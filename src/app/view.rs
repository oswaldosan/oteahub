//! Pantallas de OTEA HUB: barra lateral, cabecera, hojas y barra de estado.
//! Medidas y colores salen de `theme` (tokens de diseño); las piezas, de `kit`.

use super::*;
use crate::kit::{self, Kind, Line, State, W, btn, glyphs as g, ib};
use crate::theme::{self, t};
use egui::{CornerRadius, Pos2, Rect, UiBuilder, pos2};

/// Menú flotante abierto.
#[derive(Clone, PartialEq)]
pub enum Pop {
    App(Page),
    Account,
    More,
    Pr,
    Expand,
    GitHub,
}

/// Página del menú de la app.
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Main,
    Theme,
    Language,
    GitHub,
    Terminal,
    Memory,
    Voice,
    Diagnostics,
}

pub fn state_of(st: St, review: bool) -> State {
    match st {
        St::Needs => State::Need,
        _ if review => State::Done,
        St::Running => State::Work,
        St::Idle => State::Idle,
        St::Off | St::Exited | St::Sleep => State::Rest,
    }
}

/// "1 archivo" / "3 archivos"
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Blanco translúcido de un botón encendido.
const ON: Color32 = Color32::from_rgba_premultiplied(31, 31, 31, 31);

impl App {
    pub(super) fn toggle_pop(&mut self, p: Pop, at: Pos2) {
        let same = match (&self.pop, &p) {
            (Some((Pop::App(_), _)), Pop::App(_)) => true,
            (Some((a, _)), b) => a == b,
            _ => false,
        };
        self.pop = if same { None } else { Some((p, at)) };
        self.pop_new = true;
    }

    pub(super) fn state_for(&self, id: &str) -> State {
        self.rt.get(id).map(|r| state_of(r.st(), r.review)).unwrap_or(State::Rest)
    }

    // ------------------------------------------------------------ barra lateral

