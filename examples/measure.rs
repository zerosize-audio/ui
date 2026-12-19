//! Measures where text and controls land, in pixels, so layout rules are checked by numbers.
//!
//! ```sh
//! cargo run --release --example measure
//! ```

mod support;

use egui::{Align2, Pos2, vec2};
use zerosize_ui::{Skin, Type, paint_tracked};

/// Ink rows (any channel brighter than `t`) inside x range, at 4 px per point.
fn ink_rows(img: &support::Image, x0: usize, x1: usize, t: u8) -> Option<(f32, f32)> {
    let rows: Vec<usize> = (0..img.h)
        .filter(|&y| (x0..x1).any(|x| img.at(x, y).iter().any(|&c| c > t)))
        .collect();
    Some((
        *rows.first()? as f32 / 4.0,
        (*rows.last()? + 1) as f32 / 4.0,
    ))
}

fn main() {
    rows();
    let styles = [
        ("CAPTION", Type::CAPTION),
        ("BUTTON", Type::BUTTON),
        ("TAB", Type::TAB),
        ("READOUT", Type::READOUT),
        ("VALUE_XL", Type::VALUE_XL),
        ("TITLE", Type::TITLE),
    ];
    println!(
        "caps 'HXE' drawn with CENTER anchor at y = 50 (cap drop applied): caps top / bottom / centre"
    );
    for (name, style) in styles {
        let img = support::render(Skin::STUDIO, vec2(300.0, 100.0), 4.0, |ui| {
            paint_tracked(
                ui.painter(),
                Pos2::new(20.0, 50.0),
                Align2::LEFT_CENTER,
                "HXE",
                style,
                Skin::STUDIO.ink,
            );
        });
        if let Some((top, bot)) = ink_rows(&img, 0, img.w, 80) {
            println!(
                "  {name:9} {:5.1} pt: top {top:6.2} bottom {bot:6.2} centre {:6.2} (off {:+.2})",
                style.size,
                f32::midpoint(top, bot),
                f32::midpoint(top, bot) - 50.0
            );
        }
    }
}

/// Lowest and highest ink rows (in points) inside a rect, at 4 px per point.
fn ink_in(img: &support::Image, r: egui::Rect, t: u8) -> Option<(f32, f32)> {
    let (x0, x1) = (
        (r.left() * 4.0) as usize,
        ((r.right() * 4.0) as usize).min(img.w),
    );
    let (y0, y1) = (
        (r.top() * 4.0).max(0.0) as usize,
        ((r.bottom() * 4.0) as usize).min(img.h),
    );
    let rows: Vec<usize> = (y0..y1)
        .filter(|&y| (x0..x1).any(|x| img.at(x, y).iter().any(|&c| c > t)))
        .collect();
    Some((
        *rows.first()? as f32 / 4.0,
        (*rows.last()? + 1) as f32 / 4.0,
    ))
}

#[expect(clippy::too_many_lines, reason = "one measurement report")]
fn rows() {
    use std::cell::RefCell;
    use zerosize_ui::{AmountSlider, Button, Header, Knob, Mark, Readout, Segment};
    let rects: RefCell<Vec<(&str, egui::Rect)>> = RefCell::new(Vec::new());
    let img = support::render(Skin::STUDIO, vec2(1280.0, 400.0), 4.0, |ui| {
        rects.borrow_mut().clear();
        let (mut seg, mut amt, mut v) = (0, 0.25_f32, 62);
        Header::new("PLUGIN").status("RUNNING · 2.49× RT").show(
            ui,
            |ui| {
                rects.borrow_mut().push((
                    "readout PROG A·01",
                    ui.add(Readout::new("PROG", "A·01")).rect,
                ));
                rects.borrow_mut().push((
                    "segment SYNC HOST INT",
                    ui.add(
                        Segment::new(&mut seg, &["HOST", "INT"])
                            .caption("SYNC")
                            .mark(Mark::Accent)
                            .gap(10.0),
                    )
                    .rect,
                ));
            },
            |ui| {
                rects
                    .borrow_mut()
                    .push(("button PANIC", ui.add(Button::new("PANIC")).rect));
            },
        );
        ui.add_space(40.0);
        ui.horizontal(|ui| {
            rects
                .borrow_mut()
                .push(("amount slider", ui.add(AmountSlider::new(&mut amt)).rect));
            rects
                .borrow_mut()
                .push(("button RANDOM", ui.add(Button::new("RANDOM")).rect));
        });
        ui.add_space(20.0);
        rects.borrow_mut().push((
            "knob E1 CUTOFF",
            ui.add(Knob::new(&mut v, 0..=127).label("CUTOFF").slot("E1"))
                .rect,
        ));
    });
    let r = rects.borrow();
    println!("\nheader row (centre y = 30): text ink bottom (≈ baseline) per item");
    let status_x = r
        .iter()
        .find(|x| x.0.starts_with("segment"))
        .map_or(0.0, |x| x.1.right());
    for (name, rect) in r.iter().take(3) {
        if let Some((t, b)) = ink_in(&img, *rect, 60) {
            println!(
                "  {name:26} ink {t:6.2}..{b:6.2}  rect centre {:6.2}  right edge {:7.2}",
                rect.center().y,
                rect.right()
            );
        }
    }
    let status = egui::Rect::from_min_max(
        egui::pos2(status_x + 30.0, 0.0),
        egui::pos2(status_x + 300.0, 60.0),
    );
    if let Some((t, b)) = ink_in(&img, status, 60) {
        println!("  {:26} ink {t:6.2}..{b:6.2}", "status RUNNING");
    }
    for (name, rect) in r.iter().skip(3) {
        println!(
            "  {name:26} rect {:7.2},{:7.2} .. {:7.2},{:7.2}  centre y {:6.2}",
            rect.left(),
            rect.top(),
            rect.right(),
            rect.bottom(),
            rect.center().y
        );
    }
    let knob = r.iter().find(|x| x.0.starts_with("knob")).expect("knob").1;
    if let Some((t, b)) = ink_in(
        &img,
        egui::Rect::from_min_max(knob.min, egui::pos2(knob.right(), knob.top() + 18.0)),
        60,
    ) {
        println!(
            "  knob slot caps {t:.2}..{b:.2} centre {:.2}; ring top {:.2} -> {:.2} above",
            f32::midpoint(t, b),
            knob.top() + 27.5,
            knob.top() + 27.5 - f32::midpoint(t, b)
        );
    }
    if let Some((t, b)) = ink_in(
        &img,
        egui::Rect::from_min_max(egui::pos2(knob.left(), knob.bottom() - 20.0), knob.max),
        60,
    ) {
        let ring_bottom = knob.top() + 27.5 + 112.0;
        println!(
            "  knob caption caps {t:.2}..{b:.2} centre {:.2}; ring bottom {ring_bottom:.2} -> {:.2} below",
            f32::midpoint(t, b),
            f32::midpoint(t, b) - ring_bottom
        );
    }
}
