//! Drives real egui frames with pointer, wheel and key events and checks what the numeral and
//! the stepper do.

use egui::epaint::{ClippedShape, Shape};
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use zerosize_ui::{Numeral, Skin, Stepper, Type, tracked_width};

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

fn wheel(dy: f32) -> Event {
    Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, dy),
        modifiers: Modifiers::NONE,
    }
}

fn enter() -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// One press and release at `p`, then a long gap so the next click is never a double-click.
fn click(s: &mut Screen, p: Pos2, modifiers: Modifiers, mut draw: impl FnMut(&mut egui::Ui)) {
    s.frame(
        vec![Event::PointerMoved(p), press(p, true, modifiers)],
        modifiers,
        &mut draw,
    );
    s.frame(vec![press(p, false, modifiers)], modifiers, &mut draw);
    s.time += 1.0;
}

/// Two quick clicks at `p`: a double-click.
fn double_click(s: &mut Screen, p: Pos2, mut draw: impl FnMut(&mut egui::Ui)) {
    s.frame(
        vec![Event::PointerMoved(p), press(p, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    s.frame(
        vec![press(p, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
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
    s.idle(&mut draw);
    s.time += 1.0;
}

/// The numeral 0..=127 with a default of 64 and a stored 62; returns its rect.
fn numeral(ui: &mut egui::Ui, v: &mut i32, out: &mut Rect) {
    *out = ui.add(Numeral::new(v, 0..=127).default(64).stored(62)).rect;
}

/// A stepper 0..=10 with the given step and wrap; returns its rect.
fn stepper(ui: &mut egui::Ui, v: &mut i32, out: &mut Rect, step: i32, wrap: bool) {
    *out = ui
        .add(Stepper::new(v, 0..=10).step(step).wrap(wrap).default(7))
        .rect;
}

#[test]
fn numeral_drag_up_raises_the_value() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (50, Rect::NOTHING);
    s.idle(|ui| numeral(ui, &mut v, &mut rect));
    let c = rect.center();
    s.frame(
        vec![Event::PointerMoved(c), press(c, true, Modifiers::NONE)],
        Modifiers::NONE,
        |ui| numeral(ui, &mut v, &mut rect),
    );
    for i in 1..=5 {
        s.frame(
            vec![Event::PointerMoved(c - vec2(0.0, 22.0 * i as f32))],
            Modifiers::NONE,
            |ui| numeral(ui, &mut v, &mut rect),
        );
    }
    s.frame(
        vec![press(c - vec2(0.0, 110.0), false, Modifiers::NONE)],
        Modifiers::NONE,
        |ui| numeral(ui, &mut v, &mut rect),
    );
    // 110 px of a 220 px range drag is about half of 127, on top of 50.
    assert!((112..=115).contains(&v), "drag gave {v}");
}

#[test]
fn numeral_alt_click_resets_and_wheel_steps_by_one() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (10, Rect::NOTHING);
    s.idle(|ui| numeral(ui, &mut v, &mut rect));
    let c = rect.center();
    s.frame(vec![Event::PointerMoved(c)], Modifiers::NONE, |ui| {
        numeral(ui, &mut v, &mut rect);
    });
    s.frame(vec![press(c, true, Modifiers::ALT)], Modifiers::ALT, |ui| {
        numeral(ui, &mut v, &mut rect);
    });
    s.frame(
        vec![press(c, false, Modifiers::ALT)],
        Modifiers::ALT,
        |ui| {
            numeral(ui, &mut v, &mut rect);
        },
    );
    assert_eq!(v, 64, "Alt-click resets to the default");

    s.frame(vec![wheel(40.0)], Modifiers::NONE, |ui| {
        numeral(ui, &mut v, &mut rect);
    });
    for _ in 0..10 {
        s.idle(|ui| numeral(ui, &mut v, &mut rect));
    }
    assert_eq!(v, 65, "a wheel notch up is one step");
    s.frame(vec![wheel(-40.0)], Modifiers::NONE, |ui| {
        numeral(ui, &mut v, &mut rect);
    });
    for _ in 0..10 {
        s.idle(|ui| numeral(ui, &mut v, &mut rect));
    }
    assert_eq!(v, 64, "a wheel notch down is one step");
}

#[test]
fn numeral_double_click_types_a_value() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (10, Rect::NOTHING);
    s.idle(|ui| numeral(ui, &mut v, &mut rect));
    double_click(&mut s, rect.center(), |ui| numeral(ui, &mut v, &mut rect));
    s.idle(|ui| numeral(ui, &mut v, &mut rect));
    s.frame(vec![Event::Text("42".into())], Modifiers::NONE, |ui| {
        numeral(ui, &mut v, &mut rect);
    });
    s.frame(vec![enter()], Modifiers::NONE, |ui| {
        numeral(ui, &mut v, &mut rect);
    });
    s.idle(|ui| numeral(ui, &mut v, &mut rect));
    assert_eq!(v, 42, "typed 42 and Enter sets it");
}

// With no caption, the left chevron cell is the item's first 18 px and the right one its last.
fn dec_at(rect: Rect) -> Pos2 {
    Pos2::new(rect.left() + 9.0, rect.center().y)
}

fn inc_at(rect: Rect) -> Pos2 {
    Pos2::new(rect.right() - 9.0, rect.center().y)
}

#[test]
fn stepper_chevrons_step_by_the_step_size() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (3, Rect::NOTHING);
    s.idle(|ui| stepper(ui, &mut v, &mut rect, 2, false));
    click(&mut s, inc_at(rect), Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 2, false);
    });
    assert_eq!(v, 5, "inc steps up by 2");
    click(&mut s, dec_at(rect), Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 2, false);
    });
    click(&mut s, dec_at(rect), Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 2, false);
    });
    assert_eq!(v, 1, "dec steps down by 2");
}

