//! Audited SDL3-to-wgpu window-handle adapter.

#![allow(
    unsafe_code,
    reason = "the documented SDL3/wgpu adapter requires Send and Sync assertions"
)]

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use sdl3::video::Window;

/// Allows wgpu to retain SDL3's native handles for a presentation surface.
///
/// SDL windows must still be created, accessed and destroyed on the application
/// thread. This wrapper does not expose the window or permit SDL operations
/// from another thread; it only forwards raw-handle queries during safe wgpu
/// surface creation. The borrow guarantees that the window outlives the target
/// and the resulting surface.
#[derive(Clone, Copy)]
pub(crate) struct SdlWindowSurfaceTarget<'window>(&'window Window);

impl<'window> SdlWindowSurfaceTarget<'window> {
    pub(crate) const fn new(window: &'window Window) -> Self {
        Self(window)
    }
}

// SAFETY: The wrapper only carries an immutable, lifetime-bound window
// reference and exposes raw native handles. It does not expose SDL's Window or
// make SDL operations callable across threads. wgpu retains the wrapper solely
// to keep the native handle owner alive for the Surface lifetime.
unsafe impl Send for SdlWindowSurfaceTarget<'_> {}

// SAFETY: As above, sharing this opaque handle provider cannot be used to call
// SDL window APIs. The application keeps all SDL access on its owning thread.
unsafe impl Sync for SdlWindowSurfaceTarget<'_> {}

impl HasWindowHandle for SdlWindowSurfaceTarget<'_> {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for SdlWindowSurfaceTarget<'_> {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}
