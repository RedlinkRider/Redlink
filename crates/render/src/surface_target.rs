//! Lifetime-bound native handle bridge for wgpu surface creation.

use std::marker::PhantomData;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle,
    RawDisplayHandle, RawWindowHandle,
};

/// Native window handles whose owner is borrowed for the target lifetime.
///
/// This type records handle lifetime without claiming that the platform window
/// itself is safe to send to or share with other threads. It can only be
/// created from a safe raw-window-handle provider.
#[derive(Debug)]
pub struct NativeSurfaceTarget<'window> {
    raw_window: RawWindowHandle,
    raw_display: RawDisplayHandle,
    _window_lifetime: PhantomData<&'window ()>,
}

impl<'window> NativeSurfaceTarget<'window> {
    /// Borrows a platform window and captures its current native handles.
    pub fn from_window(
        window: &'window (impl HasWindowHandle + HasDisplayHandle),
    ) -> Result<Self, HandleError> {
        Ok(Self {
            raw_window: window.window_handle()?.as_raw(),
            raw_display: window.display_handle()?.as_raw(),
            _window_lifetime: PhantomData,
        })
    }
}

/// Creates a surface while restoring the lifetime erased by raw handles.
#[allow(
    unsafe_code,
    reason = "audited native handles remain valid for the borrowed window lifetime"
)]
pub(super) fn create_surface<'window>(
    instance: &wgpu::Instance,
    target: NativeSurfaceTarget<'window>,
) -> Result<wgpu::Surface<'window>, wgpu::CreateSurfaceError> {
    // SAFETY: `NativeSurfaceTarget` can only be constructed by borrowing a
    // safe window/display handle provider for `'window`. Its private fields
    // prevent replacement with unrelated raw handles, and the returned
    // surface carries the same lifetime, so both native handles remain valid
    // until after the surface is dropped.
    unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(target.raw_display),
            raw_window_handle: target.raw_window,
        })
    }
}

/// The window system's display connection, which wgpu's GL backend needs
/// when its instance is created on Linux.
///
/// It is created only from a [`NativeSurfaceTarget`] and only for Wayland
/// and Xlib, whose display connections are thread-safe: libwayland's
/// `wl_display` is designed for multi-threaded clients, and libX11 1.8 and
/// later initialize Xlib threading automatically. The renderer owns the
/// wgpu instance holding it and borrows the window for `'window`, so the
/// connection outlives every use.
#[derive(Debug)]
pub(super) struct DisplayConnection {
    raw: RawDisplayHandle,
}

impl DisplayConnection {
    /// The display connection of `target`, when its window system needs
    /// one for GL. Other platforms' display handles carry no connection.
    pub(super) fn of(target: &NativeSurfaceTarget<'_>) -> Option<Self> {
        Self::from_raw(target.raw_display)
    }

    fn from_raw(raw: RawDisplayHandle) -> Option<Self> {
        matches!(raw, RawDisplayHandle::Wayland(_) | RawDisplayHandle::Xlib(_))
            .then_some(Self { raw })
    }
}

#[allow(
    unsafe_code,
    reason = "audited Wayland/Xlib display connection; see DisplayConnection"
)]
impl HasDisplayHandle for DisplayConnection {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: `raw` came from a `NativeSurfaceTarget` borrowing a live
        // window, and the renderer owning this connection cannot outlive
        // that borrow, so the connection is valid while `self` exists.
        Ok(unsafe { DisplayHandle::borrow_raw(self.raw) })
    }
}

// SAFETY: only Wayland and Xlib connections are wrapped (see
// `DisplayConnection::from_raw`); both libraries support use of one
// connection from several threads, as documented on the type.
#[allow(unsafe_code, reason = "audited Wayland/Xlib display connection")]
unsafe impl Send for DisplayConnection {}
// SAFETY: as for `Send`.
#[allow(unsafe_code, reason = "audited Wayland/Xlib display connection")]
unsafe impl Sync for DisplayConnection {}

#[cfg(test)]
mod tests;