#[test]
fn stepper_clamps_at_the_ends() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (10, Rect::NOTHING);
    s.idle(|ui| stepper(ui, &mut v, &mut rect, 1, false));
    click(&mut s, inc_at(rect), Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 1, false);
    });
    assert_eq!(v, 10, "clamped at the top");
    v = 0;
    click(&mut s, dec_at(rect), Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 1, false);
    });
    assert_eq!(v, 0, "clamped at the bottom");
}

#[test]
fn stepper_wraps_when_asked() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (0, Rect::NOTHING);
    s.idle(|ui| stepper(ui, &mut v, &mut rect, 1, true));
    click(&mut s, dec_at(rect), Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 1, true);
    });
    assert_eq!(v, 10, "dec past the bottom wraps to the top");
    click(&mut s, inc_at(rect), Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 1, true);
    });
    assert_eq!(v, 0, "inc past the top wraps to the bottom");
}

#[test]
fn stepper_alt_click_on_the_value_resets() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (2, Rect::NOTHING);
    s.idle(|ui| stepper(ui, &mut v, &mut rect, 1, false));
    click(&mut s, rect.center(), Modifiers::ALT, |ui| {
        stepper(ui, &mut v, &mut rect, 1, false);
    });
    assert_eq!(v, 7, "Alt-click resets to the default");
}

#[test]
fn stepper_double_click_types_a_value() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (2, Rect::NOTHING);
    s.idle(|ui| stepper(ui, &mut v, &mut rect, 1, false));
    double_click(&mut s, rect.center(), |ui| {
        stepper(ui, &mut v, &mut rect, 1, false);
    });
    s.idle(|ui| stepper(ui, &mut v, &mut rect, 1, false));
    s.frame(vec![Event::Text("9".into())], Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 1, false);
    });
    s.frame(vec![enter()], Modifiers::NONE, |ui| {
        stepper(ui, &mut v, &mut rect, 1, false);
    });
    s.idle(|ui| stepper(ui, &mut v, &mut rect, 1, false));
    assert_eq!(v, 9, "typed 9 and Enter sets it");
}

#[test]
fn stepper_wheel_steps_anywhere_over_the_item() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (4, Rect::NOTHING);
    s.idle(|ui| stepper(ui, &mut v, &mut rect, 2, false));
    // Over the value, not on a chevron.
    let c = rect.center();
    s.frame(
        vec![Event::PointerMoved(c), wheel(40.0)],
        Modifiers::NONE,
        |ui| {
            stepper(ui, &mut v, &mut rect, 2, false);
        },
    );
    for _ in 0..10 {
        s.idle(|ui| stepper(ui, &mut v, &mut rect, 2, false));
    }
    assert_eq!(v, 6, "one notch is one step of 2");
}

#[test]
fn a_style_sets_the_text_style() {
    let mut s = Screen::new();
    let mut v = 60;
    let fmt = |_: i32| "C4".to_owned();
    let (mut styled, mut default, mut expected_styled, mut expected_default) =
        (Rect::NOTHING, Rect::NOTHING, 0.0, 0.0);
    s.idle(|ui| {
        styled = ui
            .add(
                Numeral::new(&mut v, 0..=127)
                    .format(&fmt)
                    .style(Type::VALUE_SM),
            )
            .rect;
        default = ui.add(Numeral::new(&mut v, 0..=127).format(&fmt)).rect;
        expected_styled = tracked_width(ui.painter(), Type::VALUE_SM, "C4");
        expected_default =
            tracked_width(ui.painter(), Type::PATCH_NUMBER.sized(Numeral::SIZE), "C4");
    });
    assert!(
        (styled.width() - expected_styled).abs() <= 0.5,
        "styled numeral is {} wide, want {expected_styled}",
        styled.width()
    );
    assert!(
        (default.width() - expected_default).abs() <= 0.5,
        "default numeral is {} wide, want {expected_default}",
        default.width()
    );
}

