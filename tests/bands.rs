//! The bands behind the header and the tab bar, with one hairline at each.

use egui::{Color32, Context, Pos2, RawInput, Rect, Shape, UiBuilder, vec2};
use zerosize_ui::{Chrome, Skin, TabBar, chrome_with, metrics};

const SCREEN: Rect =
    Rect::from_min_max(Pos2::ZERO, Pos2::new(metrics::CANVAS_W, metrics::CANVAS_H));

/// The shapes of a page's chrome with its tab bar.
fn page(chrome: Chrome, skin: Skin) -> Vec<Shape> {
    let ctx = Context::default();
    zerosize_ui::install(&ctx, skin);
    let mut tab = 0;
    let mut out = Vec::new();
    for _ in 0..2 {
        let raw = RawInput {
            screen_rect: Some(SCREEN),
            ..RawInput::default()
        };
        let mut frame = ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let plate = chrome_with(ui, chrome, 0, &mut []);
                    assert_eq!(plate, chrome.plate(SCREEN));
                    ui.scope_builder(UiBuilder::new().max_rect(chrome.tabbar(SCREEN)), |ui| {
                        ui.add(TabBar::new(&mut tab, &["HOME", "SETUP"]));
                    });
                });
        });
        frame.textures_delta.clear();
        out = frame.shapes.into_iter().map(|s| s.shape).collect();
    }
    out
}

#[test]
fn both_chromes_draw_bands_and_one_line_at_each() {
    for skin in [Skin::STUDIO, Skin::BLUEPRINT, Skin::SILVER] {
        for chrome in [Chrome::Frame, Chrome::Rules] {
            let shapes = page(chrome, skin);
            let bands: Vec<Rect> = shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect(r) if r.fill == skin.band() => Some(r.rect),
                    _ => None,
                })
                .collect();
            let footer = SCREEN.bottom() - metrics::TABBAR_FROM_BOTTOM;
            assert_eq!(
                bands,
                [
                    Rect::from_min_size(Pos2::ZERO, vec2(SCREEN.width(), metrics::HEADER_H)),
                    Rect::from_min_max(Pos2::new(0.0, footer), SCREEN.max),
                ]
            );
            let lines: Vec<[Pos2; 2]> = shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::LineSegment { points, .. } => Some(*points),
                    _ => None,
                })
                .collect();
            let across = |y| [Pos2::new(0.0, y), Pos2::new(SCREEN.right(), y)];
            assert_eq!(
                lines,
                [across(metrics::HEADER_H - 0.5), across(footer + 0.5)],
                "{chrome:?}"
            );
            let framed = shapes
                .iter()
                .any(|s| matches!(s, Shape::Rect(r) if r.stroke.color != Color32::TRANSPARENT && r.stroke.width > 0.0));
            assert!(!framed, "{chrome:?} draws no frame");
        }
    }
}
