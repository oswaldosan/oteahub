//! Agregar una cuenta de Claude: nombre, carpeta aparte e inicio de sesión, sin tocar el archivo de configuración.

use super::*;
use crate::kit::{self, Kind, W, btn};
use crate::theme::{self, t};

/// Quién usa la cuenta nueva apenas se crea.
#[derive(Clone, PartialEq)]
pub(super) enum AccountFor {
    /// Nadie todavía: queda en la lista.
    Nobody,
    Project(String),
    Bot(String),
    /// El formulario de bot que está abierto detrás.
    NewBot,
}

pub(super) struct NewAccount {
    pub buf: String,
    pub target: AccountFor,
    /// Nombre definitivo, cuando ya se creó.
    pub made: Option<String>,
    pub login: Option<Term>,
    pub ok: bool,
    /// Lo que se teclea mientras se inicia sesión.
    pub input: Vec<egui::Event>,
}

/// Lo imprime el shell cuando `claude auth login` termina bien.
const LOGIN_OK: &str = "OTEAHUB_LOGIN_OK";

/// "Cliente Ñandú " -> "cliente-nandu": sirve de nombre y de carpeta (~/.claude-cliente-nandu).
pub(super) fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c if c.is_ascii_alphanumeric() || c == '_' => c,
            _ => '-',
        };
        if c != '-' || !(out.is_empty() || out.ends_with('-')) {
            out.push(c);
        }
    }
    out.truncate(30);
    let out = out.trim_end_matches('-');
    // Quien escribe "claude-cliente" se refiere a "cliente".
    out.strip_prefix("claude-").unwrap_or(out).to_string()
}

impl App {
    pub(super) fn open_new_account(&mut self, target: AccountFor) {
        self.new_account = Some(NewAccount { buf: String::new(), target, made: None, login: None, ok: false, input: vec![] });
        self.modal_focus = true;
        self.pop = None;
    }

