mod accounts;
mod dialogs;
mod view;

use crate::config::{self, ChatCfg, Config, Project};
use crate::term::{self, Term};
use crate::i18n::tr;
use crate::trf;
use crate::updater::{self, Upd};
use crate::{bots, claude, git, idle, ssh, voice};
use std::sync::{Arc, Mutex};
use egui::{Align, Align2, Color32, Frame, Key, Layout, Margin, Modifiers, RichText, Sense, vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Clave de la terminal rápida en el daemon.
// (con el nombre anterior a propósito: así se reconecta a la que ya estaba abierta)
const QUICK: &str = "tonycode-quick-terminal";


#[derive(Clone, Copy, PartialEq)]
enum St {
    Off,
    Idle,
    Running,
    Needs,
    Exited,
    /// Cerrada por inactividad: al abrirla se retoma la conversación.
    Sleep,
}

#[derive(Default)]
struct ChatRt {
    term: Option<Term>,
    tracker: claude::Tracker,
    st: Option<St>,
    review: bool,
    last_poll: Option<Instant>,
    branch: String,
    branch_at: Option<Instant>,
    err: Option<String>,
    last_summary: Option<String>,
    /// Último estado reportado por los hooks de Claude y cuándo llegó.
    hooked: Option<(St, Instant)>,
    /// PR de la rama del chat (si hay) y cuándo se revisó.
    pr: Option<git::Pr>,
    pr_at: Option<Instant>,
    pr_busy: bool,
    /// Última vez que estuvo en pantalla.
    viewed: Option<Instant>,
    /// Últimas líneas antes de cerrarse por inactividad (las siguen viendo los bots).
    snap: Vec<String>,
}

impl ChatRt {
    fn st(&self) -> St {
        self.st.unwrap_or(St::Off)
    }
    fn attention(&self) -> bool {
        self.st() == St::Needs || self.review
    }
}

struct Editor {
    path: PathBuf,
    text: String,
    dirty: bool,
}

struct DiffView {
    files: Vec<crate::code::FileDiff>,
    /// Archivo que se está viendo.
    sel: usize,
}

enum Act {
    SelectProject(String),
    SelectChat(String),
    NewChat(String),
    NewShell(String),
    OpenIconPicker(IconTarget),
    SetIcon(IconTarget, Option<String>),
    PickIconFile(IconTarget),
    ToggleInbox,
    ToggleBots,
    SetBotExpanded(String, bool),
    CreatePr(String),
    OpenPr(String),
    CheckPr(String),
    Cleanup(String),
    ConfirmCleanup(String),
    Move(usize, usize, i32),
    MoveToGroup(String, usize),
    RemoveProject(String),
    AddProject(usize),
    AddGroup(String),
    DeleteGroup(usize),
    SetAccount(String, String),
    SetDefault(String),
    AddAccount(accounts::AccountFor),
    Restart(String),
    Stop(String),
    DeleteChat(String),
    Rename(String, String),
    SetGh(String),
    OpenFile(PathBuf),
    OpenLink(PathBuf),
    RefreshDiff,
    Commit,
    Revert,
    SetLang(String),
    ToggleVoice,
    SetVoice(String),
    SetVoiceRate(u32),
    TestVoice,
    Replay(String),
    StopVoice,
    SetExpanded(String, Option<bool>),
    ExpandAll(Option<bool>),
    PasteImage(String),
    SetTheme(String),
    SetFont(String),
    SetTermSize(f32),
    SetTermLine(f32),
    SetCursor(String),
    SelectBot(String),
    CreateBot,
    EditBot(String),
    SetBotAccount(String, String),
    ToggleBotApprove(String),
    RestartBot(String),
    DeleteBot(String),
    SetIdle(u32),
    SleepNow,
}

#[derive(Clone, PartialEq)]
enum IconTarget {
    Project(String),
    Bot(String),
}

/// Iniciales de un nombre: "Aceable Bot" -> "AB".
fn initials(name: &str) -> String {
    let ws: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    match ws.len() {
        0 => String::new(),
        1 => ws[0].chars().take(2).collect::<String>().to_uppercase(),
        _ => ws.iter().take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase(),
    }
}

struct NewBot {
    /// Some(id) cuando se edita un bot existente.
    editing: Option<String>,
    name: String,
    account: String,
    projects: Vec<String>,
    worktree: bool,
    approve: bool,
}

pub struct App {
    cfg: Config,
    rt: HashMap<String, ChatRt>,
    project: Option<String>,
    chat: Option<String>,
    font_name: String,
    fonts_avail: Vec<&'static str>,
    want_focus: bool,
    pal: bool,
    pal_q: String,
    pal_sel: usize,
    files: bool,
    diff_open: bool,
    /// Menú flotante abierto y dónde.
    pop: Option<(view::Pop, egui::Pos2)>,
    /// Se abrió en este mismo cuadro: el clic que lo abrió no debe cerrarlo.
    pop_new: bool,
    /// El campo de texto que se acaba de mostrar debe tomar el foco.
    modal_focus: bool,
    /// Tamaños que se ajustan arrastrando.
    files_w: f32,
    diff_w: f32,
    find_w: f32,
    quick_h: f32,
    /// ¿Hay cambios sin commit en el worktree que se va a limpiar?
    cleanup_dirty: Option<bool>,
    new_wt: bool,
    /// Árbol de archivos: contenido de cada carpeta leída y cuáles están abiertas.
    tree: HashMap<PathBuf, Vec<(String, bool)>>,
    tree_open: std::collections::HashSet<PathBuf>,
    editor: Option<Editor>,
    diff: Option<DiffView>,
    commit_msg: String,
    confirm_revert: bool,
    rename: Option<(String, String)>,
    /// Búsqueda abierta (Cmd+F).
    find: Option<crate::find::Find>,
    /// Chat cuyo worktree se quiere limpiar (confirmación).
    cleanup: Option<String>,
    /// Resultados de tareas en segundo plano (PRs): (chat, pr, mensaje).
    bg: Arc<Mutex<Vec<(String, Option<git::Pr>, Option<String>)>>>,
    new_group: Option<String>,
    toast: Option<(String, Instant)>,
    gh_hosts: Vec<ssh::GhHost>,
    last_scan: Instant,
    term_input: Vec<egui::Event>,
    /// Terminal rápida (panel de abajo, Ctrl+` o Cmd+J): un shell general, aparte de los chats.
    quick: Option<Term>,
    quick_open: bool,
    /// El teclado va a la terminal rápida (se activa al hacer clic en ella).
    quick_focus: bool,
    bot: Option<String>,
    new_bot: Option<NewBot>,
    /// Ventana para agregar una cuenta de Claude.
    new_account: Option<accounts::NewAccount>,
    /// Íconos cargados / detectados.
    icons: crate::icons::Icons,
    /// Selector de ícono abierto: a quién y el robot en edición.
    icon_pick: Option<(IconTarget, crate::icons::Robot)>,
    last_inbox: Instant,
    last_status: Instant,
    pending_enter: Vec<(String, Instant)>,
    bot_events: HashMap<String, Vec<String>>,
    upd: Arc<Mutex<Upd>>,
    upd_open: bool,
    upd_term: Option<Term>,
    /// Búsqueda manual en curso: al terminar, si hay cambios se actualiza solo.
    upd_checking: Arc<std::sync::atomic::AtomicBool>,
    upd_auto: bool,
    speaking: Option<std::process::Child>,
    voices_cache: Option<(String, Vec<(String, String)>)>,
    last_events: Instant,
    /// Cierre por inactividad: última revisión y resultado de la que corre en segundo plano.
    last_idle: Instant,
    idle_check: Arc<Mutex<idle::Check>>,
    /// Mensajes de bots que esperan a que su chat termine de despertar.
    pending_text: Vec<(String, String, Instant)>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg0 = Config::load();
        let font_name = setup_fonts(&cc.egui_ctx, &cfg0.term_font);
        term::set_theme(&cfg0.term_theme);
        crate::theme::refresh(&cc.egui_ctx);
        crate::log::log(format!("OTEA HUB {} {} iniciado", env!("CARGO_PKG_VERSION"), updater::short_commit()));
        crate::daemon::ensure_fresh();
        let cfg = Config::load();
        crate::i18n::set_lang(&cfg.lang);
        let mut cfg = cfg;
        if cfg.term_theme == "tonycode" {
            cfg.term_theme = "OteaHub".into();
        }
        if (cfg.term_line - 1.15).abs() < 0.001 {
            cfg.term_line = config::LINE; // el de fábrica anterior
        }
        cfg.save();
        let last = cfg.last_chat.clone();
        let mut app = Self {
            cfg,
            rt: HashMap::new(),
            project: None,
            chat: None,
            font_name,
            fonts_avail: available_fonts(),
            want_focus: false,
            pal: false,
            pal_q: String::new(),
            pal_sel: 0,
            files: false,
            diff_open: false,
            pop: None,
            pop_new: false,
            modal_focus: false,
            files_w: crate::theme::FILES_PANEL,
            diff_w: crate::theme::DIFF_PANEL,
            find_w: 420.0,
            quick_h: 240.0,
            cleanup_dirty: None,
            new_wt: true,
            tree: HashMap::new(),
            tree_open: Default::default(),
            editor: None,
            diff: None,
            commit_msg: String::new(),
            confirm_revert: false,
            rename: None,
            find: None,
            cleanup: None,
            bg: Arc::new(Mutex::new(Vec::new())),
            new_group: None,
            toast: None,
            gh_hosts: ssh::github_hosts(),
            last_scan: Instant::now(),
            term_input: Vec::new(),
            quick: None,
            quick_open: false,
            quick_focus: false,
            bot: None,
            new_bot: None,
            new_account: None,
            icons: Default::default(),
            icon_pick: None,
            last_inbox: Instant::now(),
            last_status: Instant::now(),
            pending_enter: Vec::new(),
            bot_events: HashMap::new(),
            upd: Arc::new(Mutex::new(Upd::Unknown)),
            upd_open: false,
            upd_term: None,
            upd_checking: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            upd_auto: false,
            speaking: None,
            voices_cache: None,
            last_events: Instant::now(),
            last_idle: Instant::now(),
            idle_check: Default::default(),
            pending_text: Vec::new(),
        };
        updater::spawn_checker(app.upd.clone(), cc.egui_ctx.clone());
        app.reattach_sessions(&cc.egui_ctx);
        crate::bridge::cleanup();
        if let Some(id) = last {
            if app.cfg.find_chat(&id).is_some() {
                app.apply(Act::SelectChat(id), &cc.egui_ctx);
            }
        }
        app
    }

    /// Se reconecta a las sesiones que siguieron vivas en el daemon mientras la app estaba cerrada.
    fn reattach_sessions(&mut self, ctx: &egui::Context) {
        #[cfg(unix)]
        for key in crate::daemon::list() {
            if key == QUICK {
                self.quick = Term::attach(&key, &self.current_dir(), ctx.clone());
                continue;
            }
            let cwd = if let Some((p, c)) = self.cfg.find_chat(&key) {
                Self::chat_cwd(p, c)
            } else if let Some(b) = self.cfg.bot(&key) {
                b.dir()
            } else {
                continue;
            };
            if let Some(t) = Term::attach(&key, &cwd, ctx.clone()) {
                let rt = self.rt.entry(key.clone()).or_default();
                rt.term = Some(t);
                rt.st = Some(St::Idle);
            }
        }
        let n = self.rt.values().filter(|r| r.term.is_some()).count();
        if n > 0 {
            crate::log::log(format!("reconectado a {n} sesiones vivas"));
            self.toast(trf!("Reconectado a {n} sesiones que siguieron trabajando", "Reconnected to {n} sessions that kept working"));
        }
        let _ = ctx;
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn chat_cwd(p: &Project, c: &ChatCfg) -> PathBuf {
        match &c.worktree {
            Some(w) => config::expand(w),
            None => config::expand(&p.path),
        }
    }

    fn active_cwd(&self) -> Option<PathBuf> {
        let id = self.chat.as_ref()?;
        let (p, c) = self.cfg.find_chat(id)?;
        Some(Self::chat_cwd(p, c))
    }

    fn current_gh(&self) -> Option<String> {
        self.project
            .as_ref()
            .and_then(|p| self.cfg.project(p))
            .and_then(|p| p.gh.clone())
            .or_else(|| self.cfg.gh_active.clone())
    }

    #[allow(clippy::too_many_arguments)]
    /// Cuenta de un chat: la que tiene su conversación. Si el proyecto cambió de cuenta, los chats
    /// anteriores siguen con la suya (en la nueva se abrirían vacíos); los nuevos usan la del proyecto.
    fn chat_account<'a>(cfg: &'a Config, p: &'a Project, c: &ChatCfg) -> &'a str {
        let cwd = Self::chat_cwd(p, c);
        let has = |a: &str| claude::session_path(&cfg.account_dir(a), &cwd, &c.session_id).exists();
        if has(&p.account) {
            return &p.account;
        }
        cfg.accounts.iter().map(|a| a.name.as_str()).find(|a| *a != p.account && has(a)).unwrap_or(&p.account)
    }

    fn spawn_claude(
        &mut self,
        key: &str,
        cwd: PathBuf,
        acct_dir: PathBuf,
        sid: String,
        prompt: Option<String>,
        extra_env: Vec<(String, String)>,
        fresh: bool,
        ctx: &egui::Context,
    ) -> bool {
        let exists = claude::session_path(&acct_dir, &cwd, &sid).exists();
        let flag = if exists { "--resume" } else { "--session-id" };
        let prompt = if exists { None } else { prompt };
        let mut prompt_file = None;
        if let Some(pr) = &prompt {
            let dir = config::app_dir().join("prompts");
            let _ = std::fs::create_dir_all(&dir);
            let f = dir.join(format!("{key}.txt"));
            if std::fs::write(&f, pr).is_ok() {
                prompt_file = Some(f);
            }
        }
        // Hooks siempre (estado exacto). En modo voz además se pide una línea "Resumen:" al final.
        let mut extra: Vec<String> = Vec::new();
        if let Some(settings) = voice::hook_settings() {
            extra.push("--settings".into());
            extra.push(settings.to_string_lossy().to_string());
        }
        if self.cfg.voice_enabled {
            if let Some(append) = voice::append_prompt(crate::i18n::en()) {
                extra.push("--append-system-prompt-file".into());
                extra.push(append.to_string_lossy().to_string());
            }
        }
        let (prog, args) = if self.cfg.login_shell {
            let sh = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
            let mut line = format!("exec {} {} {}", self.cfg.claude_cmd, flag, sid);
            for e in &extra {
                line.push_str(&format!(" '{}'", e.replace('\'', "'\\''")));
            }
            if let Some(f) = &prompt_file {
                line.push_str(&format!(" \"$(cat '{}')\"", f.display()));
            }
            (sh, vec!["-lic".to_string(), line])
        } else {
            let mut a = vec![flag.to_string(), sid];
            a.extend(extra.iter().cloned());
            if let Some(pr) = prompt {
                a.push(pr);
            }
            (self.cfg.claude_cmd.clone(), a)
        };
        let mut env = vec![
            ("CLAUDE_CONFIG_DIR".to_string(), acct_dir.to_string_lossy().to_string()),
            ("OTEAHUB_CHAT".to_string(), key.to_string()),
        ];
        env.extend(extra_env);
        let rt = self.rt.entry(key.to_string()).or_default();
        if !cwd.exists() {
            rt.err = Some(trf!("La carpeta no existe: {}", "Folder does not exist: {}", cwd.display()));
            return false;
        }
        match Term::open(key, &prog, &args, &cwd, &env, fresh, ctx.clone()) {
            Ok(t) => {
                let reattached = t.reattached;
                rt.term = Some(t);
                rt.hooked = None;
                rt.st = Some(if reattached { St::Idle } else { St::Running });
                rt.err = None;
                // Si ya existía (sigue viva en segundo plano) no se le manda de nuevo el prompt inicial.
                !reattached
            }
            Err(e) => {
                crate::log::log(format!("no pude iniciar la sesión {key}: {e}"));
                rt.err = Some(e);
                false
            }
        }
    }

    fn start_chat(&mut self, id: &str, ctx: &egui::Context) {
        self.start_chat_ex(id, false, ctx);
    }

    fn start_chat_ex(&mut self, id: &str, fresh: bool, ctx: &egui::Context) {
        let Some((p, c)) = self.cfg.find_chat(id) else { return };
        let cwd = Self::chat_cwd(p, c);
        if c.is_shell() {
            let sh = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
            let env = vec![("OTEAHUB_CHAT".to_string(), id.to_string())];
            let rt = self.rt.entry(id.to_string()).or_default();
            match Term::open(id, &sh, &["-l".to_string()], &cwd, &env, fresh, ctx.clone()) {
                Ok(t) => {
                    rt.term = Some(t);
                    rt.st = Some(St::Idle);
                    rt.err = None;
                }
                Err(e) => rt.err = Some(e),
            }
            return;
        }
        let acct_dir = self.cfg.account_dir(Self::chat_account(&self.cfg, p, c));
        let sid = c.session_id.clone();
        let prompt = c.initial_prompt.clone();
        let had_prompt = prompt.is_some();
        if self.spawn_claude(id, cwd, acct_dir, sid, prompt, vec![], fresh, ctx) && had_prompt {
            for g in &mut self.cfg.groups {
                for p in &mut g.projects {
                    if let Some(c) = p.chats.iter_mut().find(|c| c.id == id) {
                        c.initial_prompt = None;
                    }
                }
            }
            self.cfg.save();
        }
    }

    fn start_bot(&mut self, id: &str, ctx: &egui::Context) {
        self.start_bot_ex(id, false, ctx);
    }

    fn start_bot_ex(&mut self, id: &str, fresh: bool, ctx: &egui::Context) {
        let Some(bot) = self.cfg.bot(id).cloned() else { return };
        match bots::prepare(&self.cfg, &bot) {
            Ok(dir) => {
                let acct = self.cfg.account_dir(&bot.account);
                self.spawn_claude(id, dir, acct, bot.session_id.clone(), None, vec![("OTEAHUB_BOT".into(), bot.id.clone())], fresh, ctx);
            }
            Err(e) => self.rt.entry(id.to_string()).or_default().err = Some(trf!("No pude preparar la carpeta del bot: {e}", "Could not prepare the bot folder: {e}")),
        }
    }

    fn bot_event(&mut self, bot: &str, msg: String) {
        let v = self.bot_events.entry(bot.to_string()).or_default();
        let t = chrono_now();
        v.push(format!("{t} {msg}"));
        if v.len() > 30 {
            v.remove(0);
        }
    }

    /// Crea un chat en un proyecto (opcionalmente con worktree) y devuelve su id.
    fn create_chat(&mut self, path: &str, id: String, name: Option<String>, wt: bool, bot: Option<String>, prompt: Option<String>) -> Option<String> {
        let p = self.cfg.project(path)?;
        let n = p.chats.len() + 1;
        let pname = claude::sanitize(&p.name);
        let mut chat = ChatCfg {
            id: id.clone(),
            name: name.unwrap_or_else(|| format!("Chat {n}")),
            session_id: id.clone(),
            bot,
            initial_prompt: prompt,
            ..Default::default()
        };
        let root = config::expand(path);
        if wt {
            if git::is_repo(&root) {
                let slug = format!("chat-{n}-{}", &id[..4]);
                let wtp = config::app_dir().join("worktrees").join(&pname).join(&slug);
                let branch = format!("oteahub/{slug}");
                let _ = std::fs::create_dir_all(wtp.parent().unwrap());
                let wt_s = wtp.to_string_lossy().to_string();
                match git::run(&root, &["worktree", "add", "-b", &branch, &wt_s]) {
                    Ok(_) => {
                        chat.worktree = Some(config::short(&wtp));
                        chat.branch = Some(branch);
                    }
                    Err(e) => {
                    crate::log::log(format!("worktree: {e}"));
                    self.toast(trf!("Sin worktree: {e}", "No worktree: {e}"));
                },
                }
            } else {
                self.toast(tr("La carpeta no es un repo git: chat sin worktree", "Folder is not a git repo: chat without worktree"));
            }
        }
        self.cfg.project_mut(path)?.chats.push(chat);
        self.cfg.save();
        Some(id)
    }

    /// Lee las órdenes que dejan los bots en ~/.oteahub/inbox.
    fn process_inbox(&mut self, ctx: &egui::Context) {
        if self.last_inbox.elapsed() < Duration::from_millis(900) || self.cfg.bots.is_empty() {
            return;
        }
        self.last_inbox = Instant::now();
        let Ok(rd) = std::fs::read_dir(config::inbox_dir()) else { return };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "json").unwrap_or(false)).collect();
        files.sort();
        for f in files {
            let order = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str::<bots::Order>(&s).ok());
            let _ = std::fs::remove_file(&f);
            let Some(o) = order else { continue };
            let Some(bot) = self.cfg.bot(&o.bot).cloned() else { continue };
            match o.kind.as_str() {
                "delegate" => {
                    if !bot.allows(&o.project) {
                        self.bot_event(&bot.id, trf!("Rechazada: {} no está asignado a este bot", "Rejected: {} is not assigned to this bot", o.project));
                        continue;
                    }
                    let pname = self.cfg.project(&o.project).map(|p| p.name.clone()).unwrap_or_default();
                    match self.create_chat(&o.project, o.id.clone(), Some(o.title.clone()), bot.use_worktree, Some(bot.id.clone()), Some(o.text)) {
                        Some(id) => {
                            self.start_chat(&id, ctx);
                            self.bot_event(&bot.id, trf!("Delegada '{}' a {pname}", "Delegated '{}' to {pname}", o.title));
                            self.toast(trf!("{} delegó '{}' a {pname}", "{} delegated '{}' to {pname}", bot.name, o.title));
                        }
                        None => self.bot_event(&bot.id, trf!("No pude crear la tarea '{}'", "Could not create task '{}'", o.title)),
                    }
                }
                "send" => {
                    let owns = self.cfg.find_chat(&o.id).map(|(_, c)| c.bot.as_deref() == Some(bot.id.as_str())).unwrap_or(false);
                    if !owns {
                        self.bot_event(&bot.id, trf!("send rechazado: la tarea {} no es de este bot", "send rejected: task {} does not belong to this bot", &o.id[..8]));
                        continue;
                    }
                    let needs = self.rt.get(&o.id).map(|r| r.st() == St::Needs).unwrap_or(false);
                    if needs && !bot.allow_approve {
                        self.bot_event(&bot.id, trf!("Bloqueado: la tarea {} espera aprobación del usuario", "Blocked: task {} is waiting for user approval", &o.id[..8]));
                        continue;
                    }
                    if self.rt.get(&o.id).and_then(|r| r.term.as_ref()).is_none() {
                        // Estaba cerrado o en reposo: el mensaje espera a que Claude termine de abrir.
                        self.start_chat(&o.id, ctx);
                        self.pending_text.push((o.id.clone(), o.text, Instant::now()));
                        self.bot_event(&bot.id, trf!("Mensaje en espera: abriendo {}", "Message queued: opening {}", &o.id[..8]));
                        continue;
                    }
                    if let Some(t) = self.rt.get_mut(&o.id).and_then(|r| r.term.as_mut()) {
                        t.write(o.text.as_bytes());
                        self.pending_enter.push((o.id.clone(), Instant::now() + Duration::from_millis(250)));
                        self.bot_event(&bot.id, trf!("Mensaje enviado a {}", "Message sent to {}", &o.id[..8]));
                    }
                }
                _ => {}
            }
        }
    }

    /// Publica bots/<id>/status.json para que el bot vea sus tareas.
    fn write_bot_status(&mut self) {
        let now = Instant::now();
        let due: Vec<(String, Instant)> = self.pending_enter.iter().filter(|(_, t)| *t <= now).cloned().collect();
        self.pending_enter.retain(|(_, t)| *t > now);
        let mut waiting = Vec::new();
        for (id, text, at) in std::mem::take(&mut self.pending_text) {
            let Some(t) = self.rt.get_mut(&id).and_then(|r| r.term.as_mut()) else { continue };
            if t.ready() || at.elapsed().as_secs() > 25 {
                t.write(text.as_bytes());
                self.pending_enter.push((id, now + Duration::from_millis(250)));
            } else {
                waiting.push((id, text, at));
            }
        }
        self.pending_text = waiting;
        for (id, _) in due {
            if let Some(t) = self.rt.get_mut(&id).and_then(|r| r.term.as_mut()) {
                t.write(b"\r");
            }
        }
        if self.last_status.elapsed() < Duration::from_secs(2) || self.cfg.bots.is_empty() {
            return;
        }
        self.last_status = Instant::now();
        for bot in self.cfg.bots.clone() {
            if !bot.dir().exists() {
                continue;
            }
            let mut tasks = Vec::new();
            for g in &self.cfg.groups {
                for p in &g.projects {
                    for c in p.chats.iter().filter(|c| c.bot.as_deref() == Some(bot.id.as_str())) {
                        let cwd = Self::chat_cwd(p, c);
                        let rt = self.rt.entry(c.id.clone()).or_default();
                        let path = claude::session_path(&self.cfg.account_dir(Self::chat_account(&self.cfg, p, c)), &cwd, &c.session_id);
                        rt.tracker.poll(&path);
                        let state = match rt.st() {
                            St::Running => "running",
                            St::Idle | St::Sleep => "idle",
                            St::Needs => "needs",
                            St::Exited => "exited",
                            St::Off => "off",
                        };
                        let last_lines: Vec<String> = rt
                            .term
                            .as_ref()
                            .map(|t| t.screen_text())
                            .unwrap_or_else(|| rt.snap.join("\n"))
                            .lines()
                            .map(|l| l.trim_end().to_string())
                            .filter(|l| !l.trim().is_empty())
                            .collect();
                        let skip = last_lines.len().saturating_sub(40);
                        tasks.push(bots::TaskStatus {
                            id: c.id.clone(),
                            project: p.name.clone(),
                            title: c.name.clone(),
                            state: state.into(),
                            branch: c.branch.clone().unwrap_or_default(),
                            cwd: bots::cwd_string(&cwd),
                            agents_running: rt.tracker.running(),
                            last_lines: last_lines[skip..].to_vec(),
                        });
                    }
                }
            }
            let st = bots::Status {
                bot: bot.name.clone(),
                updated: chrono_now(),
                tasks,
                events: self.bot_events.get(&bot.id).cloned().unwrap_or_default(),
            };
            if let Ok(js) = serde_json::to_string_pretty(&st) {
                let path = bots::status_path(&bot.id);
                let tmp = path.with_extension("tmp");
                if std::fs::write(&tmp, js).is_ok() {
                    let _ = std::fs::rename(tmp, path);
                }
            }
        }
    }

    /// Revisa estados de todos los chats (barato: cada 400 ms).
    fn scan(&mut self, ctx: &egui::Context) {
        if self.last_scan.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.last_scan = Instant::now();
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        let mut notes: Vec<(String, String, Option<String>, Option<PathBuf>)> = Vec::new();
        for (id, rt) in self.rt.iter_mut() {
            let old = rt.st();
            let Some(t) = &mut rt.term else { continue };
            if !t.is_alive() {
                rt.st = Some(St::Exited);
                continue;
            }
            let bell = t.take_bell();
            let needs = t.needs_answer();
            let running = t.idle_secs() < 2.5;
            let new = match rt.hooked {
                // Con hooks: el estado viene de Claude; la pantalla solo corrige casos raros.
                Some((St::Running, _)) => {
                    if needs {
                        St::Needs
                    } else if t.idle_secs() > 30.0 {
                        St::Idle
                    } else {
                        St::Running
                    }
                }
                Some((St::Idle, _)) => {
                    if needs {
                        St::Needs
                    } else {
                        St::Idle
                    }
                }
                Some((St::Needs, at)) => {
                    if !needs && running && at.elapsed().as_secs() > 3 {
                        St::Running
                    } else {
                        St::Needs
                    }
                }
                _ => {
                    if needs {
                        St::Needs
                    } else if running {
                        St::Running
                    } else {
                        St::Idle
                    }
                }
            };
            let active = self.chat.as_deref() == Some(id.as_str()) || self.bot.as_deref() == Some(id.as_str());
            if active {
                rt.viewed = Some(Instant::now());
            }
            let name = self
                .cfg
                .find_chat(id)
                .map(|(_, c)| c.name.clone())
                .or_else(|| self.cfg.bot(id).map(|b| b.name.clone()))
                .unwrap_or_default();
            // Quién avisa: proyecto (o bot) con su ícono.
            let (owner, icon, dir) = match self.cfg.find_chat(id) {
                Some((p, _)) => (p.name.clone(), p.icon.clone(), Some(config::expand(&p.path))),
                None => match self.cfg.bot(id) {
                    Some(b) => (b.name.clone(), b.icon.clone(), None),
                    None => (String::new(), None, None),
                },
            };
            let shell = self.cfg.find_chat(id).map(|(_, c)| c.is_shell()).unwrap_or(false);
            if shell {
                // Una terminal normal no "termina" ni pide permiso: sin avisos.
                rt.st = Some(if running { St::Running } else { St::Idle });
                rt.review = false;
                continue;
            }
            if active && focused {
                rt.review = false;
            } else {
                if old == St::Running && new == St::Idle && t.started.elapsed().as_secs() > 8 {
                    rt.review = true;
                    notes.push((owner.clone(), trf!("Terminó: {name}", "Finished: {name}"), icon.clone(), dir.clone()));
                }
                if new == St::Needs && old != St::Needs {
                    notes.push((owner.clone(), trf!("Pide permiso: {name}", "Needs permission: {name}"), icon.clone(), dir.clone()));
                }
                if bell && new != St::Needs {
                    rt.review = true;
                }
            }
            rt.st = Some(new);
        }
        if self.cfg.notify && !focused {
            for (owner, msg, icon, dir) in notes {
                let image = match crate::icons::kind(icon.as_deref()) {
                    crate::icons::Kind::Image => icon.as_deref().map(config::expand),
                    crate::icons::Kind::Detect => dir.as_deref().and_then(|d| self.icons.detected(d)),
                    _ => None,
                };
                let badge = crate::icons::kind(icon.as_deref());
                let emoji = match &badge {
                    crate::icons::Kind::Robot(r) => crate::icons::emoji(&r.style),
                    _ => "",
                };
                notify_rich(&format!("{emoji}{}{owner}", if emoji.is_empty() { "" } else { " " }), &msg, image.as_deref());
            }
        }
        // sub agentes y rama del chat activo
        if let Some(id) = self.chat.clone() {
            if let Some((p, c)) = self.cfg.find_chat(&id) {
                let cwd = Self::chat_cwd(p, c);
                let path = claude::session_path(&self.cfg.account_dir(Self::chat_account(&self.cfg, p, c)), &cwd, &c.session_id);
                let rt = self.rt.entry(id).or_default();
                if rt.last_poll.map(|t| t.elapsed().as_secs_f32() > 1.5).unwrap_or(true) {
                    rt.last_poll = Some(Instant::now());
                    rt.tracker.poll(&path);
                }
                if rt.branch_at.map(|t| t.elapsed().as_secs() > 5).unwrap_or(true) {
                    rt.branch_at = Some(Instant::now());
                    rt.branch = git::branch(&cwd);
                }
            }
        }
    }

    /// Terminales que se pueden cerrar: nadie las ve, no trabajan, no esperan permiso ni tienen
    /// texto sin enviar. Con `now` no se exige el tiempo de inactividad.
    fn sleepers(&self, now: bool) -> Vec<idle::Candidate> {
        let limit = Duration::from_secs(self.cfg.idle_minutes as u64 * 60);
        if limit.is_zero() && !now {
            return vec![];
        }
        let quiet = |at: Option<Instant>, lim: Duration| at.map(|a| a.elapsed() >= lim).unwrap_or(true);
        let mut out = Vec::new();
        for (id, rt) in &self.rt {
            let Some(t) = rt.term.as_ref().filter(|t| t.is_alive() && !t.draft) else { continue };
            let active = self.chat.as_deref() == Some(id.as_str()) || self.bot.as_deref() == Some(id.as_str());
            let queued = self.pending_enter.iter().any(|(k, _)| k == id) || self.pending_text.iter().any(|(k, _, _)| k == id);
            if active || queued || rt.st() != St::Idle || t.idle_secs() < 10.0 {
                continue;
            }
            let shell = self.cfg.find_chat(id).map(|(_, c)| c.is_shell()).unwrap_or(false);
            // Un chat que solo se abrió para mirarlo se cierra antes.
            let peeked = !shell && !t.reattached && t.last_input.is_none() && rt.hooked.is_none();
            let lim = match (now, peeked) {
                (true, _) => Duration::ZERO,
                (_, true) => limit.min(Duration::from_secs(180)),
                _ => limit,
            };
            // Con hooks cuenta desde que Claude terminó; sin ellos, desde la última salida.
            let done = match rt.hooked {
                Some((_, at)) => at.elapsed() >= lim,
                None => t.idle_secs() >= lim.as_secs_f32(),
            };
            if done && quiet(t.last_input, lim) && quiet(rt.viewed, lim) {
                let transcript = self.transcript_path(id);
                // Hubo conversación pero no se encuentra su archivo: no se podría retomar.
                let used = t.reattached || t.last_input.is_some() || rt.hooked.is_some();
                if !shell && used && !transcript.as_ref().map(|p| p.exists()).unwrap_or(false) {
                    continue;
                }
                out.push(idle::Candidate { key: id.clone(), shell, pid: t.local_pid(), transcript });
            }
        }
        if let Some(t) = self.quick.as_ref().filter(|t| !self.quick_open && t.is_alive() && !t.draft) {
            if now || (t.idle_secs() >= limit.as_secs_f32() && quiet(t.last_input, limit)) {
                out.push(idle::Candidate { key: QUICK.into(), shell: true, pid: t.local_pid(), transcript: None });
            }
        }
        out
    }

    /// Cierra las terminales inactivas. Mirar los procesos se hace en otro hilo para no trabar la interfaz.
    fn sleep_idle(&mut self, now: bool, ctx: &egui::Context) {
        let done = self.idle_check.lock().ok().and_then(|mut c| c.done.take());
        if let Some((free, forced)) = done {
            // Pudo cambiar algo mientras se revisaba: solo las que siguen inactivas.
            let still: Vec<String> = self.sleepers(forced).into_iter().map(|c| c.key).filter(|k| free.contains(k)).collect();
            for key in &still {
                self.sleep(key);
            }
            if !still.is_empty() {
                crate::log::log(format!("{} terminales cerradas por inactividad", still.len()));
            }
            if forced {
                self.toast(trf!("{} terminales cerradas", "{} terminals closed", still.len()));
            }
        }
        if !now && self.last_idle.elapsed() < Duration::from_secs(20) {
            return;
        }
        self.last_idle = Instant::now();
        let list = self.sleepers(now);
        if list.is_empty() {
            if now {
                self.toast(tr("No hay terminales inactivas que cerrar", "No idle terminals to close"));
            }
            return;
        }
        idle::spawn_check(self.idle_check.clone(), list, now, ctx.clone());
    }

    fn sleep(&mut self, key: &str) {
        if key == QUICK {
            if let Some(mut t) = self.quick.take() {
                t.kill();
            }
            return;
        }
        let Some(rt) = self.rt.get_mut(key) else { return };
        if let Some(mut t) = rt.term.take() {
            rt.snap = t.screen_text().lines().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty()).collect();
            t.kill();
        }
        rt.hooked = None;
        rt.st = Some(St::Sleep);
    }

    /// Carpeta "actual" para la terminal rápida: la del chat o bot que se ve, o la del proyecto.
    fn current_dir(&self) -> PathBuf {
        if let Some(b) = self.bot.as_ref().and_then(|b| self.cfg.bot(b)) {
            return b.dir();
        }
        if let Some((p, c)) = self.chat.as_ref().and_then(|c| self.cfg.find_chat(c)) {
            return Self::chat_cwd(p, c);
        }
        if let Some(p) = self.project.as_ref().and_then(|p| self.cfg.project(p)) {
            return config::expand(&p.path);
        }
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
    }

    fn toggle_quick(&mut self, ctx: &egui::Context) {
        self.quick_open = !self.quick_open;
        self.quick_focus = self.quick_open;
        if self.quick_open && self.quick.as_ref().map(|t| !t.is_alive()).unwrap_or(true) {
            self.start_quick(false, ctx);
        }
        if self.quick_open {
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
        }
    }

    fn start_quick(&mut self, fresh: bool, ctx: &egui::Context) {
        let sh = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let cwd = self.current_dir();
        match Term::open(QUICK, &sh, &["-l".to_string()], &cwd, &[], fresh, ctx.clone()) {
            Ok(t) => self.quick = Some(t),
            Err(e) => {
                crate::log::log(format!("terminal rápida: {e}"));
                self.toast(trf!("No se pudo abrir la terminal: {e}", "Could not open the terminal: {e}"));
                self.quick_open = false;
            }
        }
    }

    /// El teclado va a la terminal si hay chat activo y ningún campo de texto tiene el foco.
    fn term_owns_keys(&self, ctx: &egui::Context) -> bool {
        (self.chat.is_some() || self.bot.is_some() || (self.quick_open && self.quick_focus))
            && !self.pal
            && self.new_bot.is_none()
            && self.new_account.is_none()
            && self.rename.is_none()
            && !self.confirm_revert
            && self.new_group.is_none()
            && ctx.memory(|m| m.focused().is_none())
    }

    fn grab_term_input(&mut self, ctx: &egui::Context) {
        // Esc con la búsqueda abierta la cierra (no se manda a la terminal).
        if self.find.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.find = None;
        }
        let login = self.new_account.as_ref().is_some_and(|n| n.login.as_ref().is_some_and(|t| t.is_alive()));
        if !login && !self.term_owns_keys(ctx) {
            return;
        }
        let taken: Vec<egui::Event> = ctx.input_mut(|i| {
            let mut keep = Vec::new();
            let mut take = Vec::new();
            for e in i.events.drain(..) {
                match &e {
                    egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Ime(_) => take.push(e),
                    egui::Event::Copy => take.push(e),
                    #[cfg(not(target_os = "macos"))]
                    egui::Event::Cut => take.push(e),
                    egui::Event::Key { modifiers, .. } if !modifiers.mac_cmd => take.push(e),
                    _ => keep.push(e),
                }
            }
            i.events = keep;
            take
        });
        match &mut self.new_account {
            Some(n) if login => n.input = taken,
            _ => self.term_input = taken,
        }
    }

    /// Busca actualizaciones ahora. Con `auto`, si hay cambios hace pull + install solo.
    fn check_updates(&mut self, ctx: &egui::Context, auto: bool) {
        use std::sync::atomic::Ordering;
        if self.upd_checking.load(Ordering::SeqCst) || self.upd_term.as_ref().map(|t| t.is_alive()).unwrap_or(false) {
            return;
        }
        self.upd_checking.store(true, Ordering::SeqCst);
        self.upd_auto = auto;
        let st = self.upd.clone();
        let flag = self.upd_checking.clone();
        let c2 = ctx.clone();
        std::thread::spawn(move || {
            let r = updater::check();
            if let Ok(mut s) = st.lock() {
                *s = r;
            }
            flag.store(false, Ordering::SeqCst);
            c2.request_repaint();
        });
        self.toast(tr("Buscando actualizaciones...", "Checking for updates..."));
    }

    fn start_update(&mut self, ctx: &egui::Context) {
        let (prog, args, dir) = updater::update_command();
        match Term::spawn_local(&prog, &args, &dir, &[], ctx.clone()) {
            Ok(t) => {
                self.upd_term = Some(t);
                self.upd_open = true;
            }
            Err(e) => {
                    crate::log::log(format!("update: {e}"));
                    self.toast(trf!("No se pudo iniciar la actualización: {e}", "Could not start the update: {e}"));
                },
        }
    }

    /// Cuando termina una búsqueda manual, decide qué hacer.
    fn after_check(&mut self, ctx: &egui::Context) {
        use std::sync::atomic::Ordering;
        if !self.upd_auto || self.upd_checking.load(Ordering::SeqCst) {
            return;
        }
        self.upd_auto = false;
        let upd = self.upd.lock().map(|u| u.clone()).unwrap_or_default();
        match upd {
            Upd::Available(_) => self.start_update(ctx),
            Upd::UpToDate => self.toast(trf!("Ya tienes la última versión ({})", "You already have the latest version ({})", updater::short_commit())),
            Upd::NoRepo => self.toast(tr("No encuentro de dónde actualizar. Descarga la última versión desde GitHub.", "Could not find an update source. Download the latest version from GitHub.")),
            Upd::Error(e) => {
                    crate::log::log(format!("check: {e}"));
                    self.toast(trf!("No se pudo buscar actualizaciones: {e}", "Could not check for updates: {e}"));
                },
            Upd::Unknown => {}
        }
    }


    fn say(&mut self, text: &str) {
        if let Some(mut c) = self.speaking.take() {
            let _ = c.kill();
        }
        self.speaking = voice::speak(text, &self.cfg.voice_name, self.cfg.voice_rate);
    }

    fn stop_speaking(&mut self) {
        if let Some(mut c) = self.speaking.take() {
            let _ = c.kill();
        }
    }

    fn is_speaking(&mut self) -> bool {
        match &mut self.speaking {
            Some(c) => match c.try_wait() {
                Ok(None) => true,
                _ => {
                    self.speaking = None;
                    false
                }
            },
            None => false,
        }
    }

    /// Eventos de los hooks de Claude (terminó / pide permiso).
    fn process_events(&mut self) {
        if self.last_events.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_events = Instant::now();
        let Ok(rd) = std::fs::read_dir(voice::events_dir()) else { return };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "json").unwrap_or(false)).collect();
        files.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        for f in files {
            let ev = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str::<voice::HookEvent>(&s).ok());
            let _ = std::fs::remove_file(&f);
            let Some(ev) = ev else { continue };
            let name = self
                .cfg
                .find_chat(&ev.chat)
                .map(|(_, c)| c.name.clone())
                .or_else(|| self.cfg.bot(&ev.chat).map(|b| b.name.clone()))
                .unwrap_or_default();
            let active = self.chat.as_deref() == Some(ev.chat.as_str()) || self.bot.as_deref() == Some(ev.chat.as_str());
            if let Some(rt) = self.rt.get_mut(&ev.chat) {
                let st = match ev.event.as_str() {
                    "UserPromptSubmit" | "PostToolUse" => Some(St::Running),
                    "Stop" => Some(St::Idle),
                    "Notification" => Some(St::Needs),
                    _ => None,
                };
                if let Some(st) = st {
                    rt.hooked = Some((st, Instant::now()));
                }
            }
            match ev.event.as_str() {
                "Stop" => {
                    let summary = voice::spoken_summary(&ev.text);
                    let rt = self.rt.entry(ev.chat.clone()).or_default();
                    rt.last_summary = Some(summary.clone());
                    if !active {
                        rt.review = true;
                    }
                    if self.cfg.voice_enabled && !summary.is_empty() {
                        let t = if active { summary } else { trf!("{name}: {summary}", "{name}: {summary}") };
                        self.say(&t);
                    }
                }
                "Notification" => {
                    if self.cfg.voice_enabled {
                        let t = trf!("{name} necesita tu permiso", "{name} needs your permission");
                        self.say(&t);
                    }
                }
                _ => {}
            }
        }
    }

    fn term_style(&self) -> term::Style {
        term::Style {
            pad: 20.0,
            size: self.cfg.term_size.clamp(9.0, 24.0),
            line: self.cfg.term_line.clamp(1.0, 1.6),
            cursor: match self.cfg.term_cursor.as_str() {
                "block" => term::CursorKind::Block,
                "underline" => term::CursorKind::Underline,
                _ => term::CursorKind::Bar,
            },
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            if self.pal {
                self.pal = false;
            } else {
                self.open_palette();
            }
        }
        if self.pop.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.pop = None;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Period)) {
            acts.push(Act::StopVoice);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            self.save_editor();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Equals) || i.consume_key(Modifiers::COMMAND, Key::Plus)) {
            acts.push(Act::SetTermSize(self.cfg.term_size + 1.0));
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Minus)) {
            acts.push(Act::SetTermSize(self.cfg.term_size - 1.0));
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Backtick) || i.consume_key(Modifiers::COMMAND, Key::J)) {
            self.toggle_quick(ctx);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            let key = self.active_key();
            match (&mut self.find, key) {
                (Some(f), Some(k)) if f.key == k => f.focus = true,
                (_, Some(k)) => self.find = Some(crate::find::Find::new(&k)),
                _ => {}
            }
        }
        // Cmd+1..9: n-ésimo chat del proyecto actual.
        let nums = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        for (n, k) in nums.iter().enumerate() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, *k)) {
                let id = self.project.as_ref().and_then(|p| self.cfg.find_project(p)).and_then(|(g, i)| self.cfg.groups[g].projects[i].chats.get(n)).map(|c| c.id.clone());
                if let Some(id) = id {
                    acts.push(Act::SelectChat(id));
                }
            }
        }
        // Cmd+Shift+[ / ]: chat anterior / siguiente (de todos los proyectos).
        let cs = Modifiers::COMMAND | Modifiers::SHIFT;
        let prev = ctx.input_mut(|i| i.consume_key(cs, Key::OpenBracket) || i.consume_key(cs, Key::OpenCurlyBracket));
        let next = ctx.input_mut(|i| i.consume_key(cs, Key::CloseBracket) || i.consume_key(cs, Key::CloseCurlyBracket));
        if prev || next {
            let all: Vec<String> = self.cfg.groups.iter().flat_map(|g| g.projects.iter()).flat_map(|p| p.chats.iter().map(|c| c.id.clone())).collect();
            if !all.is_empty() {
                let cur = self.chat.as_ref().and_then(|c| all.iter().position(|x| x == c));
                let i = match cur {
                    Some(i) if next => (i + 1) % all.len(),
                    Some(i) => (i + all.len() - 1) % all.len(),
                    None => 0,
                };
                acts.push(Act::SelectChat(all[i].clone()));
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::T)) {
            if let Some(p) = self.project.clone() {
                acts.push(Act::NewChat(p));
            }
        }
    }

    fn save_editor(&mut self) {
        if let Some(ed) = &mut self.editor {
            match std::fs::write(&ed.path, &ed.text) {
                Ok(_) => {
                    ed.dirty = false;
                    let n = ed.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    self.toast(trf!("Guardado {n}", "Saved {n}"));
                }
                Err(e) => self.toast(trf!("No se pudo guardar: {e}", "Could not save: {e}")),
            }
        }
    }

    /// Revisa o crea el PR de una rama en segundo plano.
    fn spawn_pr(&mut self, id: String, cwd: PathBuf, branch: String, create: bool, ctx: &egui::Context) {
        let rt = self.rt.entry(id.clone()).or_default();
        if rt.pr_busy {
            return;
        }
        rt.pr_busy = true;
        rt.pr_at = Some(Instant::now());
        let bg = self.bg.clone();
        let c2 = ctx.clone();
        std::thread::spawn(move || {
            let mut msg = None;
            if create {
                let cmd = format!("git push -u origin {b} && gh pr create --fill --head {b}", b = git::q(&branch));
                match git::sh(&cwd, &cmd) {
                    Ok(_) => msg = Some(tr("PR creado", "PR created").to_string()),
                    Err(e) => {
                        crate::log::log(format!("crear PR {branch}: {e}"));
                        msg = Some(trf!("No se pudo crear el PR: {e}", "Could not create the PR: {e}"));
                    }
                }
            }
            let pr = git::pr_status(&cwd, &branch);
            if let Ok(mut v) = bg.lock() {
                v.push((id, pr, msg));
            }
            c2.request_repaint();
        });
    }

    /// Estado del PR del chat activo cada 2 minutos.
    fn pr_poll(&mut self, ctx: &egui::Context) {
        let Some(id) = self.chat.clone() else { return };
        let Some((_, c)) = self.cfg.find_chat(&id) else { return };
        if c.branch.is_none() {
            return;
        }
        let due = self.rt.get(&id).and_then(|r| r.pr_at).map(|t| t.elapsed().as_secs() > 120).unwrap_or(true);
        if due {
            self.apply(Act::CheckPr(id), ctx);
        }
    }

    fn drain_bg(&mut self) {
        let items: Vec<_> = self.bg.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
        for (id, pr, msg) in items {
            let rt = self.rt.entry(id).or_default();
            rt.pr_busy = false;
            rt.pr = pr;
            if let Some(m) = msg {
                self.toast(m);
            }
        }
    }

    /// Texto para pegar en un reporte de bug: versión, sistema, daemon, sesiones y el final del log.
    fn diagnostics(&self) -> String {
        let os = std::process::Command::new("sw_vers")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_else(|_| std::env::consts::OS.to_string());
        let daemon = match crate::daemon::hello() {
            Some(h) => format!("{} proto {} ({} sesiones)", h.version, h.proto, h.sessions),
            None => "no corre".into(),
        };
        let chats: usize = self.cfg.groups.iter().flat_map(|g| g.projects.iter()).map(|p| p.chats.len()).sum();
        let live = self.rt.values().filter(|r| r.term.as_ref().map(|t| t.is_alive()).unwrap_or(false)).count();
        format!(
            "OTEA HUB {} ({})\nsistema: {os} {}\ndaemon: {daemon}\nproyectos: {} · chats: {chats} · bots: {} · sesiones vivas: {live}\nvoz: {} · idioma: {}\n\n--- log ---\n{}",
            env!("CARGO_PKG_VERSION"),
            updater::BUILT_COMMIT,
            std::env::consts::ARCH,
            self.cfg.groups.iter().map(|g| g.projects.len()).sum::<usize>(),
            self.cfg.bots.len(),
            self.cfg.voice_enabled,
            self.cfg.lang,
            crate::log::tail(80)
        )
    }

    /// Historial (.jsonl) de la sesión de Claude de un chat o bot. None para un Shell.
    fn transcript_path(&self, key: &str) -> Option<PathBuf> {
        if let Some((p, c)) = self.cfg.find_chat(key) {
            if c.is_shell() {
                return None;
            }
            let cwd = Self::chat_cwd(p, c);
            return Some(crate::find::transcript(&self.cfg.account_dir(Self::chat_account(&self.cfg, p, c)), &cwd, &c.session_id));
        }
        let b = self.cfg.bots.iter().find(|b| b.id == key)?;
        Some(crate::find::transcript(&self.cfg.account_dir(&b.account), &b.dir(), &b.session_id))
    }

    /// Chat o bot que se está viendo.
    fn active_key(&self) -> Option<String> {
        self.bot.clone().or_else(|| self.chat.clone())
    }

    fn apply(&mut self, act: Act, ctx: &egui::Context) {
        match act {
            Act::SelectProject(path) => {
                self.project = Some(path.clone());
                let first = self.cfg.project(&path).and_then(|p| p.chats.first().map(|c| c.id.clone()));
                match first {
                    Some(id) => self.apply(Act::SelectChat(id), ctx),
                    None => {
                        let keep = self.new_wt;
                        self.new_wt = false;
                        self.apply(Act::NewChat(path), ctx);
                        self.new_wt = keep;
                    }
                }
            }
            Act::SelectChat(id) => {
                let Some((p, _)) = self.cfg.find_chat(&id) else { return };
                let ppath = p.path.clone();
                if self.chat.as_deref() != Some(&id) {
                    self.tree.clear();
                    self.tree_open.clear();
                    self.diff = None;
                    if self.diff_open {
                        self.chat = Some(id.clone());
                        self.apply(Act::RefreshDiff, ctx);
                    }
                }
                self.project = Some(ppath);
                self.chat = Some(id.clone());
                self.bot = None;
                self.want_focus = true;
                if self.cfg.last_chat.as_deref() != Some(&id) {
                    self.cfg.last_chat = Some(id.clone());
                    self.cfg.save();
                }
                let rt = self.rt.entry(id.clone()).or_default();
                rt.review = false;
                if rt.term.is_none() && rt.st() != St::Exited && rt.err.is_none() {
                    self.start_chat(&id, ctx);
                }
            }
            Act::CreatePr(id) => {
                let Some((p, c)) = self.cfg.find_chat(&id) else { return };
                let (Some(branch), cwd) = (c.branch.clone(), Self::chat_cwd(p, c)) else {
                    self.toast(tr("Este chat no tiene rama propia", "This chat has no branch of its own"));
                    return;
                };
                self.spawn_pr(id, cwd, branch, true, ctx);
                self.toast(tr("Subiendo la rama y creando el PR...", "Pushing the branch and creating the PR..."));
            }
            Act::CheckPr(id) => {
                let Some((p, c)) = self.cfg.find_chat(&id) else { return };
                if let Some(branch) = c.branch.clone() {
                    let cwd = Self::chat_cwd(p, c);
                    self.spawn_pr(id, cwd, branch, false, ctx);
                }
            }
            Act::OpenPr(id) => {
                if let Some(pr) = self.rt.get(&id).and_then(|r| r.pr.clone()) {
                    term::open_url(&pr.url);
                }
            }
            Act::Cleanup(id) => self.cleanup = Some(id),
            Act::ConfirmCleanup(id) => {
                let Some((p, c)) = self.cfg.find_chat(&id) else { return };
                let (root, wt, branch) = (PathBuf::from(config::expand(&p.path)), c.worktree.clone(), c.branch.clone());
                if let Some(mut rt) = self.rt.remove(&id) {
                    if let Some(t) = rt.term.as_mut() {
                        t.kill();
                    }
                }
                let mut errs = Vec::new();
                if let Some(w) = &wt {
                    let w = config::expand(w);
                    if let Err(e) = git::run(&root, &["worktree", "remove", "--force", &w.to_string_lossy()]) {
                        errs.push(e);
                    }
                    let _ = git::run(&root, &["worktree", "prune"]);
                }
                if let Some(b) = &branch {
                    if let Err(e) = git::run(&root, &["branch", "-D", b]) {
                        errs.push(e);
                    }
                }
                for g in &mut self.cfg.groups {
                    for p in &mut g.projects {
                        p.chats.retain(|c| c.id != id);
                    }
                }
                if self.chat.as_deref() == Some(&id) {
                    self.chat = None;
                }
                self.cfg.save();
                if errs.is_empty() {
                    self.toast(tr("Worktree y rama eliminados", "Worktree and branch removed"));
                } else {
                    let e = errs.join(" / ");
                    crate::log::log(format!("limpieza de worktree: {e}"));
                    self.toast(trf!("Limpieza con errores: {e}", "Cleanup had errors: {e}"));
                }
            }
            Act::ToggleInbox => {
                self.cfg.inbox_collapsed = !self.cfg.inbox_collapsed;
                self.cfg.save();
            }
            Act::ToggleBots => {
                self.cfg.bots_collapsed = !self.cfg.bots_collapsed;
                self.cfg.save();
            }
            Act::SetBotExpanded(id, v) => {
                if let Some(b) = self.cfg.bots.iter_mut().find(|b| b.id == id) {
                    b.expanded = Some(v);
                }
                self.cfg.save();
            }
            Act::OpenIconPicker(t) => {
                let (cur, name) = match &t {
                    IconTarget::Project(p) => {
                        let pr = self.cfg.find_project(p).map(|(g, i)| &self.cfg.groups[g].projects[i]);
                        (pr.and_then(|p| p.icon.clone()), pr.map(|p| p.name.clone()).unwrap_or_default())
                    }
                    IconTarget::Bot(id) => {
                        let b = self.cfg.bots.iter().find(|b| &b.id == id);
                        (b.and_then(|b| b.icon.clone()), b.map(|b| b.name.clone()).unwrap_or_default())
                    }
                };
                let robot = cur.as_deref().and_then(crate::icons::parse_robot).unwrap_or(crate::icons::Robot {
                    style: "good".into(),
                    color: 0,
                    initials: initials(&name),
                });
                self.icon_pick = Some((t, robot));
            }
            Act::PickIconFile(t) => {
                if let Some(f) = rfd::FileDialog::new()
                    .set_title(tr("Elige una imagen (png, ico, jpg, webp)", "Choose an image (png, ico, jpg, webp)"))
                    .add_filter("Imagen", &["png", "ico", "jpg", "jpeg", "webp", "gif"])
                    .pick_file()
                {
                    let path = config::short(&f);
                    self.apply(Act::SetIcon(t, Some(path)), ctx);
                }
            }
            Act::SetIcon(t, v) => {
                match &t {
                    IconTarget::Project(p) => {
                        if let Some(p) = self.cfg.project_mut(p) {
                            p.icon = v;
                        }
                    }
                    IconTarget::Bot(id) => {
                        if let Some(b) = self.cfg.bots.iter_mut().find(|b| &b.id == id) {
                            b.icon = v;
                        }
                    }
                }
                self.icons.reset();
                self.icon_pick = None;
                self.cfg.save();
            }
            Act::NewShell(path) => {
                let id = uuid::Uuid::new_v4().to_string();
                if let Some(id) = self.create_chat(&path, id, Some("Shell".into()), false, None, None) {
                    if let Some(p) = self.cfg.project_mut(&path) {
                        if let Some(c) = p.chats.iter_mut().find(|c| c.id == id) {
                            c.kind = Some("shell".into());
                        }
                    }
                    self.cfg.save();
                    self.apply(Act::SelectChat(id), ctx);
                }
            }
            Act::NewChat(path) => {
                let id = uuid::Uuid::new_v4().to_string();
                if let Some(id) = self.create_chat(&path, id, None, self.new_wt, None, None) {
                    self.apply(Act::SelectChat(id), ctx);
                }
            }
            Act::Move(gi, pi, d) => {
                let len = self.cfg.groups[gi].projects.len() as i32;
                let j = pi as i32 + d;
                if j >= 0 && j < len {
                    self.cfg.groups[gi].projects.swap(pi, j as usize);
                    self.cfg.save();
                }
            }
            Act::MoveToGroup(path, gj) => {
                if let Some((gi, pi)) = self.cfg.find_project(&path) {
                    let p = self.cfg.groups[gi].projects.remove(pi);
                    self.cfg.groups[gj].projects.push(p);
                    self.cfg.save();
                }
            }
            Act::RemoveProject(path) => {
                if let Some((gi, pi)) = self.cfg.find_project(&path) {
                    let p = self.cfg.groups[gi].projects.remove(pi);
                    for c in &p.chats {
                        if let Some(mut rt) = self.rt.remove(&c.id) {
                            if let Some(t) = rt.term.as_mut() {
                                t.kill();
                            }
                        }
                        if self.chat.as_deref() == Some(&c.id) {
                            self.chat = None;
                        }
                    }
                    if self.project.as_deref() == Some(&path) {
                        self.project = None;
                    }
                    self.cfg.save();
                }
            }
            Act::AddProject(gi) => {
                if let Some(dir) = rfd::FileDialog::new().set_title(tr("Elige la carpeta del proyecto", "Choose the project folder")).pick_folder() {
                    let path = config::short(&dir);
                    if self.cfg.find_project(&path).is_some() {
                        self.toast(tr("Ese proyecto ya está agregado", "That project is already added"));
                        return;
                    }
                    let name = dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(path.clone());
                    if self.cfg.groups.is_empty() {
                        self.cfg.groups.push(config::Group { name: "Proyectos".into(), projects: vec![] });
                    }
                    let gi = gi.min(self.cfg.groups.len() - 1);
                    self.cfg.groups[gi].projects.push(Project {
                        name,
                        path: path.clone(),
                        account: self.cfg.default_account.clone(),
                        gh: None,
                        icon: None,
                        expanded: None,
                        chats: vec![],
                    });
                    self.cfg.save();
                    self.project = Some(path);
                }
            }
            Act::AddGroup(name) => {
                if !name.trim().is_empty() {
                    self.cfg.groups.push(config::Group { name: name.trim().into(), projects: vec![] });
                    self.cfg.save();
                }
            }
            Act::DeleteGroup(gi) => {
                if self.cfg.groups.get(gi).map(|g| g.projects.is_empty()).unwrap_or(false) {
                    self.cfg.groups.remove(gi);
                    self.cfg.save();
                }
            }
            Act::SetAccount(path, a) => {
                if let Some(p) = self.cfg.project_mut(&path) {
                    if p.account != a {
                        p.account = a.clone();
                        self.cfg.save();
                        self.toast(trf!("Los chats nuevos usarán claude-{a}. Los anteriores siguen con su cuenta.", "New chats will use claude-{a}. Earlier ones keep their account."));
                    }
                }
            }
            Act::SetIdle(m) => {
                self.cfg.idle_minutes = m;
                self.cfg.save();
            }
            Act::SleepNow => self.sleep_idle(true, ctx),
            Act::AddAccount(target) => self.open_new_account(target),
            Act::SetDefault(a) => {
                self.cfg.default_account = a;
                self.cfg.save();
            }
            Act::Restart(id) => {
                if let Some(rt) = self.rt.get_mut(&id) {
                    if let Some(t) = rt.term.as_mut() {
                        if !t.is_daemon() {
                            t.kill();
                        }
                    }
                    rt.term = None;
                    rt.err = None;
                    rt.st = None;
                }
                self.start_chat_ex(&id, true, ctx);
                self.want_focus = true;
            }
            Act::Stop(id) => {
                if let Some(rt) = self.rt.get_mut(&id) {
                    if let Some(t) = rt.term.as_mut() {
                        t.kill();
                    }
                    rt.term = None;
                    rt.st = Some(St::Off);
                }
            }
            Act::DeleteChat(id) => {
                if let Some(mut rt) = self.rt.remove(&id) {
                    if let Some(t) = rt.term.as_mut() {
                        t.kill();
                    }
                }
                let mut wt = None;
                for g in &mut self.cfg.groups {
                    for p in &mut g.projects {
                        if let Some(i) = p.chats.iter().position(|c| c.id == id) {
                            wt = p.chats.remove(i).worktree;
                        }
                    }
                }
                if self.chat.as_deref() == Some(&id) {
                    self.chat = None;
                }
                self.cfg.save();
                if let Some(w) = wt {
                    self.toast(trf!("Chat eliminado. El worktree sigue en {w}", "Chat deleted. The worktree is still at {w}"));
                }
            }
            Act::Rename(id, name) => {
                for g in &mut self.cfg.groups {
                    for p in &mut g.projects {
                        if let Some(c) = p.chats.iter_mut().find(|c| c.id == id) {
                            c.name = name.clone();
                        }
                    }
                }
                self.cfg.save();
            }
            Act::SetGh(alias) => {
                self.cfg.gh_active = Some(alias.clone());
                let host = self.gh_hosts.iter().find(|h| h.alias == alias).cloned();
                let mut applied = String::new();
                if let Some(path) = self.project.clone() {
                    if let Some(p) = self.cfg.project_mut(&path) {
                        p.gh = Some(alias.clone());
                    }
                    let root = config::expand(&path);
                    if let (Some(h), true) = (&host, git::is_repo(&root)) {
                        if !h.key.is_empty() {
                            let key = config::expand(&h.key);
                            let cmd = format!("ssh -i {} -o IdentitiesOnly=yes", key.display());
                            let _ = git::run(&root, &["config", "core.sshCommand", &cmd]);
                        }
                        if let Some(id) = self.cfg.gh_identities.iter().find(|i| i.host == alias).cloned() {
                            if let Some(u) = id.user {
                                let _ = git::run(&root, &["config", "user.name", &u]);
                            }
                            if let Some(e) = id.email {
                                let _ = git::run(&root, &["config", "user.email", &e]);
                            }
                        }
                        applied = format!(" y aplicada en {}", path);
                    }
                }
                self.cfg.save();
                let label = host.map(|h| h.label()).unwrap_or(alias);
                self.toast(format!("GitHub: {label} activa{applied}"));
            }
            Act::OpenLink(path) => {
                self.files = true;
                self.apply(Act::OpenFile(path), ctx);
            }
            Act::OpenFile(path) => {
                if self.editor.as_ref().map(|e| e.dirty).unwrap_or(false) {
                    self.toast(tr("Guarda (Cmd+S) o descarta el archivo actual primero", "Save (Cmd+S) or discard the current file first"));
                    return;
                }
                match std::fs::metadata(&path) {
                    Ok(m) if m.len() > 2_000_000 => self.toast(tr("Archivo muy grande para el editor", "File too large for the editor")),
                    _ => match std::fs::read_to_string(&path) {
                        Ok(text) => self.editor = Some(Editor { path, text, dirty: false }),
                        Err(_) => self.toast(tr("No es un archivo de texto", "Not a text file")),
                    },
                }
            }
            Act::RefreshDiff => {
                let Some(cwd) = self.active_cwd() else { return };
                let raw = |a: &[&str]| git::run(&cwd, &[&["-c", "core.quotepath=off"], a].concat());
                let status = raw(&["status", "--porcelain"]).unwrap_or_default();
                let diff = raw(&["diff", "HEAD"]).or_else(|_| raw(&["diff"])).unwrap_or_default();
                // Al actualizar se queda en el mismo archivo.
                let old = self.diff.as_ref().and_then(|d| d.files.get(d.sel)).map(|f| f.path.clone());
                let files = crate::code::parse_diff(&status, &diff);
                let sel = files.iter().position(|f| Some(&f.path) == old.as_ref()).unwrap_or(0);
                self.diff = Some(DiffView { files, sel });
            }
            Act::Commit => {
                let Some(cwd) = self.active_cwd() else { return };
                let msg = self.commit_msg.trim().to_string();
                let r = git::run(&cwd, &["add", "-A"]).and_then(|_| git::run(&cwd, &["commit", "-m", &msg]));
                match r {
                    Ok(_) => {
                        self.commit_msg.clear();
                        self.toast(tr("Commit creado", "Commit created"));
                    }
                    Err(e) => {
                    crate::log::log(format!("commit: {e}"));
                    self.toast(trf!("Commit falló: {e}", "Commit failed: {e}"));
                },
                }
                self.apply(Act::RefreshDiff, ctx);
            }
            Act::SetTheme(t) => {
                term::set_theme(&t);
                crate::theme::refresh(ctx);
                self.cfg.term_theme = t;
                self.cfg.save();
            }
            Act::SetFont(f) => {
                self.font_name = setup_fonts(ctx, &f);
                self.cfg.term_font = f;
                self.cfg.save();
            }
            Act::SetTermSize(v) => {
                self.cfg.term_size = v.clamp(9.0, 24.0);
                self.cfg.save();
            }
            Act::SetTermLine(v) => {
                self.cfg.term_line = v.clamp(1.0, 1.6);
                self.cfg.save();
            }
            Act::SetCursor(c) => {
                self.cfg.term_cursor = c;
                self.cfg.save();
            }
            Act::PasteImage(key) => {
                // Claude Code toma la imagen del portapapeles cuando recibe Ctrl+V.
                if let Some(t) = self.rt.get_mut(&key).and_then(|r| r.term.as_mut()) {
                    t.write(&[0x16]);
                    self.want_focus = true;
                }
            }
            Act::SetExpanded(path, v) => {
                if let Some(p) = self.cfg.project_mut(&path) {
                    p.expanded = v;
                    self.cfg.save();
                }
            }
            Act::ExpandAll(v) => {
                for g in &mut self.cfg.groups {
                    for p in &mut g.projects {
                        p.expanded = v;
                    }
                }
                self.cfg.save();
            }
            Act::ToggleVoice => {
                self.cfg.voice_enabled = !self.cfg.voice_enabled;
                self.cfg.save();
                if self.cfg.voice_enabled {
                    self.toast(tr(
                        "Modo voz activado. Reinicia los chats abiertos (↻) para que lo tomen.",
                        "Voice mode on. Restart open chats (↻) so they pick it up.",
                    ));
                } else {
                    self.stop_speaking();
                }
            }
            Act::SetVoice(v) => {
                self.cfg.voice_name = v;
                self.cfg.save();
                self.say(tr("Hola, así sueno.", "Hi, this is how I sound."));
            }
            Act::SetVoiceRate(r) => {
                self.cfg.voice_rate = r;
                self.cfg.save();
            }
            Act::TestVoice => {
                self.say(tr("Listo. Arreglé el bug de agencias y los tests pasan.", "Done. I fixed the agencies bug and the tests pass."));
            }
            Act::Replay(id) => {
                if let Some(s) = self.rt.get(&id).and_then(|r| r.last_summary.clone()) {
                    self.say(&s);
                }
            }
            Act::StopVoice => self.stop_speaking(),
            Act::SetLang(l) => {
                crate::i18n::set_lang(&l);
                self.cfg.lang = l;
                self.cfg.save();
            }
            Act::SelectBot(id) => {
                self.bot = Some(id.clone());
                self.chat = None;
                self.files = false;
                self.diff_open = false;
                self.want_focus = true;
                let rt = self.rt.entry(id.clone()).or_default();
                rt.review = false;
                if rt.term.is_none() && rt.st() != St::Exited && rt.err.is_none() {
                    self.start_bot(&id, ctx);
                }
            }
            Act::EditBot(id) => {
                if let Some(b) = self.cfg.bots.iter().find(|b| b.id == id) {
                    self.new_bot = Some(NewBot {
                        editing: Some(id.clone()),
                        name: b.name.clone(),
                        account: b.account.clone(),
                        projects: b.projects.clone(),
                        worktree: b.use_worktree,
                        approve: b.allow_approve,
                    });
                }
            }
            Act::CreateBot => {
                let Some(nb) = self.new_bot.take() else { return };
                if let Some(id) = nb.editing.clone() {
                    let Some(b) = self.cfg.bots.iter_mut().find(|b| b.id == id) else { return };
                    let account_changed = b.account != nb.account;
                    if !nb.name.trim().is_empty() {
                        b.name = nb.name.trim().into();
                    }
                    b.account = nb.account;
                    b.projects = nb.projects;
                    b.use_worktree = nb.worktree;
                    b.allow_approve = nb.approve;
                    let bot = b.clone();
                    self.cfg.save();
                    // Reescribe su CLAUDE.md con la lista nueva. `./tc projects` y `./tc delegate`
                    // leen la configuración en el momento, así que el cambio aplica ya.
                    if let Err(e) = bots::prepare(&self.cfg, &bot) {
                        crate::log::log(format!("editar bot: {e}"));
                    }
                    let n = self.cfg.bot_projects(&bot).len();
                    self.toast(if account_changed {
                        trf!("Bot actualizado ({n} proyectos). Reinícialo para usar la cuenta nueva.", "Bot updated ({n} projects). Restart it to use the new account.")
                    } else {
                        trf!("Bot actualizado: ya puede delegar a {n} proyectos.", "Bot updated: it can now delegate to {n} projects.")
                    });
                    return;
                }
                let id = uuid::Uuid::new_v4().to_string();
                self.cfg.bots.push(config::Bot {
                    id: id.clone(),
                    name: if nb.name.trim().is_empty() { "Lead Bot".into() } else { nb.name.trim().into() },
                    account: nb.account,
                    session_id: id.clone(),
                    projects: nb.projects,
                    use_worktree: nb.worktree,
                    allow_approve: nb.approve,
                    expanded: None,
                    icon: None,
                });
                self.cfg.save();
                self.apply(Act::SelectBot(id), ctx);
            }
            Act::SetBotAccount(id, a) => {
                if let Some(b) = self.cfg.bots.iter_mut().find(|b| b.id == id) {
                    if b.account != a {
                        b.account = a.clone();
                        self.cfg.save();
                        self.toast(trf!("El bot usará claude-{a}. Reinícialo para aplicarlo.", "The bot will use claude-{a}. Restart it to apply."));
                    }
                }
            }
            Act::ToggleBotApprove(id) => {
                if let Some(b) = self.cfg.bots.iter_mut().find(|b| b.id == id) {
                    b.allow_approve = !b.allow_approve;
                    let on = b.allow_approve;
                    self.cfg.save();
                    self.toast(if on { tr("El bot puede responder prompts de permiso (reinícialo)", "The bot can answer permission prompts (restart it)") } else { tr("El bot ya no puede aprobar permisos (reinícialo)", "The bot can no longer approve permissions (restart it)") });
                }
            }
            Act::RestartBot(id) => {
                if let Some(rt) = self.rt.get_mut(&id) {
                    if let Some(t) = rt.term.as_mut() {
                        if !t.is_daemon() {
                            t.kill();
                        }
                    }
                    rt.term = None;
                    rt.err = None;
                    rt.st = None;
                }
                self.start_bot_ex(&id, true, ctx);
                self.want_focus = true;
            }
            Act::DeleteBot(id) => {
                if let Some(mut rt) = self.rt.remove(&id) {
                    if let Some(t) = rt.term.as_mut() {
                        t.kill();
                    }
                }
                self.cfg.bots.retain(|b| b.id != id);
                if self.bot.as_deref() == Some(&id) {
                    self.bot = None;
                }
                self.cfg.save();
                self.toast(tr("Bot eliminado (sus tareas siguen en cada proyecto)", "Bot deleted (its tasks remain in each project)"));
            }
            Act::Revert => {
                let Some(cwd) = self.active_cwd() else { return };
                match git::run(&cwd, &["restore", "--staged", "--worktree", "."]) {
                    Ok(_) => self.toast(tr("Cambios revertidos (los archivos nuevos sin seguimiento se conservan)", "Changes reverted (new untracked files are kept)")),
                    Err(e) => {
                    crate::log::log(format!("revert: {e}"));
                    self.toast(trf!("No se pudo revertir: {e}", "Could not revert: {e}"));
                },
                }
                self.apply(Act::RefreshDiff, ctx);
            }
        }
    }

    // ---------- UI ----------

    fn bot_tasks(&self, bid: &str) -> Vec<(String, String, String, St, bool)> {
        let mut v = Vec::new();
        for g in &self.cfg.groups {
            for p in &g.projects {
                for c in p.chats.iter().filter(|c| c.bot.as_deref() == Some(bid)) {
                    let (st, review) = self.rt.get(&c.id).map(|r| (r.st(), r.review)).unwrap_or((St::Off, false));
                    v.push((c.id.clone(), p.name.clone(), c.name.clone(), st, review));
                }
            }
        }
        v
    }

}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::kit::track_focus(ctx);
        let mut acts = Vec::new();
        self.shortcuts(ctx, &mut acts);
        self.grab_term_input(ctx);
        for t in self.rt.values().filter_map(|r| r.term.as_ref()).chain(self.quick.as_ref()) {
            t.set_hidden();
        }
        self.scan(ctx);
        self.sleep_idle(false, ctx);
        self.after_check(ctx);
        self.process_events();
        self.drain_bg();
        self.pr_poll(ctx);
        self.process_inbox(ctx);
        self.write_bot_status();
        self.status_bar(ctx);
        self.sidebar(ctx, &mut acts);
        self.central(ctx, &mut acts);
        self.modals(ctx, &mut acts);
        for a in acts {
            self.apply(a, ctx);
        }
        if self.rt.values().any(|r| r.term.is_some()) {
            ctx.request_repaint_after(Duration::from_millis(700));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cfg.save();
        self.rt.clear();
    }
}