    pub(super) fn sidebar(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        egui::SidePanel::left("side")
            .resizable(true)
            .show_separator_line(false)
            .default_width(theme::SIDEBAR)
            .width_range(theme::SIDEBAR_MIN..=theme::SIDEBAR_MAX)
            .frame(Frame::new().fill(t().chrome).inner_margin(Margin { left: 8, right: 8, top: 8, bottom: 0 }))
            .show(ctx, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                self.brand(ui);
                ui.add_space(8.0);
                self.search_box(ui);
                self.inbox(ui, acts);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.bots_list(ui, acts);
                    self.projects_list(ui, acts);
                    ui.add_space(12.0);
                });
            });
    }

    fn brand(&mut self, ui: &mut egui::Ui) {
        let th = t();
        let p = ui.painter().clone();
        let otea = kit::galley(&p, "OTEA", theme::TEXT_TITLE, W::B, th.text, 200.0);
        let hub = kit::galley(&p, "HUB", theme::TEXT_TITLE, W::R, th.text_2, 200.0);
        let (ow, hw, h) = (otea.size().x, hub.size().x, otea.size().y);
        let open = matches!(self.pop, Some((Pop::App(_), _)));
        let (rect, r) = ui.allocate_exact_size(vec2(66.0 + ow + hw, theme::H_BUTTON), Sense::click());
        let bg = if open { ON } else if r.hovered() { th.hover_btn } else { Color32::TRANSPARENT };
        p.rect_filled(rect, theme::R_ROW, bg);
        let (mut x, y) = (rect.min.x + 6.0, rect.center().y);
        kit::logo(&p, pos2(x + 11.0, y), 22.0, th.chrome);
        x += 30.0;
        p.galley(pos2(x, y - h / 2.0), otea, th.text);
        x += ow + 4.0;
        p.galley(pos2(x, y - h / 2.0), hub, th.text_2);
        kit::icon(&p, &g::FLECHA_ABAJO, pos2(x + hw + 12.0, y), 16.0, th.text);
        if r.clicked() {
            self.toggle_pop(Pop::App(Page::Main), rect.left_bottom() + vec2(0.0, 4.0));
        }
    }

    fn search_box(&mut self, ui: &mut egui::Ui) {
        let th = t();
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
        let fill = if r.hovered() { th.hover_btn } else { th.hover };
        ui.painter().rect(rect, theme::R_FIELD, fill, egui::Stroke::new(1.0_f32, th.line), egui::StrokeKind::Inside);
        let mut l = Line::new(ui, rect, 9.0, 11.0, 8.0);
        l.icon(&g::BUSCAR, 16.0, th.text_3);
        l.r_text(if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" }, theme::TEXT_META, W::R, th.text_3, 0.0);
        l.text(tr("Ir a proyecto o chat", "Go to project or chat"), theme::TEXT_BODY, W::R, th.text_3);
        if r.clicked() {
            self.open_palette();
        }
    }

    pub(super) fn open_palette(&mut self) {
        self.pal = true;
        self.pal_q.clear();
        self.pal_sel = 0;
        self.pop = None;
    }

    /// Chats que piden permiso o terminaron sin que los vieras.
    fn inbox(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let mut list = Vec::new();
        for gr in &self.cfg.groups {
            for p in &gr.projects {
                for c in &p.chats {
                    if let Some(rt) = self.rt.get(&c.id).filter(|r| r.attention()) {
                        list.push((c.id.clone(), p.name.clone(), c.name.clone(), state_of(rt.st(), rt.review)));
                    }
                }
            }
        }
        if list.is_empty() {
            return;
        }
        // Primero lo que está detenido esperando permiso.
        list.sort_by_key(|x| x.3 != State::Need);
        ui.add_space(10.0);
        let closed = self.cfg.inbox_collapsed;
        if section_toggle(ui, tr("Te necesita", "Needs you"), theme::NEEDS, closed, list.len()) {
            acts.push(Act::ToggleInbox);
        }
        if closed {
            return;
        }
        egui::ScrollArea::vertical().id_salt("inbox").max_height(theme::H_NOTICE * 3.5).auto_shrink([false, true]).show(ui, |ui| {
            for (i, (id, project, chat, st)) in list.into_iter().enumerate() {
                if i > 0 {
                    ui.add_space(2.0);
                }
                let col = if st == State::Need { theme::NEEDS } else { theme::DONE };
                let (rect, r, _) = kit::row(ui, theme::H_NOTICE, theme::R_ROW, false, theme::tint(col, 0.12));
                let mut l = Line::new(ui, rect, 8.0, 8.0, 8.0);
                l.state(st, 16.0);
                l.r_icon(&g::FLECHA_DERECHA, 16.0, t().text_2);
                let why = if st == State::Need { tr("pide permiso", "permission") } else { tr("terminó, revisar", "finished, review") };
                let max = l.r - l.l;
                kit::text(&l.p, pos2(l.l, l.y - 7.5), &chat, theme::TEXT_BODY, W::M, t().text, max);
                kit::text(&l.p, pos2(l.l, l.y + 8.5), &format!("{project} · {why}"), theme::TEXT_META, W::R, t().text_2, max);
                if r.clicked() {
                    acts.push(Act::SelectChat(id));
                }
            }
        });
    }

    fn bots_list(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let th = t();
        ui.add_space(10.0);
        let plus = ui.cursor().min + vec2(ui.available_width() - 13.0, 13.0);
        if section_toggle(ui, "Bots", th.text_3, self.cfg.bots_collapsed, self.cfg.bots.len()) {
            acts.push(Act::ToggleBots);
        }
        if kit::ib_at(ui, "new_bot", plus, 22.0, &g::MAS, true).on_hover_text(tr("Nuevo bot líder: reparte tickets entre tus proyectos", "New lead bot: splits tickets across your projects")).clicked() {
            self.new_bot = Some(NewBot { editing: None, name: String::new(), account: self.cfg.default_account.clone(), projects: vec![], worktree: true, approve: false });
            self.modal_focus = true;
        }
        if self.cfg.bots_collapsed {
            return;
        }
        for b in self.cfg.bots.clone() {
            let sel = self.bot.as_deref() == Some(b.id.as_str());
            let own = self.state_for(&b.id);
            let tasks = self.bot_tasks(&b.id);
            let open = b.expanded.unwrap_or(sel) && !tasks.is_empty();
            let run = tasks.iter().filter(|x| x.3 == St::Running).count();
            let states: Vec<State> = tasks.iter().map(|x| state_of(x.3, x.4)).chain([own]).collect();
            let st = [State::Need, State::Work, State::Done].into_iter().find(|s| states.contains(s)).unwrap_or(own);

            let (rect, r, _) = kit::row(ui, theme::H_ROW, theme::R_ROW, sel, Color32::TRANSPARENT);
            let col = if sel { th.text } else { th.text_2 };
            let mut l = Line::new(ui, rect, 6.0, 6.0, 6.0);
            let arrow = l.slot(16.0);
            if !tasks.is_empty() {
                kit::icon(&l.p, if open { &g::FLECHA_ABAJO } else { &g::FLECHA_DERECHA }, arrow, 16.0, col);
                let hit = Rect::from_min_size(rect.min, vec2(26.0, rect.height()));
                if ui.interact(hit, r.id.with("open"), Sense::click()).on_hover_text(tr("Mostrar u ocultar sus tareas", "Show or hide its tasks")).clicked() {
                    acts.push(Act::SetBotExpanded(b.id.clone(), !open));
                }
            }
            let c = l.slot(16.0);
            if !self.icons.paint_at(ui, b.icon.as_deref(), None, Rect::from_center_size(c, vec2(18.0, 18.0))) {
                kit::icon(&l.p, &g::BOT, c, 16.0, col);
            }
            l.r_badge(&b.account);
            if !tasks.is_empty() {
                l.r_text(&format!("{run}/{}", tasks.len()), theme::TEXT_META, W::R, th.text_3, 14.0);
            }
            l.r_state(st);
            l.text(&b.name, theme::TEXT_BODY, if sel { W::M } else { W::R }, col);
            if r.clicked() {
                acts.push(Act::SelectBot(b.id.clone()));
            }
            kit::context(&r, |ui| {
                kit::menu_label(ui, st.tip());
                if kit::citem(ui, tr("Editar bot (proyectos, nombre...)", "Edit bot (projects, name...)"), false) {
                    acts.push(Act::EditBot(b.id.clone()));
                }
                kit::hline(ui, 8.0, 6.0);
                kit::menu_label(ui, tr("Cuenta de Claude", "Claude account"));
                for a in &self.cfg.accounts {
                    if kit::citem(ui, &format!("claude-{}", a.name), b.account == a.name) {
                        acts.push(Act::SetBotAccount(b.id.clone(), a.name.clone()));
                    }
                }
                if kit::citem(ui, tr("Agregar cuenta...", "Add account..."), false) {
                    acts.push(Act::AddAccount(super::accounts::AccountFor::Bot(b.id.clone())));
                }
                kit::hline(ui, 8.0, 6.0);
                if kit::citem(ui, tr("Puede aprobar permisos", "Can approve permissions"), b.allow_approve) {
                    acts.push(Act::ToggleBotApprove(b.id.clone()));
                }
                if kit::citem(ui, tr("Reiniciar sesión", "Restart session"), false) {
                    acts.push(Act::RestartBot(b.id.clone()));
                }
                if kit::citem(ui, tr("Ícono...", "Icon..."), false) {
                    acts.push(Act::OpenIconPicker(IconTarget::Bot(b.id.clone())));
                }
                kit::hline(ui, 8.0, 6.0);
                if kit::citem(ui, tr("Eliminar bot", "Delete bot"), false) {
                    acts.push(Act::DeleteBot(b.id.clone()));
                }
            });
            if open {
                for (id, project, title, st, review) in &tasks {
                    let (rect, r, _) = kit::row(ui, theme::H_ROW, theme::R_ROW, false, Color32::TRANSPARENT);
                    let mut l = Line::new(ui, rect, 28.0, 6.0, 6.0);
                    l.state(state_of(*st, *review), 16.0);
                    l.text(&format!("{title} · {project}"), theme::TEXT_BODY, W::R, th.text_2);
                    if r.clicked() {
                        acts.push(Act::SelectChat(id.clone()));
                    }
                }
            }
        }
    }

    fn projects_list(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let th = t();
        ui.add_space(10.0);
        let (rect, _) = kit::section(ui, tr("Proyectos", "Projects"), theme::H_ROW, W::B, th.text_3);
        let at = |i: f32| pos2(rect.max.x - 13.0 - 22.0 * i, rect.center().y);
        if kit::ib_at(ui, "add_project", at(0.0), 22.0, &g::MAS, true).on_hover_text(tr("Nuevo proyecto", "New project")).clicked() {
            acts.push(Act::AddProject(0));
        }
        if kit::ib_at(ui, "add_group", at(1.0), 22.0, &g::GRUPO_NUEVO, true).on_hover_text(tr("Nuevo grupo", "New group")).clicked() {
            self.new_group = Some(String::new());
            self.modal_focus = true;
        }
        let more = kit::ib_at(ui, "expand", at(2.0), 22.0, &g::OPCIONES, true).on_hover_text(tr("Mostrar u ocultar chats", "Show or hide chats"));
        if more.clicked() {
            self.toggle_pop(Pop::Expand, more.rect.left_bottom() + vec2(0.0, 4.0));
        }
        self.group_form(ui, acts);

        let groups = &self.cfg.groups;
        for (gi, gr) in groups.iter().enumerate() {
            if gi > 0 {
                ui.add_space(8.0);
            }
            let (_, hr) = kit::section(ui, &gr.name, theme::H_GROUP, W::M, th.text_3);
            kit::context(&hr, |ui| {
                if kit::citem(ui, tr("Agregar proyecto aquí", "Add project here"), false) {
                    acts.push(Act::AddProject(gi));
                }
                if gr.projects.is_empty() && kit::citem(ui, tr("Eliminar grupo", "Delete group"), false) {
                    acts.push(Act::DeleteGroup(gi));
                }
            });
            let n = gr.projects.len();
            for (pi, p) in gr.projects.iter().enumerate() {
                let sel = self.project.as_deref() == Some(p.path.as_str());
                let rts = || p.chats.iter().filter_map(|c| self.rt.get(&c.id));
                let alert = if rts().any(|r| r.st() == St::Needs) {
                    Some(State::Need)
                } else if rts().any(|r| r.review) {
                    Some(State::Done)
                } else {
                    None
                };
                let live = rts().any(|r| r.term.as_ref().map(|t| t.is_alive()).unwrap_or(false));
                let open = p.expanded.unwrap_or(sel || live || alert.is_some());

                // Si su chat no está a la vista, la selección se marca en el proyecto.
                let mark = sel && (!open || self.chat.is_none()) && self.bot.is_none();
                let (rect, r, hover) = kit::row(ui, theme::H_ROW, theme::R_ROW, mark, Color32::TRANSPARENT);
                if ui.is_rect_visible(rect) {
                    let mut l = Line::new(ui, rect, 6.0, 6.0, 6.0);
                    l.icon(if open { &g::FLECHA_ABAJO } else { &g::FLECHA_DERECHA }, 16.0, th.text);
                    let dir = config::expand(&p.path);
                    if self.icons.has(ui.ctx(), p.icon.as_deref(), Some(&dir)) {
                        let c = l.slot(16.0);
                        self.icons.paint_at(ui, p.icon.as_deref(), Some(&dir), Rect::from_center_size(c, vec2(16.0, 16.0)));
                    }
                    l.r_badge(&p.account);
                    if hover {
                        let id = r.id;
                        if kit::ib_at(ui, id.with("new"), l.r_slot(16.0), 20.0, &g::MAS, true).on_hover_text(tr("Nuevo chat", "New chat")).clicked() {
                            acts.push(Act::NewChat(p.path.clone()));
                        }
                        if kit::ib_at(ui, id.with("down"), l.r_slot(16.0), 20.0, &g::BAJAR, pi + 1 < n).on_hover_text(tr("Bajar", "Move down")).clicked() {
                            acts.push(Act::Move(gi, pi, 1));
                        }
                        if kit::ib_at(ui, id.with("up"), l.r_slot(16.0), 20.0, &g::SUBIR, pi > 0).on_hover_text(tr("Subir", "Move up")).clicked() {
                            acts.push(Act::Move(gi, pi, -1));
                        }
                    } else {
                        if !p.chats.is_empty() {
                            l.r_text(&p.chats.len().to_string(), theme::TEXT_META, W::R, th.text_3, 14.0);
                        }
                        if let Some(s) = alert {
                            l.r_state(s);
                        }
                    }
                    l.text(&p.name, theme::TEXT_BODY, if mark { W::M } else { W::R }, th.text);
                }
                let hit = Rect::from_min_size(rect.min, vec2(26.0, rect.height()));
                if ui.interact(hit, r.id.with("open"), Sense::click()).clicked() {
                    acts.push(Act::SetExpanded(p.path.clone(), Some(!open)));
                }
                if r.clicked() {
                    acts.push(Act::SelectProject(p.path.clone()));
                }
                kit::context(&r, |ui| {
                    kit::menu_label(ui, &p.path);
                    kit::hline(ui, 8.0, 6.0);
                    kit::menu_label(ui, tr("Cuenta de Claude", "Claude account"));
                    for a in &self.cfg.accounts {
                        if kit::citem(ui, &format!("claude-{}", a.name), p.account == a.name) {
                            acts.push(Act::SetAccount(p.path.clone(), a.name.clone()));
                        }
                    }
                    if kit::citem(ui, tr("Agregar cuenta...", "Add account..."), false) {
                        acts.push(Act::AddAccount(super::accounts::AccountFor::Project(p.path.clone())));
                    }
                    if groups.len() > 1 {
                        kit::hline(ui, 8.0, 6.0);
                        kit::menu_label(ui, tr("Mover a grupo", "Move to group"));
                        for (gj, other) in groups.iter().enumerate() {
                            if gj != gi && kit::citem(ui, &other.name, false) {
                                acts.push(Act::MoveToGroup(p.path.clone(), gj));
                            }
                        }
                    }
                    kit::hline(ui, 8.0, 6.0);
                    if kit::citem(ui, tr("Ícono...", "Icon..."), false) {
                        acts.push(Act::OpenIconPicker(IconTarget::Project(p.path.clone())));
                    }
                    if kit::citem(ui, tr("Quitar de OTEA HUB", "Remove from OTEA HUB"), false) {
                        acts.push(Act::RemoveProject(p.path.clone()));
                    }
                });
                if !open {
                    continue;
                }
                for c in &p.chats {
                    let on = self.chat.as_deref() == Some(c.id.as_str());
                    let rt = self.rt.get(&c.id);
                    let st = rt.map(|r| state_of(r.st(), r.review)).unwrap_or(State::Rest);
                    let (rect, r, _) = kit::row(ui, theme::H_ROW, theme::R_ROW, on, Color32::TRANSPARENT);
                    if ui.is_rect_visible(rect) {
                        let mut l = Line::new(ui, rect, 28.0, 6.0, 6.0);
                        l.state(st, 16.0);
                        if c.worktree.is_some() {
                            l.r_icon(&g::RAMA, 12.0, th.text_3);
                        }
                        let name = if c.is_shell() { format!("$ {}", c.name) } else { c.name.clone() };
                        l.text(&name, theme::TEXT_BODY, if on { W::M } else { W::R }, if on { th.text } else { th.text_2 });
                    }
                    if r.clicked() {
                        acts.push(Act::SelectChat(c.id.clone()));
                    }
                    kit::context(&r, |ui| {
                        kit::menu_label(ui, st.tip());
                        if kit::citem(ui, tr("Renombrar", "Rename"), false) {
                            self.rename = Some((c.id.clone(), c.name.clone()));
                            self.modal_focus = true;
                        }
                        if kit::citem(ui, tr("Reiniciar sesión", "Restart session"), false) {
                            acts.push(Act::Restart(c.id.clone()));
                        }
                        if kit::citem(ui, tr("Detener", "Stop"), false) {
                            acts.push(Act::Stop(c.id.clone()));
                        }
                        kit::hline(ui, 8.0, 6.0);
                        if kit::citem(ui, tr("Eliminar chat", "Delete chat"), false) {
                            acts.push(Act::DeleteChat(c.id.clone()));
                        }
                    });
                    let Some(rt) = rt.filter(|_| on) else { continue };
                    let (shown, hidden) = agents_for_display(&rt.tracker.agents, 5);
                    for a in &shown {
                        let (rect, r, _) = kit::row(ui, theme::H_ROW_AGENT, theme::R_ROW, false, Color32::TRANSPARENT);
                        let mut l = Line::new(ui, rect, 50.0, 6.0, 6.0);
                        l.state(if a.done { State::Done } else { State::Work }, theme::ICON_SMALL);
                        l.text(&a.desc, theme::TEXT_SMALL, W::R, th.text_2);
                        r.on_hover_text(format!("{} · {}", a.kind, a.desc));
                    }
                    if hidden > 0 {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_ROW_AGENT), Sense::hover());
                        kit::text(ui.painter(), pos2(rect.min.x + 68.0, rect.center().y), &trf!("{hidden} más", "{hidden} more"), theme::TEXT_SMALL, W::R, th.text_3, 200.0);
                    }
                }
            }
        }
        if groups.iter().all(|g| g.projects.is_empty()) {
            ui.add_space(6.0);
            Frame::new().inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
                kit::label(ui, tr("Agrega tu primer proyecto con el + de arriba.", "Add your first project with the + above."), theme::TEXT_SMALL, W::R, th.text_3);
            });
        }
    }

    fn group_form(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(buf) = &mut self.new_group else { return };
        let mut close = false;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let r = kit::field(ui, buf, tr("Nombre del grupo", "Group name"), ui.available_width() - 34.0);
            if std::mem::take(&mut self.modal_focus) {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                acts.push(Act::AddGroup(buf.clone()));
                close = true;
            }
            if ib(&g::CERRAR).show(ui).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                close = true;
            }
        });
        ui.add_space(6.0);
        if close {
            self.new_group = None;
        }
    }

    // ------------------------------------------------------------ barra de estado

    pub(super) fn status_bar(&mut self, ctx: &egui::Context) {
        let th = t();
        let speaking = self.is_speaking();
        egui::TopBottomPanel::bottom("status")
            .exact_height(theme::H_STATUS)
            .show_separator_line(false)
            .frame(Frame::new().fill(th.chrome).inner_margin(Margin { left: 18, right: 8, top: 0, bottom: 0 }))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let short = full.width() < 1120.0;
                let mut right = ui.new_child(UiBuilder::new().max_rect(full).layout(Layout::right_to_left(Align::Center)));
                right.spacing_mut().item_spacing.x = 0.0;
                if btn("Terminal").small().on(self.quick_open).show(&mut right).on_hover_text(tr("Terminal general (Ctrl+` o Cmd+J)", "General terminal (Ctrl+` or Cmd+J)")).clicked() {
                    self.toggle_quick(ctx);
                }
                right.add_space(8.0);
                let gh = match self.current_gh() {
                    Some(a) => format!("GitHub: {}", self.gh_hosts.iter().find(|h| h.alias == a).map(|h| h.label()).unwrap_or(a)),
                    None => tr("GitHub: elegir cuenta", "GitHub: choose account").into(),
                };
                let r = btn(&gh).icon(&g::CUENTA).small().color(th.text_3).show(&mut right);
                if r.clicked() {
                    self.toggle_pop(Pop::GitHub, r.rect.right_top() - vec2(0.0, 6.0));
                }
                let upd = self.upd.lock().map(|u| u.clone()).unwrap_or_default();
                if let Upd::Available(c) = &upd {
                    let s = trf!("Actualizar ({})", "Update ({})", c.len());
                    if btn(&s).icon(&g::DESCARGAR).small().color(th.text).show(&mut right).on_hover_text(tr("Hay una versión nueva", "A new version is available")).clicked() {
                        self.upd_open = true;
                    }
                } else {
                    let tip = match &upd {
                        Upd::NoRepo => tr("El código fuente no tiene un remoto git configurado", "The source folder has no git remote configured").to_string(),
                        Upd::UpToDate => tr("Tienes la última versión", "You have the latest version").to_string(),
                        Upd::Error(e) => trf!("No se pudo revisar: {e}", "Could not check: {e}"),
                        _ => tr("Revisando...", "Checking...").to_string(),
                    };
                    let v = format!("v{} · {}", env!("CARGO_PKG_VERSION"), updater::short_commit());
                    if btn(&v).small().color(th.text_3).show(&mut right).on_hover_text(trf!("{tip}\nClic para buscar y actualizar", "{tip}\nClick to check and update")).clicked() {
                        self.check_updates(ctx, true);
                    }
                }
                let edge = right.min_rect().min.x - 12.0;

                let mut l = Line::new(ui, full.with_max_x(edge), 0.0, 0.0, 16.0);
                let add = |l: &mut Line, glyph: Option<&kit::Glyph>, s: &str, col: Color32| {
                    let c = l.slot(14.0);
                    match glyph {
                        Some(gl) => kit::icon(&l.p, gl, c, 14.0, col),
                        None => kit::state(&l.p, State::Need, c, 14.0),
                    }
                    l.l -= 11.0;
                    l.text(s, theme::TEXT_META, W::R, col);
                };
                let branch = self.chat.as_ref().and_then(|id| self.rt.get(id)).map(|r| r.branch.as_str()).unwrap_or("");
                if !branch.is_empty() {
                    add(&mut l, Some(&g::RAMA), &ellip(branch, 28), th.text_3);
                }
                let en = crate::i18n::en();
                let running = self.rt.values().filter(|r| r.st() == St::Running).count();
                let agents: usize = self.rt.values().map(|r| r.tracker.running()).sum();
                let live = self.rt.values().filter(|r| r.term.as_ref().map(|t| t.is_alive()).unwrap_or(false)).count();
                let asleep = self.rt.values().filter(|r| r.st() == St::Sleep).count();
                let s = match (short, en) {
                    (true, _) => trf!("{running} activos", "{running} active"),
                    (_, true) => plural(running, "active chat", "active chats"),
                    _ => plural(running, "chat activo", "chats activos"),
                };
                add(&mut l, Some(&g::CHAT), &s, th.text_3);
                if agents > 0 {
                    let s = match (short, en) {
                        (true, false) => plural(agents, "agente", "agentes"),
                        (true, true) => plural(agents, "agent", "agents"),
                        (false, false) => plural(agents, "sub agente", "sub agentes"),
                        (false, true) => plural(agents, "subagent", "subagents"),
                    };
                    add(&mut l, Some(&g::SUB_AGENTES), &s, th.text_3);
                }
                let s = if short {
                    trf!("{live} abiertas, {asleep} en reposo", "{live} open, {asleep} resting")
                } else {
                    let term = plural(live, "terminal", if en { "terminals" } else { "terminales" });
                    trf!("{term}, {asleep} en reposo", "{term}, {asleep} resting")
                };
                add(&mut l, Some(&g::TERMINAL), &s, th.text_3);
                let need = self.rt.values().filter(|r| r.attention()).count();
                if need > 0 {
                    let s = if need == 1 { tr("1 te necesita", "1 needs you").to_string() } else { trf!("{need} te necesitan", "{need} need you") };
                    add(&mut l, None, &s, theme::NEEDS);
                }
                if speaking {
                    let rect = Rect::from_min_size(pos2(l.l, full.min.y), vec2(140.0, full.height()));
                    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
                    if btn(tr("Detener voz", "Stop voice")).icon(&g::CERRAR).small().show(&mut c).on_hover_text("Cmd+.").clicked() {
                        self.stop_speaking();
                    }
                    l.l += 140.0;
                    ctx.request_repaint_after(Duration::from_millis(400));
                }
                if let Some((m, _)) = self.toast.as_ref().filter(|x| x.1.elapsed().as_secs() < 6) {
                    l.text(m, theme::TEXT_META, W::M, th.text);
                }
            });
    }

    // ------------------------------------------------------------ cabecera

    /// Reiniciar y pegar imagen: comunes a chats y bots. `r` va de derecha a izquierda.
    fn paste_restart(&mut self, r: &mut egui::Ui, id: &str, bot: bool, acts: &mut Vec<Act>) {
        if ib(&g::ACTUALIZAR).show(r).on_hover_text(tr("Reiniciar sesión", "Restart session")).clicked() {
            acts.push(if bot { Act::RestartBot(id.into()) } else { Act::Restart(id.into()) });
        }
        let tip = tr(
            "Pega la imagen del portapapeles en Claude (igual que Ctrl+V). También puedes arrastrar imágenes o archivos a la terminal.",
            "Pastes the clipboard image into Claude (same as Ctrl+V). You can also drag images or files onto the terminal.",
        );
        if ib(&g::IMAGEN).show(r).on_hover_text(tip).clicked() {
            acts.push(Act::PasteImage(id.into()));
        }
    }

    fn account_btn(&mut self, l: &mut egui::Ui, account: &str) {
        let open = matches!(self.pop, Some((Pop::Account, _)));
        let r = btn(account).trail(&g::FLECHA_ABAJO).height(24.0).size(theme::TEXT_SMALL).pad(8.0, 4.0).color(theme::account(account)).on(open).show(l);
        if r.clicked() {
            self.toggle_pop(Pop::Account, r.rect.left_bottom() + vec2(0.0, 4.0));
        }
    }

    fn chat_header(&mut self, ui: &mut egui::Ui, rect: Rect, p: &Project, c: &ChatCfg, acts: &mut Vec<Act>) {
        let th = t();
        let compact = rect.width() < theme::COMPACT_HEADER;
        let mut r = ui.new_child(UiBuilder::new().id_salt("head_r").max_rect(rect).layout(Layout::right_to_left(Align::Center)));
        r.spacing_mut().item_spacing.x = 0.0;
        let sm = theme::R_ROW;
        let more = ib(&g::FLECHA_ABAJO).kind(Kind::Primary).width(24.0).radius(CornerRadius { nw: 0, sw: 0, ne: sm, se: sm }).show(&mut r).on_hover_text(tr("Más tipos de chat", "More chat types"));
        if more.clicked() {
            self.toggle_pop(Pop::More, more.rect.right_bottom() + vec2(0.0, 4.0));
        }
        r.add_space(1.0);
        if btn("Chat").icon(&g::MAS).kind(Kind::Primary).pad(8.0, 10.0).radius(CornerRadius { nw: sm, sw: sm, ne: 0, se: 0 }).show(&mut r).on_hover_text(tr("Chat nuevo (Cmd+T)", "New chat (Cmd+T)")).clicked() {
            acts.push(Act::NewChat(p.path.clone()));
        }
        r.add_space(12.0);
        let view = |label: &'static str, glyph: &'static kit::Glyph, on: bool| btn(if compact { "" } else { label }).icon(glyph).on(on);
        if view(tr("Cambios", "Changes"), &g::CAMBIOS, self.diff_open).show(&mut r).on_hover_text(tr("Ver los cambios y hacer commit", "See changes and commit")).clicked() {
            self.diff_open = !self.diff_open;
            if self.diff_open {
                self.files = false;
                acts.push(Act::RefreshDiff);
            }
        }
        r.add_space(4.0);
        if view(tr("Archivos", "Files"), &g::CARPETA, self.files).show(&mut r).on_hover_text(tr("Explorar y editar archivos", "Browse and edit files")).clicked() {
            self.files = !self.files;
            if self.files {
                self.diff_open = false;
            }
        }
        r.add_space(4.0);
        if let Some(branch) = &c.branch {
            let label = match self.rt.get(&c.id).and_then(|r| r.pr.as_ref()) {
                Some(p) => format!("PR {}", p.state.to_lowercase()),
                None => "PR".into(),
            };
            let open = matches!(self.pop, Some((Pop::Pr, _)));
            let b = btn(if compact { "" } else { &label }).icon(&g::RAMA).on(open).show(&mut r).on_hover_text(branch);
            if b.clicked() {
                self.toggle_pop(Pop::Pr, b.rect.right_bottom() + vec2(0.0, 4.0));
            }
            r.add_space(4.0);
        }
        r.add_space(6.0);
        let (sep, _) = r.allocate_exact_size(vec2(1.0, 16.0), Sense::hover());
        r.painter().rect_filled(sep, 0.0, th.line_strong);
        r.add_space(10.0);
        r.spacing_mut().item_spacing.x = 4.0;
        self.paste_restart(&mut r, &c.id, false, acts);
        if self.rt.get(&c.id).map(|r| r.last_summary.is_some()).unwrap_or(false)
            && btn(tr("Escuchar", "Listen")).show(&mut r).on_hover_text(tr("Lee en voz alta el resumen de la última respuesta", "Reads aloud the summary of the last reply")).clicked()
        {
            acts.push(Act::Replay(c.id.clone()));
        }
        let area = rect.with_max_x(r.min_rect().min.x - 8.0);

        let mut l = ui.new_child(UiBuilder::new().id_salt("head_l").max_rect(area).layout(Layout::left_to_right(Align::Center)));
        l.set_clip_rect(area.intersect(ui.clip_rect()));
        l.spacing_mut().item_spacing.x = 0.0;
        let st = self.state_for(&c.id);
        let (sr, sresp) = l.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
        kit::state(l.painter(), st, sr.center(), 16.0);
        sresp.on_hover_text(st.tip());
        l.add_space(6.0);
        head_text(&mut l, &c.name, theme::TEXT_TITLE, W::B, th.text, area.width() * 0.5);
        l.add_space(12.0);
        head_text(&mut l, &p.name, theme::TEXT_BODY, W::R, th.text_3, area.width() * 0.3).on_hover_text(&p.path);
        l.add_space(4.0);
        let account = if c.is_shell() { &p.account } else { Self::chat_account(&self.cfg, p, c) }.to_string();
        self.account_btn(&mut l, &account);
        if !compact && !c.is_shell() {
            l.add_space(4.0);
            let (ir, _) = l.allocate_exact_size(vec2(16.0, 12.0), Sense::hover());
            kit::icon(l.painter(), &g::RETOMAR, ir.left_center() + vec2(6.0, 0.0), 12.0, th.text_3);
            let sid: String = c.session_id.chars().take(8).collect();
            head_text(&mut l, &sid, theme::TEXT_META, W::Mono, th.text_3, 100.0)
                .on_hover_text(trf!("Sesión {}\nSe retoma con claude --resume", "Session {}\nResumed with claude --resume", c.session_id));
            if let Some(b) = c.bot.as_ref().and_then(|b| self.cfg.bot(b)) {
                l.add_space(12.0);
                let (ir, _) = l.allocate_exact_size(vec2(18.0, 14.0), Sense::hover());
                kit::icon(l.painter(), &g::BOT, ir.left_center() + vec2(7.0, 0.0), 14.0, th.text_3);
                head_text(&mut l, &b.name, theme::TEXT_SMALL, W::R, th.text_3, 200.0).on_hover_text(tr("Delegado por este bot", "Delegated by this bot"));
            }
        }
    }

    fn bot_header(&mut self, ui: &mut egui::Ui, rect: Rect, bot: &config::Bot, tasks: usize, acts: &mut Vec<Act>) {
        let th = t();
        let mut r = ui.new_child(UiBuilder::new().id_salt("head_r").max_rect(rect).layout(Layout::right_to_left(Align::Center)));
        r.spacing_mut().item_spacing.x = 4.0;
        if btn(tr("Editar bot", "Edit bot")).icon(&g::BOT).show(&mut r).clicked() {
            acts.push(Act::EditBot(bot.id.clone()));
        }
        self.paste_restart(&mut r, &bot.id, true, acts);
        let area = rect.with_max_x(r.min_rect().min.x - 8.0);
        let mut l = ui.new_child(UiBuilder::new().id_salt("head_l").max_rect(area).layout(Layout::left_to_right(Align::Center)));
        l.set_clip_rect(area.intersect(ui.clip_rect()));
        l.spacing_mut().item_spacing.x = 0.0;
        let (sr, _) = l.allocate_exact_size(vec2(22.0, 16.0), Sense::hover());
        kit::state(l.painter(), self.state_for(&bot.id), sr.left_center() + vec2(8.0, 0.0), 16.0);
        head_text(&mut l, &bot.name, theme::TEXT_TITLE, W::B, th.text, area.width() * 0.5);
        l.add_space(12.0);
        let scope = if bot.projects.is_empty() { tr("todos los proyectos", "all projects").to_string() } else { trf!("{} proyectos", "{} projects", bot.projects.len()) };
        head_text(&mut l, &format!("{}, {scope}", if crate::i18n::en() { plural(tasks, "task", "tasks") } else { plural(tasks, "tarea", "tareas") }), theme::TEXT_BODY, W::R, th.text_3, 300.0);
        l.add_space(4.0);
        self.account_btn(&mut l, &bot.account);
        if bot.allow_approve {
            l.add_space(8.0);
            head_text(&mut l, tr("puede aprobar permisos", "can approve permissions"), theme::TEXT_SMALL, W::R, th.text_2, 240.0);
        }
    }

    // ------------------------------------------------------------ área central

    pub(super) fn central(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let th = t();
        egui::CentralPanel::default().frame(Frame::new().fill(th.chrome)).show(ctx, |ui| {
            let full = ui.max_rect();
            let full = full.with_max_x(full.max.x - 8.0);
            let head = Rect::from_min_max(full.min + vec2(6.0, 0.0), pos2(full.max.x, full.min.y + theme::H_HEADER));
            let mut body = full.with_min_y(head.max.y);
            let gap = theme::SHEET_GAP;

            if self.quick_open {
                self.quick_h = self.quick_h.clamp(100.0, (body.height() - 160.0).max(100.0));
                let top = body.max.y - self.quick_h;
                self.quick_h -= kit::splitter(ui, "quick_split", Rect::from_min_max(pos2(body.min.x, top - gap), pos2(body.max.x, top)), false);
                self.quick_panel(ui, ctx, body.with_min_y(top));
                body.max.y = top - gap;
            }

            if let Some(bot) = self.bot.as_ref().and_then(|b| self.cfg.bot(b)).cloned() {
                let tasks = self.bot_tasks(&bot.id);
                self.bot_header(ui, head, &bot, tasks.len(), acts);
                let Some(area) = self.find_sheet(ui, &bot.id, body) else { return };
                let mut s = kit::sheet(ui, "term", area, th.term);
                if !tasks.is_empty() {
                    let run = tasks.iter().filter(|x| x.3 == St::Running).count();
                    strip(&mut s, head.width() < theme::COMPACT_HEADER, &trf!("{run} trabajando de {}", "{run} working of {}", tasks.len()), |ui| {
                        for (id, project, title, st, review) in &tasks {
                            if kit::chip(ui, state_of(*st, *review), &format!("{title} · {project}"), true).on_hover_text(tr("Abrir tarea", "Open task")).clicked() {
                                acts.push(Act::SelectChat(id.clone()));
                            }
                        }
                    });
                }
                self.term_view(&mut s, ctx, &bot.id, &bot.dir(), true, acts);
                return;
            }

            let Some((p, c)) = self.chat.as_ref().and_then(|id| self.cfg.find_chat(id)).map(|(p, c)| (p.clone(), c.clone())) else {
                let s = kit::sheet(ui, "empty", body, th.term);
                let c = body.center();
                kit::logo(s.painter(), c - vec2(0.0, 44.0), 56.0, th.term);
                s.painter().text(c + vec2(0.0, 12.0), Align2::CENTER_CENTER, tr("Elige un proyecto o agrega uno", "Pick a project or add one"), kit::font(theme::TEXT_TITLE, W::B), th.text);
                s.painter().text(c + vec2(0.0, 36.0), Align2::CENTER_CENTER, tr("Cmd+K para buscar, Cmd+T para un chat nuevo", "Cmd+K to search, Cmd+T for a new chat"), kit::font(theme::TEXT_BODY, W::R), th.text_3);
                return;
            };
            let cwd = Self::chat_cwd(&p, &c);
            self.chat_header(ui, head, &p, &c, acts);

            // Archivos a la izquierda; Cambios y Buscar a la derecha. Si no caben, cubren la terminal.
            let Some(mut body) = self.find_sheet(ui, &c.id, body) else { return };
            if self.files || self.diff_open {
                let cover = body.width() < theme::COVER_TERMINAL;
                let min = if self.files { theme::FILES_PANEL_MIN } else { theme::DIFF_PANEL_MIN };
                let w = if self.files { &mut self.files_w } else { &mut self.diff_w };
                *w = w.clamp(min, (body.width() - gap - 300.0).max(min));
                let w = if cover { body.width() } else { *w };
                if self.files {
                    let r = body.with_max_x(body.min.x + w);
                    let mut s = kit::sheet(ui, "files", r, th.panel);
                    self.files_ui(&mut s, &cwd, acts);
                    if !cover {
                        self.files_w += kit::splitter(ui, "files_split", Rect::from_min_max(r.right_top(), pos2(r.max.x + gap, r.max.y)), true);
                    }
                    body.min.x = r.max.x + gap;
                } else {
                    let r = body.with_min_x(body.max.x - w);
                    let mut s = kit::sheet(ui, "diff", r, th.panel);
                    self.diff_ui(&mut s, acts);
                    if !cover {
                        self.diff_w -= kit::splitter(ui, "diff_split", Rect::from_min_max(pos2(r.min.x - gap, r.min.y), r.left_bottom()), true);
                    }
                    body.max.x = r.min.x - gap;
                }
                if cover {
                    return;
                }
            }

            let mut s = kit::sheet(ui, "term", body, th.term);
            if let Some(ag) = self.rt.get(&c.id).map(|r| &r.tracker.agents).filter(|a| !a.is_empty()) {
                let running = ag.iter().filter(|a| !a.done).count();
                let (shown, hidden) = agents_for_display(ag, 12);
                let more = if hidden > 0 { trf!("{hidden} más · ", "{hidden} more · ") } else { String::new() };
                strip(&mut s, head.width() < theme::COMPACT_HEADER, &trf!("{more}{running} corriendo · {} listos", "{more}{running} running · {} done", ag.len() - running), |ui| {
                    for a in &shown {
                        kit::chip(ui, if a.done { State::Done } else { State::Work }, &a.desc, false).on_hover_text(format!("{} · {}", a.kind, a.desc));
                    }
                });
            }
            self.term_view(&mut s, ctx, &c.id, &cwd, false, acts);
        });
    }

    /// Panel de búsqueda (Cmd+F). Devuelve lo que queda para la terminal (None si la cubre).
    fn find_sheet(&mut self, ui: &mut egui::Ui, key: &str, body: Rect) -> Option<Rect> {
        if !self.find.as_ref().map(|f| f.key == key).unwrap_or(false) {
            return Some(body);
        }
        if self.find.as_ref().map(|f| f.due()).unwrap_or(false) {
            let path = self.transcript_path(key);
            let term = self.rt.get(key).and_then(|r| r.term.as_ref());
            if let Some(f) = self.find.as_mut() {
                f.refresh(path.as_deref(), || term.map(|t| t.all_lines().0).unwrap_or_default());
            }
        }
        let gap = theme::SHEET_GAP;
        let cover = body.width() < theme::COVER_TERMINAL;
        self.find_w = self.find_w.clamp(300.0, (body.width() - gap - 300.0).max(300.0));
        let r = if cover { body } else { body.with_min_x(body.max.x - self.find_w) };
        let mut s = kit::sheet(ui, "find", r, t().panel);
        let mut close = false;
        Frame::new().inner_margin(Margin::same(12)).show(&mut s, |ui| {
            if let Some(f) = self.find.as_mut() {
                close = f.ui(ui);
            }
        });
        if close {
            self.find = None;
        }
        if cover {
            return None;
        }
        self.find_w -= kit::splitter(ui, "find_split", Rect::from_min_max(pos2(r.min.x - gap, r.min.y), r.left_bottom()), true);
        Some(body.with_max_x(r.min.x - gap))
    }

    fn term_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, key: &str, cwd: &Path, is_bot: bool, acts: &mut Vec<Act>) {
        let want = std::mem::take(&mut self.want_focus);
        let quick = self.quick_open && self.quick_focus;
        let focused = self.term_owns_keys(ctx) && !quick;
        let input = if quick { Vec::new() } else { std::mem::take(&mut self.term_input) };
        let style = self.term_style();
        let rt = self.rt.entry(key.to_string()).or_default();
        match &mut rt.term {
            Some(t) if t.is_alive() => {
                let r = t.ui(ui, &style, input, focused);
                if let Some(f) = t.clicked_link.take() {
                    acts.push(Act::OpenLink(f));
                }
                if focused {
                    let cur = t.last_cursor.unwrap_or(r.rect);
                    ctx.output_mut(|o| o.ime = Some(egui::output::IMEOutput { rect: r.rect, cursor_rect: cur }));
                }
                let dropped: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string())).collect());
                if !dropped.is_empty() {
                    let txt = dropped
                        .iter()
                        .map(|p| if p.contains(' ') || p.contains('\'') { format!("'{}'", p.replace('\'', "'\\''")) } else { p.clone() })
                        .collect::<Vec<_>>()
                        .join(" ");
                    t.paste(&format!("{txt} "));
                }
                if r.clicked() || want {
                    self.quick_focus = false;
                    release_focus(ctx);
                }
            }
            _ => {
                let msg = match (&rt.err, rt.st()) {
                    (Some(e), _) => trf!("No se pudo iniciar Claude: {e}", "Could not start Claude: {e}"),
                    (None, St::Exited) => tr("La sesión de Claude terminó.", "The Claude session ended.").into(),
                    _ => tr("Sesión detenida.", "Session stopped.").into(),
                };
                ui.add_space((ui.available_height() / 2.0 - 60.0).max(20.0));
                ui.vertical_centered(|ui| {
                    kit::label(ui, msg, theme::TEXT_BODY, W::M, t().text);
                    ui.add_space(4.0);
                    kit::label(ui, config::short(cwd), theme::TEXT_CODE, W::Mono, t().text_3);
                    ui.add_space(16.0);
                    if btn(tr("Iniciar sesión de Claude", "Start Claude session")).kind(Kind::Primary).show(ui).clicked() {
                        acts.push(if is_bot { Act::RestartBot(key.to_string()) } else { Act::Restart(key.to_string()) });
                    }
                });
            }
        }
    }

    fn quick_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
        let th = t();
        let here = self.current_dir();
        let mut s = kit::sheet(ui, "quick", rect, th.term);
        let (head, _) = s.allocate_exact_size(vec2(s.available_width(), 36.0), Sense::hover());
        let mut l = Line::new(&s, head, 12.0, 8.0, 8.0);
        l.icon(&g::TERMINAL, 16.0, if self.quick_focus { th.text } else { th.text_3 });
        l.text("Terminal", theme::TEXT_BODY, W::B, if self.quick_focus { th.text } else { th.text_2 });
        let mut r = s.new_child(UiBuilder::new().max_rect(head.shrink2(vec2(6.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
        r.spacing_mut().item_spacing.x = 4.0;
        let close = ib(&g::CERRAR).show(&mut r).on_hover_text(tr("Ocultar (sigue corriendo)", "Hide (keeps running)")).clicked();
        let mut restart = ib(&g::ACTUALIZAR).show(&mut r).on_hover_text(tr("Reiniciar", "Restart")).clicked();
        let cd = btn(tr("Ir a la carpeta actual", "Go to current folder")).icon(&g::CARPETA).show(&mut r).on_hover_text(config::short(&here)).clicked();
        s.painter().hline(head.x_range(), head.max.y, egui::Stroke::new(1.0_f32, th.line));

        let quick = self.quick_focus;
        let owns = self.term_owns_keys(ctx) && quick;
        let input = if quick { std::mem::take(&mut self.term_input) } else { Vec::new() };
        let style = term::Style { pad: 12.0, ..self.term_style() };
        if let Some(t) = self.quick.as_mut().filter(|t| t.is_alive()) {
            let r = t.ui(&mut s, &style, input, owns);
            if owns {
                let cur = t.last_cursor.unwrap_or(r.rect);
                ctx.output_mut(|o| o.ime = Some(egui::output::IMEOutput { rect: r.rect, cursor_rect: cur }));
            }
            if r.clicked() {
                self.quick_focus = true;
                release_focus(ctx);
            }
        } else {
            s.add_space(20.0);
            s.vertical_centered(|ui| {
                kit::label(ui, tr("La terminal se cerró.", "The terminal closed."), theme::TEXT_BODY, W::R, th.text_2);
                ui.add_space(10.0);
                restart |= btn(tr("Abrir de nuevo", "Open again")).kind(Kind::Primary).show(ui).clicked();
            });
        }
        if cd {
            if let Some(t) = self.quick.as_mut() {
                let p = here.to_string_lossy().replace('\'', "'\\''");
                t.write(format!("cd '{p}'\r").as_bytes());
            }
            self.quick_focus = true;
        }
        if restart {
            if let Some(t) = self.quick.as_mut() {
                t.kill();
            }
            self.start_quick(true, ctx);
            self.quick_focus = true;
        }
        if close {
            self.quick_open = false;
            self.quick_focus = false;
        }
    }

    // ------------------------------------------------------------ archivos

    fn files_ui(&mut self, ui: &mut egui::Ui, root: &Path, acts: &mut Vec<Act>) {
        let th = t();
        let full = ui.max_rect();
        let line = egui::Stroke::new(1.0_f32, th.line);
        let split = full.min.x + (full.width() * 0.28).clamp(168.0, 260.0);
        let (left, right) = (full.with_max_x(split), full.with_min_x(split));
        ui.painter().vline(split, full.y_range(), line);

        // Árbol de carpetas
        let head = left.with_max_y(left.min.y + theme::H_HEADER);
        kit::text(ui.painter(), pos2(head.min.x + 14.0, head.center().y), tr("Archivos", "Files"), theme::TEXT_BODY, W::B, th.text, 120.0);
        if kit::ib_at(ui, "reload", pos2(head.max.x - 22.0, head.center().y), 28.0, &g::ACTUALIZAR, true).on_hover_text(tr("Actualizar", "Refresh")).clicked() {
            self.tree.clear();
        }
        let mut rows = Vec::new();
        self.tree_rows(root, 0, &mut rows);
        let area = left.with_min_y(head.max.y);
        let mut tree = ui.new_child(UiBuilder::new().id_salt("tree").max_rect(area.shrink2(vec2(8.0, 0.0))));
        tree.set_clip_rect(area.intersect(ui.clip_rect()));
        tree.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(&mut tree, theme::H_ROW, rows.len(), |ui, range| {
            for (depth, path, name, dir, open) in &rows[range] {
                let on = self.editor.as_ref().map(|e| &e.path == path).unwrap_or(false);
                let (rect, r, _) = kit::row(ui, theme::H_ROW, theme::R_ROW, on, Color32::TRANSPARENT);
                let col = if on { th.text } else { th.text_2 };
                let mut l = Line::new(ui, rect, 6.0 + 22.0 * *depth as f32, 6.0, 6.0);
                l.icon(if !dir { &g::ARCHIVO } else if *open { &g::FLECHA_ABAJO } else { &g::FLECHA_DERECHA }, 16.0, col);
                l.text(name, theme::TEXT_BODY, if on { W::M } else { W::R }, col);
                if r.clicked() {
                    if !dir {
                        acts.push(Act::OpenFile(path.clone()));
                    } else if !self.tree_open.remove(path) {
                        self.tree_open.insert(path.clone());
                    }
                }
            }
        });

        // Editor
        let head = right.with_max_y(right.min.y + theme::H_HEADER);
        ui.painter().hline(head.x_range(), head.max.y, line);
        let (mut save, mut discard) = (false, false);
        let mut r = ui.new_child(UiBuilder::new().id_salt("ed_head").max_rect(head.shrink2(vec2(8.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
        r.spacing_mut().item_spacing.x = 4.0;
        if ib(&g::CERRAR).show(&mut r).on_hover_text(tr("Cerrar archivos", "Close files")).clicked() {
            self.files = false;
        }
        if self.editor.as_ref().map(|e| e.dirty).unwrap_or(false) {
            save = btn(tr("Guardar", "Save")).kind(Kind::Primary).show(&mut r).on_hover_text("Cmd+S").clicked();
            discard = btn(tr("Descartar", "Discard")).show(&mut r).clicked();
        }
        let edge = r.min_rect().min.x - 8.0;
        let Some(ed) = &mut self.editor else {
            let c = right.center();
            kit::icon(ui.painter(), &g::ARCHIVO, c - vec2(0.0, 14.0), 24.0, th.text_3);
            ui.painter().text(c + vec2(0.0, 16.0), Align2::CENTER_CENTER, tr("Elige un archivo para editarlo", "Pick a file to edit"), kit::font(theme::TEXT_BODY, W::R), th.text_3);
            return;
        };
        let rel = ed.path.strip_prefix(root).unwrap_or(&ed.path).display().to_string();
        let rel = if ed.dirty { format!("{rel} ●") } else { rel };
        kit::text(ui.painter(), pos2(head.min.x + 14.0, head.center().y), &rel, theme::TEXT_CODE, W::Mono, th.text_2, edge - head.min.x - 14.0);
        let area = right.with_min_y(head.max.y + 1.0);
        let mut e = ui.new_child(UiBuilder::new().id_salt("editor").max_rect(area));
        e.set_clip_rect(area.intersect(ui.clip_rect()));
        if crate::code::editor(&mut e, &mut ed.text, &ed.path) {
            ed.dirty = true;
        }
        if save {
            self.save_editor();
        }
        if discard {
            self.editor = None;
        }
    }

    /// Filas visibles del árbol: (nivel, ruta, nombre, es carpeta, abierta). Cada carpeta se lee una vez.
    fn tree_rows(&mut self, dir: &Path, depth: usize, out: &mut Vec<(usize, PathBuf, String, bool, bool)>) {
        if !self.tree.contains_key(dir) {
            let mut v: Vec<(String, bool)> = std::fs::read_dir(dir)
                .map(|rd| rd.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path().is_dir())).filter(|(n, _)| n != ".git" && n != ".DS_Store").collect())
                .unwrap_or_default();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            self.tree.insert(dir.to_path_buf(), v);
        }
        for (name, is_dir) in self.tree.get(dir).cloned().unwrap_or_default() {
            let path = dir.join(&name);
            let open = is_dir && self.tree_open.contains(&path);
            out.push((depth, path.clone(), name, is_dir, open));
            if open && depth < 24 {
                self.tree_rows(&path, depth + 1, out);
            }
        }
    }

    // ------------------------------------------------------------ cambios

    fn diff_ui(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let th = t();
        let full = ui.max_rect();
        let head = full.with_max_y(full.min.y + theme::H_HEADER);
        let foot = full.with_min_y(full.max.y - 95.0);
        let line = egui::Stroke::new(1.0_f32, th.line);
        ui.painter().hline(full.x_range(), head.max.y, line);
        ui.painter().hline(full.x_range(), foot.min.y, line);
        let n = self.diff.as_ref().map(|d| d.files.len()).unwrap_or(0);
        let w = kit::text(ui.painter(), pos2(head.min.x + 14.0, head.center().y), tr("Cambios", "Changes"), theme::TEXT_BODY, W::B, th.text, 120.0);
        let s = if crate::i18n::en() { plural(n, "file", "files") } else { plural(n, "archivo", "archivos") };
        kit::text(ui.painter(), pos2(head.min.x + 24.0 + w, head.center().y), &s, theme::TEXT_SMALL, W::R, th.text_3, 120.0);
        if kit::ib_at(ui, "close", pos2(head.max.x - 22.0, head.center().y), 28.0, &g::CERRAR, true).on_hover_text(tr("Cerrar cambios", "Close changes")).clicked() {
            self.diff_open = false;
        }
        if kit::ib_at(ui, "refresh", pos2(head.max.x - 54.0, head.center().y), 28.0, &g::ACTUALIZAR, true).on_hover_text(tr("Actualizar", "Refresh")).clicked() {
            acts.push(Act::RefreshDiff);
        }

        // Pie: mensaje, revertir y commit
        let mut f = ui.new_child(UiBuilder::new().id_salt("commit").max_rect(foot.shrink(12.0)));
        f.spacing_mut().item_spacing.y = 10.0;
        let fw = f.available_width();
        let r = kit::field(&mut f, &mut self.commit_msg, tr("Mensaje del commit", "Commit message"), fw);
        let can = n > 0 && !self.commit_msg.trim().is_empty();
        let enter = r.lost_focus() && f.input(|i| i.key_pressed(Key::Enter));
        f.horizontal(|ui| {
            if btn(tr("Revertir", "Revert")).kind(Kind::Danger).enabled(n > 0).show(ui).clicked() {
                self.confirm_revert = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if btn("Commit").kind(Kind::Primary).enabled(can).show(ui).clicked() || (enter && can) {
                    acts.push(Act::Commit);
                }
            });
        });

        let body = Rect::from_min_max(pos2(full.min.x, head.max.y + 1.0), pos2(full.max.x, foot.min.y));
        let Some(d) = self.diff.as_mut().filter(|d| !d.files.is_empty()) else {
            ui.painter().text(body.center(), Align2::CENTER_CENTER, tr("Sin cambios pendientes", "No pending changes"), kit::font(theme::TEXT_BODY, W::R), th.text_3);
            return;
        };
        d.sel = d.sel.min(d.files.len() - 1);
        let list_h = (d.files.len() as f32).min(6.0) * theme::H_ROW;
        let list = Rect::from_min_size(body.min + vec2(8.0, 6.0), vec2(body.width() - 16.0, list_h));
        let mut lu = ui.new_child(UiBuilder::new().id_salt("diff_files").max_rect(list));
        lu.spacing_mut().item_spacing.y = 0.0;
        lu.set_clip_rect(list.intersect(ui.clip_rect()));
        let mut pick = d.sel;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(&mut lu, theme::H_ROW, d.files.len(), |ui, range| {
            for i in range {
                let fl = &d.files[i];
                let (rect, r, _) = kit::row(ui, theme::H_ROW, theme::R_ROW, i == d.sel, Color32::TRANSPARENT);
                let mut l = Line::new(ui, rect, 8.0, 8.0, 6.0);
                let col = match fl.code.as_str() {
                    "A" | "U" => theme::DONE,
                    "D" => theme::NEEDS,
                    _ => theme::BUSY,
                };
                let c = l.slot(16.0);
                kit::text(&l.p, pos2(c.x - 8.0, c.y), &fl.code, theme::TEXT_CODE, W::Mono, col, 20.0);
                if fl.del > 0 {
                    l.r_text(&format!("-{}", fl.del), theme::TEXT_META, W::Mono, theme::NEEDS, 0.0);
                }
                if fl.add > 0 {
                    l.r_text(&format!("+{}", fl.add), theme::TEXT_META, W::Mono, theme::DONE, 0.0);
                }
                l.text(&fl.path, theme::TEXT_CODE, W::Mono, if i == d.sel { th.text } else { th.text_2 });
                if r.on_hover_text(&fl.path).clicked() {
                    pick = i;
                }
            }
        });
        d.sel = pick;
        let y = list.max.y + 6.0;
        ui.painter().hline(full.x_range(), y, line);
        let area = body.with_min_y(y + 1.0);
        let mut c = ui.new_child(UiBuilder::new().id_salt("diff_lines").max_rect(area));
        c.set_clip_rect(area.intersect(ui.clip_rect()));
        crate::code::diff_lines(&mut c, &d.files[d.sel]);
    }
}

/// Rótulo que oculta o muestra su lista. La flecha aparece al pasar el cursor o si está oculta.
fn section_toggle(ui: &mut egui::Ui, s: &str, col: Color32, closed: bool, n: usize) -> bool {
    let label = if closed && n > 0 { format!("{s}  {n}") } else { s.to_string() };
    let (rect, r) = kit::section(ui, &label, theme::H_ROW, W::B, col);
    if closed || r.hovered() {
        let w = kit::galley(ui.painter(), &label, theme::TEXT_META, W::B, col, 400.0).size().x;
        kit::icon(ui.painter(), if closed { &g::FLECHA_DERECHA } else { &g::FLECHA_ABAJO }, pos2(rect.min.x + 20.0 + w, rect.center().y), 12.0, col);
    }
    r.clicked()
}

fn head_text(ui: &mut egui::Ui, s: &str, size: f32, w: W, col: Color32, max: f32) -> egui::Response {
    let gal = kit::galley(ui.painter(), s, size, w, col, max);
    let (rect, r) = ui.allocate_exact_size(gal.size(), Sense::hover());
    ui.painter().galley(rect.min, gal, col);
    r
}

pub fn release_focus(ctx: &egui::Context) {
    ctx.memory_mut(|m| {
        if let Some(f) = m.focused() {
            m.surrender_focus(f);
        }
    });
}

/// Franja de píldoras arriba de la terminal. En ventanas angostas (`one`) queda en una sola línea.
fn strip(ui: &mut egui::Ui, one: bool, note: &str, add: impl FnOnce(&mut egui::Ui)) {
    let full = ui.max_rect();
    let body = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        add(ui);
        let gal = kit::galley(ui.painter(), note, theme::TEXT_SMALL, W::R, t().text_3, 260.0);
        let (rect, _) = ui.allocate_exact_size(vec2(gal.size().x + 6.0, theme::H_CHIP), Sense::hover());
        ui.painter().galley(pos2(rect.min.x + 6.0, rect.center().y - gal.size().y / 2.0), gal, t().text_3);
    };
    let r = Frame::new().inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        if one {
            egui::ScrollArea::horizontal().id_salt("strip").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(body));
        } else {
            ui.horizontal_wrapped(body);
        }
    });
    ui.painter().hline(full.x_range(), r.response.rect.max.y, egui::Stroke::new(1.0_f32, t().line));
}
