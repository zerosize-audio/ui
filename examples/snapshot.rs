//! Renders a HOME page built from the kit, in every preset, to PNG files: no window or GPU
//! needed (a small software rasterizer draws egui's own tessellated output).
//!
//! ```sh
//! cargo run --release --example snapshot -- target/snapshots
//! ```

mod support;

use egui::{Color32, Pos2, Rect, UiBuilder, vec2};
use zerosize_ui::{
    AmountSlider, Backdrop, Bar, Button, Capsule, Cell, Envelope, Field, Header, Icon, Key, Knob,
    KnobSize, KnobStyle, Label, LevelMeter, Mark, Node, NodeGraph, NodeLayout, NodeState, Numeral,
    Pad, PadState, Peaks, Popover, Readout, Scanlines, Segment, SignalChain, Skin, SliceRow,
    Slider, StepBar, StepGrid, Stepper, Switch, TabBar, TableRow, Waveform, metrics, nav_switch,
    patch_stepper, signal_chain,
};

/// Editor state a plugin would keep in its params and editor struct.
struct State {
    knobs: [i32; 8],
    stored: [i32; 8],
    amount: f32,
    scope: usize,
    page: usize,
    audition: bool,
    fx: bool,
    sync: usize,
    selector: usize,
    dac: usize,
    tab: usize,
    bpm: i32,
    beats: i32,
    crop: (f32, f32),
    peaks: Peaks,
    zone: i32,
    octave: i32,
    adsr: [i32; 4],
    level: i32,
    pan: i32,
    wave: i32,
    mods: [i32; 4],
    steps: [i32; 16],
    seq: bool,
    folder: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            knobs: [62, 25, 25, 70, 80, 80, 45, 95],
            stored: [62, 0, 25, 70, 80, 80, 45, 95],
            amount: 0.25,
            scope: 0,
            page: 0,
            audition: false,
            fx: true,
            sync: 0,
            selector: 0,
            dac: 0,
            tab: 0,
            bpm: 120,
            beats: 8,
            crop: (0.0, 1.0),
            zone: 0,
            octave: 0,
            adsr: [14, 62, 94, 52],
            level: 100,
            pan: 18,
            wave: 2,
            mods: [140, 99, 60, 120],
            steps: [
                80, 40, 60, 102, 90, 30, 50, 70, 100, 20, 102, 60, 85, 45, 65, 101,
            ],
            seq: false,
            folder: String::new(),
            peaks: Peaks::from_samples(
                &(0..48_000)
                    .map(|i| {
                        let t = i as f32 / 48_000.0;
                        let beat = (t * 16.0).fract();
                        (t * 2400.0).sin()
                            * (-beat * 6.0).exp()
                            * (0.6 + 0.4 * (t * 37.0).sin().abs())
                    })
                    .collect::<Vec<_>>(),
            ),
        }
    }
}

const ENCODERS: [&str; 8] = [
    "CUTOFF", "ENV AMT", "RESO", "ATTACK", "DECAY", "RELEASE", "DELAY", "VOLUME",
];

fn at(ui: &mut egui::Ui, rect: Rect, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(UiBuilder::new().max_rect(rect), add);
}

