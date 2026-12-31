//! Runs the window module against a stand-in for nice-plug-egui's window, which follows egui's
//! `InnerSize` command and also resizes itself by any change of zoom.

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2, ViewportCommand};
use zerosize_ui::window::{self, GripEvent};

const DESIGN: (u32, u32) = (640, 480);

struct Window {
    ctx: Context,
    /// Logical points.
    size: Vec2,
    time: f64,
}

impl Window {
    fn new(scale: f32) -> Self {
        let (w, h) = window::scaled_size(DESIGN, scale);
        let mut s = Self {
            ctx: Context::default(),
            size: Vec2::new(w as f32, h as f32),
            time: 0.0,
        };
        s.frame(vec![]);
        s
    }

    /// A frame of an editor as the README wires it; `events` are in logical points.
    fn frame(&mut self, events: Vec<Event>) -> GripEvent {
        let zoom = self.ctx.zoom_factor();
        let points = self.size / zoom;
        let events = events
            .into_iter()
            .map(|e| match e {
                Event::PointerMoved(p) => Event::PointerMoved((p.to_vec2() / zoom).to_pos2()),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } => Event::PointerButton {
                    pos: (pos.to_vec2() / zoom).to_pos2(),
                    button,
                    pressed,
                    modifiers,
                },
                other => other,
            })
            .collect();
        let raw = RawInput {
            time: Some(self.time),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, points)),
            ..RawInput::default()
        };
        self.time += 0.05;
        let real = self.size();
        let mut seen = GripEvent::default();
        let mut out = self.ctx.run_ui(raw, |ui| {
            window::apply_zoom(ui.ctx(), real, DESIGN);
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let ev = window::resize_grip(ui, real, DESIGN, 1.0);
                    if let Some(size) = ev.request {
                        window::request_size(ui.ctx(), size);
                    }
                    seen.request = seen.request.or(ev.request);
                    seen.settled = seen.settled.or(ev.settled);
                });
        });
        out.textures_delta.clear();
        let now = self.ctx.zoom_factor();
        if (now - zoom).abs() > 1e-6 {
            self.size = points * now;
        }
        for command in &out.viewport_output[&egui::ViewportId::ROOT].commands {
            if let ViewportCommand::InnerSize(size) = command {
                self.size = *size * now;
            }
        }
        seen
    }

    fn size(&self) -> (u32, u32) {
        (self.size.x.round() as u32, self.size.y.round() as u32)
    }

    fn button(&mut self, pos: Pos2, pressed: bool) -> GripEvent {
        self.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }])
    }

    /// Drag the grip by eight `step`s, resting two frames after each.
    fn drag(&mut self, step: Vec2) -> Option<f32> {
        let mut at = (self.size - Vec2::splat(6.0)).to_pos2();
        self.frame(vec![Event::PointerMoved(at)]);
        self.button(at, true);
        for _ in 0..8 {
            at += step;
            self.frame(vec![Event::PointerMoved(at)]);
            let followed = self.size();
            self.frame(vec![]);
            self.frame(vec![]);
            assert_eq!(self.size(), followed, "a resting pointer moves nothing");
        }
        self.button(at, false).settled
    }
}

#[test]
fn a_resized_window_keeps_its_size_and_the_design_fills_it() {
    let mut w = Window::new(1.0);
    w.size = Vec2::new(960.0, 720.0);
    for _ in 0..5 {
        w.frame(vec![]);
        assert_eq!(w.size(), (960, 720));
        assert!((w.ctx.zoom_factor() - 1.5).abs() < 1e-4);
        let points = w.ctx.content_rect().size();
        assert!((points - Vec2::new(640.0, 480.0)).length() < 0.01);
    }
}

#[test]
fn a_backend_that_lays_out_once_keeps_the_size_too() {
    let mut w = Window::new(1.0);
    w.ctx
        .options_mut(|o| o.max_passes = std::num::NonZeroUsize::MIN);
    w.size = Vec2::new(960.0, 720.0);
    for _ in 0..5 {
        w.frame(vec![]);
        assert_eq!(w.size(), (960, 720));
    }
}

#[test]
fn the_grip_follows_the_pointer_both_ways() {
    let mut w = Window::new(1.0);
    let settled = w.drag(Vec2::new(20.0, 15.0)).expect("settled on release");
    assert_eq!(w.size(), (800, 600));
    assert!((settled - 1.25).abs() < 1e-3);

    let mut w = Window::new(1.5);
    let settled = w.drag(Vec2::new(-20.0, -15.0)).expect("settled on release");
    assert_eq!(w.size(), (800, 600));
    assert!((settled - 1.25).abs() < 1e-3);
}
