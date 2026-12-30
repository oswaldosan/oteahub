//! Componentes de la interfaz: íconos vectoriales, filas, botones, campos, menús y modales.
//! Todo se dibuja directo con el pintor de egui: sin imágenes ni capas extra.

pub mod glyphs;

use crate::theme::{self, t};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::*;
use std::sync::Arc;

/// Ícono de 16 x 16: líneas con puntas redondas y, a veces, un relleno.
pub struct Glyph {
    pub lines: &'static [&'static [[f32; 2]]],
    pub fill: &'static [&'static [[f32; 2]]],
    pub width: f32,
}

pub fn icon(p: &Painter, g: &Glyph, center: Pos2, size: f32, col: Color32) {
    let k = size / 16.0;
    let at = |q: &[f32; 2]| center + vec2((q[0] - 8.0) * k, (q[1] - 8.0) * k);
    for f in g.fill {
        p.add(Shape::convex_polygon(f.iter().map(at).collect(), col, Stroke::NONE));
    }
    let w = (g.width * k).max(1.0);
    for l in g.lines {
        let pts: Vec<Pos2> = l.iter().map(at).collect();
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        if a.distance(b) < 0.05 && pts.len() > 2 {
            p.add(Shape::closed_line(pts[..pts.len() - 1].to_vec(), Stroke::new(w, col)));
            continue;
        }
        p.add(Shape::line(pts, Stroke::new(w, col)));
        if col.is_opaque() || a.distance(b) < 0.5 {
            p.circle_filled(a, w / 2.0, col);
            p.circle_filled(b, w / 2.0, col);
        }
    }
}

/// Estado de un chat. Cada uno tiene forma propia, además de color.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Work,
    Need,
    Done,
    Idle,
    Rest,
}

impl State {
    pub fn tip(self) -> &'static str {
        use crate::i18n::tr;
        match self {
            State::Work => tr("Trabajando", "Working"),
            State::Need => tr("Pide permiso", "Needs permission"),
            State::Done => tr("Terminó, falta revisar", "Finished, needs review"),
            State::Idle => tr("Inactivo", "Idle"),
            State::Rest => tr("En reposo: se retoma al abrirlo", "Resting: resumes when opened"),
        }
    }
}

pub fn state(p: &Painter, s: State, c: Pos2, size: f32) {
    let k = size / 16.0;
    let at = |x: f32, y: f32| c + vec2((x - 8.0) * k, (y - 8.0) * k);
    match s {
        State::Work => {
            let pts = (0..=22)
                .map(|i| {
                    let a = (-60.0 + 262.0 * i as f32 / 22.0).to_radians();
                    c + vec2(a.cos(), a.sin()) * 5.25 * k
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(1.5 * k, theme::BUSY)));
            p.circle_filled(c, 2.25 * k, theme::BUSY);
        }
        State::Need => {
            let ink = Color32::from_rgb(0x1A, 0x10, 0x16);
            p.circle_filled(c, 6.0 * k, theme::NEEDS);
            p.line_segment([at(8.0, 4.6), at(8.0, 8.8)], Stroke::new(1.75 * k, ink));
            p.circle_filled(at(8.0, 10.95), 0.95 * k, ink);
        }
        State::Done => {
            p.circle_filled(c, 6.0 * k, theme::DONE);
            p.add(Shape::line(vec![at(5.4, 8.2), at(7.2, 10.0), at(10.6, 6.3)], Stroke::new(1.6 * k, Color32::from_rgb(0x0F, 0x1A, 0x15))));
        }
        State::Idle => {
            p.circle_filled(c, 3.0 * k, theme::IDLE);
        }
        State::Rest => {
            p.circle_stroke(c, 3.5 * k, Stroke::new(1.5 * k, theme::IDLE));
        }
    }
}

