//! Theme override for the real-app check: `OH3_THEME=dark|light` forces a theme, anything else follows the system.

use egui::ThemePreference;

/// Maps the value of `OH3_THEME` to a theme preference.
pub(crate) fn from_env(value: Option<&str>) -> ThemePreference {
    match value {
        Some("dark") => ThemePreference::Dark,
        Some("light") => ThemePreference::Light,
        _ => ThemePreference::System,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(Some("dark"), ThemePreference::Dark)]
    #[case(Some("light"), ThemePreference::Light)]
    #[case(Some("DARK"), ThemePreference::System)]
    #[case(Some("blue"), ThemePreference::System)]
    #[case(None, ThemePreference::System)]
    fn maps_env_value(#[case] value: Option<&str>, #[case] expected: ThemePreference) {
        assert_eq!(from_env(value), expected);
    }
}