#[expect(
    clippy::too_many_lines,
    reason = "a whole page, top to bottom, as a reference layout"
)]
/// The HOME page, laid out absolutely on the 1280 × 960 canvas as the plugins do.
fn home(ui: &mut egui::Ui, s: &mut State, layers: &mut [&mut dyn Backdrop]) {
    let plate = zerosize_ui::faceplate_with(ui, s.page, layers);
    let tabbar = metrics::tabbar_rect(ui.max_rect());
    at(
        ui,
        Rect::from_min_size(Pos2::ZERO, vec2(metrics::CANVAS_W, metrics::HEADER_H)),
        |ui| {
            Header::new("PLUGIN").status("RUNNING · 2.49× RT").show(
                ui,
                |ui| {
                    ui.add(Readout::new("PROG", "A·01"));
                    ui.add(Readout::new("BPM", "120"));
                },
                |ui| {
                    ui.add(Button::new("PANIC"));
                    ui.add(Capsule::new(&mut s.fx, "FX RACK"));
                    ui.add(Capsule::new(&mut s.audition, "AUDITION"));
                    ui.add(Button::new("INIT"));
                },
            );
        },
    );
    let x0 = plate.left() + metrics::SPACE_10;
    at(
        ui,
        Rect::from_min_size(Pos2::new(x0 + 150.0, 100.0), vec2(300.0, 20.0)),
        |ui| {
            ui.add(Label::caption("BANK A · SINGLE PATCH"));
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(x0 - 20.0, 120.0), vec2(500.0, 110.0)),
        |ui| {
            let _ = patch_stepper(ui, "001", 110.0);
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(600.0, 110.0), vec2(640.0, 220.0)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 18.0;
            ui.add(Label::title("Da 'V' Code"));
            ui.add(Label::sub("BASS · UNCHANGED").style(zerosize_ui::Type::SUBLABEL));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.add(AmountSlider::new(&mut s.amount));
                ui.add(
                    Button::new("RANDOM")
                        .strong(true)
                        .icon(Icon::Dice)
                        .width(150.0),
                );
                ui.add(Button::new("UNDO"));
            });
            ui.add(
                Segment::new(&mut s.scope, &["ALL", "OSC", "FILTER", "AMP", "FX"]).caption("SCOPE"),
            );
        },
    );
    let oscs = [
        ("OSC 1", "SAW · 60", NodeState::On),
        ("OSC 2", "SAW · 60", NodeState::On),
        ("OSC 3", "WAVE 21", NodeState::On),
        ("OSC 4", "OFF", NodeState::Off),
    ];
    for (i, (n, d, st)) in oscs.into_iter().enumerate() {
        let p = Pos2::new(
            x0 + 20.0 + 260.0 * (i % 2) as f32,
            390.0 + 96.0 * (i / 2) as f32,
        );
        at(ui, Rect::from_min_size(p, vec2(240.0, 60.0)), |ui| {
            ui.add(Node::new(n).detail(d).state(st));
        });
    }
    at(
        ui,
        Rect::from_min_max(
            Pos2::new(630.0, 420.0),
            Pos2::new(plate.right() - 50.0, 540.0),
        ),
        |ui| {
            let chain = [
                ("FILTER", "4-POLE · 62", NodeState::On),
                ("VCA", "ENV 100", NodeState::On),
                ("DIST", "OUT 0", NodeState::Off),
                ("OUT", "MONO", NodeState::On),
            ]
            .map(|(n, d, st)| Node::new(n).detail(d).state(st).layout(NodeLayout::Column));
            let _ = signal_chain(ui, &chain);
        },
    );
    at(
        ui,
        Rect::from_min_max(
            Pos2::new(x0, 600.0),
            Pos2::new(plate.right() - metrics::SPACE_10, 602.0),
        ),
        zerosize_ui::rule,
    );
    let span = plate.width() - 2.0 * metrics::SPACE_10;
    for (i, label) in ENCODERS.into_iter().enumerate() {
        let cx = x0 + span * (i as f32 + 0.5) / 8.0;
        at(
            ui,
            Rect::from_center_size(Pos2::new(cx, 725.0), vec2(150.0, 200.0)),
            |ui| {
                ui.vertical_centered(|ui| {
                    let slot = format!("E{}", i + 1);
                    let (lo, hi, signed) = if i == 1 {
                        (-64, 63, true)
                    } else {
                        (0, 127, false)
                    };
                    ui.add(
                        Knob::new(&mut s.knobs[i], lo..=hi)
                            .label(label)
                            .slot(&slot)
                            .stored(s.stored[i])
                            .signed(signed),
                    );
                });
            },
        );
    }
    at(ui, tabbar, |ui| {
        ui.add(TabBar::new(
            &mut s.page,
            &[
                "HOME", "PROGRAMS", "OSC", "FILTER", "AMP", "MOD", "FX", "SETUP",
            ],
        ));
    });
}

/// A hardware outline drawn with plain egui lines: the slot a plugin's GL renderer fills.
/// A box with a knob row and a display, slowly turning, in `line_hi` at low opacity.
struct WireBox {
    t: f32,
}

