//! The user's display settings (language, theme): loading and saving them through eframe's storage, and applying them
//! to the window (ADR 0010).

use egui::ThemePreference;
use oh3_core::{Language, LanguageChoice, ThemeChoice};
use rust_i18n::t;

use crate::theme;

/// File name of the settings file in the data folder.
pub(crate) const FILE_NAME: &str = "settings.ron";

/// Storage key of the language choice.
const LANGUAGE_KEY: &str = "language";
/// Storage key of the theme choice.
const THEME_KEY: &str = "theme";

/// What the user picked on the Display tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Settings {
    pub(crate) language: LanguageChoice,
    pub(crate) theme: ThemeChoice,
}

impl Settings {
    /// Reads the stored choices; missing storage, missing keys and unknown values give System.
    pub(crate) fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let read = |key| storage.and_then(|storage| storage.get_string(key));
        Self {
            language: read(LANGUAGE_KEY).map_or_else(Default::default, |code| LanguageChoice::from_code(&code)),
            theme: read(THEME_KEY).map_or_else(Default::default, |code| ThemeChoice::from_code(&code)),
        }
    }

    /// Writes both choices; eframe flushes them to the file.
    pub(crate) fn save(self, storage: &mut dyn eframe::Storage) {
        storage.set_string(LANGUAGE_KEY, self.language.code().to_owned());
        storage.set_string(THEME_KEY, self.theme.code().to_owned());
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

    #[test]
    fn no_storage_gives_the_defaults() {
        assert_eq!(Settings::load(None), Settings::default());
        assert_eq!(Settings::default().language, LanguageChoice::System);
        assert_eq!(Settings::default().theme, ThemeChoice::System);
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
    #[case(LanguageChoice::German, ThemeChoice::Light)]
    #[case(LanguageChoice::English, ThemeChoice::Dark)]
    #[case(LanguageChoice::System, ThemeChoice::System)]
    fn saved_settings_load_again(#[case] language: LanguageChoice, #[case] theme: ThemeChoice) {
        let settings = Settings { language, theme };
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
