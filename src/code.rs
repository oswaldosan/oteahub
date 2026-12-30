//! Código en pantalla: editor con números de línea y colores, y líneas de un diff.

use crate::kit::{self, W};
use crate::theme::{self, t};
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Margin, Rect, pos2, vec2};
use std::path::Path;

const ROW: f32 = 20.0;
const GUTTER: i8 = 40;
/// Arriba de esto no se colorea: abrir archivos enormes sigue siendo instantáneo.
const MAX_COLOR: usize = 200_000;

const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "break", "case", "catch", "class", "const", "continue", "def", "default", "do", "elif", "else", "enum", "export", "extends", "False", "false", "final", "finally", "fn", "for", "from", "func", "function", "if",
    "impl", "implements", "import", "in", "interface", "let", "match", "mod", "mut", "namespace", "new", "nil", "None", "null", "package", "private", "protected", "pub", "public", "return", "self", "static", "struct", "super", "switch", "this", "throw",
    "trait", "True", "true", "try", "type", "undefined", "use", "var", "while", "with", "yield",
];

/// Trozos (inicio, fin, clase): 0 normal, 1 palabra clave, 2 texto, 3 comentario.
pub fn spans(s: &str, ext: &str) -> Vec<(usize, usize, u8)> {
    let hash = matches!(ext, "py" | "sh" | "bash" | "zsh" | "rb" | "yml" | "yaml" | "toml" | "env" | "conf" | "Dockerfile" | "Makefile");
    let slash = matches!(ext, "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "rs" | "go" | "java" | "kt" | "swift" | "c" | "h" | "cpp" | "cs" | "php" | "css" | "scss" | "dart" | "vue" | "svelte" | "json" | "sql" | "astro");
    if !hash && !slash {
        return vec![(0, s.len(), 0)];
    }
    let b = s.as_bytes();
    let mut marks: Vec<(usize, usize, u8)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1).copied();
        if (hash && c == b'#') || (slash && c == b'/' && next == Some(b'/') && (i == 0 || b[i - 1] != b':')) {
            let e = s[i..].find('\n').map(|n| i + n).unwrap_or(s.len());
            marks.push((i, e, 3));
            i = e;
        } else if slash && c == b'/' && next == Some(b'*') {
            let e = s[i + 2..].find("*/").map(|n| i + n + 4).unwrap_or(s.len());
            marks.push((i, e, 3));
            i = e;
        } else if matches!(c, b'"' | b'\'' | b'`') {
            // Las comillas simples y dobles cierran en la misma línea; si no cierran, no es un texto.
            let mut j = i + 1;
            while j < b.len() && b[j] != c && (c == b'`' || b[j] != b'\n') {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            if b.get(j) == Some(&c) {
                marks.push((i, j + 1, 2));
                i = j + 1;
            } else {
                i += 1;
            }
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            if KEYWORDS.contains(&&s[i..j]) {
                marks.push((i, j, 1));
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let mut out = Vec::with_capacity(marks.len() * 2 + 1);
    let mut last = 0;
    for m in marks {
        if last < m.0 {
            out.push((last, m.0, 0));
        }
        last = m.1;
        out.push(m);
    }
    if last < s.len() {
        out.push((last, s.len(), 0));
    }
    out
}

fn job(s: &str, ext: &str) -> LayoutJob {
    let fg = crate::term::fg();
    let mut job = LayoutJob::default();
    let all = if s.len() > MAX_COLOR || s.is_empty() { vec![(0, s.len(), 0)] } else { spans(s, ext) };
    for (a, z, k) in all {
        let color = match k {
            1 => theme::OTHER,
            2 => Color32::from_rgb(0xA6, 0xD9, 0xB0),
            3 => fg.gamma_multiply(0.65),
            _ => fg,
        };
        job.append(&s[a..z], 0.0, TextFormat { font_id: FontId::monospace(theme::TEXT_CODE), color, line_height: Some(ROW), valign: egui::Align::Center, ..Default::default() });
    }
    job
}

/// Último texto coloreado: solo se recalcula cuando cambia.
#[derive(Clone, Default)]
struct Cached {
    key: u64,
    galley: Option<std::sync::Arc<egui::Galley>>,
}

/// Editor. Devuelve true si el texto cambió.
pub fn editor(ui: &mut egui::Ui, text: &mut String, path: &Path) -> bool {
    let ext = path.extension().or(path.file_name()).map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    let area = ui.max_rect();
    let id = egui::Id::new(("code", path));
    let mut changed = false;
    egui::ScrollArea::both().id_salt(path).auto_shrink([false, false]).show(ui, |ui| {
        let mut layouter = |ui: &egui::Ui, s: &str, _: f32| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (s, crate::term::bg(), ui.ctx().pixels_per_point().to_bits()).hash(&mut h);
            let key = h.finish();
            let c: Cached = ui.data(|d| d.get_temp(id)).unwrap_or_default();
            if let (true, Some(g)) = (c.key == key, c.galley) {
                return g;
            }
            let g = ui.fonts(|f| f.layout_job(job(s, &ext)));
            ui.data_mut(|d| d.insert_temp(id, Cached { key, galley: Some(g.clone()) }));
            g
        };
        let out = egui::TextEdit::multiline(text)
            .code_editor()
            .id(id.with("edit"))
            .frame(false)
            .margin(Margin { left: GUTTER, right: 12, top: 12, bottom: 12 })
            .desired_width(area.width())
            .desired_rows(4)
            .min_size(area.size())
            .layouter(&mut layouter)
            .show(ui);
        changed = out.response.changed();
        let clip = ui.clip_rect();
        let top = out.galley_pos.y;
        let n = out.galley.rows.len();
        let first = ((clip.min.y - top) / ROW).floor().max(0.0) as usize;
        let last = (((clip.max.y - top) / ROW).ceil().max(0.0) as usize).min(n);
        for i in first..last {
            let y = top + i as f32 * ROW;
            ui.painter().text(pos2(out.galley_pos.x - 12.0, y), egui::Align2::RIGHT_TOP, (i + 1).to_string(), FontId::monospace(theme::TEXT_CODE), t().text_3);
        }
        if let Some(c) = out.cursor_range.filter(|_| out.response.has_focus()) {
            let y = top + c.primary.rcursor.row as f32 * ROW - 3.0;
            ui.painter().rect_filled(Rect::from_min_max(pos2(clip.min.x, y), pos2(clip.max.x, y + ROW)), 0.0, t().hover);
        }
    });
    changed
}

/// Un archivo con cambios.
#[derive(Default, Debug)]
pub struct FileDiff {
    /// M, A, D, R o U (sin seguimiento).
    pub code: String,
    pub path: String,
    pub add: usize,
    pub del: usize,
    /// (tipo, número de línea, texto). Tipo: ' ', '+', '-' o '@'.
    pub lines: Vec<(char, usize, String)>,
}

/// Une `git status --porcelain` con `git diff`.
pub fn parse_diff(status: &str, diff: &str) -> Vec<FileDiff> {
    let clean = |p: &str| p.trim_end_matches('\t').trim_matches('"').to_string();
    let mut files: Vec<FileDiff> = status
        .lines()
        .filter(|l| l.len() > 3 && l.is_char_boundary(3))
        .map(|l| {
            let (st, p) = l.split_at(3);
            let code = if st.starts_with("??") { 'U' } else { st.trim().chars().next().unwrap_or('M') };
            FileDiff { code: code.to_string(), path: clean(p.rsplit(" -> ").next().unwrap_or(p)), ..Default::default() }
        })
        .collect();
    let mut cur: Option<usize> = None;
    let (mut old, mut new) = (0, 0);
    let mut hunk = false;
    let mut from = String::new();
    for l in diff.lines() {
        if l.starts_with("diff --git ") {
            hunk = false;
            cur = None;
        } else if !hunk && l.starts_with("--- ") {
            from = clean(&l[4..]).trim_start_matches("a/").to_string();
        } else if !hunk && l.starts_with("+++ ") {
            let to = clean(&l[4..]).trim_start_matches("b/").to_string();
            let path = if to == "/dev/null" { from.clone() } else { to };
            cur = files.iter().position(|f| f.path == path).or_else(|| {
                files.push(FileDiff { code: "M".into(), path, ..Default::default() });
                Some(files.len() - 1)
            });
        } else if let Some(i) = cur {
            let f = &mut files[i];
            if l.starts_with("@@ ") {
                hunk = true;
                let num = |s: Option<&str>| s.and_then(|s| s.get(1..)?.split(',').next()?.parse().ok()).unwrap_or(0);
                let mut it = l.split(' ').skip(1);
                old = num(it.next());
                new = num(it.next());
                f.lines.push(('@', 0, l.to_string()));
                continue;
            }
            if !hunk {
                continue;
            }
            let body = l.get(1..).unwrap_or("").replace('\t', "    ");
            match l.chars().next() {
                Some('+') => {
                    f.add += 1;
                    f.lines.push(('+', new, body));
                    new += 1;
                }
                Some('-') => {
                    f.del += 1;
                    f.lines.push(('-', old, body));
                    old += 1;
                }
                Some('\\') => {}
                _ => {
                    f.lines.push((' ', new, body));
                    old += 1;
                    new += 1;
                }
            }
        }
    }
    files
}

pub fn diff_lines(ui: &mut egui::Ui, f: &FileDiff) {
    let th = t();
    let area = ui.max_rect();
    if f.lines.is_empty() {
        let s = if f.code == "U" { crate::i18n::tr("Archivo nuevo, todavía sin seguimiento", "New file, not tracked yet") } else { crate::i18n::tr("Sin texto que mostrar", "No text to show") };
        ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, s, kit::font(theme::TEXT_BODY, W::R), th.text_3);
        return;
    }
    let font = FontId::monospace(theme::TEXT_CODE);
    let cw = ui.fonts(|x| x.glyph_width(&font, 'M'));
    let digits = f.lines.iter().map(|l| l.1).max().unwrap_or(0).to_string().len().max(2);
    let longest = f.lines.iter().map(|l| l.2.chars().count()).max().unwrap_or(0).min(2000);
    let width = (28.0 + cw * (digits + 3 + longest) as f32).max(area.width());
    let fg = crate::term::fg();
    egui::ScrollArea::both().id_salt(&f.path).auto_shrink([false, false]).show_viewport(ui, |ui, view| {
        let size = vec2(width, 24.0 + ROW * f.lines.len() as f32);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let first = ((view.min.y - 12.0) / ROW).floor().max(0.0) as usize;
        let last = (((view.max.y - 12.0) / ROW).ceil().max(0.0) as usize).min(f.lines.len());
        for (i, (k, n, s)) in f.lines.iter().enumerate().take(last).skip(first) {
            let r = Rect::from_min_size(pos2(rect.min.x, rect.min.y + 12.0 + i as f32 * ROW), vec2(width, ROW));
            let put = |x: f32, s: String, col: Color32| {
                ui.painter().text(pos2(r.min.x + 14.0 + x, r.center().y), egui::Align2::LEFT_CENTER, s, font.clone(), col);
            };
            let (bg, mark) = match k {
                '@' => {
                    put(0.0, s.clone(), theme::WORK);
                    continue;
                }
                '+' => (theme::tint(theme::DONE, 0.16), theme::DONE),
                '-' => (theme::tint(theme::NEEDS, 0.16), theme::DANGER_TEXT),
                _ => (Color32::TRANSPARENT, th.text_3),
            };
            ui.painter().rect_filled(r, 0.0, bg);
            put(0.0, format!("{n:<digits$} {k}"), mark);
            put(cw * (digits + 3) as f32, s.chars().take(2000).collect(), fg);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_cover_all_text() {
        let s = "import x from \"./a\"; // ñandú\nconst u = 'http://x.y'; /* z */ don't";
        let v = spans(s, "ts");
        assert_eq!(v.iter().map(|(a, z, _)| &s[*a..*z]).collect::<String>(), s);
        let pick = |k: u8| v.iter().filter(|x| x.2 == k).map(|(a, z, _)| &s[*a..*z]).collect::<Vec<_>>();
        assert_eq!(pick(1), ["import", "from", "const"]);
        assert_eq!(pick(2), ["\"./a\"", "'http://x.y'"]);
        assert_eq!(pick(3), ["// ñandú", "/* z */"]);
        assert_eq!(spans("# hola", "md"), vec![(0, 6, 0)]);
    }

    #[test]
    fn diff_by_file() {
        let st = " M src/a.ts\n?? nuevo.txt\nR  viejo.rs -> otro.rs\n D x.md\n";
        let d = "diff --git a/src/a.ts b/src/a.ts\nindex 1..2 100644\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -11,2 +11,2 @@ fn\n uno\n--- dos\n+dos b\n\\ No newline at end of file\ndiff --git a/x.md b/x.md\n--- a/x.md\n+++ /dev/null\n@@ -1 +0,0 @@\n-chao\n";
        let f = parse_diff(st, d);
        let got: Vec<_> = f.iter().map(|x| (x.code.as_str(), x.path.as_str(), x.add, x.del)).collect();
        assert_eq!(got, [("M", "src/a.ts", 1, 1), ("U", "nuevo.txt", 0, 0), ("R", "otro.rs", 0, 0), ("D", "x.md", 0, 1)]);
        assert_eq!(f[0].lines[1], (' ', 11, "uno".into()));
        assert_eq!(f[0].lines[2], ('-', 12, "-- dos".into()));
        assert_eq!(f[0].lines[3], ('+', 12, "dos b".into()));
    }
}