impl Backdrop for WireBox {
    fn step(&mut self, dt: f32) {
        self.t += dt;
    }
    fn repaint_after(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_millis(33))
    }
    fn shape(&mut self, rect: Rect, skin: &Skin) -> Option<egui::Shape> {
        let (w, h, d) = (6.0_f32, 1.1_f32, 3.4_f32);
        let yaw = 0.55 + 0.05 * (self.t * 0.3).sin();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = 0.42_f32.sin_cos();
        let project = |p: [f32; 3]| {
            let x = p[0] * cy - p[2] * sy;
            let z = p[0] * sy + p[2] * cy;
            let y = p[1] * cp - z * sp;
            let z = p[1] * sp + z * cp + 11.0;
            let f = 900.0 / z;
            Pos2::new(
                rect.center().x + 60.0 + x * f,
                rect.center().y + 40.0 - y * f,
            )
        };
        let ink = skin.line_hi();
        let stroke = egui::Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 70),
        );
        let mut shapes = Vec::new();
        let mut seg = |a: [f32; 3], b: [f32; 3]| {
            shapes.push(egui::Shape::line_segment([project(a), project(b)], stroke));
        };
        let (x0, x1, y0, y1, z0, z1) = (-w / 2.0, w / 2.0, -h / 2.0, h / 2.0, -d / 2.0, d / 2.0);
        for (a, b) in [
            ([x0, y0, z0], [x1, y0, z0]),
            ([x1, y0, z0], [x1, y0, z1]),
            ([x1, y0, z1], [x0, y0, z1]),
            ([x0, y0, z1], [x0, y0, z0]),
            ([x0, y1, z0], [x1, y1, z0]),
            ([x1, y1, z0], [x1, y1, z1]),
            ([x1, y1, z1], [x0, y1, z1]),
            ([x0, y1, z1], [x0, y1, z0]),
            ([x0, y0, z0], [x0, y1, z0]),
            ([x1, y0, z0], [x1, y1, z0]),
            ([x1, y0, z1], [x1, y1, z1]),
            ([x0, y0, z1], [x0, y1, z1]),
        ] {
            seg(a, b);
        }
        // A display window and a row of eight knobs on the top face.
        let (dx0, dx1, dz0, dz1) = (-2.6, -0.6, -1.2, 0.2);
        for (a, b) in [
            ([dx0, y1, dz0], [dx1, y1, dz0]),
            ([dx1, y1, dz0], [dx1, y1, dz1]),
            ([dx1, y1, dz1], [dx0, y1, dz1]),
            ([dx0, y1, dz1], [dx0, y1, dz0]),
        ] {
            seg(a, b);
        }
        for k in 0..8 {
            let cx = 0.0 + k as f32 * 0.36;
            let pts: Vec<[f32; 3]> = (0..=16)
                .map(|i| {
                    let a = i as f32 / 16.0 * std::f32::consts::TAU;
                    [cx + 0.13 * a.cos(), y1, 0.9 + 0.13 * a.sin()]
                })
                .collect();
            for pair in pts.windows(2) {
                seg(pair[0], pair[1]);
            }
        }
        Some(egui::Shape::Vec(shapes))
    }
}

