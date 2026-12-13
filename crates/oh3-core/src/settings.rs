//! The user's display preferences: the UI language and the theme, each with "follow the system" as the default.

use crate::Language;

/// Which UI language the user picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LanguageChoice {
    /// The OS language (ADR 0005).
    #[default]
    System,
    German,
    English,
}

impl LanguageChoice {
    /// The stored code: `system`, `de` or `en`.
    pub fn code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::German => "de",
            Self::English => "en",
        }
    }

    /// The choice stored as `code`; anything unknown is [`LanguageChoice::System`].
    pub fn from_code(code: &str) -> Self {
        match code {
            "de" => Self::German,
            "en" => Self::English,
            _ => Self::System,
        }
    }

    /// The language to show: the picked one, or `os` for [`LanguageChoice::System`].
    pub fn resolve(self, os: Language) -> Language {
        match self {
            Self::System => os,
            Self::German => Language::German,
            Self::English => Language::English,
        }
    }
}

/// Which theme the user picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeChoice {
    /// The OS theme.
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    /// The stored code: `system`, `light` or `dark`.
    pub fn code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// The choice stored as `code`; anything unknown is [`ThemeChoice::System`].
    pub fn from_code(code: &str) -> Self {
        match code {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(LanguageChoice::System, "system")]
    #[case(LanguageChoice::German, "de")]
    #[case(LanguageChoice::English, "en")]
    fn language_codes_round_trip(#[case] choice: LanguageChoice, #[case] code: &str) {
        assert_eq!(choice.code(), code);
        assert_eq!(LanguageChoice::from_code(code), choice);
    }

    #[rstest]
    #[case(ThemeChoice::System, "system")]
    #[case(ThemeChoice::Light, "light")]
    #[case(ThemeChoice::Dark, "dark")]
    fn theme_codes_round_trip(#[case] choice: ThemeChoice, #[case] code: &str) {
        assert_eq!(choice.code(), code);
        assert_eq!(ThemeChoice::from_code(code), choice);
    }

    #[rstest]
    #[case("")]
    #[case("DE")]
    #[case("english")]
    #[case("blue")]
    fn unknown_codes_give_system(#[case] code: &str) {
        assert_eq!(LanguageChoice::from_code(code), LanguageChoice::System);
        assert_eq!(ThemeChoice::from_code(code), ThemeChoice::System);
    }

    #[rstest]
    #[case(LanguageChoice::System, Language::German, Language::German)]
    #[case(LanguageChoice::System, Language::English, Language::English)]
    #[case(LanguageChoice::German, Language::German, Language::German)]
    #[case(LanguageChoice::German, Language::English, Language::German)]
    #[case(LanguageChoice::English, Language::German, Language::English)]
    #[case(LanguageChoice::English, Language::English, Language::English)]
    fn resolve_picks_the_choice_or_the_os_language(
        #[case] choice: LanguageChoice,
        #[case] os: Language,
        #[case] expected: Language,
    ) {
        assert_eq!(choice.resolve(os), expected);
    }
}