/// terminal-notifier (Homebrew), si está: permite mostrar la imagen del proyecto.
#[cfg(target_os = "macos")]
fn terminal_notifier() -> Option<PathBuf> {
    ["/opt/homebrew/bin/terminal-notifier", "/usr/local/bin/terminal-notifier"].iter().map(PathBuf::from).find(|p| p.exists())
}

/// Notificación con título (proyecto o bot) y, si se puede, su ícono.
fn notify_rich(title: &str, msg: &str, image: Option<&Path>) {
    #[cfg(target_os = "macos")]
    {
        if let Some(tn) = terminal_notifier() {
            let mut cmd = std::process::Command::new(tn);
            let group = format!("oteahub-{title}");
            cmd.args(["-title", "OTEA HUB", "-subtitle", title, "-message", msg, "-group", group.as_str()]);
            if let Some(img) = image {
                let img = img.to_string_lossy().to_string();
                cmd.args(["-contentImage", img.as_str()]);
            }
            if cmd.spawn().is_ok() {
                return;
            }
        }
        let q = |s: &str| s.replace('\\', "").replace('"', "'");
        let _ = std::process::Command::new("osascript")
            .args(["-e", &format!("display notification \"{}\" with title \"OTEA HUB\" subtitle \"{}\"", q(msg), q(title))])
            .spawn();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (title, msg, image);
    }
}