/// Digicore's PLAY page in the kit: compact header with a mode readout, LED and nav switch,
/// hero, slice row, knobs with position choices, meter and pads.
#[expect(
    clippy::too_many_lines,
    reason = "a whole page, top to bottom, as a reference layout"
)]
fn play(ui: &mut egui::Ui, s: &mut State, layers: &mut [&mut dyn Backdrop]) {
    let skin = Skin::current(ui.ctx());
    zerosize_ui::chrome_with(ui, zerosize_ui::Chrome::Rules, 0, layers);
    let tabbar = zerosize_ui::Chrome::Rules.tabbar(ui.max_rect());
    at(
        ui,
        Rect::from_min_max(Pos2::new(40.0, 0.0), Pos2::new(1240.0, metrics::HEADER_H)),
        |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 28.0;
                ui.add(
                    Segment::new(&mut s.sync, &["HOST", "INT"])
                        .caption("SYNC")
                        .mark(Mark::Accent)
                        .gap(10.0),
                );
                ui.add(Readout::new("BPM", "120.00"));
                ui.add(Readout::new("SLICE", "21/32"));
                ui.add(Capsule::new(&mut s.audition, "LOCK CLK"));
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                zerosize_ui::led_rgb(ui.painter(), r.center(), 4.0, [40, 60, 255]);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let _ = nav_switch(ui, "BANK", false);
                });
            });
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(40.0, 100.0), vec2(420.0, 150.0)),
        |ui| {
            let _ = patch_stepper(ui, "01", 150.0);
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(560.0, 110.0), vec2(680.0, 200.0)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 16.0;
            ui.add(Label::title("synth-break-172"));
            ui.add(Label::caption("172 BPM / 16 BEATS · 32 SLICES"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.add(
                    AmountSlider::new(&mut s.amount)
                        .caption("BREAK")
                        .track(160.0),
                );
                ui.add(Button::new("RESET FX").strong(true).width(230.0));
                ui.add(Button::new("STOP"));
            });
        },
    );
    at(
        ui,
        Rect::from_min_max(Pos2::new(40.0, 340.0), Pos2::new(1240.0, 390.0)),
        |ui| {
            ui.add(SliceRow::new(32, Some(20)));
        },
    );
    at(
        ui,
        Rect::from_min_max(Pos2::new(40.0, 400.0), Pos2::new(1240.0, 402.0)),
        zerosize_ui::rule,
    );
    let names = [
        "SAMPLE / BREAK",
        "SAMPLE",
        "BREAK",
        "FILTER / VOL",
        "OUTPUT",
    ];
    for (i, label) in names.into_iter().enumerate() {
        let cx = 40.0 + 1200.0 * (i as f32 + 0.5) / 5.0;
        at(
            ui,
            Rect::from_center_size(Pos2::new(cx, 540.0), vec2(220.0, 240.0)),
            |ui| {
                ui.vertical_centered(|ui| {
                    ui.add(
                        Knob::new(&mut s.knobs[i], 0..=127)
                            .label(label)
                            .stored(s.stored[i])
                            .id_salt(("play", i))
                            .style(zerosize_ui::KnobStyle::Dot),
                    );
                    ui.add_space(6.0);
                    match i {
                        0 => {
                            ui.add(
                                Segment::new(
                                    &mut s.selector,
                                    &["1", "2", "3", "4", "5", "6", "7", "8"],
                                )
                                .mark(Mark::Accent)
                                .gap(12.0),
                            );
                        }
                        3 => {
                            ui.add(
                                Segment::new(&mut s.dac, &["PWM DAC", "CLEAN"])
                                    .mark(Mark::Accent)
                                    .gap(16.0),
                            );
                        }
                        4 => {
                            ui.add(LevelMeter::new(-25.0).readout(true));
                        }
                        _ => {}
                    }
                });
            },
        );
    }
    at(
        ui,
        Rect::from_min_max(Pos2::new(40.0, 690.0), Pos2::new(1240.0, 770.0)),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for k in 0..8 {
                    let st = PadState {
                        held: k == 4,
                        led: if k == 4 { 255 } else { 0 },
                    };
                    ui.add(Pad::new(&(k + 1).to_string(), st).size(138.0, 72.0));
                }
            });
        },
    );
    at(ui, tabbar, |ui| {
        ui.add(
            TabBar::new(&mut s.tab, &["PLAY", "BANK", "SEQUENCE", "SETUP"])
                .spread(zerosize_ui::Spread::Edges),
        );
    });
    let _ = skin;
}