    /// Guarda la cuenta, se la asigna a quien la pidió e inicia sesión.
    fn create_account(&mut self, ctx: &egui::Context) {
        let Some(na) = self.new_account.as_mut() else { return };
        let name = slug(&na.buf);
        if name.is_empty() || self.cfg.accounts.iter().any(|a| a.name == name) {
            return;
        }
        let dir = config::home().join(format!(".claude-{name}"));
        let used = dir.join(".claude.json").exists();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.toast(trf!("No pude crear {}: {e}", "Could not create {}: {e}", config::short(&dir)));
            return;
        }
        self.cfg.accounts.push(config::Account { name: name.clone(), config_dir: config::short(&dir) });
        self.cfg.save();
        na.made = Some(name.clone());
        let target = na.target.clone();
        match target {
            AccountFor::Nobody => {}
            AccountFor::Project(p) => self.apply(Act::SetAccount(p, name.clone()), ctx),
            AccountFor::Bot(b) => self.apply(Act::SetBotAccount(b, name.clone()), ctx),
            AccountFor::NewBot => {
                if let Some(nb) = self.new_bot.as_mut() {
                    nb.account = name.clone();
                }
            }
        }
        // Una carpeta que ya se usó conserva su sesión: no hace falta entrar de nuevo.
        if used {
            if let Some(na) = self.new_account.as_mut() {
                na.ok = true;
            }
        } else {
            self.start_login(ctx);
        }
    }

    fn start_login(&mut self, ctx: &egui::Context) {
        let Some(na) = self.new_account.as_mut() else { return };
        let Some(name) = &na.made else { return };
        let dir = self.cfg.account_dir(name);
        let line = format!("{} auth login && echo {LOGIN_OK}", self.cfg.claude_cmd);
        let (sh, flag) = if self.cfg.login_shell { (std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into()), "-lic") } else { ("/bin/sh".into(), "-c") };
        let env = [("CLAUDE_CONFIG_DIR".to_string(), dir.to_string_lossy().to_string())];
        match Term::spawn_local(&sh, &[flag.into(), line], &config::home(), &env, ctx.clone()) {
            Ok(t) => na.login = Some(t),
            Err(e) => {
                crate::log::log(format!("login: {e}"));
                self.toast(trf!("No se pudo abrir Claude Code: {e}", "Could not open Claude Code: {e}"));
            }
        }
    }

    pub(super) fn account_modal(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some(na) = self.new_account.as_mut() else { return };
        let th = t();
        let focus = std::mem::take(&mut self.modal_focus);
        let (mut close, mut create, mut retry, mut chat) = (false, false, false, false);
        let name = na.made.clone().unwrap_or_else(|| slug(&na.buf));
        let taken = na.made.is_none() && self.cfg.accounts.iter().any(|a| a.name == name);
        // Al terminar bien se suelta la terminal: ya no hay nada que mirar.
        if na.login.as_ref().is_some_and(|l| !l.is_alive() && l.screen_text().lines().any(|l| l.trim() == LOGIN_OK)) {
            na.login = None;
            na.ok = true;
        }
        let width = if na.login.is_some() { 720.0_f32.min(ctx.screen_rect().width() - 40.0) } else { 440.0 };
        // El id cambia por etapa: egui recuerda el tamaño de cada ventana.
        let id = if na.login.is_some() { "account_login" } else { "account" };
        let out = kit::modal(ctx, id, width, |ui| {
            let title = if na.ok {
                tr("Cuenta lista", "Account ready").to_string()
            } else if na.made.is_some() {
                trf!("Inicia sesión en claude-{name}", "Sign in to claude-{name}")
            } else {
                tr("Agregar cuenta de Claude", "Add a Claude account").to_string()
            };
            close = kit::modal_head(ui, &title);
            kit::modal_body(ui, |ui| {
                let w = ui.available_width();
                if na.ok {
                    let s = match &na.target {
                        AccountFor::Nobody => trf!("claude-{name} ya aparece en la lista. Elígela en el proyecto o bot que la va a usar.", "claude-{name} is now in the list. Choose it in the project or bot that will use it."),
                        AccountFor::Project(_) => trf!("Los chats nuevos de este proyecto usan claude-{name}. Los anteriores siguen con su cuenta y su conversación.", "New chats in this project use claude-{name}. Earlier ones keep their account and conversation."),
                        AccountFor::Bot(_) => trf!("El bot usará claude-{name} cuando lo reinicies.", "The bot will use claude-{name} once you restart it."),
                        AccountFor::NewBot => trf!("El bot nuevo usará claude-{name}.", "The new bot will use claude-{name}."),
                    };
                    kit::label(ui, s, theme::TEXT_BODY, W::R, th.text_2);
                } else if let Some(term) = &mut na.login {
                    kit::label(ui, tr("Se abre tu navegador. Entra con la cuenta que quieres usar aquí. Si te da un código, pégalo abajo.", "Your browser opens. Sign in with the account you want to use here. If it gives you a code, paste it below."), theme::TEXT_BODY, W::R, th.text_2);
                    ui.add_space(12.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 260.0), Sense::hover());
                    let mut s = kit::sheet(ui, "login_term", rect, th.term);
                    let st = term::Style { size: 12.0, line: 1.2, cursor: term::CursorKind::Bar, pad: 12.0 };
                    term.ui(&mut s, &st, std::mem::take(&mut na.input), true);
                } else if na.made.is_some() {
                    kit::label(ui, tr("No se pudo abrir Claude Code para iniciar sesión. La cuenta quedó guardada.", "Could not open Claude Code to sign in. The account was saved."), theme::TEXT_BODY, W::R, th.text_2);
                } else {
                    kit::label(ui, tr("Nombre", "Name"), theme::TEXT_SMALL, W::M, th.text_2);
                    ui.add_space(7.0);
                    let r = kit::field(ui, &mut na.buf, tr("cliente", "client"), w);
                    if focus {
                        r.request_focus();
                    }
                    create = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    ui.add_space(8.0);
                    let (s, col) = if taken {
                        (trf!("Ya existe claude-{name}.", "claude-{name} already exists."), theme::DANGER_TEXT)
                    } else if name.is_empty() {
                        (tr("Su sesión, configuración e historial se guardan aparte de tus otras cuentas.", "Its sign-in, settings and history are kept apart from your other accounts.").to_string(), th.text_3)
                    } else {
                        (trf!("Se guarda aparte, en ~/.claude-{name}", "Kept apart, in ~/.claude-{name}"), th.text_3)
                    };
                    kit::label(ui, s, theme::TEXT_SMALL, W::R, col);
                }
            });
            kit::modal_foot(ui, |ui| {
                if na.ok {
                    if matches!(na.target, AccountFor::Project(_)) {
                        chat = btn(tr("Abrir un chat", "Open a chat")).kind(Kind::Primary).show(ui).clicked();
                        close |= btn(tr("Cerrar", "Close")).show(ui).clicked();
                    } else {
                        close |= btn(tr("Listo", "Done")).kind(Kind::Primary).show(ui).clicked();
                    }
                } else if na.made.is_some() {
                    let alive = na.login.as_ref().is_some_and(|l| l.is_alive());
                    if !alive {
                        retry = btn(tr("Intentar de nuevo", "Try again")).kind(Kind::Primary).show(ui).clicked();
                    }
                    close |= btn(tr("Iniciar sesión después", "Sign in later")).show(ui).clicked();
                    if !alive {
                        kit::label(ui, tr("No se completó el inicio de sesión.", "Sign-in was not completed."), theme::TEXT_SMALL, W::R, theme::DANGER_TEXT);
                    }
                } else {
                    create |= btn(tr("Crear e iniciar sesión", "Create and sign in")).kind(Kind::Primary).enabled(!name.is_empty() && !taken).show(ui).clicked();
                    close |= btn(tr("Cancelar", "Cancel")).show(ui).clicked();
                }
            });
        });
        if chat {
            if let AccountFor::Project(p) = &na.target {
                acts.push(Act::NewChat(p.clone()));
            }
        }
        if create {
            self.create_account(ctx);
        } else if retry {
            self.start_login(ctx);
        } else if close || chat || out {
            self.new_account = None;
            self.want_focus = self.new_bot.is_none();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn account_names_are_safe_folders() {
        assert_eq!(slug("  Cliente Ñandú  "), "cliente-nandu");
        assert_eq!(slug("claude-work"), "work");
        assert_eq!(slug("Mayan / Princess"), "mayan-princess");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("a'; rm -rf ~"), "a-rm-rf");
        assert_eq!(slug("日本"), "");
        assert_eq!(slug("--"), "");
        assert!(slug(&"x ".repeat(50)).len() <= 30);
    }
}
