//! The mouse wheel as steps.

use egui::{Event, MouseWheelUnit, TouchPhase, Ui};

/// How far the wheel turned this frame, in points (up is positive), kept from any parent that
/// would scroll by it. A control steps by its sign: egui only offers the wheel smoothed over
/// several frames, which would count one notch many times, so this reads the events themselves.
pub(super) fn take(ui: &Ui) -> f32 {
    let options = ui.ctx().options(|o| o.input_options);
    ui.input_mut(|i| {
        i.smooth_scroll_delta.y = 0.0;
        let page = i.viewport_rect().height();
        i.events
            .iter()
            .filter_map(|event| match event {
                // Shift turns the wheel sideways, as it does in egui.
                Event::MouseWheel {
                    unit,
                    delta,
                    phase: TouchPhase::Move,
                    modifiers,
                    ..
                } if !modifiers.matches_any(options.horizontal_scroll_modifier) => {
                    Some(match unit {
                        MouseWheelUnit::Point => delta.y,
                        MouseWheelUnit::Line => delta.y * options.line_scroll_speed,
                        MouseWheelUnit::Page => delta.y * page,
                    })
                }
                _ => None,
            })
            .sum()
    })
}
