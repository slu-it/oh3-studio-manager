//! Themes: the stored choice as egui's preference, and the override for the real-app check (`OH3_THEME=dark|light`
//! wins over the stored choice at startup).

use egui::ThemePreference;
use oh3_core::ThemeChoice;

/// Maps the value of `OH3_THEME` to a theme preference; `None` when it is unset or not `dark` or `light`.
pub(crate) fn from_env(value: Option<&str>) -> Option<ThemePreference> {
    match value {
        Some("dark") => Some(ThemePreference::Dark),
        Some("light") => Some(ThemePreference::Light),
        _ => None,
    }
}

/// The egui preference for a stored choice.
pub(crate) fn preference(choice: ThemeChoice) -> ThemePreference {
    match choice {
        ThemeChoice::System => ThemePreference::System,
        ThemeChoice::Light => ThemePreference::Light,
        ThemeChoice::Dark => ThemePreference::Dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(Some("dark"), Some(ThemePreference::Dark))]
    #[case(Some("light"), Some(ThemePreference::Light))]
    #[case(Some("DARK"), None)]
    #[case(Some("blue"), None)]
    #[case(None, None)]
    fn maps_env_value(#[case] value: Option<&str>, #[case] expected: Option<ThemePreference>) {
        assert_eq!(from_env(value), expected);
    }

    #[rstest]
    #[case(ThemeChoice::System, ThemePreference::System)]
    #[case(ThemeChoice::Light, ThemePreference::Light)]
    #[case(ThemeChoice::Dark, ThemePreference::Dark)]
    fn maps_a_choice_to_the_preference(#[case] choice: ThemeChoice, #[case] expected: ThemePreference) {
        assert_eq!(preference(choice), expected);
    }
}
