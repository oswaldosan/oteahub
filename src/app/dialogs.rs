//! Menús flotantes, buscador (Cmd+K) y modales de OTEA HUB.

use super::accounts::AccountFor;
use super::view::{Page, Pop};
use super::*;
use crate::kit::{self, Kind, Line, State, W, btn, glyphs as g};
use crate::theme::{self, t};
use egui::{Rect, UiBuilder, pos2};

fn color(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl App {
    fn popups(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some((pop, at)) = self.pop.clone() else { return };
        let fresh = std::mem::take(&mut self.pop_new);
        // Página a la que se pasa, o Some(None) para cerrar.
        let mut next: Option<Option<Pop>> = None;
        let keep = match &pop {
            Pop::App(page) => kit::popup(ctx, "pop_app", at, Align2::LEFT_TOP, 288.0, |ui| next = self.app_menu(ui, ctx, *page, acts)),
            Pop::Account => {
                let current = match self.bot.as_ref().and_then(|b| self.cfg.bot(b)) {
                    Some(b) => Some((b.account.clone(), None)),
                    None => self.project.as_ref().and_then(|p| self.cfg.project(p)).map(|p| (p.account.clone(), Some(p.path.clone()))),
                };
                kit::popup(ctx, "pop_account", at, Align2::LEFT_TOP, 230.0, |ui| {
                    let Some((cur, path)) = &current else { return };
                    kit::menu_label(ui, if path.is_some() { tr("Cuenta de este proyecto", "This project's account") } else { tr("Cuenta de este bot", "This bot's account") });
                    for a in &self.cfg.accounts {
                        if kit::item(ui, None, Some(&a.name), &format!("claude-{}", a.name), "", false, *cur == a.name) {
                            match (path, &self.bot) {
                                (Some(p), _) => acts.push(Act::SetAccount(p.clone(), a.name.clone())),
                                (None, Some(b)) => acts.push(Act::SetBotAccount(b.clone(), a.name.clone())),
                                _ => {}
                            }
                            next = Some(None);
                        }
                    }
                    kit::hline(ui, 8.0, 6.0);
                    if kit::item(ui, Some(&g::MAS), None, tr("Agregar cuenta...", "Add account..."), "", false, false) {
                        acts.push(Act::AddAccount(match (path, &self.bot) {
                            (Some(p), _) => AccountFor::Project(p.clone()),
                            (None, Some(b)) => AccountFor::Bot(b.clone()),
                            _ => AccountFor::Nobody,
                        }));
                        next = Some(None);
                    }
                })
            }
            Pop::More => kit::popup(ctx, "pop_more", at, Align2::RIGHT_TOP, 290.0, |ui| {
                if kit::item(ui, Some(&g::TERMINAL), None, tr("Shell (terminal normal)", "Shell (plain terminal)"), "", false, false) {
                    if let Some(p) = self.project.clone() {
                        acts.push(Act::NewShell(p));
                    }
                    next = Some(None);
                }
                kit::hline(ui, 8.0, 6.0);
                if kit::item(ui, Some(&g::RAMA), None, tr("Chats nuevos con worktree", "New chats get a worktree"), "", false, self.new_wt) {
                    self.new_wt = !self.new_wt;
                }
            }),
            Pop::Pr => kit::popup(ctx, "pop_pr", at, Align2::RIGHT_TOP, 270.0, |ui| {
                let Some(id) = self.chat.clone() else { return };
                let mut act = |a: Act| {
                    acts.push(a);
                    next = Some(None);
                };
                match self.rt.get(&id).and_then(|r| r.pr.as_ref()) {
                    Some(p) => {
                        if kit::item(ui, Some(&g::RAMA), None, tr("Abrir PR en el navegador", "Open PR in browser"), &p.state.to_lowercase(), false, false) {
                            act(Act::OpenPr(id.clone()));
                        }
                    }
                    None => {
                        if kit::item(ui, Some(&g::SUBIR), None, tr("Subir rama y crear PR", "Push branch and create PR"), "", false, false) {
                            act(Act::CreatePr(id.clone()));
                        }
                    }
                }
                if kit::item(ui, Some(&g::ACTUALIZAR), None, tr("Actualizar estado", "Refresh status"), "", false, false) {
                    act(Act::CheckPr(id.clone()));
                }
                kit::hline(ui, 8.0, 6.0);
                if kit::item(ui, Some(&g::CERRAR), None, tr("Limpiar worktree y rama...", "Clean up worktree and branch..."), "", false, false) {
                    act(Act::Cleanup(id));
                }
            }),
            Pop::Expand => kit::popup(ctx, "pop_expand", at, Align2::LEFT_TOP, 250.0, |ui| {
                for (label, v) in [(tr("Expandir todos", "Expand all"), Some(true)), (tr("Colapsar todos", "Collapse all"), Some(false)), (tr("Automático (los que usas)", "Automatic (the ones in use)"), None)] {
                    if kit::item(ui, None, None, label, "", false, false) {
                        acts.push(Act::ExpandAll(v));
                        next = Some(None);
                    }
                }
            }),
            Pop::GitHub => kit::popup(ctx, "pop_github", at, Align2::RIGHT_BOTTOM, 340.0, |ui| self.github_menu(ui, acts)),
        };
        match next {
            Some(None) => self.pop = None,
            Some(Some(p)) => self.pop = Some((p, at)),
            None if !keep && !fresh => self.pop = None,
            None => {}
        }
    }

    fn github_menu(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let cur = self.current_gh();
        kit::menu_label(ui, tr("Cuenta de GitHub activa", "Active GitHub account"));
        if self.gh_hosts.is_empty() {
            kit::menu_note(ui, tr("No encontré hosts de GitHub en ~/.ssh/config", "No GitHub hosts found in ~/.ssh/config"));
        }
        for h in &self.gh_hosts {
            if kit::item(ui, Some(&g::CUENTA), None, &h.label(), &h.alias, false, cur.as_deref() == Some(h.alias.as_str())) {
                acts.push(Act::SetGh(h.alias.clone()));
            }
        }
        kit::hline(ui, 8.0, 6.0);
        if kit::item(ui, Some(&g::ACTUALIZAR), None, tr("Releer ~/.ssh/config", "Reload ~/.ssh/config"), "", false, false) {
            self.gh_hosts = ssh::github_hosts();
        }
        let note = match self.project.as_ref().and_then(|p| self.cfg.project(p)) {
            Some(p) => trf!("Al elegir, se aplica git config core.sshCommand en {}.", "Choosing one sets git config core.sshCommand in {}.", p.name),
            None => tr("Elige un proyecto para aplicarla en su repo.", "Pick a project to apply it to its repo.").into(),
        };
        kit::menu_note(ui, &note);
    }

    fn app_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, page: Page, acts: &mut Vec<Act>) -> Option<Option<Pop>> {
        let mut next = None;
        let go = |p: Page| Some(Some(Pop::App(p)));
        if page != Page::Main {
            let title = match page {
                Page::Theme => tr("Tema", "Theme"),
                Page::Language => "Idioma / Language",
                Page::GitHub => "GitHub",
                Page::Terminal => "Terminal",
                Page::Memory => tr("Memoria", "Memory"),
                Page::Voice => tr("Voz", "Voice"),
                Page::Diagnostics | Page::Main => tr("Diagnóstico", "Diagnostics"),
            };
            let (rect, r, _) = kit::row(ui, theme::H_MENU_ITEM, theme::R_ROW, false, Color32::TRANSPARENT);
            let c = pos2(rect.min.x + 16.0, rect.center().y);
            ui.painter().add(egui::Shape::line(vec![c + vec2(1.5, -3.5), c + vec2(-2.0, 0.0), c + vec2(1.5, 3.5)], egui::Stroke::new(1.5_f32, t().text_2)));
            kit::text(ui.painter(), pos2(rect.min.x + 32.0, rect.center().y), title, theme::TEXT_BODY, W::B, t().text, 200.0);
            if r.clicked() {
                next = go(Page::Main);
            }
            kit::hline(ui, 8.0, 6.0);
        }
        match page {
            Page::Main => {
                kit::menu_label(ui, tr("Cuenta por defecto", "Default account"));
                for a in &self.cfg.accounts {
                    if kit::item(ui, None, Some(&a.name), &format!("claude-{}", a.name), "", false, self.cfg.default_account == a.name) {
                        acts.push(Act::SetDefault(a.name.clone()));
                    }
                }
                if kit::item(ui, Some(&g::MAS), None, tr("Agregar cuenta...", "Add account..."), "", false, false) {
                    acts.push(Act::AddAccount(AccountFor::Nobody));
                    next = Some(None);
                }
                kit::hline(ui, 8.0, 6.0);
                let gh = self.current_gh().map(|a| self.gh_hosts.iter().find(|h| h.alias == a).map(|h| h.label()).unwrap_or(a)).unwrap_or_default();
                let mem = match self.cfg.idle_minutes {
                    0 => tr("nunca cierra", "never closes").to_string(),
                    60 => "1 h".into(),
                    m => format!("{m} min"),
                };
                let voice = if self.cfg.voice_enabled { tr("activada", "on") } else { tr("apagada", "off") };
                let lang = if self.cfg.lang == "en" { "English" } else { "Español" };
                let rows: [(&'static kit::Glyph, &str, String, Page); 7] = [
                    (&g::TEMA, tr("Tema", "Theme"), self.cfg.term_theme.clone(), Page::Theme),
                    (&g::IDIOMA, tr("Idioma", "Language"), lang.into(), Page::Language),
                    (&g::CUENTA, "GitHub", gh, Page::GitHub),
                    (&g::TERMINAL, "Terminal", format!("{:.0} pt", self.cfg.term_size), Page::Terminal),
                    (&g::RETOMAR, tr("Memoria", "Memory"), mem, Page::Memory),
                    (&g::CHAT, tr("Voz", "Voice"), voice.into(), Page::Voice),
                    (&g::ARCHIVO, tr("Diagnóstico", "Diagnostics"), String::new(), Page::Diagnostics),
                ];
                for (ic, label, note, p) in rows {
                    if kit::item(ui, Some(ic), None, label, &note, true, false) {
                        next = go(p);
                    }
                }
                kit::hline(ui, 8.0, 6.0);
                let busy = self.upd_checking.load(std::sync::atomic::Ordering::SeqCst) || self.upd_term.as_ref().map(|t| t.is_alive()).unwrap_or(false);
                let label = if busy { tr("Actualizando...", "Updating...") } else { tr("Buscar actualizaciones", "Check for updates") };
                if kit::item(ui, Some(&g::DESCARGAR), None, label, concat!("v", env!("CARGO_PKG_VERSION")), false, false) && !busy {
                    self.check_updates(ctx, true);
                    next = Some(None);
                }
            }
            Page::Theme => {
                for th in term::THEMES {
                    let (rect, r, _) = kit::row(ui, theme::H_MENU_ITEM, theme::R_ROW, false, Color32::TRANSPARENT);
                    let mut l = Line::new(ui, rect, 8.0, 8.0, 8.0);
                    let c = l.slot(16.0);
                    l.p.rect(Rect::from_center_size(c, vec2(16.0, 16.0)), theme::R_BADGE, color(th.bg), egui::Stroke::new(1.0_f32, t().line_strong), egui::StrokeKind::Inside);
                    for (i, k) in [th.ansi[1], th.ansi[2], th.ansi[4]].into_iter().enumerate() {
                        l.p.circle_filled(c + vec2(-3.5 + 3.5 * i as f32, 0.0), 1.4, color(k));
                    }
                    if self.cfg.term_theme == th.name {
                        l.r_icon(&g::MARCA, 16.0, t().text);
                    }
                    l.text(th.name, theme::TEXT_BODY, W::R, t().text);
                    if r.clicked() {
                        acts.push(Act::SetTheme(th.name.to_string()));
                    }
                }
            }
            Page::Language => {
                for (code, name) in [("es", "Español"), ("en", "English")] {
                    if kit::item(ui, None, None, name, "", false, self.cfg.lang == code) {
                        acts.push(Act::SetLang(code.to_string()));
                    }
                }
            }
            Page::GitHub => self.github_menu(ui, acts),
            Page::Terminal => {
                options(ui, tr("Tamaño", "Size"), 92.0, |ui| {
                    if btn("−").show(ui).clicked() {
                        acts.push(Act::SetTermSize(self.cfg.term_size - 1.0));
                    }
                    kit::label(ui, format!("{:.0}", self.cfg.term_size), theme::TEXT_BODY, W::M, t().text);
                    if btn("+").show(ui).clicked() {
                        acts.push(Act::SetTermSize(self.cfg.term_size + 1.0));
                    }
                });
                options(ui, tr("Interlineado", "Line height"), 118.0, |ui| {
                    for (v, l) in [(1.0_f32, "1.0"), (config::LINE, "1.2"), (1.4, "1.4")] {
                        if btn(l).on((self.cfg.term_line - v).abs() < 0.02).show(ui).clicked() {
                            acts.push(Act::SetTermLine(v));
                        }
                    }
                });
                options(ui, "Cursor", 168.0, |ui| {
                    for (k, l) in [("bar", tr("Barra", "Bar")), ("block", tr("Bloque", "Block")), ("underline", tr("Raya", "Line"))] {
                        if btn(l).on(self.cfg.term_cursor == k).show(ui).clicked() {
                            acts.push(Act::SetCursor(k.into()));
                        }
                    }
                });
                kit::hline(ui, 8.0, 6.0);
                kit::menu_label(ui, tr("Fuente", "Font"));
                if kit::item(ui, None, None, tr("Automática", "Automatic"), &self.font_name, false, self.cfg.term_font == "auto") {
                    acts.push(Act::SetFont("auto".into()));
                }
                for f in &self.fonts_avail {
                    if kit::item(ui, None, None, f, "", false, self.cfg.term_font == *f) {
                        acts.push(Act::SetFont(f.to_string()));
                    }
                }
            }
            Page::Memory => {
                kit::menu_label(ui, tr("Cerrar terminales sin actividad tras", "Close idle terminals after"));
                for (m, l) in [(5_u32, "5 min"), (15, "15 min"), (30, "30 min"), (60, "1 h"), (0, tr("Nunca", "Never"))] {
                    if kit::item(ui, None, None, l, "", false, self.cfg.idle_minutes == m) {
                        acts.push(Act::SetIdle(m));
                    }
                }
                kit::hline(ui, 8.0, 6.0);
                if kit::item(ui, Some(&g::CERRAR), None, tr("Cerrar las inactivas ahora", "Close idle ones now"), "", false, false) {
                    acts.push(Act::SleepNow);
                    next = Some(None);
                }
                kit::menu_note(ui, tr("Al abrir el chat, Claude retoma donde se quedó.", "Open the chat and Claude resumes where it left off."));
            }
            Page::Voice => {
                let mut on = self.cfg.voice_enabled;
                if kit::check(ui, &mut on, tr("Leer un resumen al terminar", "Read a summary when done"), None, None).changed() {
                    acts.push(Act::ToggleVoice);
                }
                options(ui, tr("Velocidad", "Speed"), 178.0, |ui| {
                    for (r, l) in [(170_u32, tr("Lenta", "Slow")), (195, "Normal"), (230, tr("Rápida", "Fast"))] {
                        if btn(l).pad(8.0, 8.0).on(self.cfg.voice_rate == r).show(ui).clicked() {
                            acts.push(Act::SetVoiceRate(r));
                        }
                    }
                });
                if kit::item(ui, Some(&g::CHAT), None, tr("Probar voz", "Test voice"), "", false, false) {
                    acts.push(Act::TestVoice);
                }
                kit::hline(ui, 8.0, 6.0);
                kit::menu_label(ui, tr("Voz del sistema", "System voice"));
                let lang = if crate::i18n::en() { "en" } else { "es" };
                if self.voices_cache.as_ref().map(|(l, _)| l != lang).unwrap_or(true) {
                    self.voices_cache = Some((lang.to_string(), voice::voices(lang)));
                }
                if kit::item(ui, None, None, tr("Predeterminada", "Default"), "", false, self.cfg.voice_name.is_empty()) {
                    acts.push(Act::SetVoice(String::new()));
                }
                for (name, loc) in self.voices_cache.iter().flat_map(|(_, v)| v) {
                    if kit::item(ui, None, None, name, loc, false, self.cfg.voice_name == *name) {
                        acts.push(Act::SetVoice(name.clone()));
                    }
                }
                kit::menu_note(ui, tr(
                    "Dictar: escribe /voice tap una vez en Claude (por cuenta). Luego toca Espacio para hablar y otra vez para enviar.",
                    "Dictation: type /voice tap once in Claude (per account). Then tap Space to talk and again to send.",
                ));
            }
            Page::Diagnostics => {
                if kit::item(ui, Some(&g::ARCHIVO), None, tr("Copiar diagnóstico", "Copy diagnostics"), "", false, false) {
                    ctx.copy_text(self.diagnostics());
                    self.toast(tr("Diagnóstico copiado al portapapeles", "Diagnostics copied to clipboard"));
                    next = Some(None);
                }
                if kit::item(ui, Some(&g::CARPETA), None, tr("Abrir carpeta de logs", "Open logs folder"), "", false, false) {
                    term::open_url(&crate::log::dir().to_string_lossy());
                    next = Some(None);
                }
                kit::menu_note(ui, &format!("v{} · {}\n{}", env!("CARGO_PKG_VERSION"), updater::short_commit(), config::short(&updater::source_dir())));
            }
        }
        next
    }

    // ------------------------------------------------------------ modales

    pub(super) fn modals(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        self.popups(ctx, acts);
        self.icon_modal(ctx, acts);
        self.cleanup_modal(ctx, acts);
        self.bot_modal(ctx, acts);
        self.account_modal(ctx, acts);
        self.palette(ctx, acts);
        self.rename_modal(ctx, acts);
        self.revert_modal(ctx, acts);
        self.update_modal(ctx);
    }

    fn icon_modal(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some((target, mut robot)) = self.icon_pick.clone() else { return };
        let th = t();
        let detected = match &target {
            IconTarget::Project(p) => self.icons.detected(&config::expand(p)),
            IconTarget::Bot(_) => None,
        };
        let mut close = false;
        let out = kit::modal(ctx, "icon_pick", 620.0, |ui| {
            close = kit::modal_head(ui, tr("Ícono", "Icon"));
            kit::modal_body(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(84.0, 84.0), Sense::hover());
                    ui.painter().rect_filled(rect, theme::R_SHEET, th.field);
                    crate::icons::draw_robot(ui.painter(), rect.shrink(8.0), &robot);
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.horizontal_wrapped(|ui| {
                            for (key, es, en) in crate::icons::STYLES {
                                let r = crate::icons::Robot { style: key.to_string(), ..robot.clone() };
                                if crate::icons::robot_rect_preview(ui, &r, 48.0, robot.style == *key).on_hover_text(tr(es, en)).clicked() {
                                    robot.style = key.to_string();
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            for (i, c) in crate::icons::COLORS.iter().enumerate() {
                                let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                                ui.painter().circle_filled(rect.center(), 7.5, Color32::from_rgb(c[0], c[1], c[2]));
                                if robot.color == i {
                                    ui.painter().circle_stroke(rect.center(), 9.5, egui::Stroke::new(1.5_f32, th.text));
                                }
                                if resp.clicked() {
                                    robot.color = i;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            let mut ini = robot.initials.clone();
                            if kit::field(ui, &mut ini, tr("Iniciales", "Initials"), 100.0).changed() {
                                robot.initials = ini.chars().filter(|c| !c.is_whitespace() && *c != ':').take(3).collect();
                            }
                            kit::label(ui, tr("Hasta 3, o vacío", "Up to 3, or empty"), theme::TEXT_SMALL, W::R, th.text_3);
                        });
                    });
                });
                ui.add_space(18.0);
                kit::label(ui, tr("O usa una imagen: el logo de la empresa o del app", "Or use an image: the company or app logo"), theme::TEXT_SMALL, W::M, th.text_2);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if btn(tr("Elegir imagen...", "Choose image...")).icon(&g::IMAGEN).show(ui).clicked() {
                        acts.push(Act::PickIconFile(target.clone()));
                    }
                    if let IconTarget::Project(_) = &target {
                        let tip = match &detected {
                            Some(d) => d.to_string_lossy().to_string(),
                            None => tr("No se encontró favicon ni ícono del app", "No favicon or app icon found").into(),
                        };
                        if btn(tr("Detectar", "Auto-detect")).icon(&g::BUSCAR).show(ui).on_hover_text(tip).clicked() {
                            acts.push(Act::SetIcon(target.clone(), None));
                        }
                    }
                    if btn(tr("Sin ícono", "No icon")).icon(&g::CERRAR).show(ui).clicked() {
                        acts.push(Act::SetIcon(target.clone(), Some(crate::icons::NONE.into())));
                    }
                });
            });
            kit::modal_foot(ui, |ui| {
                if btn(tr("Usar este robot", "Use this robot")).kind(Kind::Primary).show(ui).clicked() {
                    acts.push(Act::SetIcon(target.clone(), Some(robot.encode())));
                }
                close |= btn(tr("Cancelar", "Cancel")).show(ui).clicked();
            });
        });
        if close || out {
            self.icon_pick = None;
        } else if let Some(p) = self.icon_pick.as_mut() {
            p.1 = robot;
        }
    }

    fn cleanup_modal(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some(id) = self.cleanup.clone() else { return };
        let Some((p, c)) = self.cfg.find_chat(&id) else {
            self.cleanup = None;
            return;
        };
        let cwd = Self::chat_cwd(p, c);
        let (name, branch) = (c.name.clone(), c.branch.clone().unwrap_or_default());
        // Se revisa una sola vez al abrir: antes corría `git status` en cada cuadro.
        let dirty = *self.cleanup_dirty.get_or_insert_with(|| git::run(&cwd, &["status", "--porcelain"]).map(|s| !s.trim().is_empty()).unwrap_or(false));
        let merged = self.rt.get(&id).and_then(|r| r.pr.as_ref()).map(|p| p.state == "MERGED").unwrap_or(false);
        let mut close = false;
        let out = kit::modal(ctx, "cleanup", 440.0, |ui| {
            close = kit::modal_head(ui, &trf!("Limpiar \"{name}\"", "Clean up \"{name}\""));
            kit::modal_body(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let s = trf!(
                    "Se detiene la sesión, se borra el worktree y la rama {branch}, y se quita el chat.",
                    "Stops the session, deletes the worktree and the branch {branch}, and removes the chat."
                );
                kit::label(ui, s, theme::TEXT_BODY, W::R, t().text_2);
                if dirty {
                    kit::label(ui, tr("Hay cambios sin commit que se van a perder.", "There are uncommitted changes that will be lost."), theme::TEXT_BODY, W::M, theme::DANGER_TEXT);
                }
                if !merged {
                    kit::label(ui, tr("El PR no aparece como mergeado.", "The PR does not show as merged."), theme::TEXT_SMALL, W::R, t().text_3);
                }
            });
            kit::modal_foot(ui, |ui| {
                if btn(tr("Eliminar", "Delete")).kind(Kind::Danger).show(ui).clicked() {
                    acts.push(Act::ConfirmCleanup(id.clone()));
                    close = true;
                }
                close |= btn(tr("Cancelar", "Cancel")).show(ui).clicked();
            });
        });
        if close || out {
            self.cleanup = None;
            self.cleanup_dirty = None;
        }
    }

    fn bot_modal(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some(nb) = &mut self.new_bot else { return };
        let th = t();
        let (mut create, mut cancel) = (false, false);
        let focus = self.new_account.is_none() && std::mem::take(&mut self.modal_focus);
        let editing = nb.editing.is_some();
        let max = ctx.screen_rect().height() - 52.0 - 53.0 - 40.0;
        let caption = |ui: &mut egui::Ui, s: &str| {
            kit::label(ui, s, theme::TEXT_SMALL, W::M, th.text_2);
            ui.add_space(7.0);
        };
        let out = kit::modal(ctx, "new_bot", theme::MODAL, |ui| {
            cancel = kit::modal_head(ui, if editing { tr("Editar bot", "Edit bot") } else { tr("Nuevo bot líder", "New lead bot") });
            egui::ScrollArea::vertical().max_height(max).show(ui, |ui| {
                kit::modal_body(ui, |ui| {
                    caption(ui, tr("Nombre", "Name"));
                    let w = ui.available_width();
                    let r = kit::field(ui, &mut nb.name, tr("Bot de soporte", "Support bot"), w);
                    if focus {
                        r.request_focus();
                    }
                    ui.add_space(18.0);
                    caption(ui, tr("Cuenta de Claude con la que trabaja", "Claude account it works with"));
                    let per = self.cfg.accounts.len().clamp(1, 2) as f32;
                    let cw = (w - 8.0 * (per - 1.0)) / per;
                    for (i, pair) in self.cfg.accounts.chunks(2).enumerate() {
                        if i > 0 {
                            ui.add_space(8.0);
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for a in pair {
                                if kit::account_card(ui, &a.name, nb.account == a.name, cw).clicked() {
                                    nb.account = a.name.clone();
                                }
                            }
                        });
                    }
                    ui.add_space(6.0);
                    if btn(tr("Agregar cuenta...", "Add account...")).icon(&g::MAS).small().show(ui).clicked() {
                        acts.push(Act::AddAccount(AccountFor::NewBot));
                    }
                    ui.add_space(14.0);
                    let (cap, _) = ui.allocate_exact_size(vec2(w, 16.0), Sense::hover());
                    let mut l = Line::new(ui, cap, 0.0, 0.0, 8.0);
                    l.r_text(tr("Ninguno marcado = todos", "None checked = all"), theme::TEXT_SMALL, W::R, th.text_3, 0.0);
                    l.text(tr("Proyectos a los que puede delegar", "Projects it can delegate to"), theme::TEXT_SMALL, W::M, th.text_2);
                    ui.add_space(6.0);
                    Frame::new().stroke(egui::Stroke::new(1.0_f32, th.line_strong)).corner_radius(theme::R_RESULT).inner_margin(Margin::same(4)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                            for gr in self.cfg.groups.iter().filter(|g| !g.projects.is_empty()) {
                                kit::section(ui, &gr.name, 24.0, W::M, th.text_3);
                                for p in &gr.projects {
                                    let mut on = nb.projects.contains(&p.path);
                                    if kit::check(ui, &mut on, &p.name, None, Some(&p.account)).changed() {
                                        if on {
                                            nb.projects.push(p.path.clone());
                                        } else {
                                            nb.projects.retain(|x| x != &p.path);
                                        }
                                    }
                                }
                            }
                        });
                    });
                    ui.add_space(12.0);
                    Frame::new().inner_margin(Margin::symmetric(5, 0)).show(ui, |ui| {
                        kit::check(ui, &mut nb.worktree, tr("Cada tarea en su propio worktree", "Each task in its own worktree"), Some(tr("Trabaja en una rama aparte", "Works on a separate branch")), None);
                        kit::check(ui, &mut nb.approve, tr("Puede responder prompts de permiso", "Can answer permission prompts"), None, None);
                        if nb.approve {
                            ui.add_space(4.0);
                            Frame::new().inner_margin(Margin { left: 36, right: 10, top: 0, bottom: 8 }).show(ui, |ui| {
                                kit::label(ui, tr("El bot podrá aceptar comandos en las tareas sin pasar por ti. Sus instrucciones le prohíben aprobar push, merge, deploy o borrados, pero es tu decisión.", "The bot will be able to accept commands in its tasks without going through you. Its instructions forbid approving push, merge, deploy or deletions, but it's your call."), theme::TEXT_SMALL, W::R, theme::DANGER_TEXT);
                            });
                        }
                    });
                    ui.add_space(-8.0);
                });
            });
            kit::modal_foot(ui, |ui| {
                create = btn(if editing { tr("Guardar", "Save") } else { tr("Crear bot", "Create bot") }).kind(Kind::Primary).show(ui).clicked();
                cancel |= btn(tr("Cancelar", "Cancel")).show(ui).clicked();
            });
        });
        if create {
            acts.push(Act::CreateBot);
        } else if cancel || out {
            self.new_bot = None;
        }
    }

    fn palette(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if !self.pal {
            return;
        }
        let th = t();
        let q = self.pal_q.trim().to_lowercase();
        // (estado, o None si es proyecto; nombre; a la derecha; acción)
        let mut res: Vec<(Option<State>, String, String, Act)> = Vec::new();
        for gr in &self.cfg.groups {
            for p in &gr.projects {
                if p.name.to_lowercase().contains(&q) {
                    res.push((None, p.name.clone(), gr.name.clone(), Act::SelectProject(p.path.clone())));
                }
                for c in &p.chats {
                    if !q.is_empty() && c.name.to_lowercase().contains(&q) {
                        res.push((Some(self.state_for(&c.id)), c.name.clone(), p.name.clone(), Act::SelectChat(c.id.clone())));
                    }
                }
            }
        }
        res.truncate(50);
        let n = res.len();
        let key = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let (up, down, enter, esc) = (key(Key::ArrowUp), key(Key::ArrowDown), key(Key::Enter), key(Key::Escape));
        if n > 0 {
            if down {
                self.pal_sel = (self.pal_sel + 1) % n;
            }
            if up {
                self.pal_sel = (self.pal_sel + n - 1) % n;
            }
            self.pal_sel = self.pal_sel.min(n - 1);
        }
        let mut pick = (enter && n > 0).then_some(self.pal_sel);
        let screen = ctx.screen_rect();
        let w = theme::SEARCH.min(screen.width() - 40.0);
        let top = 120.0_f32.min(screen.height() * 0.14);
        let max = (screen.height() - top - 150.0).min(theme::H_RESULT * 12.0);
        let mut veil = false;
        egui::Area::new(egui::Id::new("palette")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            // Velo: cubre todo y cierra al hacer clic.
            let (_, back) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(screen, 0.0, th.scrim);
            veil = back.clicked();
            let area = Rect::from_min_size(pos2(screen.center().x - w / 2.0, screen.min.y + top), vec2(w, max + 120.0));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(area));
            Frame::new().fill(th.overlay).stroke(egui::Stroke::new(1.0_f32, th.line_strong)).corner_radius(theme::R_POPUP).shadow(ui.visuals().popup_shadow).show(&mut ui, |ui| {
                ui.set_width(w - 2.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_SEARCH), Sense::click());
                kit::icon(ui.painter(), &g::BUSCAR, pos2(rect.min.x + 26.0, rect.center().y), 16.0, th.text_3);
                let field = egui::TextEdit::singleline(&mut self.pal_q)
                    .frame(false)
                    .margin(Margin::ZERO)
                    .vertical_align(Align::Center)
                    .font(kit::font(theme::TEXT_MODAL, W::R))
                    .text_color(th.text)
                    .hint_text(RichText::new(tr("Ir a proyecto o chat", "Go to project or chat")).color(th.text_3));
                let r = ui.put(Rect::from_min_max(pos2(rect.min.x + 44.0, rect.min.y + 14.0), rect.max - vec2(18.0, 14.0)), field);
                if r.changed() {
                    self.pal_sel = 0;
                }
                if !r.has_focus() {
                    r.request_focus();
                }
                kit::hline(ui, 0.0, 0.0);
                Frame::new().inner_margin(Margin::same(8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if n == 0 {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_RESULT), Sense::hover());
                        kit::text(ui.painter(), pos2(rect.min.x + 10.0, rect.center().y), tr("Sin resultados", "No results"), theme::TEXT_BODY, W::R, th.text_3, 300.0);
                    }
                    egui::ScrollArea::vertical().max_height(max).show(ui, |ui| {
                        for (i, (st, name, side, _)) in res.iter().enumerate() {
                            let on = i == self.pal_sel;
                            let (rect, r, _) = kit::row(ui, theme::H_RESULT, theme::R_RESULT, on, Color32::TRANSPARENT);
                            if on && (up || down) {
                                ui.scroll_to_rect(rect, None);
                            }
                            let mut l = Line::new(ui, rect, 10.0, 10.0, 10.0);
                            match st {
                                Some(s) => l.state(*s, 16.0),
                                None => l.icon(&g::CARPETA, 16.0, if on { th.text } else { th.text_2 }),
                            }
                            l.r_text(side, theme::TEXT_SMALL, W::R, th.text_3, 0.0);
                            l.text(name, theme::TEXT_BODY, if on { W::M } else { W::R }, th.text);
                            if r.clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                });
                kit::hline(ui, 0.0, 0.0);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
                let (mut x, y) = (rect.min.x + 18.0, rect.center().y);
                for (keys, label) in [(&["↑", "↓"][..], tr("Mover", "Move")), (&["↵"][..], tr("Abrir", "Open")), (&["esc"][..], tr("Cerrar", "Close"))] {
                    for k in keys {
                        let gal = kit::galley(ui.painter(), k, theme::TEXT_META, W::R, th.text_3, 60.0);
                        let bw = (gal.size().x + 10.0).max(18.0);
                        let b = Rect::from_min_size(pos2(x, y - 9.0), vec2(bw, 18.0));
                        ui.painter().rect_filled(b, theme::R_BADGE, th.selected);
                        ui.painter().galley(b.center() - gal.size() / 2.0, gal, th.text_3);
                        x += bw + 6.0;
                    }
                    x += kit::text(ui.painter(), pos2(x, y), label, theme::TEXT_META, W::R, th.text_3, 100.0) + 18.0;
                }
            });
        });
        if let Some(i) = pick {
            acts.push(res.swap_remove(i).3);
            self.pal = false;
        } else if esc || veil {
            self.pal = false;
        }
    }

    fn rename_modal(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let focus = self.rename.is_some() && std::mem::take(&mut self.modal_focus);
        let Some((id, buf)) = &mut self.rename else { return };
        let (mut close, mut save) = (false, false);
        let out = kit::modal(ctx, "rename", 380.0, |ui| {
            close = kit::modal_head(ui, tr("Nombre del chat", "Chat name"));
            kit::modal_body(ui, |ui| {
                let w = ui.available_width();
                let r = kit::field(ui, buf, "", w);
                if focus {
                    r.request_focus();
                }
                save = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            });
            kit::modal_foot(ui, |ui| {
                save |= btn(tr("Guardar", "Save")).kind(Kind::Primary).show(ui).clicked();
                close |= btn(tr("Cancelar", "Cancel")).show(ui).clicked();
            });
        });
        if save {
            acts.push(Act::Rename(id.clone(), buf.trim().to_string()));
        }
        if close || save || out {
            self.rename = None;
            self.want_focus = true;
        }
    }

    fn revert_modal(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if !self.confirm_revert {
            return;
        }
        let mut close = false;
        let out = kit::modal(ctx, "revert", 420.0, |ui| {
            close = kit::modal_head(ui, tr("¿Revertir los cambios de este chat?", "Revert this chat's changes?"));
            kit::modal_body(ui, |ui| {
                kit::label(ui, tr("Se descartan los cambios en archivos con seguimiento. No se puede deshacer.", "Changes to tracked files are discarded. This cannot be undone."), theme::TEXT_BODY, W::R, t().text_2);
            });
            kit::modal_foot(ui, |ui| {
                if btn(tr("Revertir", "Revert")).kind(Kind::Danger).show(ui).clicked() {
                    acts.push(Act::Revert);
                    close = true;
                }
                close |= btn(tr("Cancelar", "Cancel")).show(ui).clicked();
            });
        });
        if close || out {
            self.confirm_revert = false;
        }
    }

    fn update_modal(&mut self, ctx: &egui::Context) {
        if !self.upd_open {
            return;
        }
        let th = t();
        let upd = self.upd.lock().map(|u| u.clone()).unwrap_or_default();
        let live = self.rt.values().filter(|r| r.term.as_ref().map(|t| t.is_alive()).unwrap_or(false)).count();
        let (mut close, mut start, mut restart) = (false, false, false);
        let w = 780.0_f32.min(ctx.screen_rect().width() - 40.0);
        // (texto, color, ofrece reiniciar)
        let mut foot = (String::new(), th.text_3, false);
        let out = kit::modal(ctx, "update", w, |ui| {
            close = kit::modal_head(ui, tr("Actualizar OTEA HUB", "Update OTEA HUB"));
            kit::modal_body(ui, |ui| {
                if let Upd::Available(commits) = &upd {
                    kit::label(ui, if commits.len() == 1 { tr("Novedades:", "What's new:").to_string() } else { trf!("{} cambios nuevos:", "{} new changes:", commits.len()) }, theme::TEXT_SMALL, W::M, th.text_2);
                    ui.add_space(6.0);
                    for c in commits.iter().take(12) {
                        kit::label(ui, c, theme::TEXT_CODE, W::Mono, th.text);
                        ui.add_space(3.0);
                    }
                    ui.add_space(10.0);
                }
                let Some(term) = &mut self.upd_term else {
                    kit::label(ui, tr("Se descarga e instala la versión nueva. Tus sesiones siguen trabajando y se reconectan al volver a abrir.", "Downloads and installs the new version. Your sessions keep working and reconnect when it reopens."), theme::TEXT_BODY, W::R, th.text_2);
                    return;
                };
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 300.0), Sense::hover());
                let mut s = kit::sheet(ui, "upd_term", rect, th.term);
                let st = term::Style { size: 12.0, line: 1.2, cursor: term::CursorKind::Bar, pad: 12.0 };
                term.ui(&mut s, &st, vec![], false);
                foot = if term.is_alive() {
                    (tr("Actualizando...", "Updating...").into(), th.text_2, false)
                } else if !term.screen_text().contains("OTEAHUB_UPDATE_OK") {
                    (tr("La actualización falló. Revisa la salida.", "The update failed. Check the output.").into(), theme::DANGER_TEXT, false)
                } else if live == 0 {
                    restart = true;
                    (tr("Listo. Reiniciando...", "Done. Restarting...").into(), th.text_2, false)
                } else {
                    (trf!("Listo. {live} sesiones abiertas se reconectan al reiniciar.", "Done. {live} open sessions reconnect after restarting."), th.text_2, true)
                };
            });
            kit::modal_foot(ui, |ui| {
                if self.upd_term.is_none() {
                    start = btn(tr("Actualizar ahora", "Update now")).kind(Kind::Primary).show(ui).clicked();
                    close |= btn(tr("Después", "Later")).show(ui).clicked();
                } else if foot.2 {
                    restart |= btn(tr("Reiniciar OTEA HUB", "Restart OTEA HUB")).kind(Kind::Primary).show(ui).clicked();
                }
                if !foot.0.is_empty() {
                    kit::label(ui, foot.0.clone(), theme::TEXT_SMALL, W::R, foot.1);
                }
            });
        });
        if start {
            self.start_update(ctx);
        }
        if restart {
            self.cfg.save();
            self.rt.clear();
            updater::relaunch();
        }
        if close || out {
            self.upd_open = false;
            if self.upd_term.as_ref().map(|t| !t.is_alive()).unwrap_or(false) {
                self.upd_term = None;
            }
        }
    }
}

/// Renglón de un menú con botones a la derecha (`w`: ancho aproximado de los botones).
fn options(ui: &mut egui::Ui, label: &str, w: f32, add: impl FnOnce(&mut egui::Ui)) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    kit::text(ui.painter(), pos2(rect.min.x + 8.0, rect.center().y), label, theme::TEXT_BODY, W::R, t().text, 110.0);
    let mut c = ui.new_child(UiBuilder::new().id_salt(label).max_rect(rect.with_min_x(rect.max.x - w - 4.0)).layout(Layout::left_to_right(Align::Center)));
    c.spacing_mut().item_spacing.x = 2.0;
    add(&mut c);
}