#[expect(
    clippy::too_many_lines,
    reason = "a whole page, top to bottom, as a reference layout"
)]
/// Digicore's BANK page: list with reorder arrows, waveform with crop, fields and switch.
fn bank(ui: &mut egui::Ui, s: &mut State, layers: &mut [&mut dyn Backdrop]) {
    zerosize_ui::chrome_with(ui, zerosize_ui::Chrome::Rules, 1, layers);
    let tabbar = zerosize_ui::Chrome::Rules.tabbar(ui.max_rect());
    at(
        ui,
        Rect::from_min_max(Pos2::new(40.0, 0.0), Pos2::new(1240.0, metrics::HEADER_H)),
        |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 28.0;
                ui.add(Readout::new("BANK", "FACTORY 01"));
                ui.add(Readout::new("SAMPLES", "10 / 128"));
                ui.add(Readout::new("USED", "1.2 / 15.5 MB"));
                ui.add(Bar::new(0.08).size(140.0, 2.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(Button::new("FILE"));
                    ui.add(Button::new("IMPORT").strong(true));
                });
            });
        },
    );
    let cols: zerosize_ui::Columns<'_> = &[
        ("#", 0.0),
        ("NAME", 44.0),
        ("BPM", 260.0),
        ("BEATS", 316.0),
        ("LEN", 380.0),
        ("SIZE", 444.0),
    ];
    let rows = [
        ("synth-break-172", "172", "16", "5.6s", "131 KB"),
        ("tape-shuffle-120", "120", "8", "4.0s", "94 KB"),
        ("jungle-roller-165", "165", "16", "5.8s", "136 KB"),
        ("dusty-funk-128", "128", "8", "3.8s", "88 KB"),
        ("boom-808-140", "140", "16", "6.9s", "161 KB"),
        ("noise-perc-150", "150", "8", "3.2s", "75 KB"),
    ];
    at(
        ui,
        Rect::from_min_size(Pos2::new(40.0, 90.0), vec2(560.0, 420.0)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            zerosize_ui::table_header(ui, cols);
            for (i, r) in rows.iter().enumerate() {
                let idx = format!("{:02}", i + 1);
                let cells = [r.0, r.1, r.2, r.3, r.4];
                let mut row = zerosize_ui::TableRow::new(&idx, &cells, cols)
                    .selected(i == 1)
                    .marked(i == 0)
                    .small_from(4);
                if i == 1 {
                    row = row.reorder(true, true);
                }
                let _ = row.show(ui);
            }
            ui.add_space(16.0);
            zerosize_ui::note(
                ui,
                "Reorder with the arrows; double-click a row to preview.",
            );
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(610.0, 90.0), vec2(630.0, 600.0)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 16.0;
            // Number and name share one baseline, as in Digicore: place both by it.
            let (row, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 64.0), egui::Sense::hover());
            let base = row.top() + 52.0;
            let big = zerosize_ui::Type::TITLE.sized(64.0);
            let name = zerosize_ui::Type::TITLE.sized(34.0);
            let ink = Skin::current(ui.ctx()).ink;
            let num = zerosize_ui::paint_tracked(
                ui.painter(),
                Pos2::new(
                    row.left(),
                    zerosize_ui::text::center_for_baseline(base, big),
                ),
                egui::Align2::LEFT_CENTER,
                "02",
                big,
                ink,
            );
            zerosize_ui::paint_tracked(
                ui.painter(),
                Pos2::new(
                    num.right() + 18.0,
                    zerosize_ui::text::center_for_baseline(base, name),
                ),
                egui::Align2::LEFT_CENTER,
                "tape-shuffle-120",
                name,
                ink,
            );
            ui.add(
                Waveform::new(&s.peaks)
                    .slices(16)
                    .playing(Some(5))
                    .size(550.0, 170.0)
                    .crop(&mut s.crop),
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.add(
                    zerosize_ui::NumberField::new(&mut s.bpm, 40..=300, "bpm").size(167.0, 40.0),
                );
                ui.add(
                    zerosize_ui::NumberField::new(&mut s.beats, 1..=64, "beats").size(167.0, 40.0),
                );
                ui.add(Switch::new(&mut s.dac, &["PWM", "CLEAN"]).size(167.0, 40.0));
            });
            zerosize_ui::note(
                ui,
                "Imported audio becomes 24 kHz, 8-bit mono, peak -1 dBFS.",
            );
        },
    );
    at(ui, tabbar, |ui| {
        let mut tab = 1;
        ui.add(
            TabBar::new(&mut tab, &["PLAY", "BANK", "SEQUENCE", "SETUP"])
                .spread(zerosize_ui::Spread::Edges),
        );
    });
}

