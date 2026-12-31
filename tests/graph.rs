//! `NodeGraph` drags and the knob's bipolar origin, driven through real egui frames.

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use zerosize_ui::{Knob, NodeGraph, Skin};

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

fn press(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    }
}

/// The plot's inner rect (the graph insets its grid by 8 px, as `DotGraph` does).
fn plot_of(allocated: Rect) -> Rect {
    allocated.shrink(8.0)
}

/// Screen position of a graph point (0..=1, y up) inside the plot.
fn screen_of(plot: Rect, q: [f32; 2]) -> Pos2 {
    Pos2::new(
        plot.left() + q[0] * plot.width(),
        plot.bottom() - q[1] * plot.height(),
    )
}

/// Graph point (0..=1, y up) of a pointer position inside the plot, unclamped.
fn point_of(plot: Rect, p: Pos2) -> [f32; 2] {
    [
        (p.x - plot.left()) / plot.width(),
        (plot.bottom() - p.y) / plot.height(),
    ]
}

fn assert_point(got: [f32; 2], want: [f32; 2]) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-3, "got {got:?}, want {want:?}");
    }
}

#[test]
fn node_drag_reports_index_and_follows_pointer_clamped() {
    let mut s = Screen::new();
    let line = [[0.0, 0.0], [0.5, 0.8], [1.0, 0.2]];
    let nodes = [[0.2, 0.3], [0.6, 0.5], [0.9, 0.7]];

    // Idle frame: where the graph is on screen.
    let mut allocated = None;
    s.idle(|ui| {
        allocated = Some(
            NodeGraph::new(&line, &nodes)
                .size(480.0, 180.0)
                .id_salt("test")
                .show(ui)
                .response
                .rect,
        );
    });
    let plot = plot_of(allocated.expect("graph drawn"));
    let grab = screen_of(plot, nodes[1]);

    // Nothing dragged yet: no report.
    let mut reported = None;
    s.idle(|ui| {
        reported = NodeGraph::new(&line, &nodes)
            .size(480.0, 180.0)
            .id_salt("test")
            .show(ui)
            .dragged;
    });
    assert_eq!(reported, None);

    // Press on node 1 and move the pointer up in steps.
    s.frame(
        vec![
            Event::PointerMoved(grab),
            press(grab, true, Modifiers::NONE),
        ],
        Modifiers::NONE,
        |ui| {
            reported = NodeGraph::new(&line, &nodes)
                .size(480.0, 180.0)
                .id_salt("test")
                .show(ui)
                .dragged;
        },
    );
    let mut ptr = grab;
    for _ in 0..3 {
        ptr += vec2(0.0, -20.0);
        s.frame(vec![Event::PointerMoved(ptr)], Modifiers::NONE, |ui| {
            reported = NodeGraph::new(&line, &nodes)
                .size(480.0, 180.0)
                .id_salt("test")
                .show(ui)
                .dragged;
        });
        let (i, p) = reported.expect("node 1 is dragged");
        assert_eq!(i, 1);
        assert_point(p, point_of(plot, ptr).map(|v| v.clamp(0.0, 1.0)));
    }

    // Pointer far outside the plot: clamped to the corner.
    let far = Pos2::new(plot.right() + 200.0, plot.top() - 200.0);
    s.frame(vec![Event::PointerMoved(far)], Modifiers::NONE, |ui| {
        reported = NodeGraph::new(&line, &nodes)
            .size(480.0, 180.0)
            .id_salt("test")
            .show(ui)
            .dragged;
    });
    let (i, p) = reported.expect("still dragging outside the plot");
    assert_eq!(i, 1);
    assert_point(p, [1.0, 1.0]);

    // Release: nothing is reported after the button comes up.
    s.frame(
        vec![press(far, false, Modifiers::NONE)],
        Modifiers::NONE,
        |ui| {
            reported = NodeGraph::new(&line, &nodes)
                .size(480.0, 180.0)
                .id_salt("test")
                .show(ui)
                .dragged;
        },
    );
    s.idle(|ui| {
        reported = NodeGraph::new(&line, &nodes)
            .size(480.0, 180.0)
            .id_salt("test")
            .show(ui)
            .dragged;
    });
    assert_eq!(reported, None);
}

#[test]
fn knob_with_origin_still_drags_and_alt_resets() {
    let mut s = Screen::new();
    let mut v = 0;
    let mut centre = Pos2::ZERO;
    let knob = |ui: &mut egui::Ui, v: &mut i32| ui.add(Knob::new(v, -64..=63).default(0).origin(0));

    // Unlabelled, so the ring's centre is the widget's centre.
    s.idle(|ui| {
        centre = knob(ui, &mut v).rect.center();
    });

    s.frame(
        vec![
            Event::PointerMoved(centre),
            press(centre, true, Modifiers::NONE),
        ],
        Modifiers::NONE,
        |ui| {
            knob(ui, &mut v);
        },
    );
    for i in 1..=5 {
        s.frame(
            vec![Event::PointerMoved(centre - vec2(0.0, 22.0 * i as f32))],
            Modifiers::NONE,
            |ui| {
                knob(ui, &mut v);
            },
        );
    }
    s.frame(
        vec![press(centre - vec2(0.0, 110.0), false, Modifiers::NONE)],
        Modifiers::NONE,
        |ui| {
            knob(ui, &mut v);
        },
    );
    // 110 px of a 220 px range drag from 0 on a 127-step span is about +63.
    assert!((60..=64).contains(&v), "origin knob drag gave {v}");

    // Alt-click resets to the default, which is the origin here.
    s.frame(vec![Event::PointerMoved(centre)], Modifiers::NONE, |ui| {
        knob(ui, &mut v);
    });
    s.frame(
        vec![press(centre, true, Modifiers::ALT)],
        Modifiers::ALT,
        |ui| {
            knob(ui, &mut v);
        },
    );
    s.frame(
        vec![press(centre, false, Modifiers::ALT)],
        Modifiers::ALT,
        |ui| {
            knob(ui, &mut v);
        },
    );
    assert_eq!(v, 0);
}