/// El faro de OTEA. `bg` es el color de atrás (se ve por la ventana de la torre).
pub fn logo(p: &Painter, c: Pos2, size: f32, bg: Color32) {
    let k = size / 32.0;
    let at = |x: f32, y: f32| c + vec2((x - 16.0) * k, (y - 16.0) * k);
    let light = Color32::from_rgb(0x3F, 0xD6, 0xA6);
    let tower = Color32::from_rgb(0xF3, 0xF6, 0xF9);
    p.circle_stroke(c, 14.75 * k, Stroke::new(1.5 * k, theme::tint(light, 0.45)));
    p.add(Shape::convex_polygon(vec![at(16.0, 9.5), at(29.2, 5.2), at(29.8, 12.4)], theme::tint(light, 0.35), Stroke::NONE));
    p.circle_filled(at(16.0, 9.5), 2.4 * k, light);
    p.rect_filled(Rect::from_min_max(at(12.5, 12.6), at(19.5, 14.3)), 0.5 * k, tower);
    p.add(Shape::convex_polygon(vec![at(13.7, 14.3), at(18.3, 14.3), at(20.6, 26.5), at(11.4, 26.5)], tower, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(at(15.2, 17.5), at(16.8, 20.9)), 0.0, bg);
    p.rect_filled(Rect::from_min_max(at(9.0, 26.5), at(23.0, 28.3)), 0.9 * k, tower);
}

/// Peso de la letra.
#[derive(Clone, Copy, PartialEq)]
pub enum W {
    R,
    M,
    B,
    Mono,
}

pub fn font(size: f32, w: W) -> FontId {
    FontId::new(
        size,
        match w {
            W::R => FontFamily::Proportional,
            W::M => FontFamily::Name("ui-medium".into()),
            W::B => FontFamily::Name("ui-bold".into()),
            W::Mono => FontFamily::Monospace,
        },
    )
}

/// Texto de una línea; si no cabe en `max` se corta con "…".
pub fn galley(p: &Painter, s: &str, size: f32, w: W, col: Color32, max: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(s.to_owned(), TextFormat::simple(font(size, w), col));
    job.wrap = TextWrapping { max_width: max.max(0.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    p.layout_job(job)
}

pub fn text(p: &Painter, pos: Pos2, s: &str, size: f32, w: W, col: Color32, max: f32) -> f32 {
    let g = galley(p, s, size, w, col, max);
    let width = g.size().x;
    p.galley(pos2(pos.x, pos.y - g.size().y / 2.0), g, col);
    width
}

/// Párrafo o etiqueta suelta.
pub fn label(ui: &mut Ui, s: impl Into<String>, size: f32, w: W, col: Color32) -> Response {
    ui.label(RichText::new(s.into()).font(font(size, w)).color(col))
}

thread_local! {
    /// El foco se muestra solo si se llegó con el teclado, no al hacer clic.
    static KEYS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn track_focus(ctx: &Context) {
    ctx.input(|i| {
        if i.key_pressed(Key::Tab) {
            KEYS.with(|k| k.set(true));
        } else if i.pointer.any_pressed() {
            KEYS.with(|k| k.set(false));
        }
    });
}

fn ring(ui: &Ui, r: &Response, rect: Rect, radius: impl Into<CornerRadius>) {
    if r.has_focus() && KEYS.with(|k| k.get()) {
        ui.painter().rect_stroke(rect, radius, Stroke::new(2.0_f32, t().focus), StrokeKind::Outside);
    }
}

fn mix(ui: &Ui, id: Id, on: bool) -> f32 {
    ui.ctx().animate_bool_with_time(id, on, 0.08)
}

/// Contenido de una fila: se llena desde los dos lados y el texto usa lo que sobra.
pub struct Line {
    pub p: Painter,
    pub l: f32,
    pub r: f32,
    pub y: f32,
    pub gap: f32,
}

impl Line {
    pub fn new(ui: &Ui, rect: Rect, left: f32, right: f32, gap: f32) -> Self {
        Line { p: ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), l: rect.min.x + left, r: rect.max.x - right, y: rect.center().y, gap }
    }
    pub fn slot(&mut self, size: f32) -> Pos2 {
        let c = pos2(self.l + size / 2.0, self.y);
        self.l += size + self.gap;
        c
    }
    pub fn r_slot(&mut self, size: f32) -> Pos2 {
        let c = pos2(self.r - size / 2.0, self.y);
        self.r -= size + self.gap;
        c
    }
    pub fn icon(&mut self, g: &Glyph, size: f32, col: Color32) {
        let c = self.slot(size);
        icon(&self.p, g, c, size, col);
    }
    pub fn state(&mut self, s: State, size: f32) {
        let c = self.slot(size);
        state(&self.p, s, c, size);
    }
    pub fn text(&mut self, s: &str, size: f32, w: W, col: Color32) {
        let used = text(&self.p, pos2(self.l, self.y), s, size, w, col, self.r - self.l);
        self.l += used + self.gap;
    }
    pub fn r_icon(&mut self, g: &Glyph, size: f32, col: Color32) {
        let c = self.r_slot(size);
        icon(&self.p, g, c, size, col);
    }
    pub fn r_state(&mut self, s: State) {
        let c = self.r_slot(theme::ICON);
        state(&self.p, s, c, theme::ICON);
    }
    pub fn r_text(&mut self, s: &str, size: f32, w: W, col: Color32, min: f32) {
        let g = galley(&self.p, s, size, w, col, (self.r - self.l) * 0.6);
        let x = g.size().x;
        self.p.galley(pos2(self.r - x, self.y - g.size().y / 2.0), g, col);
        self.r -= x.max(min) + self.gap;
    }
    pub fn badge(&mut self, account: &str) {
        let c = self.slot(16.0);
        badge(&self.p, c, account);
    }
    pub fn r_badge(&mut self, account: &str) {
        let c = self.r_slot(16.0);
        badge(&self.p, c, account);
    }
}

/// Insignia de cuenta: la inicial sobre su color.
pub fn badge(p: &Painter, c: Pos2, account: &str) {
    let col = theme::account(account);
    p.rect_filled(Rect::from_center_size(c, vec2(16.0, 16.0)), theme::R_BADGE, theme::tint(col, 0.18));
    let s = account.chars().next().unwrap_or('?').to_uppercase().to_string();
    p.text(c, Align2::CENTER_CENTER, s, font(10.0, W::B), col);
}

/// Fila de ancho completo con hover, selección y foco. Devuelve si el cursor está encima.
pub fn row(ui: &mut Ui, h: f32, radius: u8, on: bool, base: Color32) -> (Rect, Response, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let hover = ui.rect_contains_pointer(rect) && ui.is_enabled();
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if base != Color32::TRANSPARENT {
            p.rect_filled(rect, radius, base);
        }
        if on {
            p.rect_filled(rect, radius, t().selected);
        } else {
            let k = mix(ui, resp.id.with("h"), hover);
            if k > 0.0 {
                p.rect_filled(rect, radius, t().hover.gamma_multiply(k));
            }
        }
        ring(ui, &resp, rect, radius);
    }
    (rect, resp, hover)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    Primary,
    Danger,
}

/// Botón. Sin texto es un botón de ícono cuadrado.
pub struct Btn<'a> {
    icon: Option<&'static Glyph>,
    text: &'a str,
    trail: Option<&'static Glyph>,
    kind: Kind,
    on: bool,
    enabled: bool,
    h: f32,
    size: f32,
    col: Option<Color32>,
    pad: (f32, f32),
    radius: CornerRadius,
    width: Option<f32>,
}

pub fn btn(text: &str) -> Btn<'_> {
    Btn { icon: None, text, trail: None, kind: Kind::Plain, on: false, enabled: true, h: theme::H_BUTTON, size: theme::TEXT_BODY, col: None, pad: (10.0, 10.0), radius: CornerRadius::same(theme::R_ROW), width: None }
}

