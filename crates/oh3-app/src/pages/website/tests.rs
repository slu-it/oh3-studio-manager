//! View tests of the Website tab: its rows, the status lines, the buttons.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::civil::date;
use rstest::rstest;

use super::*;
use crate::app::website_status::LastWebsite;

type TabHarness = Harness<'static, Fixture>;

struct Fixture {
    status: WebsiteStatus,
    tab: WebsiteTabState,
    /// How often the tab left a click on "Jetzt erzeugen".
    clicks: usize,
}

/// A runner that records the folders it is asked to show.
fn recording() -> (Runner, Arc<Mutex<Vec<PathBuf>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    (
        Arc::new(move |folder: &Path| record.lock().unwrap().push(folder.to_owned())),
        seen,
    )
}

fn tab_with(locale: &str, status: WebsiteStatus, folder: &Path, runner: Runner) -> TabHarness {
    rust_i18n::set_locale(locale);
    let fixture = Fixture {
        status,
        tab: WebsiteTabState::new(folder.to_owned(), runner),
        clicks: 0,
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let view = WebsiteView {
                    status: &fixture.status,
                    tab: &mut fixture.tab,
                };
                show(ui, view);
                if fixture.tab.take_generate_now() {
                    fixture.clicks += 1;
                }
            },
            fixture,
        );
    harness.run();
    harness
}

fn tab_in(locale: &str, last: Option<LastWebsite>) -> TabHarness {
    let (runner, _) = recording();
    let mut status = WebsiteStatus::default();
    status.last = last;
    tab_with(locale, status, Path::new("/data/website"), runner)
}

fn berlin(h: i8, min: i8) -> jiff::ZonedDateTime {
    date(2026, 12, 20).at(h, min, 0, 0).in_tz("Europe/Berlin").unwrap()
}

/// The name of the button that shows the folder in the file manager, on this OS and in `locale`.
fn reveal_name(locale: &str) -> &'static str {
    match (cfg!(target_os = "macos"), locale) {
        (true, "de") => "Im Finder zeigen",
        (true, _) => "Show in Finder",
        (false, "de") => "Ordner öffnen",
        (false, _) => "Open folder",
    }
}

/// The colour of the first glyph of the text `text` painted in the last frame.
fn text_color(harness: &TabHarness, text: &str) -> egui::Color32 {
    let found: Vec<_> = oh3_ui::test_support::shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.galley.rows[0].row.visuals.mesh.vertices[0].color)
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{text:?} painted {found:?}");
    found[0]
}

#[rstest]
#[case::de("de", "Ordner der Website-Dateien", "Jetzt erzeugen", "Noch nicht erzeugt")]
#[case::en("en", "Folder of the website files", "Generate now", "Not generated yet")]
fn the_tab_shows_the_folder_its_buttons_and_the_status(
    #[case] locale: &str,
    #[case] folder: &str,
    #[case] now: &str,
    #[case] none: &str,
) {
    let harness = tab_in(locale, None);

    harness.get_by_label(folder);
    harness.get_by_label("/data/website");
    harness.get_by_role_and_label(Role::Button, reveal_name(locale));
    harness.get_by_role_and_label(Role::Button, now);
    harness.get_by_role_and_label(Role::Label, none);
}

#[rstest]
#[case::done_de(
    "de",
    Some(LastWebsite::Done(berlin(14, 3))),
    "Zuletzt erzeugt: So., 20.12.2026, 14:03"
)]
#[case::done_en(
    "en",
    Some(LastWebsite::Done(berlin(14, 3))),
    "Last generated: Sun 20 Dec 2026, 14:03"
)]
#[case::failed_de(
    "de",
    Some(LastWebsite::Failed("disk full".to_owned())),
    "Fehlgeschlagen: disk full"
)]
#[case::failed_en("en", Some(LastWebsite::Failed("disk full".to_owned())), "Failed: disk full")]
fn the_status_line_reads_the_last_result(#[case] locale: &str, #[case] last: Option<LastWebsite>, #[case] text: &str) {
    let harness = tab_in(locale, last);

    harness.get_by_role_and_label(Role::Label, text);
}

#[test]
fn the_time_of_a_utc_instant_is_the_berlin_time() {
    // 23:30 UTC on 19 December is 00:30 on the 20th in Berlin.
    let at: jiff::Timestamp = "2026-12-19T23:30:00Z".parse().unwrap();
    let harness = tab_in("de", Some(LastWebsite::Done(at.in_tz("UTC").unwrap())));

    harness.get_by_label("Zuletzt erzeugt: So., 20.12.2026, 00:30");
}

#[test]
fn a_failed_status_is_in_the_error_colour_and_the_others_are_not() {
    let failed = "Fehlgeschlagen: x";
    let bad = tab_in("de", Some(LastWebsite::Failed("x".to_owned())));
    let good = tab_in("de", None);

    let error = bad.ctx.global_style().visuals.error_fg_color;
    assert_eq!(text_color(&bad, failed), error);
    assert_ne!(text_color(&good, "Noch nicht erzeugt"), error);
}

#[test]
fn the_hint_names_the_three_minutes() {
    let de = tab_in("de", None);
    de.get_by_label("Änderungen erscheinen 3 Minuten nach der letzten Änderung in den Dateien.");
    let en = tab_in("en", None);
    en.get_by_label("Changes reach the files 3 minutes after the last edit.");
}

#[test]
fn generate_now_is_reported_once_per_click() {
    let mut harness = tab_in("de", None);

    harness.get_by_role_and_label(Role::Button, "Jetzt erzeugen").click();
    harness.run();

    assert_eq!(harness.state().clicks, 1);
}

#[test]
fn the_folder_button_shows_the_folder_in_the_file_manager() {
    let (runner, seen) = recording();
    let data = tempfile::tempdir().unwrap();
    let folder = data.path().join("website");
    let mut harness = tab_with("de", WebsiteStatus::default(), &folder, runner);

    harness.get_by_role_and_label(Role::Button, reveal_name("de")).click();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while seen.lock().unwrap().is_empty() {
        harness.run();
        assert!(std::time::Instant::now() < deadline, "no reveal in 5 s");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    // The answer of the reveal thread is taken in: the tab is ready for the next click.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while harness.state().tab.reveal.is_some() {
        harness.run();
        assert!(std::time::Instant::now() < deadline, "the answer was not taken in 5 s");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(*seen.lock().unwrap(), std::slice::from_ref(&folder));
    // The folder is not there before the first run: showing it makes it.
    assert!(folder.is_dir());
}

#[test]
fn tab_goes_from_the_folder_button_to_generate_now() {
    let mut harness = tab_in("de", None);
    harness.get_by_role_and_label(Role::Button, reveal_name("de")).focus();
    harness.run();
    assert_eq!(
        oh3_ui::test_support::focused_name(&harness).as_deref(),
        Some(reveal_name("de"))
    );

    oh3_ui::test_support::press(&mut harness, egui::Key::Tab);
    harness.run();

    assert_eq!(
        oh3_ui::test_support::focused_name(&harness).as_deref(),
        Some("Jetzt erzeugen")
    );
}

#[test]
fn the_debug_text_names_the_folder() {
    let tab = WebsiteTabState::new(PathBuf::from("/data/website"), recording().0);

    assert!(format!("{tab:?}").contains("/data/website"), "{tab:?}");
}
