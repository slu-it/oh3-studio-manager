//! The user's preferences: the UI language and the theme, each with "follow the system" as the default, and how often
//! the database is backed up.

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

/// How often the backup thread writes an interval backup (ADR 0024).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackupInterval {
    /// No interval backups; manual and exit backups still run.
    Off,
    Minutes15,
    Minutes30,
    #[default]
    Hour1,
    Hours2,
    Hours4,
}

impl BackupInterval {
    /// Every interval, shortest first, as the settings offer them.
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::Minutes15,
        Self::Minutes30,
        Self::Hour1,
        Self::Hours2,
        Self::Hours4,
    ];

    /// The stored code: `off`, or the minutes (`15`, `30`, `60`, `120`, `240`).
    pub fn code(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Minutes15 => "15",
            Self::Minutes30 => "30",
            Self::Hour1 => "60",
            Self::Hours2 => "120",
            Self::Hours4 => "240",
        }
    }

    /// The interval stored as `code`; anything unknown is [`BackupInterval::Hour1`].
    pub fn from_code(code: &str) -> Self {
        match code {
            "off" => Self::Off,
            "15" => Self::Minutes15,
            "30" => Self::Minutes30,
            "120" => Self::Hours2,
            "240" => Self::Hours4,
            _ => Self::Hour1,
        }
    }

    /// The minutes between two interval backups; `None` for [`BackupInterval::Off`].
    pub fn minutes(self) -> Option<u32> {
        match self {
            Self::Off => None,
            Self::Minutes15 => Some(15),
            Self::Minutes30 => Some(30),
            Self::Hour1 => Some(60),
            Self::Hours2 => Some(120),
            Self::Hours4 => Some(240),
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

    #[rstest]
    #[case(BackupInterval::Off, "off")]
    #[case(BackupInterval::Minutes15, "15")]
    #[case(BackupInterval::Minutes30, "30")]
    #[case(BackupInterval::Hour1, "60")]
    #[case(BackupInterval::Hours2, "120")]
    #[case(BackupInterval::Hours4, "240")]
    fn backup_interval_codes_round_trip(#[case] interval: BackupInterval, #[case] code: &str) {
        assert_eq!(interval.code(), code);
        assert_eq!(BackupInterval::from_code(code), interval);
    }

    #[rstest]
    #[case("")]
    #[case("90")]
    #[case("Off")]
    #[case("60 ")]
    fn unknown_backup_interval_codes_give_an_hour(#[case] code: &str) {
        assert_eq!(BackupInterval::from_code(code), BackupInterval::Hour1);
    }

    #[rstest]
    #[case(BackupInterval::Off, None)]
    #[case(BackupInterval::Minutes15, Some(15))]
    #[case(BackupInterval::Minutes30, Some(30))]
    #[case(BackupInterval::Hour1, Some(60))]
    #[case(BackupInterval::Hours2, Some(120))]
    #[case(BackupInterval::Hours4, Some(240))]
    fn backup_interval_minutes(#[case] interval: BackupInterval, #[case] minutes: Option<u32>) {
        assert_eq!(interval.minutes(), minutes);
    }

    #[test]
    fn all_backup_intervals_are_listed_off_first_then_shortest_first() {
        assert_eq!(
            BackupInterval::ALL,
            [
                BackupInterval::Off,
                BackupInterval::Minutes15,
                BackupInterval::Minutes30,
                BackupInterval::Hour1,
                BackupInterval::Hours2,
                BackupInterval::Hours4,
            ]
        );
    }
}
