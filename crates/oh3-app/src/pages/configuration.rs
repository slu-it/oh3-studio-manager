//! The Configuration page: a tab control and the open tab.

use oh3_core::{
    BreakLength, ConfigTab, EntryType, EntryTypeId, LanguageChoice, Navigation, Page, PeopleWorking, Planning,
    ThemeChoice,
};
use rust_i18n::t;

use super::backup::{BackupChanges, BackupView};
use super::planning::PlanningStep;
use super::website::{UploadRequest, WebsiteView};

use oh3_sheets::Dialogs;
use oh3_ui::settings::Settings;
use oh3_ui::widgets::segmented;

/// The tabs in the order the sidebar's submenu and the tab control list them.
pub(crate) const TABS: [ConfigTab; 5] = [
    ConfigTab::Display,
    ConfigTab::EntryTypes,
    ConfigTab::Planning,
    ConfigTab::Backup,
    ConfigTab::Website,
];

/// The label of `tab`: its sidebar row and its segment.
pub(crate) fn tab_label(tab: ConfigTab) -> String {
    match tab {
        ConfigTab::Display => t!("nav.display"),
        ConfigTab::EntryTypes => t!("nav.entry_types"),
        ConfigTab::Planning => t!("nav.planning"),
        ConfigTab::Backup => t!("nav.backup"),
        ConfigTab::Website => t!("nav.website"),
    }
    .into_owned()
}

/// What the user changed on the page this frame.
#[derive(Debug, Default)]
pub(crate) struct Changes {
    /// The new order of all entry type ids when the user dropped a type in a new place.
    pub(crate) reordered_types: Option<Vec<EntryTypeId>>,
    /// The number of people working the user stepped to.
    pub(crate) people_working: Option<PeopleWorking>,
    /// The break after each entry the user stepped to.
    pub(crate) break_length: Option<BreakLength>,
    /// What the user chose on the Backup tab.
    pub(crate) backup: BackupChanges,
    /// What the user asked of the Website tab's upload section.
    pub(crate) upload: Option<UploadRequest>,
}

/// What the tabs draw besides the settings, types and dialogs: the planning the worker last said, the Backup tab's
/// status and settings, and the Website tab's status.
#[derive(Debug)]
pub(crate) struct TabData<'a> {
    pub(crate) planning: Option<Planning>,
    pub(crate) backup: BackupView<'a>,
    pub(crate) website: WebsiteView<'a>,
}

/// Draws the page, with the `data` its tabs show.
pub(crate) fn show(
    ui: &mut egui::Ui,
    tab: ConfigTab,
    nav: &mut Navigation,
    settings: &mut Settings,
    types: &[EntryType],
    dialogs: &mut Dialogs,
    data: TabData<'_>,
) -> Changes {
    super::header(ui, &t!("nav.configuration"), None, |_| {});
    let mut shown = tab;
    let tabs = TABS.map(|tab| (tab, tab_label(tab)));
    if segmented::show(ui, "config-tabs", &tabs, &mut shown) {
        nav.go(Page::Configuration(shown));
        ui.ctx().request_repaint();
    }
    ui.add_space(ui.spacing().item_spacing.y);
    match tab {
        ConfigTab::Display => {
            display(ui, settings);
            Changes::default()
        }
        ConfigTab::EntryTypes => Changes {
            reordered_types: super::entry_types::show(ui, types, dialogs),
            ..Changes::default()
        },
        ConfigTab::Planning => match super::planning::show(ui, data.planning) {
            Some(PlanningStep::People(people)) => Changes {
                people_working: Some(people),
                ..Changes::default()
            },
            Some(PlanningStep::Break(length)) => Changes {
                break_length: Some(length),
                ..Changes::default()
            },
            None => Changes::default(),
        },
        ConfigTab::Backup => Changes {
            backup: super::backup::show(ui, data.backup),
            ..Changes::default()
        },
        ConfigTab::Website => Changes {
            upload: super::website::show(ui, data.website),
            ..Changes::default()
        },
    }
}

/// The Display tab: language and theme, each a labelled segmented control.
fn display(ui: &mut egui::Ui, settings: &mut Settings) {
    let languages = [
        (LanguageChoice::System, t!("display.system").into_owned()),
        // Language names are always in their own language.
        (LanguageChoice::German, "Deutsch".to_owned()),
        (LanguageChoice::English, "English".to_owned()),
    ];
    row(ui, &t!("display.language"), |ui| {
        segmented::show(ui, "language", &languages, &mut settings.language)
    });
    let themes = [
        (ThemeChoice::System, t!("display.system").into_owned()),
        (ThemeChoice::Light, t!("display.light").into_owned()),
        (ThemeChoice::Dark, t!("display.dark").into_owned()),
    ];
    row(ui, &t!("display.theme"), |ui| {
        segmented::show(ui, "theme", &themes, &mut settings.theme)
    });
}

