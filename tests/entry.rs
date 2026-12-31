//! Typed value entry: list names, the field kept on screen, and text fitting.

use egui::{Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense, vec2};
use zerosize_ui::entry::{self, LIST_DELAY, LIST_EXPIRY, NameEntry};
use zerosize_ui::text::{self, Type};
use zerosize_ui::{Skin, install};

const SCREEN: f32 = 640.0;

struct Screen {
    ctx: Context,
    time: f64,
}

impl Screen {
    fn new() -> Self {
        let ctx = Context::default();
        install(&ctx, Skin::STUDIO);
        Self { ctx, time: 0.0 }
    }

    fn frame(
        &mut self,
        mut events: Vec<Event>,
        modifiers: Modifiers,
        mut draw: impl FnMut(&mut egui::Ui),
    ) {
        events.insert(0, Event::ModifiersChanged(modifiers));
        let raw = RawInput {
            time: Some(self.time),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SCREEN, 480.0))),
            ..RawInput::default()
        };
        self.time += 0.05;
        self.ctx
            .run_ui(raw, |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| draw(ui));
            })
            .drop_without_applying_deltas();
    }

    fn idle(&mut self, draw: impl FnMut(&mut egui::Ui)) {
        self.frame(vec![], Modifiers::NONE, draw);
    }
}

fn press(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    }
}

fn enter_key() -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// The list name under test, as the editor lays it out.
fn name_rect() -> Rect {
    Rect::from_min_size(Pos2::new(100.0, 100.0), vec2(80.0, 20.0))
}

fn name_centre() -> Pos2 {
    name_rect().center()
}

fn words(v: i32) -> String {
    ["SAW", "SAW/TRI", "TRI", "SINE"][v as usize].to_owned()
}

fn read_word(text: &str) -> Option<i32> {
    zerosize_ui::entry::read(text, 0, 3, &words)
}

/// One frame of the name; records the frame time and what `name_entry` reported.
fn draw_name(ui: &mut egui::Ui, list: bool, log: &mut Vec<(f64, NameEntry)>) {
    let at = name_rect();
    let resp = ui.interact(at, Id::unique("name"), Sense::click());
    let out = entry::name_entry(ui, &resp, at, "SAW", &read_word, list);
    log.push((ui.input(|i| i.time), out));
}

/// A press and release on the name, one frame each.
fn click(s: &mut Screen, modifiers: Modifiers, log: &mut Vec<(f64, NameEntry)>) {
    let p = name_centre();
    s.frame(
        vec![Event::PointerMoved(p), press(p, true, modifiers)],
        modifiers,
        |ui| draw_name(ui, true, log),
    );
    s.frame(vec![press(p, false, modifiers)], modifiers, |ui| {
        draw_name(ui, true, log);
    });
}

#[test]
fn plain_click_opens_the_list_once_after_the_delay() {
    let mut s = Screen::new();
    let mut log = Vec::new();
    s.idle(|ui| draw_name(ui, true, &mut log));
    click(&mut s, Modifiers::NONE, &mut log);
    let clicked_at = log.last().expect("a frame ran").0;
    for _ in 0..30 {
        s.idle(|ui| draw_name(ui, true, &mut log));
    }
    let opened: Vec<f64> = log
        .iter()
        .filter(|(_, n)| n.list_opens)
        .map(|(t, _)| *t)
        .collect();
    assert_eq!(opened.len(), 1, "the list opens once: {opened:?}");
    let late = opened[0] - clicked_at;
    assert!(late >= LIST_DELAY - 1e-9, "opened too early: {late} s");
    assert!(late <= LIST_EXPIRY, "opened too late: {late} s");
    assert!(log.iter().all(|(_, n)| !n.editing), "no field for a click");
}

#[test]
fn double_click_types_instead_of_opening_the_list() {
    let mut s = Screen::new();
    let mut log = Vec::new();
    s.idle(|ui| draw_name(ui, true, &mut log));
    click(&mut s, Modifiers::NONE, &mut log);
    click(&mut s, Modifiers::NONE, &mut log);
    assert!(log.last().is_some_and(|(_, n)| n.editing), "field open");
    for _ in 0..30 {
        s.idle(|ui| draw_name(ui, true, &mut log));
    }
    assert!(
        log.iter().all(|(_, n)| !n.list_opens),
        "a double-click cancels the list"
    );
    s.frame(vec![Event::Text("tri".into())], Modifiers::NONE, |ui| {
        draw_name(ui, true, &mut log);
    });
    s.frame(vec![enter_key()], Modifiers::NONE, |ui| {
        draw_name(ui, true, &mut log);
    });
    let value = log.iter().find_map(|(_, n)| n.value);
    assert_eq!(value, Some(2), "Enter on typed text sets the value");
}

#[test]
fn alt_click_never_schedules_the_list() {
    let mut s = Screen::new();
    let mut log = Vec::new();
    s.idle(|ui| draw_name(ui, true, &mut log));
    click(&mut s, Modifiers::ALT, &mut log);
    for _ in 0..30 {
        s.idle(|ui| draw_name(ui, true, &mut log));
    }
    assert!(
        log.iter().all(|(_, n)| !n.list_opens),
        "Alt-click opens no list"
    );
    assert!(
        log.iter().all(|(_, n)| !n.editing),
        "Alt-click opens no field"
    );
}

