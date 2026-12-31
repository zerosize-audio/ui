//! Needs an X server: `xvfb-run cargo test -p zerosize-x11 -- --ignored`

#![cfg(target_os = "linux")]

use x11rb::{
    COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT,
    connection::Connection as _,
    protocol::{
        Event,
        xproto::{ConnectionExt as _, CreateWindowAux, EventMask, InputFocus, WindowClass},
    },
    rust_connection::RustConnection,
};
use zerosize_x11::{focus, has_focus};

/// A window in `parent`, as baseview opens an editor in the host's. Not shown yet.
fn window(connection: &RustConnection, parent: u32) -> u32 {
    let id = connection.generate_id().unwrap();
    let keys = CreateWindowAux::new().event_mask(EventMask::KEY_PRESS | EventMask::FOCUS_CHANGE);
    connection
        .create_window(
            COPY_DEPTH_FROM_PARENT,
            id,
            parent,
            0,
            0,
            100,
            100,
            0,
            WindowClass::INPUT_OUTPUT,
            COPY_FROM_PARENT,
            &keys,
        )
        .unwrap()
        .check()
        .unwrap();
    id
}

fn show(connection: &RustConnection, window: u32) {
    connection.map_window(window).unwrap().check().unwrap();
}

#[test]
#[ignore = "needs an X server"]
fn an_editor_takes_the_keyboard_from_its_host_and_gives_it_back() {
    let (connection, screen) = RustConnection::connect(None).unwrap();
    let root = connection.setup().roots[screen].root;
    let host = window(&connection, root);
    show(&connection, host);
    let editor = window(&connection, host);

    // Refused while the editor is not on screen, without a panic.
    assert!(!focus(editor));
    show(&connection, editor);

    assert!(focus(host));
    assert!(has_focus(host) && !has_focus(editor));
    assert!(focus(editor));
    assert!(has_focus(editor) && !has_focus(host));
    let mut told = false;
    while let Some(event) = connection.poll_for_event().unwrap() {
        told |= matches!(event, Event::FocusIn(e) if e.event == editor);
    }
    assert!(told, "the editor's own connection hears of it");

    connection.destroy_window(editor).unwrap().check().unwrap();
    assert!(has_focus(host), "the host has the keyboard again");
    assert!(!focus(editor), "a window that is gone is refused");

    connection
        .set_input_focus(InputFocus::POINTER_ROOT, root, x11rb::CURRENT_TIME)
        .unwrap()
        .check()
        .unwrap();
}
