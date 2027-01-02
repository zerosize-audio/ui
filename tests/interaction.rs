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
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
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
fn a_wheel_notch_moves_a_fine_knob_by_its_step() {
    let mut s = Screen::new();
    let mut v = 500;
    let c = KNOB_CENTRE;
    let fine = |ui: &mut egui::Ui, v: &mut i32| {
        ui.add(Knob::new(v, 0..=1000).wheel_step(20));
    };
    s.frame(vec![Event::PointerMoved(c)], Modifiers::NONE, |ui| {
        fine(ui, &mut v);
    });
    for dy in [40.0, -40.0, -40.0] {
        s.frame(
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                delta: vec2(0.0, dy),
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
            |ui| fine(ui, &mut v),
        );
        for _ in 0..10 {
            s.idle(|ui| fine(ui, &mut v));
        }
    }
    assert_eq!(v, 480);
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
            .fonts_mut(|f| f.glyph_width(&zerosize_ui::text::mono(13.0), c))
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

#[test]
fn switch_picks_and_number_field_drags_resets_and_types() {
    use zerosize_ui::{NumberField, Switch};
    let mut s = Screen::new();
    let (mut sync, mut note) = (0usize, 36);
    macro_rules! draw {
        () => {
            |ui: &mut egui::Ui| {
                ui.add(Switch::new(&mut sync, &["HOST", "INTERNAL"]).size(220.0, 30.0));
                ui.add(
                    NumberField::new(&mut note, 0..=127, "pad1")
                        .default(36)
                        .size(130.0, 30.0),
                );
            }
        };
    }
    s.idle(draw!());
    // Second cell of the switch.
    let p = Pos2::new(165.0, 15.0);
    s.frame(
        vec![Event::PointerMoved(p), press(p, true, Modifiers::NONE)],
        Modifiers::NONE,
        draw!(),
    );
    s.frame(
        vec![press(p, false, Modifiers::NONE)],
        Modifiers::NONE,
        draw!(),
    );
    assert_eq!(sync, 1);
    // Drag the field up 40 px: 0.25 per px → +10.
    let f = Pos2::new(65.0, 30.0 + 3.0 + 15.0);
    s.time += 1.0;
    s.frame(
        vec![Event::PointerMoved(f), press(f, true, Modifiers::NONE)],
        Modifiers::NONE,
        draw!(),
    );
    for i in 1..=4 {
        s.frame(
            vec![Event::PointerMoved(f - vec2(0.0, 10.0 * i as f32))],
            Modifiers::NONE,
            draw!(),
        );
    }
    s.frame(
        vec![press(f - vec2(0.0, 40.0), false, Modifiers::NONE)],
        Modifiers::NONE,
        draw!(),
    );
    assert!((45..=46).contains(&note), "dragged to {note}");
    s.time += 1.0;
    s.frame(
        vec![Event::PointerMoved(f), press(f, true, Modifiers::ALT)],
        Modifiers::ALT,
        draw!(),
    );
    s.frame(
        vec![press(f, false, Modifiers::ALT)],
        Modifiers::ALT,
        draw!(),
    );
    assert_eq!(note, 36, "Alt-click resets");
}

#[test]
fn waveform_crop_handles_drag_and_stay_ordered() {
    use zerosize_ui::{Peaks, Waveform};
    let mut s = Screen::new();
    let peaks = Peaks::from_samples(
        &(0..4096)
            .map(|i| ((i as f32) * 0.01).sin())
            .collect::<Vec<_>>(),
    );
    let mut crop = (0.0_f32, 1.0_f32);
    let mut draw = |ui: &mut egui::Ui| {
        ui.add(
            Waveform::new(&peaks)
                .slices(16)
                .size(500.0, 160.0)
                .crop(&mut crop),
        );
    };
    s.idle(&mut draw);
    // Left handle sits at the inner left edge (14 px inset); drag it to the middle.
    let h = Pos2::new(14.0, 80.0);
    s.frame(
        vec![Event::PointerMoved(h), press(h, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    for i in 1..=4 {
        s.frame(
            vec![Event::PointerMoved(h + vec2(59.0 * i as f32, 0.0))],
            Modifiers::NONE,
            &mut draw,
        );
    }
    s.frame(
        vec![press(h + vec2(236.0, 0.0), false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    assert!((0.45..=0.55).contains(&crop.0), "crop start {crop:?}");
    assert!(crop.0 < crop.1);
}

#[test]
fn backdrop_layers_are_prepared_stepped_paged_and_painted() {
    use zerosize_ui::Backdrop;
    #[derive(Default)]
    struct Probe {
        prepared: usize,
        steps: usize,
        pages: Vec<usize>,
        shapes: usize,
    }
    impl Backdrop for Probe {
        fn prepare(&mut self, _: &egui::Context) {
            self.prepared += 1;
        }
        fn step(&mut self, _: f32) {
            self.steps += 1;
        }
        fn set_page(&mut self, page: usize) {
            self.pages.push(page);
        }
        fn repaint_after(&self) -> Option<std::time::Duration> {
            Some(std::time::Duration::from_millis(33))
        }
        fn shape(&mut self, rect: Rect, skin: &Skin) -> Option<egui::Shape> {
            self.shapes += 1;
            Some(egui::Shape::rect_filled(
                rect.shrink(100.0),
                0.0,
                skin.line(),
            ))
        }
    }
    let mut s = Screen::new();
    let mut probe = Probe::default();
    let mut page = 0;
    for frame in 0..4 {
        if frame == 2 {
            page = 3;
        }
        s.idle(|ui| {
            let plate = zerosize_ui::faceplate_with(ui, page, &mut [&mut probe]);
            assert!(plate.width() > 0.0);
        });
    }
    assert_eq!((probe.prepared, probe.steps, probe.shapes), (4, 4, 4));
    assert_eq!(probe.pages, vec![0, 3], "page changes only");
}

/// A layer that fills the editor with one colour, at an opacity.
struct Flat(egui::Color32, f32);

impl zerosize_ui::Backdrop for Flat {
    fn opacity(&self) -> f32 {
        self.1
    }
    fn shape(&mut self, rect: Rect, _: &Skin) -> Option<egui::Shape> {
        Some(egui::Shape::rect_filled(rect, 0.0, self.0))
    }
}

/// The colour in the middle of the page after the fills over it, blended as the GPU does.
fn page_colour(layers: &mut [&mut dyn zerosize_ui::Backdrop]) -> [u8; 4] {
    let ctx = egui::Context::default();
    zerosize_ui::install(&ctx, Skin::STUDIO);
    let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 900.0));
    let input = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        zerosize_ui::faceplate_with(ui, 0, layers);
    });
    out.textures_delta.clear();
    let mut colour = egui::Color32::TRANSPARENT;
    for clipped in &out.shapes {
        if let egui::Shape::Rect(r) = &clipped.shape
            && r.rect.contains(screen.center())
        {
            colour = colour.blend(r.fill);
        }
    }
    colour.to_array()
}

#[test]
fn a_backdrop_shows_at_its_opacity() {
    let ground = Skin::STUDIO.ground;
    let line = Skin::STUDIO.ink;
    for (opacity, share) in [
        (1.0, 1.0),
        (0.5, 0.5),
        (0.25, 0.25),
        (0.0, 0.0),
        (-1.0, 0.0),
        (2.0, 1.0),
        (f32::NAN, 1.0),
    ] {
        let got = page_colour(&mut [&mut Flat(line, opacity)]);
        for (got, (g, l)) in got
            .into_iter()
            .zip(ground.to_array().into_iter().zip(line.to_array()))
        {
            let want = f32::from(g) + (f32::from(l) - f32::from(g)) * share;
            assert!(
                (f32::from(got) - want).abs() <= 1.5,
                "opacity {opacity}: {got}, not {want}"
            );
        }
    }
}

#[test]
fn a_layer_over_the_model_keeps_its_strength() {
    let over = egui::Color32::from_rgb(200, 30, 60);
    let got = page_colour(&mut [&mut Flat(Skin::STUDIO.ink, 0.2), &mut Flat(over, 1.0)]);
    assert_eq!(got, over.to_array());
}
