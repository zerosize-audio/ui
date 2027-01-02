# zerosize-ui

The line-art control kit shared by Zerosize Audio plugin editors, for **egui 0.37**, the version of [`nice-plug-egui`](https://crates.io/crates/nice-plug-egui) 0.6, so these widgets take its `Ui` directly. (`nih_plug_egui` is no longer maintained; `nice-plug-egui` replaces it.) Needs Rust 1.95.

A plugin picks three colours. Every control, font, size and gesture is fixed, so VXT, Bluebox, K5000RS and every later plugin look like one family.

![HOME page in the Studio skin](docs/home-studio.png)

## Colour: three inputs

```rust
use zerosize_ui::Skin;

let skin = Skin::from_hex(0x16241A, 0xE6F0DC, 0xF5B400); // ground, ink, accent
```

Every other colour is an opaque mix of ground toward ink:

| Method | Mix | Used for |
|---|---|---|
| `ink_2()` | 78 % | captions, button labels, idle tabs |
| `ink_3()` | 72 % | sub-labels, idle segment options |
| `line_hi()` | 52 % | control outlines, knob track, slider track, chain wire |
| `ink_off()` | 34 % | disabled |
| `grid()` | 30 % | graph dots, the off dot in a node |
| `line()` | 20 % | header and tab-bar rules, dividers |
| `field()` | 7 % | text fields, typed-value entry |
| `band()` | 4.5 % | the bands behind the header and the tab bar |

Presets: `Skin::STUDIO` (VXT), `Skin::BLUEPRINT` (Bluebox), `Skin::SILVER` (K5000RS).

For a new skin, keep ground↔ink ≥ 7:1 and ground↔accent ≥ 3:1. Check with `Skin::contrast`. With those, captions reach 4.5:1 and outlines 3:1.

A plugin that must keep an existing look sets its own strengths with `Neutrals`; it then answers for the contrast itself:

```rust
use zerosize_ui::{Neutrals, Skin};

let skin = Skin::STUDIO.with_neutrals(Neutrals { ink_2: 0.564, line_hi: 0.2115, ..Neutrals::DEFAULT });
```

The accent marks *one* thing at a time: the current page, a switched-on engine, a value that differs from the stored patch, the control being dragged.

## Wiring it into nice-plug

```toml
nice-plug-egui = "0.6"
egui = { version = "0.37", default-features = false } # nice-plug-egui does not re-export it
```

The editor is a type that implements `NiceEguiApp`:

```rust
use nice_plug_core::{context::gui::GuiContext, editor::{ResizeHint, dpi::PhysicalSize}};
use nice_plug_egui::{
    EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier, baseview::HandlerError,
    create_egui_editor,
};
use zerosize_ui::{Knob, Skin, window};

const DESIGN: (u32, u32) = (1280, 960);

struct Editor { params: Arc<SynthParams>, gui: Option<GuiContext>, scale: f32, opening: bool }

impl NiceEguiApp for Editor {
    // Each time the window opens: fonts + colours.
    fn build(&mut self, ctx: egui::Context, gui: GuiContext, _: &mut Frame) -> Result<(), HandlerError> {
        zerosize_ui::install(&ctx, Skin::BLUEPRINT);
        self.gui = Some(gui);
        self.opening = true;
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame) {
        let size = frame.baseview_window().size().logical;
        let size = (size.width.round() as u32, size.height.round() as u32);
        window::apply_zoom(ui.ctx(), size, DESIGN);
        if std::mem::take(&mut self.opening) {
            window::request_size(ui.ctx(), window::scaled_size(DESIGN, self.scale));
        }
        let Some(gui) = &self.gui else { return };
        let setter = gui.param_setter();
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            let plate = zerosize_ui::faceplate(ui);
            // … lay out the page on the 1280 × 960 canvas …
            let param = &self.params.cutoff;
            let mut v = param.value();
            let resp = ui.add(Knob::new(&mut v, 0..=127).label("CUTOFF").slot("E1"));
            if resp.drag_started() { setter.begin_set_parameter(param); }
            if resp.changed() {
                if !resp.dragged() { setter.begin_set_parameter(param); }
                setter.set_parameter(param, v);
                if !resp.dragged() { setter.end_set_parameter(param); }
            }
            if resp.drag_stopped() { setter.end_set_parameter(param); }

            let grip = window::resize_grip(ui, size, DESIGN, 1.0);
            if let Some(size) = grip.request { window::request_size(ui.ctx(), size); }
            if let Some(scale) = grip.settled { self.scale = scale; } // and save it
        });
    }

    fn editor_closed(&mut self) { self.gui = None; }
}

// In the plugin's `editor()`:
let (width, height) = window::scaled_size(DESIGN, scale);
let hint = ResizeHint {
    preserve_aspect_ratio: true,
    aspect_ratio_width: DESIGN.0,
    aspect_ratio_height: DESIGN.1,
    ..ResizeHint::RESIZABLE
};
create_egui_editor(
    EguiEditorState::from_size(PhysicalSize::new(width, height), 1.0),
    RepaintNotifier::new(),
    EguiNiceSettings::default().with_resize_hint(hint),
    Editor { params, gui: None, scale, opening: false },
)
```

Two settings the scaling depends on: the editor must be **resizable** (the backend ignores the grip otherwise), and its state must hold a **`PhysicalSize`** (with a `LogicalSize` the backend leaves the zoom out of the size it reports to the host).

Editors are a fixed logical canvas (1280 × 960 by default) (`metrics::CANVAS_W` and `metrics::CANVAS_H`). To scale them, use egui's `pixels_per_point` (50, 75, 100 or 125 %); never reflow the layout. `examples/snapshot.rs` builds a complete HOME page and is the reference layout.

## Layout rules

The kit enforces these; follow them in hand-drawn parts too.

| Rule | Value |
|---|---|
| Window margins | content 40 px from the window edge on every side; header tools end 40 px from the right edge |
| Header | 60 px, on a band across the window with a hairline at its foot (`bands`); readouts start 48 px after the wordmark, 40 px apart |
| Tab bar | on a band like the header's; hairline across the window, 80 px above its bottom edge, active-tab dot 18 px under it, labels centred 44 px under it (`metrics::tabbar_rect`, `Chrome::tabbar`) |
| Text in a row | one shared baseline: the row centre plus half a READOUT cap height (`text::row_baseline`). Readouts, status, segments and captions in one row line up |
| Centred text | egui centres Geist's capitals on the anchor exactly (`examples/measure.rs`); no optical drop |
| Heights | 36 buttons and capsules (`BUTTON_H`), 30 settings controls (`ROW_H`), 40 standalone fields (`FIELD_H`) |
| Radii | 3 for anything pressed, typed or picked (`RADIUS_MD`); 4 for containers: pads, wells, nav box (`RADIUS_LG`); 2 inside switches (`RADIUS_SM`) |
| Knob | slot id 22 px above the ring, caption 18 px below it (caps centres) |
| Hover | actions (buttons, capsules, pads) brighten the outline to ink; value boxes (fields, number fields) to `ink_3` |
| Responses | every widget's `Response::rect` is its whole allocated area |

Per-plugin choices, one per plugin:

- `KnobStyle::Arc` (Bluebox, K5000RS): an arc from the start to the dot, always. `KnobStyle::Dot` (VXT, Digicore): the dot only, and the arc in accent while the knob is dragged or changed.
- `Chrome::Frame` (the page's plate ends 10 px in from the window) or `Chrome::Rules` (it goes to the edges), through `chrome_with`. Both look the same. An editor that paints its own background calls `bands` after it.
- `Spread::Cells` (eight or more tabs) or `Spread::Edges` (a few tabs, flush with the margins).

## Window scale and the resize grip

Call `window::apply_zoom(ctx, window_size, design_size)` first in each frame, so the design fills the window at any size the host gives it. `window::resize_grip(ui, window_size, design_size, default_scale)` draws the corner grip and returns the size to ask for: pass it to `window::request_size`. It also returns the scale settled on at the end of a drag, to save for new instances. `window_size` is always the real window's, in logical points, as in the example above.

`apply_zoom` also keeps a drag of the grip steady: the frame in which the window changes is laid out for its new size, a resting pointer stays where it is when the zoom changes, and a pointer that leaves the window with a button held isn't gone until the button is up. A backend needs no code of its own for these. It only has to keep the pointer's position when the pointer leaves, so that a button released outside is still reported.

Both keep the scale within 0.6–2.5× of the design. A plugin with its own range passes a `ScaleLimits` to `window::resize_grip_within` and `window::apply_zoom_within` (`ScaleLimits::new(0.5, 1.6)` for 640 × 480 to 2048 × 1536 of a 1280 × 960 design); `ScaleLimits::scaled_size` and `current_scale` give the sizes for its host and its saved scale.

## Widgets

| Widget | What |
|---|---|
| `Knob` | value ring, `Large` 112 / `Medium` 88 / `Small` 64 / `Mini` 20; arc turns accent when dragged or ≠ `stored`; `show_at` places it at a fixed rect, `entry_at` moves its typed field; `parse` reads typed text with the plugin's own reader, `overrange` shows a stored value past the range as it is, `wheel_step` sets how far a wheel notch moves a fine range |
| `Button` | 36 px outlined; `strong` for the primary action; `Icon::Dice / Stop / Play` |
| `Capsule` | pill toggle with LED, for engine-wide switches in the header; `width` (with `Capsule::width_for`) keeps a row still when the text changes (START / STOP) |
| `Segment` | inline options, accent underline on the chosen one, optional caption |
| `AmountSlider` | 0..=1 amount with percentage (randomise AMOUNT) |
| `patch_stepper` | huge program number between ‹ › |
| `Header` | 60 px top bar: wordmark, `Readout`s, status (`status_color` for an engine state), right-aligned tools |
| `TabBar` | 80 px bottom navigation, accent dot over the active page |
| `Node`, `signal_chain` | signal-flow blocks and the wired row of them |
| `SignalChain` | the wired row with a grid of sources on its left (four oscillators 2 × 2 into FILTER, VCA, OUT); reports `ChainHit::Source` / `ChainHit::Node` |
| `DotGraph`, `Envelope` | dotted-grid plots and ADSR drawings; `Envelope::delay` adds a delay stage, `proportional` gives stages width by time, `sustain_max` sets the sustain scale, `baseline` the zero line |
| `Field`, `Label`, `body`, `rule`, `faceplate` | fields (`hint` in `ink_3` while empty, `char_limit`, `height`, `font`), tracked text, prose, dividers, the ground and bands |
| `Segment` + `Mark::Accent` | compact accent-text choices: SYNC HOST INT, selector positions 1–8 |
| `Switch` | boxed choice row for settings (HOST \| INTERNAL) |
| `NumberField` | boxed integer (notes, CC numbers): same gestures as a knob, accent while learning; `parse` reads typed text with the plugin's own reader (a note name) |
| `Pad`, `led`, `led_rgb` | momentary pads with an LED; glowing LEDs |
| `LevelMeter`, `meter_ballistics` | output meter with peak hold and a 0 dBFS tick; `scale`, `peak`, `hot`, `thickness` and `ticks` for an analyzer's meter |
| `Waveform`, `Peaks` | sample as bars, slice numbers, playing slice, crop handles |
| `SliceRow` | slice or step nodes on a hairline, current in accent |
| `table_header`, `TableRow` | sample lists: selection, playing mark, reorder arrows; `detail` puts a second line under the first cell (a program's description), `height` and `style` for denser lists |
| `nav_switch` | page name + setup gear in one box |
| `Bar`, `spinner`, `Link`, `note` | capacity bars, busy arc, accent links, small mono hints |
| `Numeral` | big unboxed value that is itself the control (ATTACK 14): knob gestures; `style` for a text style of its own (a note name in a table row), used as given; `parse` reads typed text (a note name) |
| `Stepper` | `CAPTION ‹ value ›` in a header row: chevrons, wheel, typing, Alt-click reset; `list(rows)` adds a ▾ mark and a click on the value opens every value in a `PopupList`; `parse`, `style`, `chevron_size`, `height`, `fit_value` for steppers inside a page |
| `PopupList` | the values of a choice in columns under the value that opened it: current in accent on a lifted cell, click picks, Escape or a click outside closes |
| `Slider` | bipolar amount on a 2 px track, accent from the origin to the value, value cell on the right (modulation amounts) |
| `StepBar` | a sequencer step: a box filled to the value, value above, number below; words for values past the range (RST), a dimmed rest (OFF) that right-click toggles |
| `StepGrid` | rows × columns of `Cell`s (`Fill`, `Bar`, `Tie`, `Empty`) for step sequencers and patterns; drag paints, Alt-click resets, wheel steps, double-click types a cell (`text`, `parse`); `beat` rules, `end` dims the columns past it; `show_at` places it at a fixed rect |
| `MemoryGrid` | read-only numbered cells along the rows (a sequencer's step memory): cells past `len` dimmed, the `current` one in accent and washed while `live`, `empty` text over an unused grid |
| `Notice` | a status line across a panel: `error` (danger wash, wrapped message, DISMISS) or `busy` (spinner and a caption) |
| `NodeGraph` | dotted-grid plot with draggable breakpoints (envelope editing) |
| `Knob::origin` | bipolar arc from a centre value (pan, ±dB trim) |
| `paint_ring`, `paint_empty_ring` | the knob's ring for controls with their own gestures; an empty slot |
| `Popover`, `settings_row` | raised panel with title and close cross; label column + controls rows |
| `key_group` | boxed row of text and icon keys (LCD \| ⚙ \| ■), with a light on an icon |

Lower level: `paint_tracked` / `tracked_width` for letter-spaced text in any `Type` of the scale, `text::fit` / `text::ellipsize` to make a name fit, and the `entry` module for typed values on your own controls (`entry::name_entry` for names that also open a list on a single click, `entry::before_press` for controls a press sets, so a double-click types the value from before it).

![A synth editor's parts in the Blueprint skin: a stepper with its list open, a signal chain with sources, a DADSR envelope, modulation sliders, sequencer steps, program rows, a field hint and an analyzer meter](docs/synth-blueprint.png)

## The 3D background slot

Each plugin draws its machine behind the page: a wireframe from a GLB model through an egui paint callback (VXT, Bluebox, K5000RS). The renderer stays in the plugin. It plugs in by implementing `Backdrop`, and the kit runs it:

```rust
impl zerosize_ui::Backdrop for Bg3d {
    fn prepare(&mut self, ctx: &egui::Context) { self.set_backing_scale(ctx.pixels_per_point()); }
    fn step(&mut self, dt: f32) { Bg3d::step(self, dt); }
    fn set_page(&mut self, page: usize) { self.set_view(BgView::from_page(page)); }
    fn set_pointer(&mut self, x: f32, y: f32) { Bg3d::set_pointer(self, x, y); }
    fn repaint_after(&self) -> Option<Duration> { self.needs_repaint().then(|| Duration::from_millis(33)) }
    fn shape(&mut self, rect: egui::Rect, skin: &Skin) -> Option<egui::Shape> {
        if self.is_visible() { Some(egui::Shape::Callback(self.paint_callback(rect))) }
        else if self.has_gl_resources() { Some(egui::Shape::Callback(self.release_callback(rect))) }
        else { None }
    }
}

// Every frame, instead of `faceplate(ui)`:
let plate = zerosize_ui::faceplate_with(ui, page, &mut [&mut self.bg3d, &mut self.scanlines]);
```

`faceplate_with` fills the ground and calls each layer, deepest first: `prepare`, then `set_page` (only when the page changes) and `set_pointer` (−1..=1, for parallax), then `step`, then `shape`. It keeps the frame rate up while any layer reports motion, then draws the bands of the header and the tab bar on top.

Take line and fog colours from the `Skin` passed to `shape` (`Skin::linear` gives shader-ready RGB), so the machine follows the plugin's skin.

To let the user set how strongly the model shows, keep a 0..=1 value, return it from `Backdrop::opacity`, and put a slider on the settings page. The kit does the fading, so the renderer needs no opacity of its own:

```rust
// In `impl Backdrop for Bg3d`:
fn opacity(&self) -> f32 { self.opacity }

// On the settings page:
ui.add(AmountSlider::new(&mut self.bg3d.opacity).caption("3D OPACITY"));
```

It fades the layers under it too, so the model goes first. An editor that paints its 3D background without `faceplate_with` calls `zerosize_ui::fade(ui.painter(), rect, opacity)` right after it, before the bands and the controls.

`Scanlines` is the ready-made Bluebox layer. `examples/snapshot.rs` has `WireBox`, a backdrop drawn with plain egui lines, to show the slot without GL.

![Digicore PLAY page in the kit, with the WireBox backdrop](docs/play-studio.png)

## Gestures (every continuous control)

| Gesture | Effect |
|---|---|
| drag ↕ | 220 px per full range |
| Shift + drag | fine, 900 px per range |
| wheel | ±1 per notch |
| Alt-click | reset to `default` (else `stored`) |
| double-click | type a value: Enter sets (out of range clamps; unreadable turns `danger`), Escape cancels |

## Snapshots and measurements without a window

```sh
cargo run --release --example snapshot -- docs
```

This renders the HOME page in every preset, plus Digicore's PLAY and BANK pages, an EDIT page and a page of synth parts, to PNG through a small software rasterizer of egui's own output. Use it to check a new skin, or in CI. `cargo run --example measure` prints where text and controls land, to the quarter pixel.

## File dialogs

`dialog/` is a crate of its own, `zerosize-dialog`. Use its `AsyncFileDialog` (or the blocking `FileDialog`, from a worker thread) in place of [rfd](https://github.com/PolyMeilex/rfd)'s: the methods and results are the same. On macOS it opens the dialog after the current frame, and when macOS has no file panel to give it has `osascript` show the dialog. With rfd alone, each of the two can end the host. On Windows and Linux it is rfd itself.

```toml
zerosize-dialog = { git = "https://github.com/zerosize-audio/ui", rev = "…" }
```

## Keyboard focus on Linux

`x11/` is a crate of its own, `zerosize-x11`. baseview has no keyboard focus on X11: `Window::focus` panics there, so clicking into a text field could end the host. Call `zerosize_x11::focus(window_id)` and `has_focus(window_id)` from the plugin's copy of baseview (`src/x11/window.rs`) instead.

```toml
[target.'cfg(target_os = "linux")'.dependencies]
zerosize-x11 = { git = "https://github.com/zerosize-audio/ui", rev = "…" }
```

`baseview/` is baseview 0.4.2 with three fixes. On Linux, closing the editor waits until its thread has ended. On macOS, no hidden window stays behind for a file dialog to open on, and the editor opens before macOS 14 too, where it used to end the host. Plugins with nice-plug take it with a line under `[patch.crates-io]`, see [`baseview/ZEROSIZE.md`](baseview/ZEROSIZE.md).

## Fonts and licences

Geist and Geist Mono (SIL OFL 1.1, `assets/fonts/OFL.txt`) are embedded, at weight 400 and with hinting added so small text stays crisp on 1× displays. `assets/fonts/hint.py` makes them from the upstream variable fonts. Code: MIT OR Apache-2.0.