#[expect(
    clippy::too_many_lines,
    reason = "a whole page, top to bottom, as a reference layout"
)]
/// An edit page: header steppers and keys, big numerals over a draggable envelope, bipolar
/// and empty knobs, and a settings popover.
fn edit(ui: &mut egui::Ui, s: &mut State, layers: &mut [&mut dyn Backdrop]) {
    let _ = zerosize_ui::faceplate_with(ui, 3, layers);
    let screen = ui.max_rect();
    at(
        ui,
        Rect::from_min_max(Pos2::new(40.0, 0.0), Pos2::new(1240.0, metrics::HEADER_H)),
        |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 28.0;
                let zone = |v: i32| format!("Z{:02}", v + 1);
                ui.add(
                    Stepper::new(&mut s.zone, 0..=15)
                        .caption("ZONE")
                        .format(&zone)
                        .accent(true),
                );
                let oct = |v: i32| {
                    if v > 0 {
                        format!("+{v}")
                    } else {
                        v.to_string()
                    }
                };
                ui.add(
                    Stepper::new(&mut s.octave, -3..=3)
                        .caption("OCT")
                        .format(&oct),
                );
                ui.add(Readout::new("BPM", "120.0"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let skin = Skin::current(ui.ctx());
                    let _ = zerosize_ui::key_group(
                        ui,
                        &[
                            Key::Text("LCD"),
                            Key::Icon {
                                icon: Icon::Gear,
                                light: Some(skin.ink),
                            },
                            Key::Icon {
                                icon: Icon::Stop,
                                light: None,
                            },
                        ],
                    );
                });
            });
        },
    );
    let content = metrics::content_rect(screen);
    at(
        ui,
        Rect::from_min_size(content.min, vec2(content.width(), 220.0)),
        |ui| {
            let line = [
                [0.0, 0.0],
                [0.12, 1.0],
                [0.34, 0.72],
                [0.62, 0.72],
                [0.86, 0.0],
                [1.0, 0.0],
            ];
            let nodes = [line[1], line[2], line[4]];
            let _ = NodeGraph::new(&line, &nodes)
                .size(content.width(), 200.0)
                .show(ui);
        },
    );
    at(
        ui,
        Rect::from_min_size(
            Pos2::new(content.left(), content.top() + 240.0),
            vec2(content.width(), 140.0),
        ),
        |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let w = content.width() / 4.0;
                for (i, (name, v)) in ["ATTACK", "DECAY", "SUSTAIN", "RELEASE"]
                    .into_iter()
                    .zip(s.adsr.iter_mut())
                    .enumerate()
                {
                    let stored = if i == 1 { 40 } else { *v };
                    ui.allocate_ui_with_layout(
                        vec2(w, 140.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(w);
                            ui.add(Label::caption(name));
                            ui.add(Numeral::new(v, 0..=127).stored(stored).id_salt(name));
                        },
                    );
                }
            });
        },
    );
    at(
        ui,
        Rect::from_min_size(
            Pos2::new(content.left(), content.top() + 420.0),
            vec2(content.width(), 160.0),
        ),
        |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 64.0;
                ui.add(
                    Knob::new(&mut s.level, 0..=127)
                        .label("LEVEL")
                        .size(KnobSize::Medium)
                        .style(KnobStyle::Dot),
                );
                ui.add(
                    Knob::new(&mut s.pan, -64..=63)
                        .label("PAN")
                        .size(KnobSize::Medium)
                        .style(KnobStyle::Dot)
                        .origin(0)
                        .stored(0)
                        .signed(true),
                );
                let (slot, _) = ui.allocate_exact_size(vec2(92.0, 120.0), egui::Sense::hover());
                zerosize_ui::paint_empty_ring(
                    ui.painter(),
                    &Skin::current(ui.ctx()),
                    Pos2::new(slot.center().x, slot.top() + 44.0),
                    KnobSize::Medium,
                );
            });
        },
    );
    let pop = Popover::new("SETUP")
        .width(560.0)
        .show(ui.ctx(), Pos2::new(660.0, 560.0), |ui| {
            zerosize_ui::settings_row(ui, "BUFFER", 120.0, |ui| {
                ui.add(Switch::new(&mut s.dac, &["SMALL", "LARGE"]).size(300.0, metrics::ROW_H));
            });
            ui.add_space(12.0);
            zerosize_ui::settings_row(ui, "CHANNEL", 120.0, |ui| {
                ui.add(
                    zerosize_ui::NumberField::new(&mut s.beats, 1..=16, "ch")
                        .size(120.0, metrics::ROW_H),
                );
            });
            ui.add_space(12.0);
            zerosize_ui::settings_row(ui, "PACKAGE", 120.0, |ui| {
                ui.add(Button::new("CHOOSE…"));
            });
        });
    let _ = pop.close;
    at(ui, zerosize_ui::Chrome::Frame.tabbar(screen), |ui| {
        let mut tab = 3;
        ui.add(TabBar::new(
            &mut tab,
            &[
                "HOME", "PATCHES", "OSC", "AMP", "FX", "MATRIX", "SCOPE", "SETUP",
            ],
        ));
    });
}

const WAVES: [&str; 16] = [
    "SAW",
    "TRIANGLE",
    "SAW-TRI",
    "PULSE",
    "SQUARE",
    "SINE",
    "NOISE",
    "SAW 2",
    "SAW 3",
    "TRIANGLE 2",
    "SYNC",
    "FORMANT",
    "BELL",
    "ORGAN",
    "VOX",
    "DIGITAL",
];

