//! Drives real egui frames with pointer and key events and checks what the widgets do.

use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use zerosize_ui::{Capsule, Knob, Segment, Skin, TabBar};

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
        events: Vec<Event>,
        modifiers: Modifiers,
        mut draw: impl FnMut(&mut egui::Ui),
    ) {
        let raw = RawInput {
            time: Some(self.time),
            modifiers,
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640.0, 480.0))),
            ..RawInput::default()
        };
        self.time += 0.05;
        let _ = self.ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| draw(ui));
        });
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

/// The knob's ring centre: allocated at the panel's top-left, slot line then ring.
const KNOB_CENTRE: Pos2 = Pos2::new(58.0, 25.0 + 56.0);

fn knob(ui: &mut egui::Ui, v: &mut i32) {
    ui.add(
        Knob::new(v, 0..=127)
            .label("CUTOFF")
            .slot("E1")
            .default(64)
            .stored(62),
    );
}

#[test]
fn dragging_up_raises_and_shift_is_finer() {
    let mut s = Screen::new();
    let mut v = 62;
    s.idle(|ui| knob(ui, &mut v));
    let c = KNOB_CENTRE;
    s.frame(
        vec![Event::PointerMoved(c), press(c, true, Modifiers::NONE)],
        Modifiers::NONE,
        |ui| knob(ui, &mut v),
    );
    for i in 1..=5 {
        s.frame(
            vec![Event::PointerMoved(c - vec2(0.0, 22.0 * i as f32))],
            Modifiers::NONE,
            |ui| knob(ui, &mut v),
        );
    }
    s.frame(
        vec![press(c - vec2(0.0, 110.0), false, Modifiers::NONE)],
        Modifiers::NONE,
        |ui| knob(ui, &mut v),
    );
    // 110 px of a 220 px range drag ≈ half of 127.
    assert!((122..=127).contains(&v), "coarse drag gave {v}");

    let mut f = 62;
    s.idle(|ui| knob(ui, &mut f));
    s.frame(
        vec![Event::PointerMoved(c), press(c, true, Modifiers::SHIFT)],
        Modifiers::SHIFT,
        |ui| knob(ui, &mut f),
    );
    for i in 1..=5 {
        s.frame(
            vec![Event::PointerMoved(c - vec2(0.0, 22.0 * i as f32))],
            Modifiers::SHIFT,
            |ui| knob(ui, &mut f),
        );
    }
    s.frame(
        vec![press(c - vec2(0.0, 110.0), false, Modifiers::SHIFT)],
        Modifiers::SHIFT,
        |ui| knob(ui, &mut f),
    );
    assert!((75..=80).contains(&f), "fine drag gave {f}");
}

#[test]
fn alt_click_resets_and_wheel_steps() {
    let mut s = Screen::new();
    let mut v = 10;
    let c = KNOB_CENTRE;
    s.frame(vec![Event::PointerMoved(c)], Modifiers::NONE, |ui| {
        knob(ui, &mut v);
    });
    s.frame(vec![press(c, true, Modifiers::ALT)], Modifiers::ALT, |ui| {
        knob(ui, &mut v);
    });
    s.frame(
        vec![press(c, false, Modifiers::ALT)],
        Modifiers::ALT,
        |ui| knob(ui, &mut v),
    );
    assert_eq!(v, 64);
    s.frame(
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 40.0),
            modifiers: Modifiers::NONE,
        }],
        Modifiers::NONE,
        |ui| knob(ui, &mut v),
    );
    for _ in 0..10 {
        s.idle(|ui| knob(ui, &mut v));
    }
    assert_eq!(v, 65);
}

#[test]
fn double_click_types_a_value() {
    let mut s = Screen::new();
    let mut v = 62;
    let c = KNOB_CENTRE;
    s.frame(vec![Event::PointerMoved(c)], Modifiers::NONE, |ui| {
        knob(ui, &mut v);
    });
    for _ in 0..2 {
        s.frame(
            vec![press(c, true, Modifiers::NONE)],
            Modifiers::NONE,
            |ui| knob(ui, &mut v),
        );
        s.frame(
            vec![press(c, false, Modifiers::NONE)],
            Modifiers::NONE,
            |ui| knob(ui, &mut v),
        );
    }
    s.idle(|ui| knob(ui, &mut v));
    s.frame(vec![Event::Text("200".into())], Modifiers::NONE, |ui| {
        knob(ui, &mut v);
    });
    let enter = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    s.frame(vec![enter], Modifiers::NONE, |ui| knob(ui, &mut v));
    s.idle(|ui| knob(ui, &mut v));
    assert_eq!(v, 127, "typed 200 clamps to the range end");
}

#[test]
fn clicks_select_segments_tabs_and_toggle_capsules() {
    let mut s = Screen::new();
    let (mut seg, mut tab, mut on) = (0usize, 0usize, false);
    let mut draw = |ui: &mut egui::Ui| {
        ui.add(Capsule::new(&mut on, "FX RACK"));
        ui.add(Segment::new(&mut seg, &["A", "B", "C"]));
        ui.add(TabBar::new(&mut tab, &["HOME", "OSC"]));
    };
    let click = |s: &mut Screen, p: Pos2, draw: &mut dyn FnMut(&mut egui::Ui)| {
        s.frame(
            vec![Event::PointerMoved(p), press(p, true, Modifiers::NONE)],
            Modifiers::NONE,
            &mut *draw,
        );
        s.frame(
            vec![press(p, false, Modifiers::NONE)],
            Modifiers::NONE,
            &mut *draw,
        );
        s.time += 1.0;
    };
    s.idle(&mut draw);
    click(&mut s, Pos2::new(30.0, 18.0), &mut draw);
    // Capsule 36 + spacing; segment row 29 high; "C" is the third option.
    let mono = |c: char| {
        s.ctx
            .fonts(|f| f.glyph_width(&zerosize_ui::text::mono(13.0), c))
    };
    let x_c = mono('A') + 24.0 + mono('B') + 24.0 + mono('C') / 2.0;
    click(&mut s, Pos2::new(x_c, 36.0 + 3.0 + 14.0), &mut draw);
    click(
        &mut s,
        Pos2::new(48.0 + (640.0 - 96.0) * 0.75, 36.0 + 3.0 + 29.0 + 3.0 + 44.0),
        &mut draw,
    );
    assert!(on, "capsule toggled");
    assert_eq!(seg, 2, "third segment chosen");
    assert_eq!(tab, 1, "second tab chosen");
}
