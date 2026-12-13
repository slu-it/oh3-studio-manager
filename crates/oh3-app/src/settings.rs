//! The user's display settings (language, theme): loading and saving them through eframe's storage, and applying them
//! to the window (ADR 0010).

use egui::ThemePreference;
use oh3_core::{CalendarMode, HourSpan, Language, LanguageChoice, MonthWeeks, ThemeChoice};
use rust_i18n::t;

use crate::theme;

/// File name of the settings file in the data folder.
pub(crate) const FILE_NAME: &str = "settings.ron";

/// Storage key of the language choice.
const LANGUAGE_KEY: &str = "language";
/// Storage key of the theme choice.
const THEME_KEY: &str = "theme";
/// Storage key of the calendar's mode (`CalendarMode::key`).
const CALENDAR_MODE_KEY: &str = "calendar_mode";
/// Storage key of the hours the calendar's day and week views show in their height, as a decimal number.
const CALENDAR_HOURS_KEY: &str = "calendar_hours";
/// Storage key of the weeks the calendar's month view shows in its height, as a whole number.
const CALENDAR_WEEKS_KEY: &str = "calendar_weeks";

/// What the user picked on the Display tab, and how the calendar was left: its mode and zoom.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Settings {
    pub(crate) language: LanguageChoice,
    pub(crate) theme: ThemeChoice,
    pub(crate) calendar_mode: CalendarMode,
    pub(crate) calendar_span: HourSpan,
    pub(crate) calendar_weeks: MonthWeeks,
}

impl Settings {
    /// Reads the stored choices; missing storage, missing keys and unknown values give System, the Week view and 14
    /// hours (6 weeks in the month view).
    pub(crate) fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let read = |key| storage.and_then(|storage| storage.get_string(key));
        Self {
            language: read(LANGUAGE_KEY).map_or_else(Default::default, |code| LanguageChoice::from_code(&code)),
            theme: read(THEME_KEY).map_or_else(Default::default, |code| ThemeChoice::from_code(&code)),
            calendar_mode: read(CALENDAR_MODE_KEY)
                .and_then(|key| CalendarMode::from_key(&key))
                .unwrap_or_default(),
            calendar_span: read(CALENDAR_HOURS_KEY)
                .and_then(|hours| hours.parse().ok())
                .map_or_else(HourSpan::default, HourSpan::from_stored),
            calendar_weeks: read(CALENDAR_WEEKS_KEY)
                .and_then(|weeks| weeks.parse().ok())
                .map_or_else(MonthWeeks::default, MonthWeeks::from_stored),
        }
    }

    /// Writes the choices and the calendar's mode and zoom; eframe flushes them to the file.
    pub(crate) fn save(self, storage: &mut dyn eframe::Storage) {
        storage.set_string(LANGUAGE_KEY, self.language.code().to_owned());
        storage.set_string(THEME_KEY, self.theme.code().to_owned());
        storage.set_string(CALENDAR_MODE_KEY, self.calendar_mode.key().to_owned());
        storage.set_string(CALENDAR_HOURS_KEY, self.calendar_span.hours().to_string());
        storage.set_string(CALENDAR_WEEKS_KEY, self.calendar_weeks.weeks().to_string());
    }
}

/// Applies the stored settings before the first frame. `env_theme` (from `OH3_THEME`) wins over the stored theme.
pub(crate) fn apply_startup(
    ctx: &egui::Context,
    settings: Settings,
    os_language: Language,
    env_theme: Option<ThemePreference>,
) {
    apply_language(ctx, settings.language, os_language);
    ctx.set_theme(env_theme.unwrap_or_else(|| theme::preference(settings.theme)));
}

/// Makes `choice` the UI language: sets the locale and retitles the window.
pub(crate) fn apply_language(ctx: &egui::Context, choice: LanguageChoice, os_language: Language) {
    rust_i18n::set_locale(choice.resolve(os_language).code());
    ctx.send_viewport_cmd(egui::ViewportCommand::Title(t!("window.title").into_owned()));
}