/// A note name for `v`: `C4` is 60.
fn note(v: i32) -> String {
    const N: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", N[v.rem_euclid(12) as usize], v / 12 - 1)
}

fn type_into_note_numeral(parse: Option<zerosize_ui::entry::Reader<'_>>) -> i32 {
    let mut s = Screen::new();
    let (mut v, mut rect) = (10, Rect::NOTHING);
    let fmt = note;
    let draw = |ui: &mut egui::Ui, v: &mut i32, rect: &mut Rect| {
        let mut n = Numeral::new(v, 0..=127).format(&fmt);
        if let Some(p) = parse {
            n = n.parse(p);
        }
        *rect = ui.add(n).rect;
    };
    s.idle(|ui| draw(ui, &mut v, &mut rect));
    let c = rect.center();
    double_click(&mut s, c, |ui| draw(ui, &mut v, &mut rect));
    s.idle(|ui| draw(ui, &mut v, &mut rect));
    s.frame(vec![Event::Text("60".into())], Modifiers::NONE, |ui| {
        draw(ui, &mut v, &mut rect);
    });
    s.frame(vec![enter()], Modifiers::NONE, |ui| {
        draw(ui, &mut v, &mut rect);
    });
    s.idle(|ui| draw(ui, &mut v, &mut rect));
    v
}

#[test]
fn a_numeral_reads_typed_text_with_its_parse() {
    let parse = |t: &str| t.trim().parse::<i32>().ok();
    assert_eq!(type_into_note_numeral(Some(&parse)), 60, "parse reads 60");
    assert_eq!(
        Some(type_into_note_numeral(None)),
        zerosize_ui::entry::read("60", 0, 127, &note),
        "without parse the formatted values read the text, as before"
    );
}

/// A stepper over the mode names 0..=7 (`UP` is 0, `UP&DOWN` 2, `NOTE-ORDER` 4).
fn mode_stepper(ui: &mut egui::Ui, v: &mut i32, out: &mut Rect) {
    const NAMES: [&str; 8] = [
        "UP",
        "DOWN",
        "UP&DOWN",
        "RANDOM",
        "NOTE-ORDER",
        "RHYTHM",
        "PHRASE",
        "AUTO",
    ];
    let fmt = |v: i32| NAMES[v as usize].to_owned();
    *out = ui.add(Stepper::new(v, 0..=7).format(&fmt).default(0)).rect;
}

#[test]
fn stepper_width_does_not_change_with_the_value() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (0, Rect::NOTHING);
    s.idle(|ui| mode_stepper(ui, &mut v, &mut rect));
    let width_at_up = rect.width();
    for value in [2, 4] {
        v = value;
        s.idle(|ui| mode_stepper(ui, &mut v, &mut rect));
        assert!(
            (rect.width() - width_at_up).abs() < f32::EPSILON,
            "value {value} is {} wide, value 0 is {width_at_up}",
            rect.width()
        );
    }
}

#[test]
fn stepper_value_is_centred_between_the_chevrons() {
    let mut s = Screen::new();
    let (mut v, mut rect) = (0, Rect::NOTHING);
    let shapes = s.frame(vec![], Modifiers::NONE, |ui| {
        mode_stepper(ui, &mut v, &mut rect);
    });
    // The value's glyphs are the text drawn inside the widget, in order.
    let mut glyphs = Vec::new();
    for shape in &shapes {
        collect_text(&shape.shape, &mut glyphs);
    }
    let inside: Vec<_> = glyphs
        .into_iter()
        .filter(|(_, r)| rect.contains_rect(*r))
        .collect();
    let drawn: String = inside.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(drawn, "UP", "the value's text is drawn");
    let text = inside
        .iter()
        .fold(Rect::NOTHING, |acc, (_, r)| acc.union(*r));
    assert!(
        (text.center().x - rect.center().x).abs() <= 1.0,
        "text centre x {} is not the cell centre {}",
        text.center().x,
        rect.center().x
    );
}

/// Every text drawn in `shape`, with its rect, looking into nested shape lists.
fn collect_text(shape: &Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Text(t) => out.push((
            t.galley.text().to_owned(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        Shape::Vec(v) => v.iter().for_each(|s| collect_text(s, out)),
        _ => {}
    }
}
