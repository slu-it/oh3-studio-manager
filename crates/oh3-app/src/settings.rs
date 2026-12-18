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
/// Storage key of whether the Overview's unpaid panel is open: `true` or `false`.
const UNPAID_OPEN_KEY: &str = "overview_unpaid_open";

/// The mode and zoom one page (the Overview or the studio pages) keeps for its calendar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CalendarSettings {
    pub(crate) mode: CalendarMode,
    /// The hours the day and week views show in their height.
    pub(crate) span: HourSpan,
    /// The weeks the month view shows in its height.
    pub(crate) weeks: MonthWeeks,
}

impl CalendarSettings {
    /// `mode` with the default zoom.
    fn in_mode(mode: CalendarMode) -> Self {
        Self {
            mode,
            span: HourSpan::default(),
            weeks: MonthWeeks::default(),
        }
    }

    /// Reads the set stored under `<prefix>_mode`, `<prefix>_hours` (a decimal number) and `<prefix>_weeks` (a whole
    /// number); each missing or bad value gives `default`'s.
    fn read(read: &impl Fn(&str) -> Option<String>, prefix: &str, default: Self) -> Self {
        Self {
            mode: read(&format!("{prefix}_mode"))
                .and_then(|key| CalendarMode::from_key(&key))
                .unwrap_or(default.mode),
            span: read(&format!("{prefix}_hours"))
                .and_then(|hours| hours.parse().ok())
                .map_or(default.span, HourSpan::from_stored),
            weeks: read(&format!("{prefix}_weeks"))
                .and_then(|weeks| weeks.parse().ok())
                .map_or(default.weeks, MonthWeeks::from_stored),
        }
    }

    /// Writes the set under the keys [`Self::read`] reads.
    fn write(self, storage: &mut dyn eframe::Storage, prefix: &str) {
        storage.set_string(&format!("{prefix}_mode"), self.mode.key().to_owned());
        storage.set_string(&format!("{prefix}_hours"), self.span.hours().to_string());
        storage.set_string(&format!("{prefix}_weeks"), self.weeks.weeks().to_string());
    }
}

/// Key prefix of the Overview's calendar set.
const OVERVIEW_PREFIX: &str = "overview";
/// Key prefix of the studio pages' calendar set.
const STUDIO_PREFIX: &str = "studio";

/// What the user picked on the Display tab, and how the calendars were left: the Overview's and the studio pages' mode
/// and zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) language: LanguageChoice,
    pub(crate) theme: ThemeChoice,
    pub(crate) overview: CalendarSettings,
    pub(crate) studio: CalendarSettings,
    /// Whether the Overview's panel of unpaid bookings is open, not collapsed to its strip.
    pub(crate) unpaid_open: bool,
}

impl Default for Settings {
    /// System language and theme; the Overview in the Day view with the unpaid panel open, the studio pages in the Week
    /// view.
    fn default() -> Self {
        Self {
            language: LanguageChoice::default(),
            theme: ThemeChoice::default(),
            overview: CalendarSettings::in_mode(CalendarMode::Day),
            studio: CalendarSettings::in_mode(CalendarMode::Week),
            unpaid_open: true,
        }
    }
}

impl Settings {
    /// Reads the stored choices; missing storage, missing keys and unknown values give the defaults, each value on its
    /// own.
    pub(crate) fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let read = |key: &str| storage.and_then(|storage| storage.get_string(key));
        let default = Self::default();
        Self {
            language: read(LANGUAGE_KEY).map_or_else(Default::default, |code| LanguageChoice::from_code(&code)),
            theme: read(THEME_KEY).map_or_else(Default::default, |code| ThemeChoice::from_code(&code)),
            overview: CalendarSettings::read(&read, OVERVIEW_PREFIX, default.overview),
            studio: CalendarSettings::read(&read, STUDIO_PREFIX, default.studio),
            unpaid_open: read(UNPAID_OPEN_KEY)
                .and_then(|flag| flag_of(&flag))
                .unwrap_or(default.unpaid_open),
        }
    }

    /// Writes the choices, both calendars' mode and zoom and the unpaid panel's flag; eframe flushes them to the file.
    pub(crate) fn save(self, storage: &mut dyn eframe::Storage) {
        storage.set_string(LANGUAGE_KEY, self.language.code().to_owned());
        storage.set_string(THEME_KEY, self.theme.code().to_owned());
        self.overview.write(storage, OVERVIEW_PREFIX);
        self.studio.write(storage, STUDIO_PREFIX);
        storage.set_string(UNPAID_OPEN_KEY, self.unpaid_open.to_string());
    }
}

