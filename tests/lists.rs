//! Drives real egui frames through popup lists and steppers that open one.

use std::cell::Cell;

use egui::{
    Color32, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    Shape, vec2,
};
use zerosize_ui::{Numeral, PopupList, Skin, Stepper, Type};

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
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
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

const WAVES: [&str; 6] = ["SAW", "TRIANGLE", "SQUARE", "PULSE", "NOISE", "SINE"];

fn wave(v: i32) -> String {
    WAVES[v as usize].to_owned()
}

/// A wave stepper with a list of three rows, at the top-left; `parse` reads typed text.
fn stepper(ui: &mut egui::Ui, v: &mut i32, parse: Option<zerosize_ui::entry::Reader<'_>>) {
    let mut s = Stepper::new(v, 0..=5)
        .format(&wave)
        .list(3)
        .fit_value(true)
        .id_salt("wave");
    if let Some(p) = parse {
        s = s.parse(p);
    }
    let _ = ui.add(s);
}

/// The centre of the value a stepper at the top-left draws.
fn value_at(s: &mut Screen, v: i32) -> Pos2 {
    let mut v = v;
    let out = s.idle(|ui| stepper(ui, &mut v, None));
    find(&out, &wave(v)).expect("the value").0.center()
}

#[test]
fn a_popup_list_shows_every_item_in_columns_and_picks() {
    let mut s = Screen::new();
    let id = egui::Id::unique("list");
    let anchor = Rect::from_min_size(Pos2::new(100.0, 100.0), vec2(60.0, 20.0));
    let got = Cell::new(None);
    let mut draw = |ui: &mut egui::Ui| {
        let r = PopupList::new(id, &WAVES)
            .current(Some(2))
            .rows(3)
            .show(ui, anchor);
        got.set(Some(r));
    };
    // An egui area sizes itself unseen on its first frame, so the list shows from the second.
    s.idle(&mut draw);
    let out = s.idle(&mut draw);
    let skin = Skin::STUDIO;
    let (saw, _) = find(&out, "SAW").expect("listed");
    let (pulse, _) = find(&out, "PULSE").expect("listed");
    let (_, square) = find(&out, "SQUARE").expect("listed");
    assert_eq!(square, skin.accent, "the current item is in accent");
    assert!(pulse.left() > saw.left() + 40.0, "a second column");
    assert!(
        (pulse.center().y - saw.center().y).abs() < 0.5,
        "rows line up"
    );
    let panel = got.get().expect("shown").rect;
    assert!(panel.top() > anchor.bottom(), "under the anchor");
    assert!(!got.get().expect("shown").close);
    // A click on an item picks it and closes.
    let at = pulse.center();
    s.frame(
        vec![Event::PointerMoved(at), press(at, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    s.frame(
        vec![press(at, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    let r = got.get().expect("shown");
    assert_eq!(r.picked, Some(3));
    assert!(r.close);
}

#[test]
fn a_popup_list_closes_on_escape_and_outside_and_moves_above_without_room() {
    let mut s = Screen::new();
    let id = egui::Id::unique("list");
    let low = Rect::from_min_size(Pos2::new(100.0, 440.0), vec2(60.0, 20.0));
    let got = Cell::new(None);
    let mut draw = |ui: &mut egui::Ui| {
        got.set(Some(PopupList::new(id, &WAVES).rows(6).show(ui, low)));
    };
    s.idle(&mut draw);
    let r = got.get().expect("shown");
    assert!(r.rect.bottom() < low.top(), "above the anchor");
    s.frame(vec![key(Key::Escape)], Modifiers::NONE, &mut draw);
    assert!(got.get().expect("shown").close && got.get().expect("shown").picked.is_none());
    s.idle(&mut draw);
    assert!(!got.get().expect("shown").close);
    // A click inside the anchor leaves it to the anchor's owner; outside closes.
    click(&mut s, low.center(), &mut draw);
    assert!(!got.get().expect("shown").close);
    let far = Pos2::new(600.0, 20.0);
    s.frame(
        vec![Event::PointerMoved(far), press(far, true, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    s.frame(
        vec![press(far, false, Modifiers::NONE)],
        Modifiers::NONE,
        &mut draw,
    );
    assert!(got.get().expect("shown").close);
}

#[test]
fn a_popup_list_stays_inside_its_bounds() {
    let mut s = Screen::new();
    let id = egui::Id::unique("list");
    let bounds = Rect::from_min_max(Pos2::new(50.0, 80.0), Pos2::new(400.0, 460.0));
    let anchor = Rect::from_min_size(Pos2::new(380.0, 100.0), vec2(40.0, 20.0));
    let got = Cell::new(None);
    s.idle(|ui| {
        got.set(Some(
            PopupList::new(id, &WAVES)
                .rows(2)
                .within(bounds)
                .show(ui, anchor),
        ));
    });
    let r = got.get().expect("shown").rect;
    assert!(bounds.contains_rect(r), "{r:?} in {bounds:?}");
}

#[test]
fn a_stepper_list_opens_on_a_click_and_a_pick_sets_the_value() {
    let mut s = Screen::new();
    let mut v = 0;
    let at = value_at(&mut s, v);
    click(&mut s, at, |ui| stepper(ui, &mut v, None));
    assert!(Stepper::list_open(&s.ctx, "wave"));
    let out = s.idle(|ui| stepper(ui, &mut v, None));
    for w in WAVES {
        assert!(find(&out, w).is_some(), "{w} listed");
    }
    let (noise, _) = find(&out, "NOISE").expect("listed");
    click(&mut s, noise.center(), |ui| stepper(ui, &mut v, None));
    assert_eq!(v, 4);
    assert!(!Stepper::list_open(&s.ctx, "wave"));
    // A click on the value toggles the list closed again.
    let at = value_at(&mut s, v);
    click(&mut s, at, |ui| stepper(ui, &mut v, None));
    assert!(Stepper::list_open(&s.ctx, "wave"));
    click(&mut s, at, |ui| stepper(ui, &mut v, None));
    assert!(!Stepper::list_open(&s.ctx, "wave"));
    // The list can be opened from outside, as a click would.
    Stepper::set_list_open(&s.ctx, "wave", true);
    let out = s.idle(|ui| stepper(ui, &mut v, None));
    assert!(find(&out, "SINE").is_some());
}

#[test]
fn a_stepper_double_click_types_instead_of_listing_and_reads_with_its_parser() {
    let mut s = Screen::new();
    let mut v = 0;
    // The plugin's own reader: wave numbers from 1.
    let parse = |t: &str| t.trim().parse::<i32>().ok().map(|n| n - 1);
    let at = value_at(&mut s, v);
    double_click(&mut s, at, |ui| stepper(ui, &mut v, Some(&parse)));
    assert!(
        !Stepper::list_open(&s.ctx, "wave"),
        "the field takes the list's place"
    );
    s.frame(vec![Event::Text("3".into())], Modifiers::NONE, |ui| {
        stepper(ui, &mut v, Some(&parse));
    });
    s.frame(vec![key(Key::Enter)], Modifiers::NONE, |ui| {
        stepper(ui, &mut v, Some(&parse));
    });
    assert_eq!(v, 2, "read by the parser, not the names");
    // Out of range clamps.
    let at = value_at(&mut s, v);
    s.time += 1.0;
    double_click(&mut s, at, |ui| stepper(ui, &mut v, Some(&parse)));
    s.frame(vec![Event::Text("99".into())], Modifiers::NONE, |ui| {
        stepper(ui, &mut v, Some(&parse));
    });
    s.frame(vec![key(Key::Enter)], Modifiers::NONE, |ui| {
        stepper(ui, &mut v, Some(&parse));
    });
    assert_eq!(v, 5);
}

#[test]
fn a_fitted_stepper_is_as_wide_as_its_value_and_draws_a_list_mark() {
    let mut s = Screen::new();
    let mut rects = Vec::new();
    for v in [0, 1] {
        let mut v = v;
        s.idle(|ui| {
            let r = ui.add(
                Stepper::new(&mut v, 0..=5)
                    .format(&wave)
                    .list(3)
                    .fit_value(true),
            );
            rects.push(r.rect);
        });
    }
    assert!(
        rects[1].width() > rects[0].width(),
        "TRIANGLE is wider than SAW"
    );
    // The same fitted stepper without a list: the mark is the one cell between them.
    let mut v = 0;
    let mut plain = Rect::NOTHING;
    s.idle(|ui| {
        plain = ui
            .add(Stepper::new(&mut v, 0..=5).format(&wave).fit_value(true))
            .rect;
    });
    assert!(
        (rects[0].width() - plain.width() - 18.0).abs() < 1.0,
        "the mark adds a cell: {} vs {}",
        rects[0].width(),
        plain.width()
    );
}

/// A wave numeral with a list of three rows, at the top-left.
fn numeral(ui: &mut egui::Ui, v: &mut i32) {
    let _ = ui.add(
        Numeral::new(v, 0..=5)
            .format(&wave)
            .style(Type::VALUE_SM)
            .list(3)
            .id_salt("note"),
    );
}

/// The centre of the value a numeral at the top-left draws.
fn numeral_at(s: &mut Screen, v: i32) -> Pos2 {
    let mut v = v;
    let out = s.idle(|ui| numeral(ui, &mut v));
    find(&out, &wave(v)).expect("the value").0.center()
}

#[test]
fn a_numeral_list_opens_on_a_click_and_a_pick_sets_the_value() {
    let mut s = Screen::new();
    let mut v = 0;
    let at = numeral_at(&mut s, v);
    click(&mut s, at, |ui| numeral(ui, &mut v));
    assert!(Numeral::list_open(&s.ctx, "note"));
    let out = s.idle(|ui| numeral(ui, &mut v));
    for w in WAVES {
        assert!(find(&out, w).is_some(), "{w} listed");
    }
    let (noise, _) = find(&out, "NOISE").expect("listed");
    click(&mut s, noise.center(), |ui| numeral(ui, &mut v));
    assert_eq!(v, 4);
    assert!(!Numeral::list_open(&s.ctx, "note"));
    // A click on the value toggles the list closed again.
    let at = numeral_at(&mut s, v);
    click(&mut s, at, |ui| numeral(ui, &mut v));
    assert!(Numeral::list_open(&s.ctx, "note"));
    click(&mut s, at, |ui| numeral(ui, &mut v));
    assert!(!Numeral::list_open(&s.ctx, "note"));
    // The list can be opened from outside, as a click would.
    Numeral::set_list_open(&s.ctx, "note", true);
    let out = s.idle(|ui| numeral(ui, &mut v));
    assert!(find(&out, "SINE").is_some());
}

#[test]
fn a_numeral_drag_moves_the_value_and_opens_no_list() {
    let mut s = Screen::new();
    let mut v = 0;
    let p = numeral_at(&mut s, v);
    s.frame(
        vec![Event::PointerMoved(p), press(p, true, Modifiers::NONE)],
        Modifiers::NONE,
        |ui| numeral(ui, &mut v),
    );
    for dy in [-30.0, -60.0] {
        let to = p + vec2(0.0, dy);
        s.frame(vec![Event::PointerMoved(to)], Modifiers::NONE, |ui| {
            numeral(ui, &mut v);
        });
    }
    let end = p + vec2(0.0, -60.0);
    s.frame(
        vec![press(end, false, Modifiers::NONE)],
        Modifiers::NONE,
        |ui| {
            numeral(ui, &mut v);
        },
    );
    assert_ne!(v, 0, "dragged up");
    assert!(!Numeral::list_open(&s.ctx, "note"));
}

#[test]
fn a_numeral_double_click_types_instead_of_listing() {
    let mut s = Screen::new();
    let mut v = 0;
    let at = numeral_at(&mut s, v);
    double_click(&mut s, at, |ui| numeral(ui, &mut v));
    assert!(
        !Numeral::list_open(&s.ctx, "note"),
        "the field takes the list's place"
    );
    s.frame(vec![Event::Text("SQUARE".into())], Modifiers::NONE, |ui| {
        numeral(ui, &mut v);
    });
    s.frame(vec![key(Key::Enter)], Modifiers::NONE, |ui| {
        numeral(ui, &mut v);
    });
    assert_eq!(v, 2);
}

#[test]
fn an_alt_click_on_a_numeral_resets_and_opens_no_list() {
    let mut s = Screen::new();
    let mut v = 4;
    let draw = |ui: &mut egui::Ui, v: &mut i32| {
        let _ = ui.add(
            Numeral::new(v, 0..=5)
                .format(&wave)
                .style(Type::VALUE_SM)
                .default(1)
                .list(3)
                .id_salt("note"),
        );
    };
    let at = numeral_at(&mut s, v);
    let alt = Modifiers::ALT;
    s.frame(
        vec![Event::PointerMoved(at), press(at, true, alt)],
        alt,
        |ui| draw(ui, &mut v),
    );
    s.frame(vec![press(at, false, alt)], alt, |ui| draw(ui, &mut v));
    assert_eq!(v, 1);
    assert!(!Numeral::list_open(&s.ctx, "note"));
}

#[test]
fn a_numeral_without_a_list_opens_none_on_a_click() {
    let mut s = Screen::new();
    let mut v = 0;
    let draw = |ui: &mut egui::Ui, v: &mut i32| {
        let _ = ui.add(Numeral::new(v, 0..=5).format(&wave).style(Type::VALUE_SM));
    };
    let out = s.idle(|ui| draw(ui, &mut v));
    let at = find(&out, "SAW").expect("the value").0.center();
    click(&mut s, at, |ui| draw(ui, &mut v));
    let out = s.idle(|ui| draw(ui, &mut v));
    assert!(find(&out, "NOISE").is_none());
}