#[expect(
    clippy::too_many_lines,
    reason = "a whole page, top to bottom, as a reference layout"
)]
/// A synth editor's parts: a stepper with its list open, a signal chain with oscillators on
/// the left, a delayed envelope, bipolar modulation sliders, sequencer steps, a program row
/// with a description, a field with a hint and a scaled meter.
fn synth(ui: &mut egui::Ui, s: &mut State, layers: &mut [&mut dyn Backdrop]) {
    let _ = zerosize_ui::faceplate_with(ui, 2, layers);
    let screen = ui.max_rect();
    let skin = Skin::current(ui.ctx());
    Stepper::set_list_open(ui.ctx(), "wave", true);
    at(
        ui,
        Rect::from_min_size(Pos2::ZERO, vec2(metrics::CANVAS_W, metrics::HEADER_H)),
        |ui| {
            let _ = Header::new("BLUEBOX")
                .status("OS FILES MISSING")
                .status_color(skin.accent)
                .show(
                    ui,
                    |ui| {
                        let wave = |v: i32| WAVES[v as usize].to_owned();
                        ui.add(
                            Stepper::new(&mut s.wave, 0..=15)
                                .caption("OSC 1")
                                .format(&wave)
                                .list(6)
                                .id_salt("wave"),
                        );
                    },
                    |ui| {
                        let w = Capsule::width_for(ui, "SEQ START")
                            .max(Capsule::width_for(ui, "SEQ STOP"));
                        let text = if s.seq { "SEQ STOP" } else { "SEQ START" };
                        ui.add(Capsule::new(&mut s.seq, text).width(w));
                    },
                );
        },
    );
    let content = metrics::content_rect(screen);
    let left = content.left();
    at(
        ui,
        Rect::from_min_max(
            Pos2::new(left, content.top() + 20.0),
            Pos2::new(content.right(), content.top() + 200.0),
        ),
        |ui| {
            let names = ["OSC 1", "OSC 2", "OSC 3", "OSC 4"];
            let details = ["SAW · 60", "PULSE · 40", "SINE · 0", "NOISE · 10"];
            let oscs: Vec<Node<'_>> = names
                .iter()
                .zip(details)
                .enumerate()
                .map(|(i, (n, d))| {
                    Node::new(n).detail(d).state(if i == 2 {
                        NodeState::Off
                    } else {
                        NodeState::On
                    })
                })
                .collect();
            let chain = [
                ("FILTER", "LP 24 · 2.1K"),
                ("VCA", "ENV 2"),
                ("FX", "DELAY"),
                ("OUT", "-6 DB"),
            ]
            .map(|(n, d)| Node::new(n).detail(d));
            let _ = SignalChain::new(&chain)
                .sources(&oscs, 2)
                .spacing(150.0)
                .show(ui);
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(left, content.top() + 220.0), vec2(520.0, 170.0)),
        |ui| {
            ui.add(Label::caption("ENV 1  ·  DADSR"));
            ui.add_space(10.0);
            ui.add(
                Envelope::new(30, 40, 60, 50)
                    .delay(20)
                    .proportional(30)
                    .sustain_max(100)
                    .baseline(true)
                    .size(520.0, 130.0),
            );
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(640.0, content.top() + 220.0), vec2(560.0, 170.0)),
        |ui| {
            let fmt = |v: i32| format!("{:+}", v - 99);
            let rows = [
                "LFO 1 → PITCH",
                "ENV 2 → CUTOFF",
                "MOD WHL → LFO 1",
                "VEL → AMP",
            ];
            for (i, (name, v)) in rows.iter().zip(s.mods.iter_mut()).enumerate() {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(220.0, Slider::HEIGHT),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_width(220.0);
                            ui.add(Label::caption(name));
                        },
                    );
                    ui.add(
                        Slider::new(v, 0..=198)
                            .origin(99)
                            .format(&fmt)
                            .track(220.0)
                            .id_salt(i),
                    );
                });
            }
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(640.0, content.top() + 340.0), vec2(560.0, 76.0)),
        |ui| {
            // Rows: fills, ties, a bar row, all past 16 dimmed.
            let cells = |r: usize, c: usize| match r {
                0 if c.is_multiple_of(4) => Cell::Fill(0.9),
                1 if c % 8 == 3 => Cell::Tie,
                2 if c.is_multiple_of(3) => Cell::Fill(0.5),
                3 if c.is_multiple_of(2) => Cell::Fill(0.3 + 0.02 * c as f32),
                4 => Cell::Bar(((c * 7) % 10) as f32 / 10.0),
                5 if c.is_multiple_of(8) => Cell::Fill(1.0),
                _ => Cell::Empty,
            };
            let rect = ui.max_rect();
            let _ = StepGrid::new(6, 32, &cells)
                .end(Some(16))
                .id_salt("arp")
                .show_at(ui, rect);
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(left, content.top() + 420.0), vec2(1200.0, 220.0)),
        |ui| {
            const WORDS: [(i32, &str); 1] = [(101, "RST")];
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let stored = [
                    80, 40, 60, 102, 90, 30, 50, 70, 100, 20, 102, 60, 85, 45, 30, 101,
                ];
                for (i, v) in s.steps.iter_mut().enumerate() {
                    let n = (i + 1).to_string();
                    ui.add(
                        StepBar::new(v, 0..=100)
                            .size(63.0, 150.0)
                            .number(&n)
                            .stored(stored[i])
                            .label(&WORDS)
                            .rest(102, "OFF")
                            .id_salt(i),
                    );
                }
            });
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(left, content.top() + 640.0), vec2(560.0, 100.0)),
        |ui| {
            let cols: &[(&str, f32)] = &[("#", 0.0), ("NAME", 56.0)];
            let _ = TableRow::new("001", &["GLASS PAD"], cols)
                .height(46.0)
                .detail("SLOW ATTACK · CHORUS")
                .selected(true)
                .show(ui);
            let _ = TableRow::new("002", &["SYNC LEAD"], cols)
                .height(46.0)
                .detail("MONO · GLIDE")
                .show(ui);
        },
    );
    at(
        ui,
        Rect::from_min_size(Pos2::new(640.0, content.top() + 644.0), vec2(560.0, 100.0)),
        |ui| {
            const TICKS: [f32; 6] = [-60.0, -40.0, -24.0, -12.0, -6.0, 0.0];
            ui.add(
                Field::editable(&mut s.folder)
                    .hint("FOLDER WITH THE OS FILES")
                    .width(560.0)
                    .height(metrics::BUTTON_H),
            );
            ui.add_space(18.0);
            ui.add(
                LevelMeter::new(-9.0)
                    .width(560.0)
                    .scale(|db| ((db.clamp(-60.0, 0.0) + 60.0) / 60.0).powf(1.6))
                    .peak(-4.0)
                    .hot(-6.0)
                    .thickness(4.0)
                    .ticks(&TICKS),
            );
        },
    );
    at(ui, zerosize_ui::Chrome::Frame.tabbar(screen), |ui| {
        let mut tab = 2;
        ui.add(TabBar::new(
            &mut tab,
            &[
                "HOME", "OSC", "SYNTH", "MOD", "SEQ", "FX", "PROGRAMS", "SETUP",
            ],
        ));
    });
}

