//! Window events: keys, mouse look, focus and resizing.

use redlink_render::{Renderer, SurfaceSize};
use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;
use sdl3::mouse::MouseUtil;
use sdl3::video::Window;

use crate::automap::AutomapController;
use crate::controls::{InputState, set_mouse_capture};

/// What the event loop does after an event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum EventResponse {
    Continue,
    /// The window lost or regained focus; time spent away is not a frame.
    FocusChanged,
    Quit,
}

/// The input side of the window: the window, its mouse and the controls
/// held in it.
pub(super) struct WindowInput<'w> {
    pub(super) window: &'w Window,
    pub(super) mouse: MouseUtil,
    pub(super) state: InputState,
    /// Whether a click captures the mouse; without a scene there is nothing
    /// to look at.
    pub(super) capture_on_click: bool,
}

impl WindowInput<'_> {
    pub(super) fn set_capture(&mut self, captured: bool) {
        set_mouse_capture(&self.mouse, self.window, &mut self.state, captured);
    }

    /// Applies one event. The automap, when open, takes keys first.
    pub(super) fn handle_event(
        &mut self,
        event: Event,
        mut automap: Option<&mut AutomapController>,
        renderer: &mut Renderer<'_>,
    ) -> EventResponse {
        match event {
            Event::Quit { .. } => return EventResponse::Quit,
            Event::KeyDown {
                keycode: Some(Keycode::Escape),
                repeat: false,
                ..
            } if self.state.mouse_captured => {
                self.set_capture(false);
            }
            Event::KeyDown {
                keycode: Some(Keycode::Escape),
                repeat: false,
                ..
            } => return EventResponse::Quit,
            Event::KeyDown {
                window_id,
                scancode: Some(scancode),
                repeat: false,
                ..
            } if window_id == self.window.id() => {
                if !automap
                    .as_mut()
                    .is_some_and(|automap| automap.set_key(scancode, true))
                {
                    self.state.set_key(scancode, true);
                }
            }
            Event::KeyUp { window_id, scancode: Some(scancode), .. }
                if window_id == self.window.id() =>
            {
                if let Some(automap) = &mut automap {
                    automap.set_key(scancode, false);
                }
                self.state.set_key(scancode, false);
            }
            Event::MouseMotion { window_id, xrel, yrel, .. }
                if window_id == self.window.id()
                    && self.state.mouse_captured =>
            {
                self.state.look_x += xrel;
                self.state.look_y += yrel;
            }
            Event::MouseButtonDown { window_id, .. }
                if window_id == self.window.id()
                    && self.capture_on_click
                    && !self.state.mouse_captured =>
            {
                self.set_capture(true);
            }
            Event::Window {
                window_id,
                win_event: WindowEvent::CloseRequested,
                ..
            } if window_id == self.window.id() => return EventResponse::Quit,
            Event::Window {
                window_id,
                win_event:
                    WindowEvent::PixelSizeChanged(_, _)
                    | WindowEvent::Resized(_, _)
                    | WindowEvent::Maximized
                    | WindowEvent::Restored,
                ..
            } if window_id == self.window.id() => {
                let (width, height) = self.window.size_in_pixels();
                renderer.resize(SurfaceSize::new(width, height));
            }
            Event::Window {
                window_id,
                win_event: WindowEvent::FocusLost,
                ..
            } if window_id == self.window.id() => {
                self.state.focus_lost();
                self.set_capture(false);
                return EventResponse::FocusChanged;
            }
            Event::Window {
                window_id,
                win_event: WindowEvent::FocusGained,
                ..
            } if window_id == self.window.id() => {
                if self.state.focus_gained() {
                    self.set_capture(true);
                }
                return EventResponse::FocusChanged;
            }
            _ => {}
        }
        EventResponse::Continue
    }
}
