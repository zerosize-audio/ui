//! Typed value entry: double-click a value, type, Enter sets it, Escape or a click elsewhere
//! cancels. One field is open at a time per `Context`.

use egui::{CornerRadius, Id, Rect, Ui, vec2};

use crate::{Skin, text};

/// Reads typed text back as a value in `lo..=hi`, the inverse of the display `label`.
/// One rule for every format: exact label, then a number (nearest label number wins, so
/// out-of-range input clamps; `+`, `%` and surrounding spaces are ignored), then a unique
/// label prefix.
///
/// # Examples
///
/// ```
/// let label = |v: i32| if v > 0 { format!("+{v}") } else { v.to_string() };
/// assert_eq!(zerosize_ui::entry::read("25", -64, 63, &label), Some(25));
/// assert_eq!(zerosize_ui::entry::read("999", -64, 63, &label), Some(63));
/// assert_eq!(zerosize_ui::entry::read("x", -64, 63, &label), None);
/// ```
#[must_use]
pub fn read(text: &str, lo: i32, hi: i32, label: &dyn Fn(i32) -> String) -> Option<i32> {
    let norm = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_uppercase()
    };
    let typed = norm(text.trim().trim_end_matches('%'));
    if typed.is_empty() {
        return None;
    }
    let labels: Vec<(i32, String)> = (lo..=hi).map(|v| (v, norm(&label(v)))).collect();
    if let Some((v, _)) = labels.iter().find(|(_, l)| *l == typed) {
        return Some(*v);
    }
    if let Ok(x) = typed.replace([' ', '+'], "").parse::<f64>()
        && x.is_finite()
    {
        let tail = |l: &str| {
            let start = l
                .rfind(|c: char| !c.is_ascii_digit() && c != '-')
                .map_or(0, |i| i + 1);
            l[start..].parse::<f64>().ok()
        };
        let key = |l: &str| {
            l.trim_start_matches('+')
                .parse::<f64>()
                .ok()
                .or_else(|| tail(l))
        };
        return labels
            .iter()
            .filter_map(|(v, l)| key(l).map(|k| (*v, (k - x).abs())))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(v, _)| v);
    }
    let mut starts = labels.iter().filter(|(_, l)| l.starts_with(&typed));
    match (starts.next(), starts.next()) {
        (Some((v, _)), None) => Some(*v),
        _ => None,
    }
}

#[derive(Clone)]
struct Entry {
    key: Id,
    text: String,
    bad: bool,
    fresh: bool,
}

fn slot() -> Id {
    Id::new("zerosize-ui::entry")
}

fn stored(ctx: &egui::Context) -> Option<Entry> {
    ctx.data(|d| d.get_temp::<Option<Entry>>(slot())).flatten()
}

/// Whether the shared field is open for `key`.
#[must_use]
pub fn is_open(ctx: &egui::Context, key: Id) -> bool {
    stored(ctx).is_some_and(|e| e.key == key)
}

/// Open the field for `key` with `text` selected.
pub fn open(ctx: &egui::Context, key: Id, text: String) {
    ctx.data_mut(|d| {
        d.insert_temp(
            slot(),
            Some(Entry {
                key,
                text,
                bad: false,
                fresh: true,
            }),
        );
    });
}

/// Draw the field for `key` over `at` if it is open, and return the value Enter read.
pub fn show(ui: &mut Ui, key: Id, at: Rect, read: &dyn Fn(&str) -> Option<i32>) -> Option<i32> {
    let mut e = stored(ui.ctx()).filter(|e| e.key == key)?;
    let skin = Skin::current(ui.ctx());
    let field = Rect::from_center_size(at.center(), vec2(at.width().max(76.0), 30.0));
    let layer = egui::LayerId::new(egui::Order::Foreground, key.with("zs-entry"));
    let mut fui = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(field));
    fui.painter().rect_filled(
        field.expand(2.0),
        CornerRadius::same(crate::metrics::RADIUS_MD),
        skin.ground,
    );
    fui.painter().rect_filled(
        field,
        CornerRadius::same(crate::metrics::RADIUS_MD),
        skin.field(),
    );
    fui.painter().rect_stroke(
        field,
        CornerRadius::same(crate::metrics::RADIUS_MD),
        egui::Stroke::new(1.0_f32, if e.bad { skin.danger } else { skin.ink_3() }),
        egui::StrokeKind::Inside,
    );
    let edit_id = key.with("zs-entry-edit");
    let before = e.text.clone();
    let resp = fui.put(
        field,
        egui::TextEdit::singleline(&mut e.text)
            .id(edit_id)
            .font(text::resolve_in(ui.ctx(), text::mono(15.0)))
            .text_color(if e.bad { skin.danger } else { skin.ink })
            .horizontal_align(egui::Align::Center)
            .vertical_align(egui::Align::Center)
            .min_size(field.size())
            .char_limit(16)
            .frame(false),
    );
    if e.text != before {
        e.bad = false;
    }
    let was_fresh = e.fresh;
    if e.fresh {
        if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), edit_id) {
            let n = e.text.chars().count();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(n),
            )));
            st.store(ui.ctx(), edit_id);
        }
        resp.request_focus();
        e.fresh = false;
    }
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let (mut picked, mut keep) = (None, true);
    if enter {
        picked = read(&e.text);
        if picked.is_some() {
            keep = false;
        } else {
            e.bad = true;
            e.fresh = true;
        }
    } else if escape || (!was_fresh && !resp.has_focus()) {
        keep = false;
    }
    ui.ctx()
        .data_mut(|d| d.insert_temp(slot(), keep.then_some(e)));
    picked
}