#[allow(dead_code)]
fn notify(msg: &str) {
    #[cfg(target_os = "macos")]
    {
        let m = msg.replace('"', "'");
        let _ = std::process::Command::new("osascript")
            .args(["-e", &format!("display notification \"{m}\" with title \"OTEA HUB\"")])
            .spawn();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = msg;
    }
}

/// Fuentes monoespaciadas que se buscan en el sistema, en orden de preferencia para "auto".
/// Cada una: (nombre visible, [regular, negrita, cursiva, negrita cursiva]) con (ruta, índice en .ttc).
fn font_catalog() -> Vec<(&'static str, [(String, u32); 4])> {
    let home = config::home();
    let lib = |f: &str| home.join("Library/Fonts").join(f).to_string_lossy().to_string();
    let sys = |f: &str| format!("/Library/Fonts/{f}");
    let term = |f: &str| format!("/System/Applications/Utilities/Terminal.app/Contents/Resources/Fonts/{f}");
    vec![
        ("MesloLGS NF", [
            (lib("MesloLGS NF Regular.ttf"), 0), (lib("MesloLGS NF Bold.ttf"), 0),
            (lib("MesloLGS NF Italic.ttf"), 0), (lib("MesloLGS NF Bold Italic.ttf"), 0)]),
        ("JetBrainsMono Nerd Font", [
            (lib("JetBrainsMonoNerdFont-Regular.ttf"), 0), (lib("JetBrainsMonoNerdFont-Bold.ttf"), 0),
            (lib("JetBrainsMonoNerdFont-Italic.ttf"), 0), (lib("JetBrainsMonoNerdFont-BoldItalic.ttf"), 0)]),
        ("JetBrains Mono", [
            (lib("JetBrainsMono-Regular.ttf"), 0), (lib("JetBrainsMono-Bold.ttf"), 0),
            (lib("JetBrainsMono-Italic.ttf"), 0), (lib("JetBrainsMono-BoldItalic.ttf"), 0)]),
        ("SF Mono", [
            (term("SFMono-Regular.otf"), 0), (term("SFMono-Bold.otf"), 0),
            (term("SFMono-RegularItalic.otf"), 0), (term("SFMono-BoldItalic.otf"), 0)]),
        ("SF Mono ", [
            (sys("SF-Mono-Regular.otf"), 0), (sys("SF-Mono-Bold.otf"), 0),
            (sys("SF-Mono-RegularItalic.otf"), 0), (sys("SF-Mono-BoldItalic.otf"), 0)]),
        ("Menlo", [
            ("/System/Library/Fonts/Menlo.ttc".into(), 0), ("/System/Library/Fonts/Menlo.ttc".into(), 1),
            ("/System/Library/Fonts/Menlo.ttc".into(), 2), ("/System/Library/Fonts/Menlo.ttc".into(), 3)]),
    ]
}

