//! OTEA HUB: tokens de diseño para egui 0.31.
//! Las superficies se derivan del fondo del tema de la terminal (temas oscuros).
//! Uso: al cambiar de tema, `Theme::from_terminal(fondo).apply(ctx)`.
#![allow(dead_code)]

use egui::{Color32, Context, CornerRadius, Margin, Shadow, Stroke, vec2};

// Colores fijos: solo significan estado o cuenta.
pub const WORK: Color32 = Color32::from_rgb(0x8A, 0xB4, 0xFF);
pub const PERSONAL: Color32 = Color32::from_rgb(0xF0, 0xA0, 0x70);
pub const OTHER: Color32 = Color32::from_rgb(0xC3, 0xA6, 0xF0);
pub const BUSY: Color32 = Color32::from_rgb(0xF0, 0xC0, 0x60);
pub const DONE: Color32 = Color32::from_rgb(0x7F, 0xC8, 0xA9);
pub const NEEDS: Color32 = Color32::from_rgb(0xF0, 0x71, 0x78);
pub const IDLE: Color32 = Color32::from_rgb(0x8A, 0x8F, 0x98);
pub const DANGER_TEXT: Color32 = Color32::from_rgb(0xF5, 0x8F, 0x95);
pub const PRIMARY: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xF1);
pub const ON_PRIMARY: Color32 = Color32::from_rgb(0x15, 0x15, 0x1C);

// Tamaños de texto, en puntos.
pub const TEXT_MODAL: f32 = 15.0;
pub const TEXT_TITLE: f32 = 14.0;
pub const TEXT_BODY: f32 = 13.0;
pub const TEXT_SMALL: f32 = 12.0;
pub const TEXT_META: f32 = 11.0;
pub const TEXT_TERMINAL: f32 = 14.0;
pub const TEXT_CODE: f32 = 12.0;

pub const SPACE: [f32; 9] = [2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 24.0];

// Radios.
pub const R_BADGE: u8 = 4;
pub const R_ROW: u8 = 6;
pub const R_FIELD: u8 = 7;
pub const R_RESULT: u8 = 8;
pub const R_SHEET: u8 = 10;
pub const R_POPUP: u8 = 12;

// Alturas.
pub const H_HEADER: f32 = 44.0;
pub const H_STATUS: f32 = 28.0;
pub const H_ROW: f32 = 26.0;
pub const H_ROW_AGENT: f32 = 22.0;
pub const H_NOTICE: f32 = 44.0;
pub const H_GROUP: f32 = 22.0;
pub const H_BUTTON: f32 = 28.0;
pub const H_BUTTON_SMALL: f32 = 22.0;
pub const H_FIELD: f32 = 32.0;
pub const H_SEARCH: f32 = 52.0;
pub const H_MENU_ITEM: f32 = 30.0;
pub const H_RESULT: f32 = 34.0;
pub const H_CHIP: f32 = 24.0;
pub const ICON: f32 = 16.0;
pub const ICON_SMALL: f32 = 12.0;

// Anchos.
pub const SIDEBAR: f32 = 280.0;
pub const SIDEBAR_MIN: f32 = 230.0;
pub const SIDEBAR_MAX: f32 = 640.0;
pub const DIFF_PANEL: f32 = 480.0;
pub const DIFF_PANEL_MIN: f32 = 360.0;
pub const FILES_PANEL: f32 = 600.0;
pub const FILES_PANEL_MIN: f32 = 420.0;
pub const SHEET_GAP: f32 = 8.0;
pub const MODAL: f32 = 520.0;
pub const SEARCH: f32 = 600.0;
/// Debajo de este ancho del área del chat, Archivos y Cambios quedan en ícono.
pub const COMPACT_HEADER: f32 = 720.0;
/// Debajo de este ancho del área del chat, el panel cubre la terminal.
pub const COVER_TERMINAL: f32 = 860.0;

/// Fondo teñido con un color de estado o cuenta (12 % y 18 % en los mockups).
pub fn tint(c: Color32, a: f32) -> Color32 {
    let k = |v: u8| (v as f32 * a).round() as u8;
    Color32::from_rgba_premultiplied(k(c.r()), k(c.g()), k(c.b()), (255.0 * a).round() as u8)
}

pub fn account(name: &str) -> Color32 {
    match name {
        "work" => WORK,
        "personal" => PERSONAL,
        _ => OTHER,
    }
}

thread_local! {
    static CUR: std::cell::Cell<Option<Theme>> = const { std::cell::Cell::new(None) };
}

