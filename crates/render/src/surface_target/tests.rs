use std::ptr::NonNull;

use raw_window_handle::{
    AppKitDisplayHandle, RawDisplayHandle, WaylandDisplayHandle,
    WindowsDisplayHandle, XlibDisplayHandle,
};

use super::DisplayConnection;

#[test]
fn only_wayland_and_xlib_connections_are_wrapped() {
    let mut display = 0_u8;
    let pointer = NonNull::from(&mut display).cast();
    for (raw, wrapped) in [
        (RawDisplayHandle::Wayland(WaylandDisplayHandle::new(pointer)), true),
        (
            RawDisplayHandle::Xlib(XlibDisplayHandle::new(Some(pointer), 0)),
            true,
        ),
        (RawDisplayHandle::Windows(WindowsDisplayHandle::new()), false),
        (RawDisplayHandle::AppKit(AppKitDisplayHandle::new()), false),
    ] {
        assert_eq!(
            DisplayConnection::from_raw(raw).is_some(),
            wrapped,
            "{raw:?}"
        );
    }
}