/// Fuentes de la lista que existen en este equipo.
pub fn available_fonts() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = font_catalog()
        .into_iter()
        .filter(|(_, f)| std::path::Path::new(&f[0].0).exists())
        .map(|(n, _)| n.trim_end())
        .collect();
    v.dedup();
    v
}

/// Carga fuentes: la monoespaciada elegida (con negrita/cursiva), respaldo de símbolos y emoji.
fn setup_fonts(ctx: &egui::Context, wanted: &str) -> String {
    let mut fonts = egui::FontDefinitions::default();
    let mut chosen = String::from("Hack");
    let mut styles: [Option<String>; 4] = [None, None, None, None];
    for (name, files) in font_catalog() {
        if !std::path::Path::new(&files[0].0).exists() {
            continue;
        }
        if wanted != "auto" && name.trim_end() != wanted {
            continue;
        }
        for (i, (path, idx)) in files.iter().enumerate() {
            let path = if std::path::Path::new(path).exists() { path.clone() } else { files[0].0.clone() };
            let idx = if std::path::Path::new(&files[i].0).exists() { *idx } else { files[0].1 };
            if let Ok(bytes) = std::fs::read(&path) {
                let key = format!("term-{i}");
                let mut fd = egui::FontData::from_owned(bytes);
                fd.index = idx;
                fonts.font_data.insert(key.clone(), std::sync::Arc::new(fd));
                styles[i] = Some(key);
            }
        }
        chosen = name.trim_end().to_string();
        break;
    }
    // Respaldo de símbolos embebido (✻ ❯ ✓ ⚠ ★ ...): no depende de las fuentes del sistema.
    fonts.font_data.insert(
        "tony-sym-mono".into(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/TonySymbolsMono.ttf"))),
    );
    fonts.font_data.insert(
        "tony-sym".into(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/TonySymbols.ttf"))),
    );
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/Apple Symbols.ttf") {
        fonts.font_data.insert("symbols".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
    }
    let has = |n: &str, f: &egui::FontDefinitions| f.font_data.contains_key(n);
    // Cadena de respaldo común
    let mut fallback: Vec<String> = vec!["Hack".into(), "tony-sym-mono".into(), "tony-sym".into()];
    if has("symbols", &fonts) {
        fallback.push("symbols".into());
    }
    fallback.push("NotoEmoji-Regular".into());
    fallback.push("emoji-icon-font".into());
    let mono_main = styles[0].clone();
    let fam = |main: Option<String>| -> Vec<String> {
        let mut v = Vec::new();
        if let Some(m) = main {
            v.push(m);
        }
        v.extend(fallback.iter().cloned());
        v
    };
    fonts.families.insert(egui::FontFamily::Monospace, fam(mono_main.clone()));
    fonts.families.insert(egui::FontFamily::Name("tc-bold".into()), fam(styles[1].clone().or(mono_main.clone())));
    fonts.families.insert(egui::FontFamily::Name("tc-italic".into()), fam(styles[2].clone().or(mono_main.clone())));
    fonts.families.insert(egui::FontFamily::Name("tc-bolditalic".into()), fam(styles[3].clone().or(mono_main.clone())));
    // Interfaz: Inter en tres pesos (la del diseño), incrustada y solo con los caracteres que se usan.
    let base: Vec<String> = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, bytes, family) in [
        ("inter", include_bytes!("../assets/Inter-Regular.otf").as_slice(), egui::FontFamily::Proportional),
        ("inter-medium", include_bytes!("../assets/Inter-Medium.otf").as_slice(), egui::FontFamily::Name("ui-medium".into())),
        ("inter-semibold", include_bytes!("../assets/Inter-SemiBold.otf").as_slice(), egui::FontFamily::Name("ui-bold".into())),
    ] {
        fonts.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
        let mut v: Vec<String> = vec![name.into(), "tony-sym".into(), "tony-sym-mono".into()];
        v.extend(base.iter().cloned());
        fonts.families.insert(family, v);
    }
    ctx.set_fonts(fonts);
    chosen
}

/// Recorta un texto a `n` caracteres con "…".
fn ellip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>().trim_end())
    }
}

