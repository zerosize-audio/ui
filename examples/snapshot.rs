//! Renders a HOME page built from the kit, in every preset, to PNG files: no window or GPU
//! needed (a small software rasterizer draws egui's own tessellated output).
//!
//! ```sh
//! cargo run --release --example snapshot -- target/snapshots
//! ```

use std::collections::HashMap;

use egui::{Color32, Context, Pos2, Rect, TextureId, UiBuilder, epaint, vec2};
use zerosize_ui::{
    AmountSlider, Backdrop, Bar, Button, Capsule, Header, Icon, Knob, Label, LevelMeter, Mark,
    Node, NodeLayout, NodeState, Pad, PadState, Peaks, Readout, Scanlines, Segment, Skin, SliceRow,
    Switch, TabBar, Waveform, metrics, nav_switch, patch_stepper, signal_chain,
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
    at(
        ui,
        Rect::from_min_max(
            Pos2::new(plate.left(), plate.bottom() - metrics::TABBAR_H),
            plate.right_bottom(),
        ),
        |ui| {
            ui.add(TabBar::new(
                &mut s.page,
                &[
                    "HOME", "PROGRAMS", "OSC", "FILTER", "AMP", "MOD", "FX", "SETUP",
                ],
            ));
        },
    );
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
    let plate = zerosize_ui::faceplate_with(ui, 0, layers);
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
                            .id_salt(("play", i)),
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
    at(
        ui,
        Rect::from_min_max(
            Pos2::new(plate.left(), plate.bottom() - metrics::TABBAR_H),
            plate.right_bottom(),
        ),
        |ui| {
            ui.add(TabBar::new(
                &mut s.tab,
                &["PLAY", "BANK", "SEQUENCE", "SETUP"],
            ));
        },
    );
    let _ = skin;
}

#[expect(
    clippy::too_many_lines,
    reason = "a whole page, top to bottom, as a reference layout"
)]
/// Digicore's BANK page: list with reorder arrows, waveform with crop, fields and switch.
fn bank(ui: &mut egui::Ui, s: &mut State, layers: &mut [&mut dyn Backdrop]) {
    let plate = zerosize_ui::faceplate_with(ui, 1, layers);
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
            ui.horizontal(|ui| {
                ui.add(
                    Label::caption("02")
                        .style(zerosize_ui::Type::TITLE.sized(64.0))
                        .ink(),
                );
                ui.add(
                    Label::title("tape-shuffle-120").style(zerosize_ui::Type::TITLE.sized(34.0)),
                );
            });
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
    at(
        ui,
        Rect::from_min_max(
            Pos2::new(plate.left(), plate.bottom() - metrics::TABBAR_H),
            plate.right_bottom(),
        ),
        |ui| {
            let mut tab = 1;
            ui.add(TabBar::new(
                &mut tab,
                &["PLAY", "BANK", "SEQUENCE", "SETUP"],
            ));
        },
    );
}

// ---------------------------------------------------------------- software rasterizer

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn blend(&mut self, x: usize, y: usize, src: [f32; 4]) {
        let d = &mut self.px[y * self.w + x];
        for k in 0..4 {
            d[k] = src[k] + d[k] * (1.0 - src[3]);
        }
    }

    fn triangle(&mut self, v: [&epaint::Vertex; 3], tex: &Texture, clip: Rect) {
        let [a, b, c] = v.map(|v| v.pos);
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area.abs() < 1e-6 {
            return;
        }
        let x0 = a.x.min(b.x).min(c.x).max(clip.left()).max(0.0).floor() as usize;
        let x1 =
            (a.x.max(b.x)
                .max(c.x)
                .min(clip.right())
                .min(self.w as f32)
                .ceil() as usize)
                .min(self.w);
        let y0 = a.y.min(b.y).min(c.y).max(clip.top()).max(0.0).floor() as usize;
        let y1 =
            (a.y.max(b.y)
                .max(c.y)
                .min(clip.bottom())
                .min(self.h as f32)
                .ceil() as usize)
                .min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let p = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((b.x - p.x) * (c.y - p.y) - (b.y - p.y) * (c.x - p.x)) / area;
                let w1 = ((c.x - p.x) * (a.y - p.y) - (c.y - p.y) * (a.x - p.x)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let lerp =
                    |f: &dyn Fn(&epaint::Vertex) -> f32| w0 * f(v[0]) + w1 * f(v[1]) + w2 * f(v[2]);
                let t = tex.sample(lerp(&|v| v.uv.x), lerp(&|v| v.uv.y));
                let col: [f32; 4] = std::array::from_fn(|k| {
                    lerp(&|v| f32::from(v.color.to_array()[k]) / 255.0) * t[k]
                });
                self.blend(x, y, col);
            }
        }
    }
}

