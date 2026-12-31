//! Drives real egui frames over a `StepGrid` and a `NumberField` with pointer and key events.

use egui::epaint::{ClippedShape, RectShape, Shape};
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use zerosize_ui::{Cell, GridEvent, NumberField, PopupList, Skin, StepGrid};

struct Screen {
    ctx: Context,
    time: f64,
}

impl Screen {
    fn new() -> Self {
        let ctx = Context::default();
        zerosize_ui::install(&ctx, Skin::STUDIO);
        Self { ctx, time: 0.0 }
    }

    fn frame(
        &mut self,
        mut events: Vec<Event>,
        modifiers: Modifiers,
        mut draw: impl FnMut(&mut egui::Ui),
    ) -> Vec<ClippedShape> {
        events.insert(0, Event::ModifiersChanged(modifiers));
        let raw = RawInput {
            time: Some(self.time),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640.0, 480.0))),
            ..RawInput::default()
        };
        self.time += 0.05;
        let mut out = self.ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| draw(ui));
        });
        out.textures_delta.clear();
        out.shapes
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

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// Cell (row, col) of the 4 × 8 test grid at (0,0)–(320,160) is 40 × 40; its centre:
fn centre(r: usize, c: usize) -> Pos2 {
    Pos2::new(40.0 * c as f32 + 20.0, 40.0 * r as f32 + 20.0)
}

fn area() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(320.0, 160.0))
}

/// One frame of the test grid: its events are appended to `out`, its hovered cell stored in
/// `hovered`.
fn grid(ui: &mut egui::Ui, out: &mut Vec<GridEvent>, hovered: &mut Option<(usize, usize)>) {
    let cell = |r: usize, c: usize| {
        if (r, c) == (0, 0) {
            Cell::Fill(0.5)
        } else {
            Cell::Empty
        }
    };
    let text = |r: usize, c: usize| {
        if (r, c) == (1, 1) {
            "128".to_owned()
        } else {
            String::new()
        }
    };
    let parse = |_: usize, t: &str| t.parse().ok();
    let res = StepGrid::new(4, 8, &cell)
        .text(&text)
        .parse(&parse)
        .show_at(ui, area());
    out.extend(res.events);
    *hovered = res.hovered;
}

