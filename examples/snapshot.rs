//! Renders a HOME page built from the kit, in every preset, to PNG files: no window or GPU
//! needed (a small software rasterizer draws egui's own tessellated output).
//!
//! ```sh
//! cargo run --release --example snapshot -- target/snapshots
//! ```

use std::collections::HashMap;

use egui::{Color32, Context, Pos2, Rect, TextureId, UiBuilder, epaint, vec2};
use zerosize_ui::{
    AmountSlider, Button, Capsule, Header, Icon, Knob, Label, Node, NodeLayout, NodeState, Readout,
    Segment, Skin, TabBar, faceplate, metrics, patch_stepper, signal_chain,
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
        }
    }
}

const ENCODERS: [&str; 8] = [
    "CUTOFF", "ENV AMT", "RESO", "ATTACK", "DECAY", "RELEASE", "DELAY", "VOLUME",
];

fn at(ui: &mut egui::Ui, rect: Rect, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(UiBuilder::new().max_rect(rect), add);
}

#[expect(clippy::too_many_lines, reason = "a whole page, top to bottom, as a reference layout")]
/// The HOME page, laid out absolutely on the 1280 × 960 canvas as the plugins do.
fn home(ui: &mut egui::Ui, s: &mut State) {
    let plate = faceplate(ui);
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

fn render(skin: Skin, path: &std::path::Path) {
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
                .show(ctx, |ui| home(ui, &mut state));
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
    for (name, skin) in [
        ("studio", Skin::STUDIO),
        ("blueprint", Skin::BLUEPRINT),
        ("silver", Skin::SILVER),
        ("custom", Skin::from_hex(0x16241A, 0xE6F0DC, 0xF5B400)),
    ] {
        let path = dir.join(format!("home-{name}.png"));
        render(skin, &path);
        println!("{}", path.display());
    }
}