/// A page: draws into the editor's root `Ui` with the state and backdrop layers.
type Page = fn(&mut egui::Ui, &mut State, &mut [&mut dyn Backdrop]);

fn render(skin: Skin, page: Page, scanlines: bool, path: &std::path::Path) {
    let mut state = State::default();
    let size = vec2(metrics::CANVAS_W, metrics::CANVAS_H);
    let image = support::render(skin, size, 1.0, |ui| {
        let mut wire = WireBox { t: 0.0 };
        let mut lines = Scanlines::default();
        if scanlines {
            page(ui, &mut state, &mut [&mut wire, &mut lines]);
        } else {
            page(ui, &mut state, &mut [&mut wire]);
        }
        let design = (metrics::CANVAS_W as u32, metrics::CANVAS_H as u32);
        let _ = zerosize_ui::window::resize_grip(ui, design, design, 1.0);
    });
    image.save(path);
}

fn main() {
    let dir = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "target/snapshots".into()),
    );
    std::fs::create_dir_all(&dir).expect("create output dir");
    let custom = Skin::from_hex(0x16241A, 0xE6F0DC, 0xF5B400);
    // VXT keeps its own, darker neutrals.
    let vxt = Skin::STUDIO.with_neutrals(zerosize_ui::Neutrals {
        ink_2: 0.564,
        ink_3: 0.564,
        line_hi: 0.2115,
        ink_off: 0.2996,
        grid: 0.1498,
        line: 0.141,
        press: 0.0352,
        field: 0.0705,
        well: 0.0132,
    });
    let shots: [(&str, Skin, Page, bool); 10] = [
        ("home-studio", Skin::STUDIO, home, false),
        ("home-blueprint", Skin::BLUEPRINT, home, true),
        ("home-silver", Skin::SILVER, home, false),
        ("home-custom", custom, home, false),
        ("play-studio", Skin::STUDIO, play, false),
        ("play-silver", Skin::SILVER, play, false),
        ("bank-studio", Skin::STUDIO, bank, false),
        ("edit-studio", Skin::STUDIO, edit, false),
        ("edit-vxt", vxt, edit, false),
        ("synth-blueprint", Skin::BLUEPRINT, synth, true),
    ];
    for (name, skin, page, scanlines) in shots {
        let path = dir.join(format!("{name}.png"));
        render(skin, page, scanlines, &path);
        println!("{}", path.display());
    }
}