pub fn ib(g: &'static Glyph) -> Btn<'static> {
    btn("").icon(g)
}

impl<'a> Btn<'a> {
    pub fn icon(mut self, g: &'static Glyph) -> Self {
        self.icon = Some(g);
        self
    }
    pub fn trail(mut self, g: &'static Glyph) -> Self {
        self.trail = Some(g);
        self
    }
    pub fn kind(mut self, k: Kind) -> Self {
        self.kind = k;
        self
    }
    pub fn on(mut self, v: bool) -> Self {
        self.on = v;
        self
    }
    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = v;
        self
    }
    pub fn small(mut self) -> Self {
        self.h = theme::H_BUTTON_SMALL;
        self.size = theme::TEXT_META;
        self.pad = (8.0, 8.0);
        self
    }
    pub fn height(mut self, h: f32) -> Self {
        self.h = h;
        self
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn color(mut self, c: Color32) -> Self {
        self.col = Some(c);
        self
    }
    pub fn pad(mut self, l: f32, r: f32) -> Self {
        self.pad = (l, r);
        self
    }
    pub fn radius(mut self, r: CornerRadius) -> Self {
        self.radius = r;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn show(self, ui: &mut Ui) -> Response {
        let th = t();
        let gap = if self.trail.is_some() { 4.0 } else { 6.0 };
        let icon_only = self.text.is_empty();
        let g = (!icon_only).then(|| galley(ui.painter(), self.text, self.size, W::M, Color32::PLACEHOLDER, f32::INFINITY));
        let tw = g.as_ref().map(|g| g.size().x).unwrap_or(0.0);
        let w = self.width.unwrap_or(if icon_only {
            self.h
        } else {
            self.pad.0 + self.pad.1 + tw + if self.icon.is_some() { 16.0 + gap } else { 0.0 } + if self.trail.is_some() { 16.0 + gap } else { 0.0 }
        });
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, self.h), sense);
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let k = mix(ui, resp.id.with("h"), self.enabled && resp.hovered());
        let mut p = ui.painter().clone();
        if !self.enabled {
            p.multiply_opacity(0.4);
        }
        let (bg, col) = match self.kind {
            Kind::Primary => (if k > 0.5 { Color32::WHITE } else { theme::PRIMARY }, theme::ON_PRIMARY),
            Kind::Danger => (theme::tint(theme::NEEDS, 0.14 * k), theme::DANGER_TEXT),
            Kind::Plain => (
                if self.on { Color32::from_rgba_premultiplied(31, 31, 31, 31) } else { th.hover_btn.gamma_multiply(k) },
                self.col.unwrap_or(if self.on || k > 0.5 { th.text } else { th.text_2 }),
            ),
        };
        if bg != Color32::TRANSPARENT {
            p.rect_filled(rect, self.radius, bg);
        }
        ring(ui, &resp, rect, self.radius);
        if icon_only {
            if let Some(g) = self.icon {
                icon(&p, g, rect.center(), theme::ICON, col);
            }
            return resp;
        }
        let mut x = rect.min.x + self.pad.0;
        if let Some(g) = self.icon {
            icon(&p, g, pos2(x + 8.0, rect.center().y), theme::ICON, col);
            x += 16.0 + gap;
        }
        if let Some(g) = g {
            p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, col);
            x += tw + gap;
        }
        if let Some(g) = self.trail {
            icon(&p, g, pos2(x + 8.0, rect.center().y), theme::ICON, col);
        }
        resp
    }
}