/// Sub agentes para mostrar: primero los que corren, luego los terminados más recientes.
fn agents_for_display(ag: &[claude::Agent], max: usize) -> (Vec<claude::Agent>, usize) {
    let mut v: Vec<claude::Agent> = ag.iter().rev().filter(|a| !a.done).cloned().collect();
    v.extend(ag.iter().rev().filter(|a| a.done).cloned());
    let hidden = v.len().saturating_sub(max);
    v.truncate(max);
    (v, hidden)
}

fn chrono_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let d = secs % 86400;
    format!("{:02}:{:02}:{:02} UTC", d / 3600, (d / 60) % 60, d % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ellip_cuts_with_ellipsis() {
        assert_eq!(ellip("hola", 10), "hola");
        assert_eq!(ellip("Fresh review of integrity", 8), "Fresh r…");
        assert_eq!(ellip("ñandú ñandú", 6).chars().count(), 6);
    }

    #[test]
    fn agents_running_first_and_capped() {
        let a = |id: &str, done: bool| claude::Agent { id: id.into(), kind: String::new(), desc: id.into(), done };
        let ag = vec![a("1", true), a("2", false), a("3", true), a("4", false), a("5", false)];
        let (v, hidden) = agents_for_display(&ag, 3);
        let ids: Vec<&str> = v.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["5", "4", "2"]);
        assert_eq!(hidden, 2);
    }

    #[test]
    fn a_chat_keeps_the_account_of_its_conversation() {
        let d = std::env::temp_dir().join("oh-chat-account");
        let _ = std::fs::remove_dir_all(&d);
        let acct = |n: &str| config::Account { name: n.into(), config_dir: d.join(n).to_string_lossy().into() };
        let mut cfg: Config = toml::from_str("groups = []").unwrap();
        cfg.accounts = vec![acct("work"), acct("cliente")];
        let mut p: Project = toml::from_str("name = \"tienda\"\npath = \"/x/tienda\"\naccount = \"work\"").unwrap();
        let c = ChatCfg { session_id: "s1".into(), ..Default::default() };
        // Sin conversación todavía: la del proyecto.
        assert_eq!(App::chat_account(&cfg, &p, &c), "work");
        let f = claude::session_path(&d.join("work"), Path::new("/x/tienda"), "s1");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "{}").unwrap();
        // El proyecto cambia de cuenta: ese chat no, los nuevos sí.
        p.account = "cliente".into();
        assert_eq!(App::chat_account(&cfg, &p, &c), "work");
        assert_eq!(App::chat_account(&cfg, &p, &ChatCfg { session_id: "s2".into(), ..Default::default() }), "cliente");
    }
}