/// A settings row: the label above its control; returns what the control returns.
pub(super) fn row<R>(ui: &mut egui::Ui, label: &str, control: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.add_space(ui.spacing().item_spacing.y);
    ui.label(label);
    control(ui)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::OH3App;
    use crate::test_support::{nth_content_button, test_harness};
    use egui::accesskit::{Role, Toggled};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable};
    use oh3_core::Language;
    use oh3_ui::store::Store;
    use oh3_ui::test_support::heading;
    use rstest::rstest;

    type AppHarness = Harness<'static, OH3App>;

    // nextest runs every test in its own process, so the global locale cannot leak into other tests.
    /// The app in German with the Configuration page open; `os` is what "System" means for the language.
    fn on_configuration(settings: Settings, os: Language) -> AppHarness {
        rust_i18n::set_locale(settings.language.resolve(os).code());
        let (store, _worker) = Store::fake();
        let mut harness = test_harness(OH3App::with_store(store).with_settings(settings, os));
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, &t!("nav.configuration"))
            .click();
        harness.run();
        harness
    }

    fn is_selected(node: &egui_kittest::Node<'_>) -> bool {
        node.accesskit_node().toggled() == Some(Toggled::True)
    }

    #[test]
    fn the_display_tab_is_shown_and_selected() {
        let harness = on_configuration(Settings::default(), Language::German);

        // The sidebar's sub row and the tab segment have the same name.
        let named = harness.query_all_by_role_and_label(Role::Button, "Darstellung").count();
        assert_eq!(named, 2, "Darstellung buttons: sidebar row and tab");
        assert!(is_selected(&nth_content_button(&harness, "Darstellung", 0)));
        harness.get_by_label("Sprache");
        harness.get_by_label("Erscheinungsbild");
    }

    #[rstest]
    #[case::entry_types("Eintragsarten", "Planung", "Eintragsart hinzufügen")]
    #[case::planning("Planung", "Eintragsarten", "Personen im Dienst")]
    #[case::backup("Datensicherung", "Planung", "Sicherungsordner")]
    #[case::website("Website", "Datensicherung", "Ordner der Website-Dateien")]
    fn clicking_a_segment_opens_that_tab(#[case] label: &str, #[case] other: &str, #[case] content: &str) {
        let mut harness = on_configuration(Settings::default(), Language::German);

        nth_content_button(&harness, label, 0).click();
        harness.run();

        assert!(is_selected(&nth_content_button(&harness, label, 0)), "segment");
        assert!(
            !is_selected(&nth_content_button(&harness, "Darstellung", 0)),
            "display segment"
        );
        assert!(!is_selected(&nth_content_button(&harness, other, 0)), "other segment");
        assert!(harness.query_by_label("Sprache").is_none(), "display tab still shown");
        harness.get_by_label(content);
        // The sidebar follows: its row is the selected one.
        let rows: Vec<_> = crate::test_support::sidebar_buttons(&harness, label);
        assert!(is_selected(&rows[0]), "sidebar row");
    }

    #[test]
    fn the_planning_tab_is_the_third_segment_and_the_third_sidebar_row() {
        let harness = on_configuration(Settings::default(), Language::German);

        let x = |label: &str| nth_content_button(&harness, label, 0).rect().left();
        assert!(
            x("Darstellung") < x("Eintragsarten") && x("Eintragsarten") < x("Planung"),
            "segments"
        );
        let y = |label: &str| crate::test_support::sidebar_buttons(&harness, label)[0].rect().top();
        assert!(
            y("Darstellung") < y("Eintragsarten") && y("Eintragsarten") < y("Planung"),
            "sidebar rows"
        );
    }

    #[test]
    fn the_backup_tab_is_the_fourth_segment_and_the_fourth_sidebar_row() {
        let harness = on_configuration(Settings::default(), Language::German);

        let x = |label: &str| nth_content_button(&harness, label, 0).rect().left();
        assert!(x("Planung") < x("Datensicherung"), "segments");
        let y = |label: &str| crate::test_support::sidebar_buttons(&harness, label)[0].rect().top();
        assert!(y("Planung") < y("Datensicherung"), "sidebar rows");
    }

    #[test]
    fn the_website_tab_comes_after_the_backup_tab_in_the_segments_and_the_sidebar() {
        let harness = on_configuration(Settings::default(), Language::German);

        let x = |label: &str| nth_content_button(&harness, label, 0).rect().left();
        assert!(x("Datensicherung") < x("Website"), "segments");
        let y = |label: &str| crate::test_support::sidebar_buttons(&harness, label)[0].rect().top();
        assert!(y("Datensicherung") < y("Website"), "sidebar rows");
    }

    #[test]
    fn the_tabs_are_five_and_end_with_the_website() {
        assert_eq!(TABS.last(), Some(&ConfigTab::Website));
        assert_eq!(TABS.len(), 5);
        assert_eq!(tab_label(ConfigTab::Website), "Website");
    }

    #[test]
    fn clicking_the_display_segment_returns_to_the_display_tab() {
        let mut harness = on_configuration(Settings::default(), Language::German);
        nth_content_button(&harness, "Eintragsarten", 0).click();
        harness.run();

        nth_content_button(&harness, "Darstellung", 0).click();
        harness.run();

        assert!(is_selected(&nth_content_button(&harness, "Darstellung", 0)));
        harness.get_by_label("Sprache");
    }

    #[test]
    fn both_controls_start_on_system() {
        let harness = on_configuration(Settings::default(), Language::German);

        assert!(is_selected(&nth_content_button(&harness, "System", 0)), "language");
        assert!(is_selected(&nth_content_button(&harness, "System", 1)), "theme");
        assert!(!is_selected(&nth_content_button(&harness, "Deutsch", 0)));
        assert!(!is_selected(&nth_content_button(&harness, "Dunkel", 0)));
    }

    #[test]
    fn picking_english_switches_the_labels_with_the_next_frame() {
        let mut harness = on_configuration(Settings::default(), Language::German);

        harness.get_by_role_and_label(Role::Button, "English").click();
        harness.run();

        assert_eq!(heading(&harness), "Configuration");
        for label in ["Overview", "Studios", "Configuration"] {
            assert!(
                harness.query_by_role_and_label(Role::Button, label).is_some(),
                "{label}"
            );
        }
        harness.get_by_label("Language");
        assert_eq!(harness.state().settings().language, LanguageChoice::English);
    }

    #[test]
    fn picking_a_language_sends_the_window_title() {
        let mut harness = on_configuration(Settings::default(), Language::German);

        harness.get_by_role_and_label(Role::Button, "English").click();
        harness.step();

        let commands = &harness.output().viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(
            commands.contains(&egui::ViewportCommand::Title("OH3 Studio Manager".to_owned())),
            "{commands:?}"
        );
    }

    #[test]
    fn picking_system_resolves_to_the_os_language() {
        let settings = Settings {
            language: LanguageChoice::German,
            theme: ThemeChoice::System,
            ..Settings::default()
        };
        let mut harness = on_configuration(settings, Language::English);
        assert_eq!(heading(&harness), "Einstellungen");

        nth_content_button(&harness, "System", 0).click();
        harness.run();

        assert_eq!(heading(&harness), "Configuration");
        assert_eq!(&*rust_i18n::locale(), "en");
    }

    #[rstest]
    #[case("Dunkel", egui::ThemePreference::Dark, ThemeChoice::Dark)]
    #[case("Hell", egui::ThemePreference::Light, ThemeChoice::Light)]
    fn picking_a_theme_sets_the_preference(
        #[case] label: &str,
        #[case] preference: egui::ThemePreference,
        #[case] choice: ThemeChoice,
    ) {
        let mut harness = on_configuration(Settings::default(), Language::German);

        harness.get_by_role_and_label(Role::Button, label).click();
        harness.run();

        assert_eq!(harness.ctx.options(|options| options.theme_preference), preference);
        assert_eq!(harness.state().settings().theme, choice);
        assert!(is_selected(&nth_content_button(&harness, label, 0)));
    }

    #[test]
    fn picking_a_theme_leaves_the_language_alone() {
        let mut harness = on_configuration(Settings::default(), Language::English);
        // Settings::default is System, so the page is in English now.
        harness.get_by_role_and_label(Role::Button, "Dark").click();
        harness.run();

        assert_eq!(heading(&harness), "Configuration");
        assert_eq!(harness.state().settings().language, LanguageChoice::System);
    }

    #[test]
    fn save_writes_both_keys_after_a_change_in_the_ui() {
        let mut harness = on_configuration(Settings::default(), Language::German);
        harness.get_by_role_and_label(Role::Button, "English").click();
        harness.run();
        harness.get_by_role_and_label(Role::Button, "Dark").click();
        harness.run();
        let mut storage = oh3_ui::test_support::MemoryStorage::default();

        eframe::App::save(harness.state_mut(), &mut storage);

        assert_eq!(storage.0.get("language").map(String::as_str), Some("en"));
        assert_eq!(storage.0.get("theme").map(String::as_str), Some("dark"));
    }

    #[test]
    fn unchanged_settings_leave_a_theme_and_locale_set_by_other_means_alone() {
        // `OH3_THEME` sets the theme at startup, over the stored System.
        let mut harness = on_configuration(Settings::default(), Language::German);
        harness.ctx.set_theme(egui::ThemePreference::Dark);
        rust_i18n::set_locale("en");

        harness.run();

        assert_eq!(
            harness.ctx.options(|options| options.theme_preference),
            egui::ThemePreference::Dark
        );
        assert_eq!(&*rust_i18n::locale(), "en");
    }
}