#[test]
fn a_name_without_a_list_never_opens_one() {
    let mut s = Screen::new();
    let mut log = Vec::new();
    s.idle(|ui| draw_name(ui, false, &mut log));
    click(&mut s, Modifiers::NONE, &mut log);
    for _ in 0..30 {
        s.idle(|ui| draw_name(ui, false, &mut log));
    }
    assert!(log.iter().all(|(_, n)| !n.list_opens));
}

#[test]
fn a_field_opened_at_the_right_edge_lies_on_screen() {
    let mut s = Screen::new();
    let key = Id::unique("right-edge");
    let edge = Rect::from_min_size(Pos2::new(SCREEN - 6.0, 200.0), vec2(6.0, 20.0));
    entry::open(&s.ctx, key, "64".to_owned());
    s.idle(|ui| {
        let _ = entry::show(ui, key, edge, &|t: &str| t.parse::<i32>().ok());
    });
    let field = entry::field_rect(&s.ctx).expect("the field is drawn");
    assert!(
        Rect::from_min_size(Pos2::ZERO, vec2(SCREEN, 480.0)).contains_rect(field),
        "field cut off: {field:?}"
    );
    assert!((field.width() - 76.0).abs() < 1e-3, "moved, not resized");
}

#[test]
fn open_text_and_close_track_the_open_field() {
    let mut s = Screen::new();
    let key = Id::unique("track");
    assert_eq!(entry::open_text(&s.ctx), None);
    assert_eq!(entry::field_rect(&s.ctx), None);
    entry::open(&s.ctx, key, "-12".to_owned());
    assert_eq!(entry::open_text(&s.ctx).as_deref(), Some("-12"));
    assert!(entry::is_open(&s.ctx, key));
    let at = Rect::from_min_size(Pos2::new(200.0, 200.0), vec2(60.0, 30.0));
    s.idle(|ui| {
        let _ = entry::show(ui, key, at, &|t: &str| t.parse::<i32>().ok());
    });
    assert!(entry::field_rect(&s.ctx).is_some(), "drawn");
    entry::close(&s.ctx);
    assert_eq!(entry::open_text(&s.ctx), None);
    assert_eq!(entry::field_rect(&s.ctx), None);
    assert!(!entry::is_open(&s.ctx, key));
}

#[test]
fn ellipsize_keeps_what_fits_and_marks_the_cut() {
    let mut s = Screen::new();
    let style = Type::CAPTION;
    let long = "A VERY LONG PATCH NAME THAT WILL NOT FIT";
    let mut checked = false;
    s.idle(|ui| {
        let p = ui.painter();
        let short = text::ellipsize(p, style, "SHORT", 1000.0);
        assert_eq!(short, "SHORT", "text that fits is returned unchanged");

        let max = 120.0;
        let cut = text::ellipsize(p, style, long, max);
        assert!(cut.ends_with('…'), "cut text ends in an ellipsis: {cut:?}");
        assert!(text::tracked_width(p, style, &cut) <= max, "fits: {cut:?}");
        assert!(cut.chars().count() < long.chars().count());
        let head = cut.trim_end_matches('…').trim_end();
        assert!(long.starts_with(head), "keeps a prefix: {cut:?}");

        let none = text::ellipsize(p, style, long, 0.0);
        assert!(none.is_empty() || none.ends_with('…'), "no room: {none:?}");
        checked = true;
    });
    assert!(checked);
}

#[test]
fn fit_takes_the_largest_size_that_fits() {
    let mut s = Screen::new();
    let style = Type::TITLE;
    let long = "A LONG PATCH NAME FOR THE HEADER";
    let mut checked = false;
    s.idle(|ui| {
        let p = ui.painter();
        let (same, st) = text::fit(p, style, "HI", 1000.0, 12.0);
        assert_eq!(same, "HI");
        assert_eq!(st, style, "fits at the full size");

        let max = 260.0;
        let (shown, st) = text::fit(p, style, long, max, 12.0);
        assert!(st.size <= style.size && st.size >= 12.0, "size {}", st.size);
        if shown == long {
            assert!(text::tracked_width(p, st, long) <= max);
            if st.size < style.size {
                let bigger = style.sized(st.size + 1.0);
                assert!(
                    text::tracked_width(p, bigger, long) > max,
                    "a larger size would have fit"
                );
            }
        } else {
            assert_eq!(st.size, 12.0, "ellipsized only at the minimum size");
            assert!(shown.ends_with('…'));
            assert!(text::tracked_width(p, st, &shown) <= max);
        }

        let (cut, st) = text::fit(p, style, long, 40.0, 12.0);
        assert_eq!(st.size, 12.0);
        assert!(cut.is_empty() || cut.ends_with('…'));
        assert!(text::tracked_width(p, st, &cut) <= 40.0);
        checked = true;
    });
    assert!(checked);
}
