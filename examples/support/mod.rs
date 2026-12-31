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
        // Corners on a 1/256 px grid, as on a GPU: exact edge tests, so a pixel centred on the
        // edge two triangles share belongs to one of them, not to neither.
        let snap = |p: Pos2| [p.x, p.y].map(|v| (v * 256.0).round() as i64);
        let edge = |p: [i64; 2], q: [i64; 2], r: [i64; 2]| {
            (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        };
        let area = edge(snap(v[0].pos), snap(v[1].pos), snap(v[2].pos));
        if area == 0 {
            return;
        }
        let v = if area < 0 { [v[0], v[2], v[1]] } else { v };
        let [a, b, c] = v.map(|v| v.pos);
        let [sa, sb, sc] = [a, b, c].map(snap);
        let area = area.abs() as f32;
        // A top or left edge owns the centres on it.
        let covers = |p: [i64; 2], q: [i64; 2], e: i64| {
            e > 0 || e == 0 && (q[1] < p[1] || q[1] == p[1] && q[0] > p[0])
        };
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
                let p = [x, y].map(|v| (v as f32 * 256.0) as i64 + 128);
                let (e0, e1, e2) = (edge(sb, sc, p), edge(sc, sa, p), edge(sa, sb, p));
                if !(covers(sb, sc, e0) && covers(sc, sa, e1) && covers(sa, sb, e2)) {
                    continue;
                }
                let [w0, w1, w2] = [e0, e1, e2].map(|e| e as f32 / area);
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
    nearest: bool,
}

impl Texture {
    /// The colour at `(u, v)`, filtered as the GPU would: egui samples its font atlas linearly.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u * self.w as f32, v * self.h as f32);
        if self.nearest {
            return self.texel(x, y);
        }
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let [a, b, c, d] = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
            .map(|(dx, dy)| self.texel(x0 + dx, y0 + dy));
        std::array::from_fn(|k| {
            egui::lerp(
                egui::lerp(a[k]..=b[k], fx)..=egui::lerp(c[k]..=d[k], fx),
                fy,
            )
        })
    }

    /// The texel holding `(x, y)`, clamped to the edge.
    fn texel(&self, x: f32, y: f32) -> [f32; 4] {
        let x = (x as usize).min(self.w - 1);
        let y = (y as usize).min(self.h - 1);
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
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| draw(ui));
        });
        for (id, delta) in out
            .textures_delta
            .set
            .iter()
            .flat_map(|(id, deltas)| deltas.iter().map(move |delta| (id, delta)))
        {
            let (w, h) = (delta.image.width(), delta.image.height());
            let px: Vec<Color32> = match &delta.image {
                egui::ImageData::Color(img) => img.pixels.clone(),
            };
            match delta.pos {
                None => {
                    let nearest = delta.options.magnification == egui::TextureFilter::Nearest;
                    textures.insert(*id, Texture { w, h, px, nearest });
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
        out.textures_delta.clear();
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
