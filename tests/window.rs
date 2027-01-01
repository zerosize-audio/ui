//! Runs the window module against a stand-in for nice-plug-egui's window, which follows egui's
//! `InnerSize` command and also resizes itself by any change of zoom.

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2, ViewportCommand};
use zerosize_ui::window::{self, GripEvent, ScaleLimits};

const DESIGN: (u32, u32) = (640, 480);

struct Window {
    ctx: Context,
    /// Logical points.
    size: Vec2,
    time: f64,
    limits: ScaleLimits,
}

impl Window {
    fn new(scale: f32) -> Self {
        Self::within(ScaleLimits::DEFAULT, scale)
    }

    fn within(limits: ScaleLimits, scale: f32) -> Self {
        let (w, h) = limits.scaled_size(DESIGN, scale);
        let mut s = Self {
            ctx: Context::default(),
            size: Vec2::new(w as f32, h as f32),
            time: 0.0,
            limits,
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
        let limits = self.limits;
        let mut seen = GripEvent::default();
        let mut out = self.ctx.run_ui(raw, |ui| {
            window::apply_zoom_within(ui.ctx(), real, DESIGN, limits);
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let ev = window::resize_grip_within(ui, real, DESIGN, 1.0, limits);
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
fn a_small_window_can_be_grabbed_as_easily() {
    let limits = ScaleLimits::new(0.3, 2.5);
    for scale in [limits.min, 1.0] {
        let mut w = Window::within(limits, scale);
        w.frame(vec![]);
        let at = (w.size - Vec2::splat(11.0)).to_pos2();
        w.frame(vec![Event::PointerMoved(at)]);
        w.button(at, true);
        w.frame(vec![Event::PointerMoved(at + Vec2::new(64.0, 48.0))]);
        w.button(at + Vec2::new(64.0, 48.0), false);
        let grown = limits.scaled_size(DESIGN, scale + 0.1);
        assert_eq!(w.size(), grown, "from {scale}");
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

/// The synths' `nih_plug_egui` resizes the window at the start of the editor's update, so inside a
/// pass, and `egui-baseview` gives egui the screen once per frame. The frame shown must fit the
/// window it is in, or each step of a drag shows the layout of the one before.
#[test]
fn a_window_resized_within_a_frame_is_laid_out_for_its_new_size() {
    let ctx = Context::default();
    let mut size = (640, 480);
    let sizes = [
        (640, 480),
        (800, 600),
        (960, 720),
        (1280, 960),
        (900, 675),
        (512, 384),
        (512, 384),
        // Not the design's shape: a host that gave another size.
        (700, 480),
        (900, 480),
    ];
    for wanted in sizes {
        let logical = |(w, h): (u32, u32)| Vec2::new(w as f32, h as f32);
        let mut laid_out = Vec2::ZERO;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                logical(size) / ctx.zoom_factor(),
            )),
            ..RawInput::default()
        };
        let out = ctx.run_ui(raw, |ui| {
            size = wanted;
            window::apply_zoom(ui.ctx(), size, DESIGN);
            laid_out = ui.ctx().viewport_rect().size();
        });
        let pixels = laid_out * out.pixels_per_point;
        out.drop_without_applying_deltas();
        assert!(
            (pixels - logical(size)).length() < 0.1,
            "{size:?} was laid out for {pixels:?}"
        );
    }
}

/// macOS reports that the pointer left the window during a drag, and goes on reporting its moves.
#[test]
fn a_grip_pulled_out_of_the_window_goes_on_until_the_button_is_up() {
    let mut w = Window::new(1.0);
    let start = (w.size - Vec2::splat(6.0)).to_pos2();
    w.frame(vec![Event::PointerMoved(start)]);
    w.button(start, true);
    // Two moves in one frame, and the window has not followed yet.
    let out = start + Vec2::new(80.0, 60.0);
    w.frame(vec![Event::PointerMoved(out), Event::PointerGone]);
    assert_eq!(w.size(), (720, 540));
    w.frame(vec![Event::PointerGone]);
    let out = out + Vec2::new(80.0, 60.0);
    w.frame(vec![Event::PointerMoved(out)]);
    assert_eq!(w.size(), (800, 600));
    assert!(w.ctx.input(|i| i.pointer.primary_down()));

    // Released outside: the pointer is gone with the button.
    let far = out + Vec2::new(300.0, 0.0);
    let settled = w.button(far, false).settled;
    assert!(settled.is_some());
    w.frame(vec![]);
    assert!(!w.ctx.input(|i| i.pointer.any_down()));
    assert_eq!(w.ctx.pointer_latest_pos(), None);
}

#[test]
fn a_pointer_that_leaves_with_no_button_held_is_gone() {
    let mut w = Window::new(1.0);
    w.frame(vec![Event::PointerMoved(Pos2::new(50.0, 50.0))]);
    assert!(w.ctx.pointer_latest_pos().is_some());
    w.frame(vec![Event::PointerGone]);
    assert_eq!(w.ctx.pointer_latest_pos(), None);
    // Nothing brings it back when the zoom changes.
    w.size = Vec2::new(960.0, 720.0);
    w.frame(vec![]);
    w.frame(vec![]);
    assert_eq!(w.ctx.pointer_latest_pos(), None);
}

/// On a slow frame the last move and the release arrive together.
#[test]
fn a_move_in_the_frame_of_the_release_counts() {
    let mut w = Window::new(1.0);
    let start = (w.size - Vec2::splat(6.0)).to_pos2();
    w.frame(vec![Event::PointerMoved(start)]);
    w.button(start, true);
    w.frame(vec![Event::PointerMoved(start + Vec2::new(80.0, 60.0))]);
    let end = start + Vec2::new(160.0, 120.0);
    let settled = w
        .frame(vec![
            Event::PointerMoved(end),
            Event::PointerButton {
                pos: end,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ])
        .settled;
    w.frame(vec![]);
    assert_eq!(w.size(), (800, 600));
    assert!((settled.expect("settled on release") - 1.25).abs() < 1e-3);
}

/// At many places of the pointer the height is right between two points, and the last digit of
/// the zoom decides which it is. The window of a grip held there changed in every frame.
#[test]
fn a_grip_held_still_keeps_the_window_still() {
    for width in (400..1200).step_by(2) {
        let mut w = Window::new(2.0);
        let corner = w.size;
        let inside = Vec2::splat(5.0);
        let start = (corner - inside).to_pos2();
        w.frame(vec![Event::PointerMoved(start)]);
        w.button(start, true);
        let to = Vec2::new(width as f32, width as f32 * 0.75 + 1.0);
        let held = (to - inside).to_pos2();
        for _ in 0..4 {
            w.frame(vec![Event::PointerMoved(held)]);
        }
        let size = w.size();
        assert!(size.0.abs_diff(width) <= 3, "{width}: {size:?}");
        for _ in 0..4 {
            // A hand that holds still sends the same place again.
            let asked = w.frame(vec![Event::PointerMoved(held)]).request;
            assert_eq!((asked, w.size()), (None, size), "held at {width}");
        }
    }
}

#[test]
fn a_slow_drag_gets_all_the_way_to_the_limits() {
    let limits = ScaleLimits::new(0.5, 1.6);
    for (from, step, end) in [(0.52, -1.0, limits.min), (1.58, 1.0, limits.max)] {
        let mut w = Window::within(limits, from);
        let mut at = (w.size - Vec2::splat(5.0)).to_pos2();
        w.frame(vec![Event::PointerMoved(at)]);
        w.button(at, true);
        for _ in 0..30 {
            at += Vec2::new(step, step * 0.75);
            w.frame(vec![Event::PointerMoved(at)]);
        }
        w.button(at, false);
        assert_eq!(w.size(), limits.scaled_size(DESIGN, end));
    }
}
