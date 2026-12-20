//! Shared by the examples: run egui frames headless and rasterize its output to RGB.

use std::collections::HashMap;

use egui::{Color32, Context, Pos2, Rect, TextureId, epaint};
use zerosize_ui::Skin;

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

/// An RGB image.
#[allow(dead_code, reason = "each example uses part of the support module")]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

#[allow(dead_code, reason = "each example uses part of the support module")]
impl Image {
    pub fn save(&self, path: &std::path::Path) {
        let file = std::fs::File::create(path).expect("create png");
        let mut enc =
            png::Encoder::new(std::io::BufWriter::new(file), self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header()
            .and_then(|mut wr| wr.write_image_data(&self.rgb))
            .expect("write png");
    }

    /// The pixel at `(x, y)`.
    pub fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
}

/// Run three frames of `draw` on a `size`-point screen at `ppp` pixels per point with
/// `skin` installed, and rasterize the last.
pub fn render(
    skin: Skin,
    size: egui::Vec2,
    ppp: f32,
    mut draw: impl FnMut(&mut egui::Ui),
) -> Image {
    let ctx = Context::default();
    zerosize_ui::install(&ctx, skin);
    ctx.set_pixels_per_point(ppp);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    let mut textures: HashMap<TextureId, Texture> = HashMap::new();
    let mut last = None;
    for frame in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(f64::from(frame) * 0.1),
            viewports: std::iter::once((
                egui::ViewportId::ROOT,
                egui::ViewportInfo {
                    native_pixels_per_point: Some(ppp),
                    ..Default::default()
                },
            ))
            .collect(),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| draw(ui));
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
    let (w, h) = ((size.x * ppp) as usize, (size.y * ppp) as usize);
    let g = skin.ground.to_array().map(|c| f32::from(c) / 255.0);
    let mut canvas = Canvas {
        w,
        h,
        px: vec![g; w * h],
    };
    for p in prims {
        if let epaint::Primitive::Mesh(mesh) = p.primitive {
            let tex = &textures[&mesh.texture_id];
            let clip = Rect::from_min_max(p.clip_rect.min * ppp, p.clip_rect.max * ppp);
            let mut mesh = mesh;
            for v in &mut mesh.vertices {
                v.pos = Pos2::new(v.pos.x * ppp, v.pos.y * ppp);
            }
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v = [
                    &mesh.vertices[tri[0] as usize],
                    &mesh.vertices[tri[1] as usize],
                    &mesh.vertices[tri[2] as usize],
                ];
                canvas.triangle(v, tex, clip);
            }
        }
    }
    let rgb = canvas
        .px
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8))
        .collect();
    Image { w, h, rgb }
}
