const FIELD_OF_VIEW_STEPS: [f32; 5] = [75.0, 90.0, 100.0, 110.0, 120.0];

/// Player preferences. A later configuration file loads and saves them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub always_run: bool,
    /// Whether changes of screen melt the old screen away.
    pub screen_melt: bool,
    /// Whether game messages are shown. Source: `showMessages`.
    pub show_messages: bool,
    /// Mouse speed from 0 to 9. Source: `mouseSensitivity`.
    pub mouse_sensitivity: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            always_run: false,
            screen_melt: true,
            show_messages: true,
            mouse_sensitivity: 5,
        }
    }
}

impl Settings {
    /// How much the mouse sensitivity scales mouse motion: 1 at the default
    /// of 5, as the original's `(sensitivity + 5) / 10`. Source:
    /// `G_Responder`.
    pub(crate) fn mouse_scale(&self) -> f32 {
        (f32::from(self.mouse_sensitivity) + 5.0) / 10.0
    }

    pub(crate) fn change_mouse_sensitivity(&mut self, faster: bool) {
        self.mouse_sensitivity = if faster {
            (self.mouse_sensitivity + 1).min(9)
        } else {
            self.mouse_sensitivity.saturating_sub(1)
        };
    }
}

/// Redlink-owned presentation preferences, separate from classic game settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RedlinkSettings {
    /// Horizontal field of view of a 4:3 view, in degrees.
    pub field_of_view_degrees: f32,
    /// Whether frames wait for the display's refresh.
    pub vsync: bool,
}

impl Default for RedlinkSettings {
    fn default() -> Self {
        Self {
            field_of_view_degrees:
                redlink_render::DEFAULT_FIELD_OF_VIEW_DEGREES,
            vsync: true,
        }
    }
}

impl RedlinkSettings {
    pub(crate) fn change_field_of_view(&mut self, wider: bool) {
        let current = FIELD_OF_VIEW_STEPS
            .iter()
            .position(|&step| step == self.field_of_view_degrees)
            .unwrap_or(1);
        let next = if wider {
            (current + 1) % FIELD_OF_VIEW_STEPS.len()
        } else {
            (current + FIELD_OF_VIEW_STEPS.len() - 1)
                % FIELD_OF_VIEW_STEPS.len()
        };
        if let Some(step) = FIELD_OF_VIEW_STEPS.get(next) {
            self.field_of_view_degrees = *step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redlink_field_of_view_cycles_through_its_steps_and_wraps() {
        let mut settings = RedlinkSettings::default();
        assert_eq!(settings.field_of_view_degrees, 90.0);
        settings.change_field_of_view(true);
        assert_eq!(settings.field_of_view_degrees, 100.0);
        settings.change_field_of_view(true);
        settings.change_field_of_view(true);
        assert_eq!(settings.field_of_view_degrees, 120.0);
        settings.change_field_of_view(true);
        assert_eq!(settings.field_of_view_degrees, 75.0);
        settings.change_field_of_view(false);
        assert_eq!(settings.field_of_view_degrees, 120.0);
    }
}