/// Botón de ícono en una posición exacta (dentro de una fila o un rótulo).
pub fn ib_at(ui: &Ui, salt: impl std::hash::Hash, c: Pos2, size: f32, g: &Glyph, enabled: bool) -> Response {
    let rect = Rect::from_center_size(c, vec2(size, size));
    let r = ui.interact(rect, ui.id().with(salt), if enabled { Sense::click() } else { Sense::hover() });
    let hover = enabled && r.hovered();
    if hover {
        ui.painter().rect_filled(rect, theme::R_ROW, t().hover_btn);
    }
    ring(ui, &r, rect, theme::R_ROW);
    let col = if !enabled { t().text_3.gamma_multiply(0.4) } else if hover { t().text } else { t().text_2 };
    icon(ui.painter(), g, c, theme::ICON, col);
    r
}

/// Rótulo de sección de la barra lateral.
pub fn section(ui: &mut Ui, s: &str, h: f32, w: W, col: Color32) -> (Rect, Response) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    if ui.is_rect_visible(rect) {
        text(ui.painter(), pos2(rect.min.x + 10.0, rect.center().y), s, theme::TEXT_META, w, col, rect.width() - 80.0);
    }
    (rect, r)
}

/// Píldora de sub agente o tarea.
pub fn chip(ui: &mut Ui, s: State, label: &str, click: bool) -> Response {
    let g = galley(ui.painter(), label, theme::TEXT_SMALL, W::R, Color32::PLACEHOLDER, 320.0);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 38.0, theme::H_CHIP), if click { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let a = if r.hovered() { 26 } else { 15 };
        ui.painter().rect_filled(rect, theme::R_POPUP, Color32::from_rgba_premultiplied(a, a, a, a));
        ring(ui, &r, rect, theme::R_POPUP);
        state(ui.painter(), s, rect.left_center() + vec2(14.0, 0.0), theme::ICON);
        let col = if r.hovered() { t().text } else { t().text_2 };
        ui.painter().galley(pos2(rect.min.x + 28.0, rect.center().y - g.size().y / 2.0), g, col);
    }
    r
}

