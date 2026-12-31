//! Typed value entry: double-click a value, type, Enter sets it, Escape or a click elsewhere
//! cancels. One field is open at a time per `Context`.

use std::time::Duration;

use egui::{CornerRadius, Id, Rect, Ui, vec2};

use crate::{Skin, text};

/// A plugin's own reader of typed text, for controls that take one (`parse`): the value the
/// text stands for, or `None` when it reads as nothing.
pub type Reader<'a> = &'a dyn Fn(&str) -> Option<i32>;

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
    let screen = ui.ctx().content_rect();
    let clip = ui.clip_rect();
    let field = move_inside(
        field,
        if screen.area() > clip.area() {
            screen
        } else {
            clip
        },
    );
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
    ui.ctx().data_mut(|d| {
        d.insert_temp(slot(), keep.then_some(e));
        d.insert_temp(rect_slot(), keep.then_some(field));
    });
    picked
}

/// The rect of the field drawn this frame, if one is open (after it was kept inside the screen).
#[must_use]
pub fn field_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Option<Rect>>(rect_slot()))
        .flatten()
}

/// The text in the open field, if one is open.
#[must_use]
pub fn open_text(ctx: &egui::Context) -> Option<String> {
    stored(ctx).map(|e| e.text)
}

/// Close the open field without a value.
pub fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp(slot(), None::<Entry>);
        d.insert_temp(rect_slot(), None::<Rect>);
    });
}

/// `resp` was clicked with Alt held: the reset gesture.
#[must_use]
pub fn alt_clicked(ui: &Ui, resp: &egui::Response) -> bool {
    resp.clicked() && ui.input(|i| i.modifiers.alt)
}

/// `resp` was clicked without Alt, and the click is not the second of a double-click.
#[must_use]
pub fn plain_clicked(ui: &Ui, resp: &egui::Response) -> bool {
    resp.clicked() && !resp.double_clicked() && !ui.input(|i| i.modifiers.alt)
}

/// For a control a press sets (a slider, a sequencer step): on the frame of a double-click on
/// `resp`, the value from before its first press, so the double-click can put it back and
/// type. `v` is the control's value this frame, before the press acts on it.
///
/// Call it every frame, before the press changes the value.
pub fn before_press(ui: &Ui, resp: &egui::Response, v: i32) -> Option<i32> {
    let id = resp.id.with("zs-before-press");
    let (pressed, now) = ui.input(|i| (i.pointer.primary_pressed(), i.time));
    if pressed && resp.hovered() {
        let last = ui.ctx().data(|d| d.get_temp::<(i32, f64)>(id));
        // The second press of a double-click keeps the first's value.
        if last.is_none_or(|(_, t)| now - t > DOUBLE_CLICK) {
            ui.ctx().data_mut(|d| d.insert_temp(id, (v, now)));
        }
    }
    if resp.double_clicked() {
        ui.ctx()
            .data(|d| d.get_temp::<(i32, f64)>(id))
            .map(|(v, _)| v)
    } else {
        None
    }
}

/// Longest gap between the presses of a double-click, as egui counts them.
const DOUBLE_CLICK: f64 = 0.3;

/// The egui temp memory slot of the rect the open field was drawn at.
fn rect_slot() -> Id {
    Id::new("zerosize-ui::entry-rect")
}

/// The egui temp memory slot of the list name whose list is pending: its id and when its click came.
fn list_slot() -> Id {
    Id::new("zerosize-ui::entry-list")
}

/// `field` moved, without resizing, the least it takes to lie inside `bounds`.
fn move_inside(field: Rect, bounds: Rect) -> Rect {
    let shift = |lo: f32, hi: f32, bound_lo: f32, bound_hi: f32| {
        if lo < bound_lo {
            bound_lo - lo
        } else if hi > bound_hi {
            bound_hi - hi
        } else {
            0.0
        }
    };
    let dx = shift(field.left(), field.right(), bounds.left(), bounds.right());
    let dy = shift(field.top(), field.bottom(), bounds.top(), bounds.bottom());
    field.translate(vec2(dx, dy))
}

/// Whether the list of the list name `resp` opens on this frame. A list picker covers the whole body,
/// so a list opened on the first click would take the second. A plain click therefore only schedules
/// the list for [`LIST_DELAY`] later, and asks for the frame. A double-click cancels the schedule, and
/// Alt-click never schedules it. A due list does not open while the name's field `key` is open, and a
/// pending open more than [`LIST_EXPIRY`] late is dropped.
fn list_opens(ui: &Ui, resp: &egui::Response, key: Id) -> bool {
    let ctx = ui.ctx();
    let now = ui.input(|i| i.time);
    let pending = ctx
        .data(|d| d.get_temp::<Option<(Id, f64)>>(list_slot()))
        .flatten();
    let mine = pending.filter(|(id, _)| *id == resp.id);
    if resp.double_clicked() {
        if mine.is_some() {
            ctx.data_mut(|d| d.insert_temp(list_slot(), None::<(Id, f64)>));
        }
        return false;
    }
    if plain_clicked(ui, resp) {
        ctx.data_mut(|d| d.insert_temp(list_slot(), Some((resp.id, now))));
        ctx.request_repaint_after(Duration::from_secs_f64(LIST_DELAY));
        return false;
    }
    let Some((_, since)) = mine else {
        return false;
    };
    let waited = now - since;
    if waited < LIST_DELAY {
        ctx.request_repaint_after(Duration::from_secs_f64(LIST_DELAY - waited));
        return false;
    }
    ctx.data_mut(|d| d.insert_temp(list_slot(), None::<(Id, f64)>));
    waited < LIST_EXPIRY && !is_open(ctx, key)
}

/// What [`name_entry`] reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NameEntry {
    /// The value Enter read, if it read one.
    pub value: Option<i32>,
    /// The name's list should open on this frame.
    pub list_opens: bool,
    /// The typed field is open over the name: do not draw the name.
    pub editing: bool,
}

/// A name that takes a typed value, and for a `list` name a list too (a wave name, a matrix
/// source). Double-click opens the field over `at` with `shown`; a plain click on a list name
/// opens its list [`LIST_DELAY`] s later, unless a second click makes it a double-click.
pub fn name_entry(
    ui: &mut Ui,
    resp: &egui::Response,
    at: Rect,
    shown: &str,
    read: &dyn Fn(&str) -> Option<i32>,
    list: bool,
) -> NameEntry {
    let key = resp.id.with("typed");
    let list_opens = list && list_opens(ui, resp, key);
    if resp.double_clicked() && !ui.input(|i| i.modifiers.alt) {
        open(ui.ctx(), key, shown.to_owned());
    }
    let value = show(ui, key, at, read);
    NameEntry {
        value,
        list_opens,
        editing: is_open(ui.ctx(), key),
    }
}

/// How long a plain click on a list name waits for a second click.
pub const LIST_DELAY: f64 = 0.3;
/// How late a pending list may still open; later, it is dropped.
pub const LIST_EXPIRY: f64 = LIST_DELAY + 0.2;
