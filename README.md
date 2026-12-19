# zerosize-ui

The line-art control kit shared by Zerosize Audio plugin editors, for **egui 0.31** (the version `nih_plug_egui` resolves to, so these widgets take its `Ui` directly).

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
| `line()` | 20 % | faceplate frame, tab-bar rule, dividers |
| `field()` | 7 % | text fields, typed-value entry |

Presets: `Skin::STUDIO` (VXT), `Skin::BLUEPRINT` (Bluebox), `Skin::SILVER` (K5000RS).

For a new skin, keep ground↔ink ≥ 7:1 and ground↔accent ≥ 3:1. Check with `Skin::contrast`. With those, captions reach 4.5:1 and outlines 3:1.

The accent marks *one* thing at a time: the current page, a switched-on engine, a value that differs from the stored patch, the control being dragged.

## Wiring it into nih-plug

```rust
use nih_plug_egui::{create_egui_editor, egui};
use zerosize_ui::{Knob, Skin, metrics};

create_egui_editor(
    editor_state,
    (),
    |ctx, _| zerosize_ui::install(ctx, Skin::BLUEPRINT), // fonts + colours, once
    move |ctx, setter, _| {
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let plate = zerosize_ui::faceplate(ui);
            // … lay out the page on the 1280 × 960 canvas …
            let param = &params.cutoff;
            let mut v = param.value();
            let resp = ui.add(Knob::new(&mut v, 0..=127).label("CUTOFF").slot("E1").stored(stored.cutoff));
            if resp.drag_started() { setter.begin_set_parameter(param); }
            if resp.changed() {
                if !resp.dragged() { setter.begin_set_parameter(param); }
                setter.set_parameter(param, v);
                if !resp.dragged() { setter.end_set_parameter(param); }
            }
            if resp.drag_stopped() { setter.end_set_parameter(param); }
        });
    },
)
```

Editors are a fixed 1280 × 960 logical canvas (`metrics::CANVAS_W` and `metrics::CANVAS_H`). To scale them, use egui's `pixels_per_point` (50, 75, 100 or 125 %); never reflow the layout. `examples/snapshot.rs` builds a complete HOME page and is the reference layout.

## Widgets

| Widget | What |
|---|---|
| `Knob` | value ring, `Large` 112 / `Medium` 88 / `Small` 64 / `Mini` 20; arc turns accent when dragged or ≠ `stored` |
| `Button` | 36 px outlined; `strong` for the primary action; `Icon::Dice / Stop / Play` |
| `Capsule` | pill toggle with LED, for engine-wide switches in the header |
| `Segment` | inline options, accent underline on the chosen one, optional caption |
| `AmountSlider` | 0..=1 amount with percentage (randomise AMOUNT) |
| `patch_stepper` | huge program number between ‹ › |
| `Header` | 60 px top bar: wordmark, `Readout`s, status, right-aligned tools |
| `TabBar` | 80 px bottom navigation, accent dot over the active page |
| `Node`, `signal_chain` | signal-flow blocks and the wired row of them |
| `DotGraph`, `Envelope` | dotted-grid plots and ADSR drawings |
| `Field`, `Label`, `body`, `rule`, `faceplate` | fields, tracked text, prose, dividers, the frame |

Lower level: `paint_tracked` / `tracked_width` for letter-spaced text in any `Type` of the scale, and the `entry` module for typed values on your own controls.

## Gestures (every continuous control)

| Gesture | Effect |
|---|---|
| drag ↕ | 220 px per full range |
| Shift + drag | fine, 900 px per range |
| wheel | ±1 per notch |
| Alt-click | reset to `default` (else `stored`) |
| double-click | type a value: Enter sets (out of range clamps; unreadable turns `danger`), Escape cancels |

## Snapshots without a window

```sh
cargo run --release --example snapshot -- docs
```

This renders the HOME page in every preset to PNG through a small software rasterizer of egui's own output. Use it to check a new skin, or in CI.

## Fonts and licences

Geist and Geist Mono (SIL OFL 1.1, `assets/fonts/OFL.txt`) are embedded. Code: MIT OR Apache-2.0.
