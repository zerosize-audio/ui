//! Drives real egui frames through popovers, settings rows and key groups.

use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use zerosize_ui::{
    Icon, Key as PopKey, KeyHit, Popover, PopoverResponse, Skin, key_group, settings_row,
};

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
    ) {
        events.insert(0, Event::ModifiersChanged(modifiers));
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

    fn idle(&mut self, draw: impl FnMut(&mut egui::Ui)) {
        self.frame(vec![], Modifiers::NONE, draw);
    }
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn escape() -> Event {
    Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

const KEYS: [PopKey<'static>; 3] = [
    PopKey::Text("LCD"),
    PopKey::Icon {
        icon: Icon::Gear,
        light: None,
    },
    PopKey::Text("SETUP"),
];

/// Draws the key group and stores what it reported.
fn keys(ui: &mut egui::Ui, out: &mut Option<KeyHit>) {
    *out = Some(key_group(ui, &KEYS));
}

#[test]
fn key_group_reports_click_hover_and_cell_rects() {
    let mut s = Screen::new();
    let mut hit = None;
    s.idle(|ui| keys(ui, &mut hit));
    let rects = hit.take().expect("drawn").rects;
    assert_eq!(rects.len(), KEYS.len());
    for pair in rects.windows(2) {
        assert!(
            pair[0].right() <= pair[1].left() + 0.01,
            "cells overlap: {pair:?}"
        );
        assert!(pair[0].left() < pair[1].left(), "cells not left to right");
    }
    let c = rects[1].center();

    s.frame(vec![Event::PointerMoved(c)], Modifiers::NONE, |ui| {
        keys(ui, &mut hit);
    });
    let h = hit.take().expect("drawn");
    assert_eq!(h.hovered, Some(1));
    assert_eq!(h.clicked, None);

    s.frame(
        vec![Event::PointerMoved(c), press(c, true)],
        Modifiers::NONE,
        |ui| {
            keys(ui, &mut hit);
        },
    );
    s.frame(vec![press(c, false)], Modifiers::NONE, |ui| {
        keys(ui, &mut hit);
    });
    assert_eq!(hit.take().expect("drawn").clicked, Some(1));
}

#[test]
fn settings_row_returns_closure_value() {
    let mut s = Screen::new();
    let mut got = None;
    s.idle(|ui| {
        got = Some(settings_row(ui, "OUTPUT", 200.0, |ui| {
            ui.label("on");
            7
        }));
    });
    assert_eq!(got, Some(7));
}

#[test]
fn popover_returns_contents_value_and_stays_on_screen() {
    let mut s = Screen::new();
    let mut resp: Option<PopoverResponse<i32>> = None;
    for _ in 0..3 {
        s.idle(|ui| {
            resp = Some(
                Popover::new("TEST")
                    .width(300.0)
                    .id_salt("bottom-right")
                    .show(ui.ctx(), Pos2::new(600.0, 460.0), |ui| {
                        ui.label("contents");
                        42
                    }),
            );
        });
    }
    let r = resp.expect("shown");
    assert_eq!(r.inner, 42);
    assert!(!r.close);
    assert!(
        r.rect.left() >= -0.5 && r.rect.top() >= -0.5,
        "{:?}",
        r.rect
    );
    assert!(r.rect.right() <= 640.5, "{:?}", r.rect);
    assert!(r.rect.bottom() <= 480.5, "{:?}", r.rect);
}

#[test]
fn popover_close_cross_and_escape_report_close() {
    let mut s = Screen::new();
    let mut resp: Option<PopoverResponse<()>> = None;
    let show = |ui: &mut egui::Ui, resp: &mut Option<PopoverResponse<()>>| {
        *resp = Some(Popover::new("TEST").width(300.0).id_salt("close").show(
            ui.ctx(),
            Pos2::new(20.0, 20.0),
            |ui| {
                ui.label("contents");
            },
        ));
    };
    for _ in 0..3 {
        s.idle(|ui| show(ui, &mut resp));
    }
    let rect = resp.take().expect("shown").rect;
    // The cross sits 16 px in from the right edge of the header row, which is 44 px tall
    // under the 32 px top padding.
    let cross = Pos2::new(rect.right() - 32.0 - 16.0, rect.top() + 32.0 + 22.0);

    s.frame(
        vec![Event::PointerMoved(cross), press(cross, true)],
        Modifiers::NONE,
        |ui| {
            show(ui, &mut resp);
        },
    );
    s.frame(vec![press(cross, false)], Modifiers::NONE, |ui| {
        show(ui, &mut resp);
    });
    assert!(
        resp.take().expect("shown").close,
        "cross click should close"
    );

    s.frame(vec![escape()], Modifiers::NONE, |ui| show(ui, &mut resp));
    assert!(resp.take().expect("shown").close, "Escape should close");

    s.idle(|ui| show(ui, &mut resp));
    assert!(
        !resp.take().expect("shown").close,
        "idle frame must not close"
    );
}