/// Makes `choice` the theme.
pub(crate) fn apply_theme(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(theme::preference(choice));
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use eframe::Storage as _;
    use rstest::rstest;
    use std::collections::HashMap;

    /// An in-memory `eframe::Storage`. `FileStorage` (eframe's own) keeps a `HashMap<String, String>` too: `get_string`
    /// returns a clone of the value or `None`, `set_string` replaces the value, `remove_string` deletes it (checked in
    /// eframe-0.38.0/src/native/file_storage.rs).
    #[derive(Default)]
    pub(crate) struct MemoryStorage(pub(crate) HashMap<String, String>);

    impl eframe::Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    fn stored(language: &str, theme: &str) -> MemoryStorage {
        let mut storage = MemoryStorage::default();
        storage.set_string(LANGUAGE_KEY, language.to_owned());
        storage.set_string(THEME_KEY, theme.to_owned());
        storage
    }

    fn stored_calendar(mode: &str, hours: &str) -> MemoryStorage {
        let mut storage = MemoryStorage::default();
        storage.set_string(CALENDAR_MODE_KEY, mode.to_owned());
        storage.set_string(CALENDAR_HOURS_KEY, hours.to_owned());
        storage
    }

    #[rstest]
    #[case::stored("4", 4)]
    #[case::clamped_to_six("9", 6)]
    #[case::clamped_to_two("1", 2)]
    #[case::garbage("many", 6)]
    #[case::negative("-3", 6)]
    #[case::empty("", 6)]
    fn the_stored_month_weeks_are_loaded_and_clamped(#[case] weeks: &str, #[case] expected: u8) {
        let mut storage = MemoryStorage::default();
        storage.set_string(CALENDAR_WEEKS_KEY, weeks.to_owned());

        let settings = Settings::load(Some(&storage));

        assert_eq!(settings.calendar_weeks.weeks(), expected);
    }

    #[test]
    fn the_month_weeks_are_saved_as_a_number_and_default_to_six() {
        let settings = Settings {
            calendar_weeks: MonthWeeks::default().zoom_in().zoom_in(),
            ..Settings::default()
        };
        let mut storage = MemoryStorage::default();

        settings.save(&mut storage);

        assert_eq!(storage.get_string("calendar_weeks").as_deref(), Some("4"));
        assert_eq!(Settings::load(Some(&storage)), settings);
        assert_eq!(Settings::default().calendar_weeks.weeks(), 6);
    }

    #[test]
    fn no_storage_gives_the_defaults() {
        assert_eq!(Settings::load(None), Settings::default());
        assert_eq!(Settings::default().language, LanguageChoice::System);
        assert_eq!(Settings::default().theme, ThemeChoice::System);
        assert_eq!(Settings::default().calendar_mode, CalendarMode::Week);
        assert_eq!(Settings::default().calendar_span.hours(), 14.0);
    }

    #[test]
    fn empty_storage_gives_the_defaults() {
        assert_eq!(Settings::load(Some(&MemoryStorage::default())), Settings::default());
    }

    #[test]
    fn stored_codes_are_loaded() {
        let settings = Settings::load(Some(&stored("en", "dark")));

        assert_eq!(settings.language, LanguageChoice::English);
        assert_eq!(settings.theme, ThemeChoice::Dark);
    }

    #[test]
    fn unknown_values_give_system() {
        assert_eq!(Settings::load(Some(&stored("klingon", "blue"))), Settings::default());
    }

    #[rstest]
    #[case::day("day", "8.5", CalendarMode::Day, 8.5)]
    #[case::month("month", "24", CalendarMode::Month, 24.0)]
    #[case::clamped_to_the_whole_day("week", "99", CalendarMode::Week, 24.0)]
    #[case::clamped_to_three_hours("week", "1", CalendarMode::Week, 3.0)]
    fn the_stored_calendar_mode_and_hours_are_loaded(
        #[case] mode: &str,
        #[case] hours: &str,
        #[case] expected_mode: CalendarMode,
        #[case] expected_hours: f32,
    ) {
        let settings = Settings::load(Some(&stored_calendar(mode, hours)));

        assert_eq!(settings.calendar_mode, expected_mode);
        assert_eq!(settings.calendar_span.hours(), expected_hours);
    }

    #[rstest]
    #[case::unknown("year", "many")]
    #[case::wrong_case("Day", "NaN")]
    #[case::empty("", "")]
    fn unknown_calendar_values_give_the_week_and_14_hours(#[case] mode: &str, #[case] hours: &str) {
        let mut storage = stored_calendar("day", "8");
        storage.set_string(CALENDAR_MODE_KEY, mode.to_owned());
        storage.set_string(CALENDAR_HOURS_KEY, hours.to_owned());

        let settings = Settings::load(Some(&storage));

        assert_eq!(settings.calendar_mode, CalendarMode::Week);
        assert_eq!(settings.calendar_span, HourSpan::default());
    }

    #[rstest]
    #[case(CalendarMode::Day, HourSpan::default(), "day", "14")]
    #[case(CalendarMode::Week, HourSpan::default().zoom_in(), "week", "11.2")]
    fn the_calendar_mode_and_hours_are_saved_as_text(
        #[case] mode: CalendarMode,
        #[case] span: HourSpan,
        #[case] mode_text: &str,
        #[case] hours_text: &str,
    ) {
        let settings = Settings {
            calendar_mode: mode,
            calendar_span: span,
            ..Settings::default()
        };
        let mut storage = MemoryStorage::default();

        settings.save(&mut storage);

        assert_eq!(storage.get_string("calendar_mode").as_deref(), Some(mode_text));
        assert_eq!(storage.get_string("calendar_hours").as_deref(), Some(hours_text));
        assert_eq!(Settings::load(Some(&storage)), settings);
    }

    #[rstest]
    #[case(LanguageChoice::German, ThemeChoice::Light)]
    #[case(LanguageChoice::English, ThemeChoice::Dark)]
    #[case(LanguageChoice::System, ThemeChoice::System)]
    fn saved_settings_load_again(#[case] language: LanguageChoice, #[case] theme: ThemeChoice) {
        let settings = Settings {
            language,
            theme,
            ..Settings::default()
        };
        let mut storage = MemoryStorage::default();

        settings.save(&mut storage);

        assert_eq!(storage.get_string("language").as_deref(), Some(language.code()));
        assert_eq!(storage.get_string("theme").as_deref(), Some(theme.code()));
        assert_eq!(Settings::load(Some(&storage)), settings);
    }

    /// The commands the context queued for the window during one pass.
    fn window_commands(ctx: &egui::Context) -> Vec<egui::ViewportCommand> {
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        // No renderer takes the font texture.
        output.textures_delta.clear();
        output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or_else(Vec::new, |viewport| viewport.commands.clone())
    }

    /// A locale neither language resolves to: rust-i18n starts every process on "en", so a stale value must not look
    /// like the right answer.
    // nextest runs every test in its own process, so the global locale cannot leak into other tests.
    fn start_on_stale_locale() {
        rust_i18n::set_locale("fr");
    }

    /// Every title command of the window means the same text, in every language.
    fn has_title_command(ctx: &egui::Context) -> bool {
        window_commands(ctx).contains(&egui::ViewportCommand::Title("OH3 Studio Manager".to_owned()))
    }

    #[rstest]
    #[case::stored_english(LanguageChoice::English, Language::German, "en")]
    #[case::stored_german(LanguageChoice::German, Language::English, "de")]
    #[case::system_follows_the_os(LanguageChoice::System, Language::English, "en")]
    fn startup_applies_the_stored_language_and_retitles_the_window(
        #[case] choice: LanguageChoice,
        #[case] os: Language,
        #[case] locale: &str,
    ) {
        start_on_stale_locale();
        let ctx = egui::Context::default();
        let settings = Settings {
            language: choice,
            theme: ThemeChoice::System,
            ..Settings::default()
        };

        apply_startup(&ctx, settings, os, None);

        assert_eq!(&*rust_i18n::locale(), locale);
        assert!(has_title_command(&ctx), "no title command");
    }

    #[rstest]
    #[case::env_wins(Some(ThemePreference::Light), ThemePreference::Light)]
    #[case::stored_without_env(None, ThemePreference::Dark)]
    fn startup_theme_is_the_env_override_or_the_stored_choice(
        #[case] env: Option<ThemePreference>,
        #[case] expected: ThemePreference,
    ) {
        let ctx = egui::Context::default();
        let settings = Settings {
            language: LanguageChoice::System,
            theme: ThemeChoice::Dark,
            ..Settings::default()
        };

        apply_startup(&ctx, settings, Language::German, env);

        assert_eq!(ctx.options(|options| options.theme_preference), expected);
    }

    #[rstest]
    #[case(LanguageChoice::System, Language::German, "de")]
    #[case(LanguageChoice::System, Language::English, "en")]
    #[case(LanguageChoice::German, Language::English, "de")]
    #[case(LanguageChoice::English, Language::German, "en")]
    fn a_language_change_sets_the_locale_and_sends_the_title(
        #[case] choice: LanguageChoice,
        #[case] os: Language,
        #[case] locale: &str,
    ) {
        start_on_stale_locale();
        let ctx = egui::Context::default();

        apply_language(&ctx, choice, os);

        assert_eq!(&*rust_i18n::locale(), locale);
        assert!(has_title_command(&ctx), "no title command");
    }

    #[test]
    fn a_theme_change_sets_the_preference() {
        let ctx = egui::Context::default();

        apply_theme(&ctx, ThemeChoice::Dark);

        assert_eq!(ctx.options(|options| options.theme_preference), ThemePreference::Dark);
    }
}
