/// The language of the user interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    /// German, the default for every locale that is not English.
    #[default]
    German,
    /// English, for locales whose language subtag is `en`.
    English,
}

impl Language {
    /// Picks the UI language for an OS locale such as `en-US`, `en_GB.UTF-8` or `de-DE`.
    ///
    /// The language subtag (the part before `-`, `_`, `.` or `@`) decides: `en` in any case gives English,
    /// everything else — including no locale at all — gives German.
    pub fn from_locale(locale: Option<&str>) -> Self {
        let subtag = locale
            .and_then(|l| l.split(['-', '_', '.', '@']).next())
            .unwrap_or_default();
        if subtag.eq_ignore_ascii_case("en") {
            Self::English
        } else {
            Self::German
        }
    }

    /// The locale code the translation catalogue uses for this language.
    pub fn code(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Language;
    use rstest::rstest;

    #[rstest]
    #[case::bcp47("en-US")]
    #[case::posix_with_codeset("en_GB.UTF-8")]
    #[case::bare("en")]
    #[case::upper_case("EN-us")]
    #[case::modifier("en@euro")]
    fn english_locales_give_english(#[case] locale: &str) {
        assert_eq!(Language::from_locale(Some(locale)), Language::English);
    }

    #[rstest]
    #[case::german("de-DE")]
    #[case::other_language("fr-FR")]
    #[case::starts_with_en_but_other_language("eng")]
    #[case::empty("")]
    #[case::posix_c_locale("C")]
    fn other_locales_give_german(#[case] locale: &str) {
        assert_eq!(Language::from_locale(Some(locale)), Language::German);
    }

    #[test]
    fn no_locale_gives_german() {
        assert_eq!(Language::from_locale(None), Language::German);
    }

    #[rstest]
    #[case(Language::German, "de")]
    #[case(Language::English, "en")]
    fn code_names_the_catalogue_locale(#[case] language: Language, #[case] code: &str) {
        assert_eq!(language.code(), code);
    }
}
