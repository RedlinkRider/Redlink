//! Lifetime-bound native handle bridge for wgpu surface creation.

use std::marker::PhantomData;

use raw_window_handle::{
    HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle,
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