/// The flag stored as `true` or `false`; `None` for anything else.
fn flag_of(stored: &str) -> Option<bool> {
    match stored {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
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

    /// A storage with one calendar set under `prefix` (`overview` or `studio`).
    fn stored_calendar(prefix: &str, mode: &str, hours: &str, weeks: &str) -> MemoryStorage {
        let mut storage = MemoryStorage::default();
        storage.set_string(&format!("{prefix}_mode"), mode.to_owned());
        storage.set_string(&format!("{prefix}_hours"), hours.to_owned());
        storage.set_string(&format!("{prefix}_weeks"), weeks.to_owned());
        storage
    }

    fn page(settings: Settings, studio: bool) -> CalendarSettings {
        if studio { settings.studio } else { settings.overview }
    }

    #[rstest]
    #[case::stored("4", 4)]
    #[case::clamped_to_six("9", 6)]
    #[case::clamped_to_two("1", 2)]
    #[case::garbage("many", 6)]
    #[case::negative("-3", 6)]
    #[case::empty("", 6)]
    fn the_stored_month_weeks_are_loaded_and_clamped(
        #[values("overview", "studio")] prefix: &str,
        #[case] weeks: &str,
        #[case] expected: u8,
    ) {
        let storage = stored_calendar(prefix, "week", "14", weeks);

        let settings = Settings::load(Some(&storage));

        assert_eq!(page(settings, prefix == "studio").weeks.weeks(), expected);
    }

    #[test]
    fn no_storage_gives_the_defaults_of_each_page() {
        let settings = Settings::load(None);

        assert_eq!(settings, Settings::default());
        assert_eq!(settings.language, LanguageChoice::System);
        assert_eq!(settings.theme, ThemeChoice::System);
        assert_eq!(settings.overview.mode, CalendarMode::Day);
        assert_eq!(settings.studio.mode, CalendarMode::Week);
        assert!(settings.unpaid_open, "the unpaid panel starts closed");
        for set in [settings.overview, settings.studio] {
            assert_eq!(set.span.hours(), 14.0);
            assert_eq!(set.weeks.weeks(), 6);
        }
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
    fn the_stored_mode_and_hours_are_loaded_for_each_page(
        #[values("overview", "studio")] prefix: &str,
        #[case] mode: &str,
        #[case] hours: &str,
        #[case] expected_mode: CalendarMode,
        #[case] expected_hours: f32,
    ) {
        let settings = Settings::load(Some(&stored_calendar(prefix, mode, hours, "6")));

        let set = page(settings, prefix == "studio");
        assert_eq!(set.mode, expected_mode);
        assert_eq!(set.span.hours(), expected_hours);
    }

    #[rstest]
    #[case::unknown("year", "many")]
    #[case::wrong_case("Day", "NaN")]
    #[case::empty("", "")]
    fn a_bad_value_gives_that_pages_default_and_leaves_the_other_page(
        #[values("overview", "studio")] prefix: &str,
        #[case] mode: &str,
        #[case] hours: &str,
    ) {
        let other = if prefix == "studio" { "overview" } else { "studio" };
        let mut storage = stored_calendar(other, "month", "8", "3");
        for (key, value) in [("mode", mode), ("hours", hours), ("weeks", "x")] {
            storage.set_string(&format!("{prefix}_{key}"), value.to_owned());
        }

        let settings = Settings::load(Some(&storage));

        let defaults = Settings::default();
        assert_eq!(page(settings, prefix == "studio"), page(defaults, prefix == "studio"));
        let kept = page(settings, prefix != "studio");
        assert_eq!(
            (kept.mode, kept.span.hours(), kept.weeks.weeks()),
            (CalendarMode::Month, 8.0, 3)
        );
    }

    #[rstest]
    #[case::mode("mode", CalendarMode::Week, 8.0, 3)]
    #[case::hours("hours", CalendarMode::Month, 14.0, 3)]
    #[case::weeks("weeks", CalendarMode::Month, 8.0, 6)]
    fn a_bad_key_gives_its_own_default_and_leaves_the_other_keys_of_its_page(
        #[values("overview", "studio")] prefix: &str,
        #[case] bad: &str,
        #[case] mode: CalendarMode,
        #[case] hours: f32,
        #[case] weeks: u8,
    ) {
        let mut storage = stored_calendar(prefix, "month", "8", "3");
        storage.set_string(&format!("{prefix}_{bad}"), "garbage".to_owned());
        let default_mode = page(Settings::default(), prefix == "studio").mode;

        let set = page(Settings::load(Some(&storage)), prefix == "studio");

        let expected_mode = if bad == "mode" { default_mode } else { mode };
        assert_eq!(
            (set.mode, set.span.hours(), set.weeks.weeks()),
            (expected_mode, hours, weeks)
        );
    }

    #[test]
    fn the_old_calendar_keys_are_not_read() {
        let storage = stored_calendar("calendar", "month", "8", "3");

        assert_eq!(Settings::load(Some(&storage)), Settings::default());
    }

    #[test]
    fn both_sets_are_saved_under_their_own_keys_and_load_again() {
        let settings = Settings {
            overview: CalendarSettings {
                mode: CalendarMode::Month,
                span: HourSpan::default().zoom_in(),
                weeks: MonthWeeks::default().zoom_in().zoom_in(),
            },
            studio: CalendarSettings {
                mode: CalendarMode::Day,
                span: HourSpan::default(),
                weeks: MonthWeeks::default().zoom_in(),
            },
            ..Settings::default()
        };
        let mut storage = MemoryStorage::default();

        settings.save(&mut storage);

        let get = |key: &str| storage.get_string(key);
        assert_eq!(get("overview_mode").as_deref(), Some("month"));
        assert_eq!(get("overview_hours").as_deref(), Some("11.2"));
        assert_eq!(get("overview_weeks").as_deref(), Some("4"));
        assert_eq!(get("studio_mode").as_deref(), Some("day"));
        assert_eq!(get("studio_hours").as_deref(), Some("14"));
        assert_eq!(get("studio_weeks").as_deref(), Some("5"));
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

    #[rstest]
    #[case::collapsed(false, "false")]
    #[case::open(true, "true")]
    fn the_unpaid_panel_flag_is_saved_and_loads_again(#[case] open: bool, #[case] stored: &str) {
        let settings = Settings {
            unpaid_open: open,
            ..Settings::default()
        };
        let mut storage = MemoryStorage::default();

        settings.save(&mut storage);

        assert_eq!(storage.get_string("overview_unpaid_open").as_deref(), Some(stored));
        assert_eq!(Settings::load(Some(&storage)), settings);
    }

    /// Loading cannot tell `true` from a bad value, which gives the default `true` too.
    #[test]
    fn a_stored_true_is_read_as_true() {
        assert_eq!(flag_of("true"), Some(true));
    }

    #[rstest]
    #[case::missing(None)]
    #[case::garbage(Some("yes"))]
    #[case::wrong_case(Some("False"))]
    #[case::empty(Some(""))]
    fn a_missing_or_bad_unpaid_panel_flag_gives_open(#[case] stored: Option<&str>) {
        let mut storage = stored_calendar("overview", "month", "8", "3");
        if let Some(value) = stored {
            storage.set_string("overview_unpaid_open", value.to_owned());
        }

        assert!(Settings::load(Some(&storage)).unpaid_open);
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