/// Every filled rect in `shapes`, looking into nested shape lists.
fn filled_rects(shapes: &[ClippedShape]) -> Vec<RectShape> {
    fn walk(shape: &Shape, out: &mut Vec<RectShape>) {
        match shape {
            Shape::Rect(r) => out.push(r.clone()),
            Shape::Vec(list) => list.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// One frame of an empty test grid with its column `marker` set; the frame's shapes.
fn marked_frame(s: &mut Screen, marker: Option<usize>) -> Vec<ClippedShape> {
    let cell = |_: usize, _: usize| Cell::Empty;
    s.frame(vec![], Modifiers::NONE, |ui| {
        let _ = StepGrid::new(4, 8, &cell)
            .marker(marker)
            .show_at(ui, area());
    })
}

/// Runs `events` through one grid frame, with the modifiers they carry.
fn run(
    s: &mut Screen,
    events: Vec<Event>,
    modifiers: Modifiers,
    out: &mut Vec<GridEvent>,
    hovered: &mut Option<(usize, usize)>,
) {
    s.frame(events, modifiers, |ui| grid(ui, out, hovered));
}

#[test]
fn press_reports_the_cell() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let p = centre(1, 2);
    run(
        &mut s,
        vec![Event::PointerMoved(p)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![press(p, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![press(p, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    assert_eq!(out, vec![GridEvent::Press { row: 1, col: 2 }]);
}

#[test]
fn paint_fills_every_cell_a_fast_drag_crosses() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let a = centre(0, 0);
    run(
        &mut s,
        vec![Event::PointerMoved(a)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![press(a, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    // One move, four cells away.
    let b = centre(0, 4);
    run(
        &mut s,
        vec![Event::PointerMoved(b)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![press(b, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    assert_eq!(
        out,
        vec![
            GridEvent::Press { row: 0, col: 0 },
            GridEvent::Paint { row: 0, col: 1 },
            GridEvent::Paint { row: 0, col: 2 },
            GridEvent::Paint { row: 0, col: 3 },
            GridEvent::Paint { row: 0, col: 4 },
        ]
    );
}

#[test]
fn paint_reports_each_cell_once() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let a = centre(0, 0);
    run(
        &mut s,
        vec![Event::PointerMoved(a)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![press(a, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    for target in [centre(0, 2), centre(0, 1), centre(0, 2)] {
        run(
            &mut s,
            vec![Event::PointerMoved(target)],
            Modifiers::NONE,
            &mut out,
            &mut hov,
        );
    }
    run(
        &mut s,
        vec![press(centre(0, 2), false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    let first = out
        .iter()
        .position(|e| *e == GridEvent::Paint { row: 0, col: 2 })
        .expect("the drag reached cell (0,2)");
    assert!(
        out[first + 1..]
            .iter()
            .all(|e| !matches!(e, GridEvent::Paint { .. })),
        "repeats after the first paint: {out:?}"
    );
}

#[test]
fn stroke_reports_the_last_segment_on_the_release_frame() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let a = centre(0, 0);
    run(
        &mut s,
        vec![Event::PointerMoved(a)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![press(a, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    // The move and the release arrive in one frame.
    let b = centre(0, 3);
    run(
        &mut s,
        vec![Event::PointerMoved(b), press(b, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    assert_eq!(
        out,
        vec![
            GridEvent::Press { row: 0, col: 0 },
            GridEvent::Paint { row: 0, col: 1 },
            GridEvent::Paint { row: 0, col: 2 },
            GridEvent::Paint { row: 0, col: 3 },
        ]
    );
}

#[test]
fn press_reports_where_it_went_down_not_where_the_move_ended() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    run(
        &mut s,
        vec![Event::PointerMoved(centre(2, 1))],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(&mut s, vec![], Modifiers::NONE, &mut out, &mut hov);
    // Press at (2,1), then the pointer moves on to (2,2), all in one frame: the press is where
    // it went down, and the move from there is the stroke's first segment.
    run(
        &mut s,
        vec![
            press(centre(2, 1), true, Modifiers::NONE),
            Event::PointerMoved(centre(2, 2)),
        ],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![Event::PointerMoved(centre(2, 4))],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![press(centre(2, 4), false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    assert_eq!(
        out,
        vec![
            GridEvent::Press { row: 2, col: 1 },
            GridEvent::Paint { row: 2, col: 2 },
            GridEvent::Paint { row: 2, col: 3 },
            GridEvent::Paint { row: 2, col: 4 },
        ]
    );
}

#[test]
fn a_press_and_release_in_one_frame_still_presses() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let p = centre(1, 2);
    // A trackpad tap can arrive as press and release in one frame.
    run(
        &mut s,
        vec![Event::PointerMoved(p)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![
            Event::PointerMoved(p),
            press(p, true, Modifiers::NONE),
            press(p, false, Modifiers::NONE),
        ],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    assert_eq!(out, vec![GridEvent::Press { row: 1, col: 2 }]);
    // No stroke is left behind: a later move paints nothing.
    out.clear();
    run(
        &mut s,
        vec![Event::PointerMoved(centre(1, 5))],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    assert_eq!(out, vec![], "a stroke survived the tap");
}

#[test]
fn an_alt_tap_in_one_frame_resets() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let p = centre(1, 2);
    let alt = Modifiers::ALT;
    run(
        &mut s,
        vec![Event::PointerMoved(p)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![
            Event::PointerMoved(p),
            press(p, true, alt),
            press(p, false, alt),
        ],
        alt,
        &mut out,
        &mut hov,
    );
    assert_eq!(out, vec![GridEvent::Reset { row: 1, col: 2 }]);
}

/// One frame of the test grid with a popup (an `Area` in the foreground) covering cell (1,2).
fn over_popup(
    s: &mut Screen,
    events: Vec<Event>,
    modifiers: Modifiers,
    out: &mut Vec<GridEvent>,
    hovered: &mut Option<(usize, usize)>,
) {
    s.frame(events, modifiers, |ui| {
        grid(ui, out, hovered);
        egui::Area::new(egui::Id::unique("zs-test-popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(80.0, 50.0))
            .show(ui.ctx(), |ui| {
                let _ = ui.add(egui::Button::new("OK").min_size(vec2(40.0, 20.0)));
            });
    });
}

#[test]
fn a_press_on_a_popup_over_the_grid_is_not_a_press() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let p = centre(1, 2);
    // egui hit-tests against the last frame's areas, so the popup is laid out first and
    // the pointer arrives a frame later.
    for _ in 0..2 {
        over_popup(&mut s, vec![], Modifiers::NONE, &mut out, &mut hov);
    }
    over_popup(
        &mut s,
        vec![Event::PointerMoved(p)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    over_popup(&mut s, vec![], Modifiers::NONE, &mut out, &mut hov);
    // A normal press and release over the popup.
    over_popup(
        &mut s,
        vec![press(p, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    over_popup(
        &mut s,
        vec![press(p, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    // A one-frame tap over the popup.
    over_popup(
        &mut s,
        vec![
            press(p, true, Modifiers::NONE),
            press(p, false, Modifiers::NONE),
        ],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    // An Alt tap over the popup.
    over_popup(
        &mut s,
        vec![
            press(p, true, Modifiers::ALT),
            press(p, false, Modifiers::ALT),
        ],
        Modifiers::ALT,
        &mut out,
        &mut hov,
    );
    assert_eq!(out, vec![], "presses on the popup reached the grid");
}

#[test]
fn a_click_in_the_open_field_does_not_press() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let p = centre(1, 1);
    run(
        &mut s,
        vec![Event::PointerMoved(p)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    for _ in 0..2 {
        run(
            &mut s,
            vec![press(p, true, Modifiers::NONE)],
            Modifiers::NONE,
            &mut out,
            &mut hov,
        );
        run(
            &mut s,
            vec![press(p, false, Modifiers::NONE)],
            Modifiers::NONE,
            &mut out,
            &mut hov,
        );
    }
    run(&mut s, vec![], Modifiers::NONE, &mut out, &mut hov);
    assert_eq!(
        zerosize_ui::entry::open_text(&s.ctx).as_deref(),
        Some("128")
    );
    // Wait out the double-click window, so the next click is a plain one.
    for _ in 0..8 {
        run(&mut s, vec![], Modifiers::NONE, &mut out, &mut hov);
    }
    let before = out.len();
    run(
        &mut s,
        vec![press(p, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![press(p, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    assert_eq!(
        &out[before..],
        &[] as &[GridEvent],
        "a click in the field pressed the grid"
    );
    assert!(
        zerosize_ui::entry::open_text(&s.ctx).is_some(),
        "the field stayed open"
    );
}

#[test]
fn alt_click_resets_and_does_not_press() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let p = centre(2, 3);
    let alt = Modifiers::ALT;
    run(
        &mut s,
        vec![Event::PointerMoved(p)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(&mut s, vec![press(p, true, alt)], alt, &mut out, &mut hov);
    run(&mut s, vec![press(p, false, alt)], alt, &mut out, &mut hov);
    assert_eq!(out, vec![GridEvent::Reset { row: 2, col: 3 }]);
}

#[test]
fn wheel_steps_once_per_notch() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let p = centre(3, 7);
    run(
        &mut s,
        vec![Event::PointerMoved(p)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    for y in [1.0, -1.0] {
        run(
            &mut s,
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                delta: vec2(0.0, y),
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
            &mut out,
            &mut hov,
        );
    }
    assert_eq!(
        out,
        vec![
            GridEvent::Scroll {
                row: 3,
                col: 7,
                delta: 1
            },
            GridEvent::Scroll {
                row: 3,
                col: 7,
                delta: -1
            },
        ]
    );
}

#[test]
fn double_click_opens_the_field_and_types() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    let p = centre(1, 1);
    run(
        &mut s,
        vec![Event::PointerMoved(p)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    // Two presses, 0.1 s apart.
    for _ in 0..2 {
        run(
            &mut s,
            vec![press(p, true, Modifiers::NONE)],
            Modifiers::NONE,
            &mut out,
            &mut hov,
        );
        run(
            &mut s,
            vec![press(p, false, Modifiers::NONE)],
            Modifiers::NONE,
            &mut out,
            &mut hov,
        );
    }
    assert_eq!(
        out.iter()
            .filter(|e| **e == GridEvent::Press { row: 1, col: 1 })
            .count(),
        2,
        "both presses of the double-click: {out:?}"
    );
    s.idle(|ui| grid(ui, &mut out, &mut hov));
    assert_eq!(
        zerosize_ui::entry::open_text(&s.ctx).as_deref(),
        Some("128"),
        "the field opens with the cell's text"
    );
    run(
        &mut s,
        vec![Event::Text("64".into())],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(
        &mut s,
        vec![key(Key::Enter)],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    assert!(
        out.contains(&GridEvent::Typed {
            row: 1,
            col: 1,
            value: 64
        }),
        "typed: {out:?}"
    );
}

#[test]
fn hovered_follows_the_pointer() {
    let mut s = Screen::new();
    let (mut out, mut hov) = (vec![], None);
    // Hover is tested against the last frame's layout, so each move is followed by a frame.
    run(
        &mut s,
        vec![Event::PointerMoved(centre(2, 5))],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(&mut s, vec![], Modifiers::NONE, &mut out, &mut hov);
    assert_eq!(hov, Some((2, 5)));
    run(
        &mut s,
        vec![Event::PointerMoved(Pos2::new(400.0, 400.0))],
        Modifiers::NONE,
        &mut out,
        &mut hov,
    );
    run(&mut s, vec![], Modifiers::NONE, &mut out, &mut hov);
    assert_eq!(hov, None);
}

#[test]
fn number_field_reads_typed_text_with_parse() {
    let mut s = Screen::new();
    let mut note = 36;
    let parse = |t: &str| (t == "C4").then_some(60);
    let mut draw = |ui: &mut egui::Ui| {
        ui.add(
            NumberField::new(&mut note, 0..=127, "note")
                .parse(&parse)
                .size(130.0, 30.0),
        );
    };
    s.idle(&mut draw);
    let p = Pos2::new(65.0, 15.0);
    s.frame(vec![Event::PointerMoved(p)], Modifiers::NONE, &mut draw);
    for _ in 0..2 {
        s.frame(
            vec![press(p, true, Modifiers::NONE)],
            Modifiers::NONE,
            &mut draw,
        );
        s.frame(
            vec![press(p, false, Modifiers::NONE)],
            Modifiers::NONE,
            &mut draw,
        );
    }
    s.idle(&mut draw);
    s.frame(vec![Event::Text("C4".into())], Modifiers::NONE, &mut draw);
    s.frame(vec![key(Key::Enter)], Modifiers::NONE, &mut draw);
    s.idle(&mut draw);
    assert_eq!(note, 60);
}

#[test]
fn the_field_opens_with_the_text_after_the_frames_edits() {
    let mut s = Screen::new();
    let text = std::cell::RefCell::new("old".to_owned());
    let frame = |s: &mut Screen, events: Vec<Event>| {
        s.frame(events, Modifiers::NONE, |ui| {
            let cell = |_: usize, _: usize| Cell::Empty;
            let read = |_: usize, _: usize| text.borrow().clone();
            StepGrid::new(4, 8, &cell).text(&read).show_at(ui, area());
        });
    };
    let p = centre(1, 1);
    frame(&mut s, vec![Event::PointerMoved(p)]);
    frame(&mut s, vec![press(p, true, Modifiers::NONE)]);
    frame(&mut s, vec![press(p, false, Modifiers::NONE)]);
    // The second press and release arrive in one frame; the host then applies its edit.
    frame(
        &mut s,
        vec![
            press(p, true, Modifiers::NONE),
            press(p, false, Modifiers::NONE),
        ],
    );
    *text.borrow_mut() = "new".to_owned();
    frame(&mut s, vec![]);
    assert_eq!(
        zerosize_ui::entry::open_text(&s.ctx).as_deref(),
        Some("new"),
        "the field shows the text as the host edited it"
    );
}

/// One frame of the test grid with an open popup list whose panel covers cell (1,2): the list
/// hangs under an anchor just above that cell.
fn over_list(
    s: &mut Screen,
    events: Vec<Event>,
    out: &mut Vec<GridEvent>,
    picked: &mut Option<usize>,
) {
    let mut hov = None;
    s.frame(events, Modifiers::NONE, |ui| {
        grid(ui, out, &mut hov);
        let c = centre(1, 2);
        let anchor = Rect::from_min_size(Pos2::new(c.x - 10.0, c.y - 40.0), vec2(20.0, 10.0));
        let items = ["AAAA", "BBBB", "CCCC"];
        let shown = PopupList::new(egui::Id::unique("zs-test-list"), &items)
            .rows(3)
            .show(ui, anchor);
        if shown.picked.is_some() {
            *picked = shown.picked;
        }
    });
}

#[test]
fn a_press_on_a_popup_list_over_the_grid_picks_and_is_not_a_press() {
    let mut s = Screen::new();
    let (mut out, mut picked) = (vec![], None);
    let p = centre(1, 2);
    for _ in 0..2 {
        over_list(&mut s, vec![], &mut out, &mut picked);
    }
    over_list(&mut s, vec![Event::PointerMoved(p)], &mut out, &mut picked);
    over_list(&mut s, vec![], &mut out, &mut picked);
    over_list(
        &mut s,
        vec![press(p, true, Modifiers::NONE)],
        &mut out,
        &mut picked,
    );
    over_list(
        &mut s,
        vec![press(p, false, Modifiers::NONE)],
        &mut out,
        &mut picked,
    );
    assert!(picked.is_some(), "the press picked an item of the list");
    assert_eq!(out, vec![], "the press on the list reached the grid");
}

#[test]
fn a_marker_tints_its_column() {
    let mut s = Screen::new();
    let shapes = marked_frame(&mut s, Some(2));
    let tint = Skin::STUDIO.accent.gamma_multiply(0.2);
    assert_eq!(tint.a(), 51, "the tint is the accent at 20 % alpha");
    let column: Vec<_> = filled_rects(&shapes)
        .into_iter()
        .filter(|r| r.fill == tint)
        .map(|r| r.rect)
        .collect();
    assert_eq!(
        column,
        vec![Rect::from_min_max(
            Pos2::new(80.0, 0.0),
            Pos2::new(120.0, 160.0)
        )],
        "column 2 is tinted over the grid's full height"
    );
}

#[test]
fn no_marker_tints_nothing() {
    let mut s = Screen::new();
    let shapes = marked_frame(&mut s, None);
    let tint = Skin::STUDIO.accent.gamma_multiply(0.2);
    assert!(filled_rects(&shapes).iter().all(|r| r.fill != tint));
}