/// Campo de texto.
pub fn field(ui: &mut Ui, buf: &mut String, hint: &str, width: f32) -> Response {
    let th = t();
    let (rect, _) = ui.allocate_exact_size(vec2(width, theme::H_FIELD), Sense::hover());
    ui.painter().rect_filled(rect, theme::R_FIELD, th.field);
    let r = ui.put(
        rect.shrink2(vec2(10.0, 6.0)),
        TextEdit::singleline(buf).frame(false).margin(Margin::ZERO).font(font(theme::TEXT_BODY, W::R)).text_color(th.text).hint_text(RichText::new(hint).color(th.text_3)).vertical_align(Align::Center),
    );
    let a = if r.has_focus() { 140 } else if ui.rect_contains_pointer(rect) { 61 } else { 36 };
    ui.painter().rect_stroke(rect, theme::R_FIELD, Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(a, a, a, a)), StrokeKind::Inside);
    r
}

/// Casilla con texto (y una segunda línea opcional).
pub fn check(ui: &mut Ui, on: &mut bool, label: &str, sub: Option<&str>, account: Option<&str>) -> Response {
    let (rect, mut r, _) = row(ui, if sub.is_some() { 40.0 } else { 28.0 }, theme::R_ROW, false, Color32::TRANSPARENT);
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    let mut l = Line::new(ui, rect, 10.0, 10.0, 10.0);
    let c = l.slot(16.0);
    let b = Rect::from_center_size(c, vec2(16.0, 16.0));
    if *on {
        l.p.rect_filled(b, theme::R_BADGE, theme::PRIMARY);
        let at = |x: f32, y: f32| c + vec2(x - 8.0, y - 8.0) * 0.75;
        l.p.add(Shape::line(vec![at(3.5, 8.4), at(6.5, 11.4), at(12.5, 4.8)], Stroke::new(1.7_f32, theme::ON_PRIMARY)));
    } else {
        l.p.rect_stroke(b, theme::R_BADGE, Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(89, 89, 89, 89)), StrokeKind::Inside);
    }
    if let Some(a) = account {
        l.r_badge(a);
    }
    if let Some(s) = sub {
        let y = l.y;
        text(&l.p, pos2(l.l, y + 9.0), s, theme::TEXT_META, W::R, t().text_3, l.r - l.l);
        l.y = y - 7.0;
    }
    l.text(label, theme::TEXT_BODY, W::R, t().text);
    r
}

/// Tarjeta para elegir una cuenta de Claude.
pub fn account_card(ui: &mut Ui, account: &str, on: bool, width: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let col = theme::account(account);
    let (fill, line) = if on { (theme::tint(col, 0.12), col) } else if r.hovered() { (t().hover, t().line_strong) } else { (Color32::TRANSPARENT, t().line_strong) };
    ui.painter().rect(rect, theme::R_FIELD, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    ring(ui, &r, rect, theme::R_FIELD);
    let mut l = Line::new(ui, rect, 10.0, 10.0, 8.0);
    l.badge(account);
    if on {
        l.r_icon(&glyphs::MARCA, 16.0, col);
    }
    l.text(&format!("claude-{account}"), theme::TEXT_BODY, W::R, t().text);
    r
}

pub fn hline(ui: &mut Ui, pad: f32, space: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0 + space * 2.0), Sense::hover());
    ui.painter().hline(r.x_range().shrink(pad), r.center().y, Stroke::new(1.0_f32, t().line));
}

fn pop_frame(pad: i8) -> Frame {
    let th = t();
    Frame::new()
        .fill(th.overlay)
        .stroke(Stroke::new(1.0_f32, th.line_strong))
        .corner_radius(theme::R_POPUP)
        .inner_margin(Margin::same(pad))
        .shadow(Shadow { offset: [0, 16], blur: 40, spread: 0, color: th.scrim })
}