struct Texture {
    w: usize,
    h: usize,
    px: Vec<Color32>,
}

impl Texture {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = ((u * self.w as f32) as usize).min(self.w - 1);
        let y = ((v * self.h as f32) as usize).min(self.h - 1);
        self.px[y * self.w + x]
            .to_array()
            .map(|c| f32::from(c) / 255.0)
    }
}

/// A page: draws into the editor's root `Ui` with the state and backdrop layers.
type Page = fn(&mut egui::Ui, &mut State, &mut [&mut dyn Backdrop]);

fn render(skin: Skin, page: Page, scanlines: bool, path: &std::path::Path) {
    let ctx = Context::default();
    zerosize_ui::install(&ctx, skin);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(metrics::CANVAS_W, metrics::CANVAS_H));
    let mut state = State::default();
    let mut textures: HashMap<TextureId, Texture> = HashMap::new();
    let mut last = None;
    for frame in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(f64::from(frame) * 0.1),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let mut wire = WireBox { t: 0.0 };
                    let mut lines = Scanlines::default();
                    if scanlines {
                        page(ui, &mut state, &mut [&mut wire, &mut lines]);
                    } else {
                        page(ui, &mut state, &mut [&mut wire]);
                    }
                });
        });
        for (id, delta) in &out.textures_delta.set {
            let (w, h) = (delta.image.width(), delta.image.height());
            let px: Vec<Color32> = match &delta.image {
                egui::ImageData::Color(img) => img.pixels.clone(),
                egui::ImageData::Font(img) => img.srgba_pixels(None).collect(),
            };
            match delta.pos {
                None => {
                    textures.insert(*id, Texture { w, h, px });
                }
                Some([ox, oy]) => {
                    let t = textures
                        .get_mut(id)
                        .expect("partial update of a known texture");
                    for y in 0..h {
                        t.px[(oy + y) * t.w + ox..(oy + y) * t.w + ox + w]
                            .copy_from_slice(&px[y * w..(y + 1) * w]);
                    }
                }
            }
        }
        last = Some(out);
    }
    let out = last.expect("rendered at least one frame");
    let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
    let (w, h) = (metrics::CANVAS_W as usize, metrics::CANVAS_H as usize);
    let g = skin.ground.to_array().map(|c| f32::from(c) / 255.0);
    let mut canvas = Canvas {
        w,
        h,
        px: vec![g; w * h],
    };
    for p in prims {
        if let epaint::Primitive::Mesh(mesh) = p.primitive {
            let tex = &textures[&mesh.texture_id];
            for tri in mesh.indices.chunks_exact(3) {
                canvas.triangle(
                    [
                        &mesh.vertices[tri[0] as usize],
                        &mesh.vertices[tri[1] as usize],
                        &mesh.vertices[tri[2] as usize],
                    ],
                    tex,
                    p.clip_rect,
                );
            }
        }
    }
    let bytes: Vec<u8> = canvas
        .px
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8))
        .collect();
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header()
        .and_then(|mut wr| wr.write_image_data(&bytes))
        .expect("write png");
}

fn main() {
    let dir = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "target/snapshots".into()),
    );
    std::fs::create_dir_all(&dir).expect("create output dir");
    let custom = Skin::from_hex(0x16241A, 0xE6F0DC, 0xF5B400);
    let shots: [(&str, Skin, Page, bool); 7] = [
        ("home-studio", Skin::STUDIO, home, false),
        ("home-blueprint", Skin::BLUEPRINT, home, true),
        ("home-silver", Skin::SILVER, home, false),
        ("home-custom", custom, home, false),
        ("play-studio", Skin::STUDIO, play, false),
        ("play-silver", Skin::SILVER, play, false),
        ("bank-studio", Skin::STUDIO, bank, false),
    ];
    for (name, skin, page, scanlines) in shots {
        let path = dir.join(format!("{name}.png"));
        render(skin, page, scanlines, &path);
        println!("{}", path.display());
    }
}
