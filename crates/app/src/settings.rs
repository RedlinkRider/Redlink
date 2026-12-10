use redlink_render::DEFAULT_FIELD_OF_VIEW_DEGREES;

const FIELD_OF_VIEW_STEPS: [f32; 5] = [75.0, 90.0, 100.0, 110.0, 120.0];

/// Player preferences. A later configuration file loads and saves them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub always_run: bool,
    /// Whether changes of screen melt the old screen away.
    pub screen_melt: bool,
    /// Whether game messages are shown. Source: `showMessages`.
    pub show_messages: bool,
    /// Horizontal field of view of a 4:3 view, in degrees.
    pub field_of_view_degrees: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            always_run: false,
            screen_melt: true,
            show_messages: true,
            field_of_view_degrees: DEFAULT_FIELD_OF_VIEW_DEGREES,
        }
    }
}

impl Settings {
    /// Selects the next wider field of view, wrapping to the narrowest.
    pub(crate) fn cycle_field_of_view(&mut self) {
        self.field_of_view_degrees = FIELD_OF_VIEW_STEPS
            .into_iter()
            .find(|&step| step > self.field_of_view_degrees)
            .unwrap_or(FIELD_OF_VIEW_STEPS[0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_of_view_cycles_through_its_steps_and_wraps() {
        let mut settings = Settings::default();
        assert_eq!(settings.field_of_view_degrees, 90.0);
        settings.cycle_field_of_view();
        assert_eq!(settings.field_of_view_degrees, 100.0);
        settings.cycle_field_of_view();
        settings.cycle_field_of_view();
        assert_eq!(settings.field_of_view_degrees, 120.0);
        settings.cycle_field_of_view();
        assert_eq!(settings.field_of_view_degrees, 75.0);
    }
}
