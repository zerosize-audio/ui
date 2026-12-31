//! Drives real egui frames through the controls a synth editor needs: a bipolar slider, a
//! sequencer step, typed knobs and a few options of the data and navigation widgets.

use egui::{
    Color32, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    Shape, vec2,
};
use zerosize_ui::{
    Capsule, ChainHit, Envelope, Field, Header, Knob, LevelMeter, Node, NodeLayout, SignalChain,
    Skin, Slider, StepBar, TableRow,
};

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
    ) -> FullOutput {
        events.insert(0, Event::ModifiersChanged(modifiers));
        let raw = RawInput {
            time: Some(self.time),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640.0, 480.0))),
            ..RawInput::default()
        };
        self.time += 0.05;
        let mut out = self.ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| draw(ui));
        });
        out.textures_delta.clear();
        out
    }

    fn idle(&mut self, draw: impl FnMut(&mut egui::Ui)) -> FullOutput {
        self.frame(vec![], Modifiers::NONE, draw)
    }
}

fn press(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    button(pos, PointerButton::Primary, pressed, modifiers)
}

fn button(pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    }
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// One press and release at `p`, then a long gap so the next click is never a double-click.
fn click(s: &mut Screen, p: Pos2, mut draw: impl FnMut(&mut egui::Ui)) {
    s.frame(
        vec![Event::PointerMoved(p), press(p, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    s.frame(
        vec![press(p, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    s.time += 1.0;
}

/// An Alt-click at `p`.
fn alt_click(s: &mut Screen, p: Pos2, mut draw: impl FnMut(&mut egui::Ui)) {
    s.frame(
        vec![Event::PointerMoved(p), press(p, true, Modifiers::ALT)],
        Modifiers::ALT,
        &mut draw,
    );
    s.frame(
        vec![press(p, false, Modifiers::ALT)],
        Modifiers::ALT,
        &mut draw,
    );
    s.time += 1.0;
}

/// A right-click at `p`.
fn right_click(s: &mut Screen, p: Pos2, mut draw: impl FnMut(&mut egui::Ui)) {
    let b = PointerButton::Secondary;
    s.frame(
        vec![Event::PointerMoved(p), button(p, b, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    s.frame(
        vec![button(p, b, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    s.time += 1.0;
}

/// Type `text` into the open field and press Enter.
fn type_in(s: &mut Screen, text: &str, mut draw: impl FnMut(&mut egui::Ui)) {
    s.frame(vec![Event::Text(text.into())], Modifiers::NONE, &mut draw);
    s.frame(vec![key(Key::Enter)], Modifiers::NONE, &mut draw);
    s.time += 1.0;
}

/// Two quick clicks at `p`: a double-click.
fn double_click(s: &mut Screen, p: Pos2, mut draw: impl FnMut(&mut egui::Ui)) {
    for _ in 0..2 {
        s.frame(
            vec![Event::PointerMoved(p), press(p, true, Modifiers::NONE)],
            Modifiers::NONE,
            &mut draw,
        );
        s.frame(
            vec![press(p, false, Modifiers::NONE)],
            Modifiers::NONE,
            &mut draw,
        );
    }
}

/// The texts drawn, each with its rect and colour; glyphs of tracked text on one line and in
/// one colour, at most a letter spacing apart, read back as one text.
fn texts(out: &FullOutput) -> Vec<(String, Rect, Color32)> {
    fn walk(shape: &Shape, out: &mut Vec<Option<(String, Rect, Color32)>>) {
        match shape {
            Shape::Text(t) => out.push(Some((
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
                t.fallback_color,
            ))),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => out.push(None),
        }
    }
    let mut pieces = Vec::new();
    for s in &out.shapes {
        walk(&s.shape, &mut pieces);
    }
    let mut joined: Vec<(String, Rect, Color32)> = Vec::new();
    let mut joinable = false;
    for p in pieces {
        let Some((t, r, c)) = p else {
            joinable = false;
            continue;
        };
        if joinable
            && let Some(last) = joined.last_mut()
            && last.2 == c
            && (last.1.center().y - r.center().y).abs() < 0.5
            && (-2.5..=5.5).contains(&(r.min.x - last.1.max.x))
        {
            last.0.push_str(&t);
            last.1 = last.1.union(r);
            continue;
        }
        joined.push((t, r, c));
        joinable = true;
    }
    joined
}

fn find(out: &FullOutput, text: &str) -> Option<(Rect, Color32)> {
    texts(out)
        .into_iter()
        .rfind(|(t, ..)| t == text)
        .map(|(_, r, c)| (r, c))
}

/// A modulation amount: -99..=99 stored as 0..=198 around 99, read with a sign.
fn amount(ui: &mut egui::Ui, v: &mut i32) -> egui::Response {
    let fmt = |v: i32| format!("{:+}", v - 99);
    let parse = |t: &str| t.trim().parse::<i32>().ok().map(|n| n + 99);
    ui.add(
        Slider::new(v, 0..=198)
            .origin(99)
            .format(&fmt)
            .parse(&parse)
            .id_salt("amount"),
    )
}

#[test]
fn a_slider_sets_from_the_track_resets_to_its_origin_and_types() {
    let mut s = Screen::new();
    let mut v = 99;
    let mut rect = Rect::NOTHING;
    s.idle(|ui| rect = amount(ui, &mut v).rect);
    assert_eq!(
        rect.size(),
        vec2(
            Slider::TRACK + Slider::GAP + Slider::READOUT,
            Slider::HEIGHT
        )
    );
    let y = rect.center().y;
    // Three quarters along the track.
    click(
        &mut s,
        Pos2::new(rect.left() + 0.75 * Slider::TRACK, y),
        |ui| {
            let _ = amount(ui, &mut v);
        },
    );
    assert!((147..=150).contains(&v), "{v}");
    let out = s.idle(|ui| {
        let _ = amount(ui, &mut v);
    });
    let shown = format!("{:+}", v - 99);
    let (r, c) = find(&out, &shown).expect("the readout");
    assert_eq!(c, Skin::STUDIO.ink);
    assert!(r.right() <= rect.right() && r.left() > rect.left() + Slider::TRACK);
    // Alt-click: back to the origin.
    alt_click(&mut s, Pos2::new(rect.left() + 10.0, y), |ui| {
        let _ = amount(ui, &mut v);
    });
    assert_eq!(v, 99);
    // Double-click the value, type a signed amount: read by the parser and clamped.
    let at = Pos2::new(rect.right() - 10.0, y);
    double_click(&mut s, at, |ui| {
        let _ = amount(ui, &mut v);
    });
    type_in(&mut s, "-20", |ui| {
        let _ = amount(ui, &mut v);
    });
    assert_eq!(v, 79);
    double_click(&mut s, at, |ui| {
        let _ = amount(ui, &mut v);
    });
    type_in(&mut s, "500", |ui| {
        let _ = amount(ui, &mut v);
    });
    assert_eq!(v, 198);
}

/// A sequencer step: a level 0..=100, then 101 (reset, a word) and 102 (rest, dimmed).
fn step(ui: &mut egui::Ui, v: &mut i32) -> egui::Response {
    const WORDS: [(i32, &str); 1] = [(101, "RST")];
    ui.add(
        StepBar::new(v, 0..=100)
            .size(40.0, 200.0)
            .number("3")
            .stored(20)
            .label(&WORDS)
            .rest(102, "OFF")
            .id_salt("step"),
    )
}

#[test]
fn a_step_bar_sets_from_its_height_rests_resets_and_types() {
    let mut s = Screen::new();
    let mut v = 20;
    let mut rect = Rect::NOTHING;
    let out = s.idle(|ui| rect = step(ui, &mut v).rect);
    assert_eq!(rect.size(), vec2(40.0, 200.0 + 2.0 * StepBar::TEXT_H));
    assert!(find(&out, "3").is_some(), "the step number");
    assert_eq!(find(&out, "20").expect("the value").1, Skin::STUDIO.ink);
    let boxed = Rect::from_min_size(rect.min + vec2(0.0, StepBar::TEXT_H), vec2(40.0, 200.0));
    // A click a quarter up the box.
    click(
        &mut s,
        Pos2::new(boxed.center().x, boxed.bottom() - 50.0),
        |ui| {
            let _ = step(ui, &mut v);
        },
    );
    assert!((24..=26).contains(&v), "{v}");
    // Right-click rests; the rest word is drawn dimmed. Right-click again leaves it.
    right_click(&mut s, boxed.center(), |ui| {
        let _ = step(ui, &mut v);
    });
    assert_eq!(v, 102);
    let out = s.idle(|ui| {
        let _ = step(ui, &mut v);
    });
    assert_eq!(
        find(&out, "OFF").expect("rest word").1,
        Skin::STUDIO.ink_3()
    );
    right_click(&mut s, boxed.center(), |ui| {
        let _ = step(ui, &mut v);
    });
    assert_eq!(v, 50, "back to the middle");
    // Alt-click: the stored value.
    alt_click(&mut s, boxed.center(), |ui| {
        let _ = step(ui, &mut v);
    });
    assert_eq!(v, 20);
    // A double-click keeps the value from before it and types; a word reads as its value.
    double_click(&mut s, boxed.center(), |ui| {
        let _ = step(ui, &mut v);
    });
    assert_eq!(v, 20, "the double-click's press does not move the bar");
    type_in(&mut s, "rst", |ui| {
        let _ = step(ui, &mut v);
    });
    assert_eq!(v, 101);
    let out = s.idle(|ui| {
        let _ = step(ui, &mut v);
    });
    assert_eq!(find(&out, "RST").expect("label").1, Skin::STUDIO.ink);
}

/// The knob's ring centre: allocated at the panel's top-left, slot line then ring.
const KNOB_CENTRE: Pos2 = Pos2::new(58.0, 25.0 + 56.0);

#[test]
fn a_knob_reads_typed_text_with_its_parser_and_shows_values_past_its_range() {
    let mut s = Screen::new();
    // Hundredths shown as a decimal: "1.5" types 150.
    let fmt = |v: i32| format!("{}.{:02}", v / 100, v % 100);
    let parse = |t: &str| {
        t.trim()
            .parse::<f32>()
            .ok()
            .map(|x| (x * 100.0).round() as i32)
    };
    let mut v = 300;
    let draw = |ui: &mut egui::Ui, v: &mut i32| {
        ui.add(
            Knob::new(v, 0..=200)
                .label("TIME")
                .slot("E1")
                .format(&fmt)
                .parse(&parse)
                .overrange(true),
        );
    };
    let out = s.idle(|ui| draw(ui, &mut v));
    assert_eq!(v, 300, "drawing does not clamp an out-of-range value");
    assert!(find(&out, "3.00").is_some(), "shown as it is");
    double_click(&mut s, KNOB_CENTRE, |ui| draw(ui, &mut v));
    type_in(&mut s, "1.5", |ui| draw(ui, &mut v));
    assert_eq!(v, 150);
    s.time += 1.0;
    double_click(&mut s, KNOB_CENTRE, |ui| draw(ui, &mut v));
    type_in(&mut s, "9", |ui| draw(ui, &mut v));
    assert_eq!(v, 200, "typed values clamp to the range");
}

#[test]
fn a_capsule_takes_a_set_width_so_a_row_does_not_shift() {
    let mut s = Screen::new();
    let mut on = false;
    let mut sizes = Vec::new();
    for text in ["START", "STOP"] {
        s.idle(|ui| {
            let w = Capsule::width_for(ui, "START").max(Capsule::width_for(ui, "STOP"));
            let r = ui.add(Capsule::new(&mut on, text).width(w));
            sizes.push(r.rect.width());
        });
    }
    assert_eq!(sizes[0], sizes[1]);
    let mut natural = 0.0;
    s.idle(|ui| natural = ui.add(Capsule::new(&mut on, "START")).rect.width());
    assert!(
        (natural - sizes[0]).abs() < 0.5,
        "{natural} vs {}",
        sizes[0]
    );
}

#[test]
fn header_status_takes_a_colour_and_fields_show_hints_and_limit_text() {
    let mut s = Screen::new();
    let accent = Skin::STUDIO.accent;
    let out = s.idle(|ui| {
        let _ = Header::new("BLUEBOX")
            .status("OS FILES MISSING")
            .status_color(accent)
            .show(ui, |_| {}, |_| {});
    });
    assert_eq!(find(&out, "OS FILES MISSING").expect("status").1, accent);
    let out = s.idle(|ui| {
        let _ = Header::new("BLUEBOX")
            .status("READY")
            .show(ui, |_| {}, |_| {});
    });
    assert_eq!(find(&out, "READY").expect("status").1, Skin::STUDIO.ink_2());

    let mut text = String::new();
    let rect = std::cell::Cell::new(Rect::NOTHING);
    let draw = |ui: &mut egui::Ui, text: &mut String| {
        ui.add(Field::new("").hint("FOLDER").width(300.0).height(36.0))
            .rect
            .size()
            .eq(&vec2(300.0, 36.0))
            .then_some(())
            .expect("sized");
        rect.set(
            ui.add(Field::editable(text).hint("NAME").char_limit(4))
                .rect,
        );
    };
    let out = s.idle(|ui| draw(ui, &mut text));
    assert_eq!(find(&out, "FOLDER").expect("hint").1, Skin::STUDIO.ink_3());
    assert!(
        texts(&out).iter().any(|(t, ..)| t == "NAME"),
        "editable hint"
    );
    click(&mut s, rect.get().center(), |ui| draw(ui, &mut text));
    s.frame(vec![Event::Text("ABCDEFG".into())], Modifiers::NONE, |ui| {
        draw(ui, &mut text);
    });
    assert_eq!(text, "ABCD");
}

#[test]
fn a_table_row_draws_a_detail_line_under_its_first_cell() {
    let mut s = Screen::new();
    let cols: &[(&str, f32)] = &[("#", 0.0), ("NAME", 40.0)];
    let mut height = 0.0;
    let out = s.idle(|ui| {
        let top = ui.cursor().top();
        let _ = TableRow::new("001", &["INIT"], cols)
            .height(46.0)
            .detail("BASIC SAW")
            .show(ui);
        height = ui.cursor().top() - top - ui.spacing().item_spacing.y;
    });
    assert_eq!(height, 46.0);
    let (name, _) = find(&out, "INIT").expect("name");
    let (detail, c) = find(&out, "BASIC SAW").expect("detail");
    assert_eq!(c, Skin::STUDIO.ink_3());
    assert!(
        detail.top() >= name.bottom() - 1.0,
        "{detail:?} under {name:?}"
    );
}

#[test]
fn an_envelope_with_a_delay_and_real_times_places_its_breakpoints() {
    let plain = Envelope::new(64, 64, 100, 64);
    assert_eq!(plain.breakpoints().len(), 5, "no delay point by default");
    assert_eq!(plain.points().to_vec(), plain.breakpoints());
    // Delay 10, attack 20, decay 30, hold 20, release 20: x is proportional to time.
    let env = Envelope::new(20, 30, 50, 20)
        .delay(10)
        .proportional(20)
        .sustain_max(100);
    let pts = env.breakpoints();
    let want = [
        [0.0, 0.0],
        [0.1, 0.0],
        [0.3, 1.0],
        [0.6, 0.5],
        [0.8, 0.5],
        [1.0, 0.0],
    ];
    assert_eq!(pts.len(), want.len());
    for (p, w) in pts.iter().zip(want) {
        assert!(
            (p[0] - w[0]).abs() < 1e-5 && (p[1] - w[1]).abs() < 1e-5,
            "{p:?} vs {w:?}"
        );
    }
}

#[test]
fn a_signal_chain_reports_which_node_was_clicked() {
    let mut s = Screen::new();
    let sources = ["OSC 1", "OSC 2"].map(|n| Node::new(n).layout(NodeLayout::Row));
    let chain = ["FILTER", "OUT"].map(|n| Node::new(n).layout(NodeLayout::Column));
    let mut hit = None;
    let out = s.idle(|ui| {
        hit = SignalChain::new(&chain).sources(&sources, 1).show(ui);
    });
    assert_eq!(hit, None);
    let (filter, _) = find(&out, "FILTER").expect("drawn");
    let (second, _) = find(&out, "OSC 2").expect("drawn");
    let (out_r, _) = find(&out, "OUT").expect("drawn");
    assert!(filter.left() < out_r.left(), "the chain runs left to right");
    click(&mut s, filter.center(), |ui| {
        if let Some(h) = SignalChain::new(&chain).sources(&sources, 1).show(ui) {
            hit = Some(h);
        }
    });
    assert_eq!(hit, Some(ChainHit::Node(0)));
    click(&mut s, second.center(), |ui| {
        if let Some(h) = SignalChain::new(&chain).sources(&sources, 1).show(ui) {
            hit = Some(h);
        }
    });
    assert_eq!(hit, Some(ChainHit::Source(1)));
}

#[test]
fn a_level_meter_marks_its_scale_and_its_peak() {
    const TICKS: [f32; 3] = [-60.0, -12.0, 0.0];
    let mut s = Screen::new();
    let out = s.idle(|ui| {
        ui.add(
            LevelMeter::new(-20.0)
                .peak(-3.0)
                .hot(-6.0)
                .thickness(4.0)
                .ticks(&TICKS),
        );
    });
    for t in ["-60", "-12", "0"] {
        let (_, c) = find(&out, t).unwrap_or_else(|| panic!("{t} marked"));
        assert_eq!(c, Skin::STUDIO.ink_3());
    }
    // The peak dot is hot (accent) above -6 dB.
    let accent = Skin::STUDIO.accent;
    let dot = out.shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Circle(c) if c.fill == accent && (c.radius - 5.0).abs() < 0.01)
    });
    assert!(dot, "an accent peak dot");
}

#[test]
fn an_error_notice_reports_its_dismiss_click() {
    let mut s = Screen::new();
    let mut dismissed = 0;
    let mut draw = |ui: &mut egui::Ui| {
        if zerosize_ui::Notice::error("loop.wav: not an audio file")
            .width(400.0)
            .show(ui)
            .dismissed
        {
            dismissed += 1;
        }
    };
    let out = s.idle(&mut draw);
    let (msg, _) = find(&out, "loop.wav: not an audio file").expect("message drawn");
    let (button, _) = find(&out, "DISMISS").expect("button drawn");
    assert!(
        msg.right() < button.left(),
        "the message wraps short of the button"
    );
    click(&mut s, button.center(), &mut draw);
    assert_eq!(dismissed, 1);
}

#[test]
fn a_long_error_notice_grows_to_fit_its_message() {
    let mut s = Screen::new();
    let mut heights = Vec::new();
    for text in ["short", &"a long message that wraps ".repeat(8)] {
        s.idle(|ui| {
            heights.push(
                zerosize_ui::Notice::error(text)
                    .width(400.0)
                    .show(ui)
                    .response
                    .rect
                    .height(),
            );
        });
    }
    assert!((heights[0] - 48.0).abs() < 0.5, "{heights:?}");
    assert!(heights[1] > heights[0] + 30.0, "{heights:?}");
}

#[test]
fn a_busy_notice_shows_its_caption_and_keeps_repainting() {
    let mut s = Screen::new();
    let out = s.idle(|ui| {
        let r = zerosize_ui::Notice::busy("WORKING...").show(ui);
        assert!(!r.dismissed);
    });
    assert!(find(&out, "WORKING...").is_some());
    assert!(
        out.viewport_output
            .values()
            .any(|v| v.repaint_delay == std::time::Duration::ZERO)
    );
}

#[test]
fn a_memory_grid_marks_the_current_cell_and_dims_unused_ones() {
    let mut s = Screen::new();
    let skin = Skin::STUDIO;
    let value = |i: usize| (i * 10).to_string();
    let area = Rect::from_min_size(Pos2::new(10.0, 10.0), vec2(600.0, 200.0));
    let out = s.idle(|ui| {
        zerosize_ui::MemoryGrid::new(32, 16, &value)
            .len(5)
            .current(Some(4))
            .live(true)
            .show_at(ui, area);
    });
    let grid = zerosize_ui::MemoryGrid::new(32, 16, &value);
    let (r, used) = find(&out, "10").expect("cell 2 drawn");
    assert!(grid.cell_rect(area, 1).contains(r.center()));
    assert_eq!(used, skin.ink);
    assert_eq!(find(&out, "40").expect("current cell").1, skin.accent);
    assert_ne!(find(&out, "50").expect("unused cell").1, skin.ink);
    assert!(find(&out, "032").is_some(), "cells are numbered from 1");
    assert!(find(&out, "EMPTY").is_none());
    assert!(grid.cell_rect(area, 31).max.x <= area.right() - 13.9);
}

#[test]
fn an_unused_memory_grid_says_so() {
    let mut s = Screen::new();
    let value = |_: usize| "0".to_string();
    let area = Rect::from_min_size(Pos2::new(10.0, 10.0), vec2(600.0, 200.0));
    let out = s.idle(|ui| {
        zerosize_ui::MemoryGrid::new(32, 16, &value)
            .len(0)
            .show_at(ui, area);
    });
    assert!(find(&out, "EMPTY").is_some());
}

/// egui 0.32 made `from_rgba_unmultiplied` dimmer; glows and tints keep the values they had.
#[test]
fn translucent_colours_keep_their_brightness() {
    for ([r, g, b, a], want) in [
        ([255, 90, 31, 60], [133, 43, 11, 60]),
        ([230, 240, 220, 70], [128, 134, 123, 70]),
        ([10, 10, 10, 200], [8, 8, 8, 200]),
        ([214, 217, 224, 200], [192, 195, 201, 200]),
        ([214, 217, 224, 0], [0, 0, 0, 0]),
        ([214, 217, 224, 255], [214, 217, 224, 255]),
    ] {
        let got = zerosize_ui::translucent(Color32::from_rgb(r, g, b), a);
        assert_eq!(got.to_array(), want);
    }
}
