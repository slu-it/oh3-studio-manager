//! View tests of the Website tab: its rows, the status lines, the buttons.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_ui::settings::UploadSettings;
use oh3_ui::test_support::studio;
use rstest::rstest;

use super::*;
use crate::app::website_status::LastWebsite;

type TabHarness = Harness<'static, Fixture>;

struct Fixture {
    status: WebsiteStatus,
    studios: Vec<Studio>,
    tab: WebsiteTabState,
    settings: UploadSettings,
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

fn tab_with(locale: &str, status: WebsiteStatus, studios: Vec<Studio>, folder: &Path, runner: Runner) -> TabHarness {
    tab_sized(egui::vec2(800.0, 600.0), locale, (status, studios), folder, runner)
}

/// [`tab_with`] in a window of `size`.
fn tab_sized(
    size: egui::Vec2,
    locale: &str,
    (status, studios): (WebsiteStatus, Vec<Studio>),
    folder: &Path,
    runner: Runner,
) -> TabHarness {
    rust_i18n::set_locale(locale);
    let fixture = Fixture {
        status,
        studios,
        tab: WebsiteTabState::new(folder.to_owned(), runner),
        settings: UploadSettings::default(),
        clicks: 0,
    };
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let view = WebsiteView {
                    status: &fixture.status,
                    studios: &fixture.studios,
                    tab: &mut fixture.tab,
                    upload: UploadView {
                        settings: &fixture.settings,
                        password: PasswordState::Unknown,
                        save: &SaveState::Idle,
                        test: &TestState::Idle,
                        last_upload: None,
                        pending_trust: None,
                    },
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
    tab_with(locale, status, Vec::new(), Path::new("/data/website"), runner)
}

/// The page's file names of `studio`: `[html, ics]`.
fn names_of(studio: &Studio) -> [String; 2] {
    let stem = format!("studio-{}", studio.id.0.hyphenated());
    [format!("{stem}.html"), format!("{stem}.ics")]
}

/// The tab with `studios` in a window 800 points wide.
fn tab_of(locale: &str, studios: Vec<Studio>) -> TabHarness {
    tab_with(
        locale,
        WebsiteStatus::default(),
        studios,
        Path::new("/data/website"),
        recording().0,
    )
}

/// How many labels of the tab contain `part`.
fn labels_containing(harness: &TabHarness, part: &str) -> usize {
    harness
        .query_all_by_role(Role::Label)
        .filter(|node| {
            // egui puts a label's text in its value, kittest finds it there too.
            let node = node.accesskit_node();
            let text = node.value().or_else(|| node.label()).unwrap_or_default();
            text.contains(part)
        })
        .count()
}

/// The top of the label `text`.
fn top(harness: &TabHarness, text: &str) -> f32 {
    harness.get_by_role_and_label(Role::Label, text).rect().min.y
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
pub(super) fn text_color<S>(harness: &Harness<'static, S>, text: &str) -> egui::Color32 {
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
    let mut harness = tab_with("de", WebsiteStatus::default(), Vec::new(), &folder, runner);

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

#[rstest]
#[case::de(
    "de",
    "Dateien je Studio",
    "Alle Studios",
    "Änderungen erscheinen 3 Minuten nach der letzten Änderung in den Dateien."
)]
#[case::en(
    "en",
    "Files per studio",
    "All studios",
    "Changes reach the files 3 minutes after the last edit."
)]
fn the_files_of_each_studio_are_listed_in_order_after_the_hint(
    #[case] locale: &str,
    #[case] heading: &str,
    #[case] all: &str,
    #[case] hint: &str,
) {
    // Nord has the higher id: sorting by id would put Loft first.
    let nord = studio(2, "Studio Nord");
    let loft = studio(1, "Loft");
    let harness = tab_of(locale, vec![nord.clone(), loft.clone()]);

    let [nord_html, nord_ics] = names_of(&nord);
    let [loft_html, loft_ics] = names_of(&loft);
    // The list comes after the hint, so the status and "Jetzt erzeugen" are above it.
    let tops = [
        top(&harness, hint),
        top(&harness, heading),
        top(&harness, "Studio Nord"),
        top(&harness, &nord_html),
        top(&harness, &nord_ics),
        top(&harness, "Loft"),
        top(&harness, &loft_html),
        top(&harness, &loft_ics),
        top(&harness, all),
        top(&harness, "studios.html"),
        top(&harness, "studios.ics"),
    ];
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "in order: {tops:?}");
}