/// Tema activo de la interfaz (se calcula una vez por cada tema de terminal).
pub fn t() -> Theme {
    CUR.with(|c| match c.get() {
        Some(t) => t,
        None => {
            let t = Theme::from_terminal(crate::term::bg());
            c.set(Some(t));
            t
        }
    })
}

/// Recalcula y aplica el tema después de cambiar el de la terminal.
pub fn refresh(ctx: &Context) {
    CUR.with(|c| c.set(None));
    t().apply(ctx);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub term: Color32,
    pub chrome: Color32,
    pub panel: Color32,
    pub overlay: Color32,
    pub field: Color32,
    pub text: Color32,
    pub text_2: Color32,
    pub text_3: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub hover: Color32,
    pub hover_btn: Color32,
    pub selected: Color32,
    pub focus: Color32,
    pub scrim: Color32,
}

fn scale(c: Color32, k: f32) -> Color32 {
    let f = |v: u8| (v as f32 * k).round() as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

fn lighten(c: Color32, k: f32) -> Color32 {
    let f = |v: u8| (v as f32 + (255.0 - v as f32) * k).round() as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

/// Blanco con transparencia, mezclado en espacio sRGB como en los mockups.
fn white(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}

impl Theme {
    pub fn from_terminal(term: Color32) -> Self {
        Self {
            term,
            chrome: scale(term, 0.60),
            panel: scale(term, 0.80),
            overlay: lighten(term, 0.05),
            field: scale(term, 0.50),
            text: white(235),
            text_2: white(184),
            text_3: white(148),
            line: white(20),
            line_strong: white(36),
            hover: white(13),
            hover_btn: white(18),
            selected: white(26),
            focus: white(179),
            scrim: Color32::from_black_alpha(115),
        }
    }

    pub fn apply(&self, ctx: &Context) {
        ctx.all_styles_mut(|s| {
            s.animation_time = 0.08;
            s.spacing.item_spacing = vec2(6.0, 0.0);
            s.spacing.button_padding = vec2(10.0, 5.0);
            s.spacing.interact_size.y = H_BUTTON;
            s.spacing.icon_width = ICON;
            s.spacing.menu_margin = Margin::same(6);

            let v = &mut s.visuals;
            v.dark_mode = true;
            v.panel_fill = self.chrome;
            v.window_fill = self.overlay;
            v.window_stroke = Stroke::new(1.0_f32, self.line_strong);
            v.window_corner_radius = CornerRadius::same(R_POPUP);
            v.menu_corner_radius = CornerRadius::same(R_POPUP);
            v.window_shadow = Shadow {
                offset: [0, 16],
                blur: 40,
                spread: 0,
                color: self.scrim,
            };
            v.popup_shadow = v.window_shadow;
            v.extreme_bg_color = self.field;
            v.selection.bg_fill = self.selected;
            v.selection.stroke = Stroke::new(1.0_f32, self.text);
            v.text_cursor.stroke = Stroke::new(1.5_f32, self.text);
            s.interaction.resize_grab_radius_side = 6.0;
            use egui::{FontFamily::*, FontId, TextStyle};
            for (k, size, fam) in [
                (TextStyle::Small, TEXT_META, Proportional),
                (TextStyle::Body, TEXT_BODY, Proportional),
                (TextStyle::Button, TEXT_BODY, Proportional),
                (TextStyle::Heading, TEXT_MODAL, Proportional),
                (TextStyle::Monospace, TEXT_CODE, Monospace),
            ] {
                s.text_styles.insert(k, FontId::new(size, fam));
            }

            let r = CornerRadius::same(R_ROW);
            let w = &mut v.widgets;
            w.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.line);
            w.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_2);
            for (state, fill, text) in [
                (&mut w.inactive, Color32::TRANSPARENT, self.text_2),
                (&mut w.hovered, self.hover_btn, self.text),
                (&mut w.active, self.selected, self.text),
                (&mut w.open, self.selected, self.text),
            ] {
                state.bg_fill = fill;
                state.weak_bg_fill = fill;
                state.bg_stroke = Stroke::NONE;
                state.fg_stroke = Stroke::new(1.5_f32, text);
                state.corner_radius = r;
                state.expansion = 0.0;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mocha() {
        let t = Theme::from_terminal(Color32::from_rgb(0x1E, 0x1E, 0x2E));
        assert_eq!(t.chrome, Color32::from_rgb(0x12, 0x12, 0x1C));
        assert_eq!(t.panel, Color32::from_rgb(0x18, 0x18, 0x25));
        assert_eq!(t.overlay, Color32::from_rgb(0x29, 0x29, 0x38));
        assert_eq!(t.field, Color32::from_rgb(0x0F, 0x0F, 0x17));
        t.apply(&Context::default());
    }
}
