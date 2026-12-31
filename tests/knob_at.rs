//! A knob drawn at a fixed rect: where it sits, that it drags without taking layout space,
//! and where its typed field opens.

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use zerosize_ui::{Knob, KnobSize, Skin};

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

    fn frame(&mut self, events: Vec<Event>, mut draw: impl FnMut(&mut egui::Ui)) {
        let raw = RawInput {
            time: Some(self.time),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640.0, 480.0))),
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
}

fn click(pos: Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    vec![Event::PointerMoved(pos), button(true), button(false)]
}

const SLOT: Rect = Rect::from_min_max(Pos2::new(100.0, 50.0), Pos2::new(300.0, 250.0));

#[test]
fn a_knob_at_a_rect_sits_at_its_top_centre_and_takes_no_space() {
    let mut s = Screen::new();
    let mut v = 10;
    let mut drawn = Rect::NOTHING;
    let mut cursor_after = Pos2::ZERO;
    s.frame(vec![], |ui| {
        let before = ui.cursor().min;
        drawn = Knob::new(&mut v, 0..=127)
            .label("CUTOFF")
            .size(KnobSize::Medium)
            .show_at(ui, SLOT)
            .rect;
        cursor_after = ui.cursor().min;
        assert_eq!(before, cursor_after, "no layout space is taken");
    });
    assert!(
        (drawn.center().x - SLOT.center().x).abs() < 0.5,
        "{drawn:?}"
    );
    assert!((drawn.top() - SLOT.top()).abs() < 0.5, "{drawn:?}");
}

#[test]
fn a_knob_at_a_rect_drags() {
    let mut s = Screen::new();
    let mut v = 10;
    let ring = Pos2::new(SLOT.center().x, SLOT.top() + 44.0);
    let mut events = vec![
        vec![Event::PointerMoved(ring)],
        vec![Event::PointerButton {
            pos: ring,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    ];
    events.extend((1..=5).map(|i| vec![Event::PointerMoved(ring - vec2(0.0, 10.0 * i as f32))]));
    for ev in events {
        s.frame(ev, |ui| {
            let _ = Knob::new(&mut v, 0..=127)
                .size(KnobSize::Medium)
                .label("A")
                .show_at(ui, SLOT);
        });
    }
    assert!(v > 10, "dragging up raised the value to {v}");
}

#[test]
fn a_mini_knob_types_only_with_an_entry_rect_and_opens_it_there() {
    let field = Rect::from_min_size(Pos2::new(400.0, 300.0), vec2(60.0, 24.0));
    for with_rect in [false, true] {
        let mut s = Screen::new();
        let mut v = 10;
        let ring = Pos2::new(SLOT.center().x, SLOT.top() + 10.0);
        let mut typing = false;
        let mut draw = |events: Vec<Event>, s: &mut Screen| {
            s.frame(events, |ui| {
                let k = Knob::new(&mut v, 0..=127)
                    .size(KnobSize::Mini)
                    .id_salt("mini");
                let k = if with_rect { k.entry_at(field) } else { k };
                let _ = k.show_at(ui, SLOT);
                typing = Knob::typing(ui, "mini", "");
            });
        };
        draw(vec![Event::PointerMoved(ring)], &mut s);
        draw(click(ring), &mut s);
        draw(click(ring), &mut s);
        draw(vec![], &mut s);
        assert_eq!(
            typing, with_rect,
            "typed field open with an entry rect: {with_rect}"
        );
        if with_rect {
            let at = zerosize_ui::entry::field_rect(&s.ctx).expect("the field is drawn");
            assert!((at.center() - field.center()).length() < 1.0, "{at:?}");
        }
    }
}