#[rstest]
#[case::de("de", "Dateien je Studio", "Alle Studios")]
#[case::en("en", "Files per studio", "All studios")]
fn without_studios_the_list_has_only_the_heading_and_the_combined_files(
    #[case] locale: &str,
    #[case] heading: &str,
    #[case] all: &str,
) {
    let harness = tab_of(locale, Vec::new());

    let studio_files = labels_containing(&harness, "studio-");
    assert_eq!(studio_files, 0);
    assert!(top(&harness, heading) < top(&harness, all));
    assert!(top(&harness, all) < top(&harness, "studios.html"));
    assert!(top(&harness, "studios.html") < top(&harness, "studios.ics"));
}

#[test]
fn the_json_files_are_not_listed() {
    let harness = tab_of("de", vec![studio(1, "Studio Nord")]);

    let json = labels_containing(&harness, ".json");
    assert_eq!(json, 0);
}

#[test]
fn tab_after_generate_now_does_not_stop_on_a_file_name() {
    let mut harness = tab_of("de", vec![studio(1, "Studio Nord")]);
    harness.get_by_role_and_label(Role::Button, "Jetzt erzeugen").focus();
    harness.run();

    oh3_ui::test_support::press(&mut harness, egui::Key::Tab);
    harness.run();

    // Nothing after the button takes the focus: Tab leaves it or comes round to a button, never to a file name.
    let focused_label = harness.query_by(|node| node.is_focused() && node.role() == Role::Label);
    assert!(focused_label.is_none(), "the file names take no keyboard focus");
}

#[test]
fn a_long_studio_name_wraps_inside_the_window() {
    // The longest name a studio can have: wider than the window in one line.
    let long = "Studio mit einem sehr langen Namen der nicht in eine Zeile passt und deshalb umbrechen muss 12345678";
    assert_eq!(long.chars().count(), oh3_core::MAX_NAME_CHARS);
    let harness = tab_of("de", vec![studio(1, long)]);

    let name = harness.get_by_role_and_label(Role::Label, long).rect();
    assert!(name.max.x <= 800.0, "{name:?}");
    // It wraps instead of running on: more than one line high.
    let line = harness
        .get_by_role_and_label(Role::Label, "studios.html")
        .rect()
        .height();
    assert!(name.height() > line * 1.5, "{name:?} {line}");
}

#[test]
fn a_file_name_can_be_marked_with_the_mouse_and_copied() {
    // Tall enough for the list to be in view below the upload section.
    let mut harness = tab_sized(
        egui::vec2(800.0, 900.0),
        "de",
        (WebsiteStatus::default(), vec![studio(1, "Studio Nord")]),
        Path::new("/data/website"),
        recording().0,
    );
    let name = harness.get_by_role_and_label(Role::Label, "studios.html").rect();

    oh3_ui::test_support::drag(
        &mut harness,
        egui::pos2(name.min.x + 1.0, name.center().y),
        egui::pos2(name.max.x - 1.0, name.center().y),
    );
    harness.event(egui::Event::Copy);
    // One frame: the output of the frame that took the event.
    harness.step();

    let copied: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(copied, ["studios.html"]);
}

#[test]
fn the_debug_text_names_the_folder() {
    let tab = WebsiteTabState::new(PathBuf::from("/data/website"), recording().0);

    assert!(format!("{tab:?}").contains("/data/website"), "{tab:?}");
}