/// Menú flotante. Devuelve false cuando hay que cerrarlo (clic afuera).
pub fn popup(ctx: &Context, id: &str, pos: Pos2, pivot: Align2, width: f32, add: impl FnOnce(&mut Ui)) -> bool {
    let max = ctx.screen_rect().height() - 90.0;
    // Sin esto egui limita el menú a 400 px y esconde las últimas opciones.
    let a = Area::new(Id::new(id)).order(Order::Foreground).fixed_pos(pos).pivot(pivot).constrain(true).default_height(max + 40.0).show(ctx, |ui| {
        pop_frame(6).show(ui, |ui| {
            ui.set_width(width - 14.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().max_height(max).show(ui, add);
        });
    });
    !a.response.clicked_elsewhere()
}

/// Opción de un menú flotante.
pub fn item(ui: &mut Ui, ic: Option<&Glyph>, account: Option<&str>, label: &str, note: &str, more: bool, checked: bool) -> bool {
    let (rect, r, _) = row(ui, theme::H_MENU_ITEM, theme::R_ROW, false, Color32::TRANSPARENT);
    let mut l = Line::new(ui, rect, 8.0, 8.0, 8.0);
    if let Some(g) = ic {
        l.icon(g, 16.0, t().text);
    }
    if let Some(a) = account {
        l.badge(a);
    }
    if checked {
        l.r_icon(&glyphs::MARCA, 16.0, t().text);
    }
    if more {
        l.r_icon(&glyphs::FLECHA_DERECHA, 16.0, t().text_3);
        l.r += 4.0;
    }
    if !note.is_empty() {
        l.r_text(note, theme::TEXT_SMALL, W::R, t().text_3, 0.0);
    }
    l.text(label, theme::TEXT_BODY, W::R, t().text);
    r.clicked()
}

/// Rótulo dentro de un menú.
pub fn menu_label(ui: &mut Ui, s: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_ROW), Sense::hover());
    text(ui.painter(), pos2(rect.min.x + 8.0, rect.center().y), s, theme::TEXT_META, W::B, t().text_3, rect.width() - 16.0);
}

/// Párrafo de ayuda dentro de un menú.
pub fn menu_note(ui: &mut Ui, s: &str) {
    Frame::new().inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| label(ui, s, theme::TEXT_META, W::R, t().text_3));
}

/// Menú de clic derecho con el mismo aspecto.
pub fn context(r: &Response, add: impl FnOnce(&mut Ui)) {
    r.context_menu(|ui| {
        ui.set_width(250.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// Opción de un menú de clic derecho: lo cierra al elegir.
pub fn citem(ui: &mut Ui, label: &str, checked: bool) -> bool {
    let c = item(ui, None, None, label, "", false, checked);
    if c {
        ui.close_menu();
    }
    c
}

/// Modal centrado. Devuelve true si se cerró con Esc o clic afuera.
pub fn modal(ctx: &Context, id: &str, width: f32, add: impl FnOnce(&mut Ui)) -> bool {
    Modal::new(Id::new(id))
        .frame(pop_frame(0))
        .backdrop_color(t().scrim)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        })
        .should_close()
}

/// Título de un modal con su botón de cerrar.
pub fn modal_head(ui: &mut Ui, title: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    text(ui.painter(), pos2(rect.min.x + 20.0, rect.center().y), title, theme::TEXT_MODAL, W::B, t().text, rect.width() - 80.0);
    ib_at(ui, "modal_close", pos2(rect.max.x - 26.0, rect.center().y), 28.0, &glyphs::CERRAR, true).clicked()
}

pub fn modal_body(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new().inner_margin(Margin { left: 20, right: 20, top: 4, bottom: 20 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

/// Pie de un modal: botones a la derecha (el primero que se agrega queda más a la derecha).
pub fn modal_foot(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    hline(ui, 0.0, 0.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(20.0, 12.0))).layout(Layout::right_to_left(Align::Center)));
    c.spacing_mut().item_spacing.x = 8.0;
    add(&mut c);
}

/// Hoja (terminal, archivos, cambios): fondo y borde redondeado. Devuelve el Ui de adentro.
pub fn sheet(ui: &mut Ui, salt: &str, rect: Rect, fill: Color32) -> Ui {
    ui.painter().rect(rect, theme::R_SHEET, fill, Stroke::new(1.0_f32, t().line), StrokeKind::Inside);
    let inner = rect.shrink(1.0);
    let mut c = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(inner).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(inner.intersect(ui.clip_rect()));
    c.spacing_mut().item_spacing.y = 0.0;
    c
}

/// Separación entre hojas que se arrastra para cambiar el tamaño.
pub fn splitter(ui: &Ui, salt: &str, rect: Rect, vertical: bool) -> f32 {
    let r = ui.interact(rect, ui.id().with(salt), Sense::drag());
    if r.hovered() || r.dragged() {
        ui.ctx().set_cursor_icon(if vertical { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical });
        let (c, th) = (rect.center(), t());
        let s = if vertical { vec2(2.0, 32.0) } else { vec2(32.0, 2.0) };
        ui.painter().rect_filled(Rect::from_center_size(c, s), 1.0, th.text_3);
    }
    if vertical { r.drag_delta().x } else { r.drag_delta().y }
}
