//! View tests of the Planning tab, on the whole app with a fake store.

use crate::app::OH3App;
use crate::test_support::{click, test_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{BreakLength, PeopleWorking, Planning};
use oh3_ui::store::{FakeWorker, Store, StoreCommand, StoreEvent};
use oh3_ui::style::MIN_TOUCH;
use oh3_ui::test_support::{focused_name, press};
use rstest::rstest;

pub(super) type AppHarness = Harness<'static, OH3App>;

pub(super) fn people(n: u8) -> PeopleWorking {
    PeopleWorking::new(n).unwrap()
}

/// `n` people working and a break of 45 minutes, not the default.
pub(super) fn planning(n: u8) -> Planning {
    Planning {
        people: people(n),
        break_length: BreakLength::new(45).unwrap(),
        ..Planning::default()
    }
}

/// The planning the worker sends with `n` people working.
fn planned(n: u8) -> StoreEvent {
    StoreEvent::Planning(planning(n))
}

/// The `locale` app with the Planning tab open, `known` people working told by the worker (none: not yet).
fn tab_in(locale: &str, known: Option<u8>) -> (AppHarness, FakeWorker) {
    tab_planned(locale, known.map(planning))
}

/// The German app with the Planning tab open, the worker having told `known` (none: not yet).
pub(super) fn tab_with(known: Option<Planning>) -> (AppHarness, FakeWorker) {
    tab_planned("de", known)
}

/// The `locale` app with the Planning tab open, the worker having told `known` (none: not yet).
pub(super) fn tab_planned(locale: &str, known: Option<Planning>) -> (AppHarness, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    if let Some(known) = known {
        worker.emit(StoreEvent::Planning(known));
    }
    harness.run();
    let (expand, tab) = if locale == "de" {
        ("Einstellungen aufklappen", "Planung")
    } else {
        ("Expand Configuration", "Planning")
    };
    click(&mut harness, expand);
    click(&mut harness, tab);
    // The Overview's calendar asked for its week's entries; tests count only the commands they cause.
    worker.commands();
    (harness, worker)
}

pub(super) fn tab(known: Option<u8>) -> (AppHarness, FakeWorker) {
    tab_in("de", known)
}

pub(super) fn is_disabled(harness: &AppHarness, name: &str) -> bool {
    harness
        .get_by_role_and_label(Role::Button, name)
        .accesskit_node()
        .is_disabled()
}

#[test]
fn before_the_worker_answered_the_number_is_a_dash_and_both_buttons_are_disabled() {
    let (harness, _worker) = tab(None);

    harness.get_by_label("Personen im Dienst");
    harness.get_by_label("Personen im Dienst: –");
    assert!(is_disabled(&harness, "Weniger"), "fewer enabled");
    assert!(is_disabled(&harness, "Mehr"), "more enabled");
}

#[test]
fn the_number_is_a_label_named_with_the_count() {
    let (harness, _worker) = tab(Some(2));

    harness.get_by_role_and_label(Role::Label, "Personen im Dienst: 2");
    assert!(!is_disabled(&harness, "Weniger") && !is_disabled(&harness, "Mehr"));
}

#[rstest]
#[case::more("Mehr", 2, 3)]
#[case::fewer("Weniger", 2, 1)]
fn a_click_shows_the_new_number_at_once_keeps_the_break_and_sends_it(
    #[case] button: &str,
    #[case] before: u8,
    #[case] after: u8,
) {
    let (mut harness, worker) = tab(Some(before));

    harness.get_by_role_and_label(Role::Button, button).click();
    harness.run();

    assert_eq!(worker.commands(), [StoreCommand::SetPeopleWorking(people(after))]);
    assert_eq!(harness.state().planning(), Some(planning(after)));
    harness.get_by_label(&format!("Personen im Dienst: {after}"));
}

#[rstest]
#[case::fewest("Weniger", 1)]
#[case::most("Mehr", 9)]
fn a_button_that_would_leave_one_to_nine_is_disabled(#[case] button: &str, #[case] at: u8) {
    let (harness, _worker) = tab(Some(at));

    assert!(is_disabled(&harness, button));
}

#[test]
fn the_focus_stays_on_more_while_the_number_changes() {
    let (mut harness, worker) = tab(Some(2));
    harness.get_by_role_and_label(Role::Button, "Mehr").focus();
    harness.run();

    press(&mut harness, egui::Key::Space);
    press(&mut harness, egui::Key::Space);

    assert_eq!(focused_name(&harness).as_deref(), Some("Mehr"));
    assert_eq!(
        worker.commands(),
        [
            StoreCommand::SetPeopleWorking(people(3)),
            StoreCommand::SetPeopleWorking(people(4))
        ]
    );
    harness.get_by_label("Personen im Dienst: 4");
}

#[test]
fn the_focus_stays_on_fewer_while_the_number_changes() {
    let (mut harness, worker) = tab(Some(5));
    harness.get_by_role_and_label(Role::Button, "Weniger").focus();
    harness.run();

    press(&mut harness, egui::Key::Space);

    assert_eq!(focused_name(&harness).as_deref(), Some("Weniger"));
    assert_eq!(worker.commands(), [StoreCommand::SetPeopleWorking(people(4))]);
}

// The button that reaches its limit is disabled and so loses the focus: it moves to the other one, so that the next Tab
// does not jump to the sidebar.
#[rstest]
#[case::more_to_nine("Mehr", 8, "Weniger")]
#[case::fewer_to_one("Weniger", 2, "Mehr")]
fn stepping_to_a_limit_with_the_keyboard_moves_the_focus_to_the_other_button(
    #[case] button: &str,
    #[case] from: u8,
    #[case] other: &str,
) {
    let (mut harness, _worker) = tab(Some(from));
    harness.get_by_role_and_label(Role::Button, button).focus();
    harness.run();

    press(&mut harness, egui::Key::Space);

    assert!(is_disabled(&harness, button), "setup: {button} reached its limit");
    assert_eq!(focused_name(&harness).as_deref(), Some(other));
}

#[test]
fn stepping_to_a_limit_with_a_click_leaves_the_focus_alone_unless_the_button_had_it() {
    let (mut harness, _worker) = tab(Some(8));
    harness.get_by_role_and_label(Role::Button, "Weniger").focus();
    harness.run();

    harness.get_by_role_and_label(Role::Button, "Mehr").click();
    harness.run();

    assert!(is_disabled(&harness, "Mehr"), "setup");
    assert_ne!(
        focused_name(&harness).as_deref(),
        Some("Weniger"),
        "the focus was taken from where it was"
    );
}

#[test]
fn the_number_the_worker_sends_back_replaces_the_optimistic_one() {
    let (mut harness, worker) = tab(Some(2));
    harness.get_by_role_and_label(Role::Button, "Mehr").click();
    harness.run();
    harness.get_by_label("Personen im Dienst: 3");

    // A failed write: the worker sends the stored number again.
    worker.emit(planned(2));
    harness.run();

    assert!(
        harness.query_by_label("Personen im Dienst: 3").is_none(),
        "optimistic number kept"
    );
    harness.get_by_label("Personen im Dienst: 2");
}

#[test]
fn the_buttons_are_at_least_44_points_square() {
    let (harness, _worker) = tab(Some(2));

    for name in ["Weniger", "Mehr"] {
        let rect = harness.get_by_role_and_label(Role::Button, name).rect();
        assert!(
            rect.width() >= MIN_TOUCH && rect.height() >= MIN_TOUCH,
            "{name}: {rect:?}"
        );
    }
}

#[test]
fn the_label_is_over_the_stepper_and_the_explanation_under_it() {
    let (harness, _worker) = tab(Some(2));

    let label = harness.get_by_label("Personen im Dienst").rect();
    let fewer = harness.get_by_role_and_label(Role::Button, "Weniger").rect();
    let more = harness.get_by_role_and_label(Role::Button, "Mehr").rect();
    let number = harness.get_by_label("Personen im Dienst: 2").rect();
    let explanation = harness
        .get_by_label_contains("So viele Kalendereinträge, die eine Person aus dem Team binden")
        .rect();
    assert!(label.bottom() <= fewer.top(), "{label:?} over {fewer:?}");
    assert!(fewer.right() <= number.left() && number.right() <= more.left(), "order");
    assert_eq!(fewer.center().y, more.center().y);
    assert!(more.bottom() <= explanation.top(), "{more:?} over {explanation:?}");
}

#[test]
fn the_tab_speaks_english() {
    let (harness, _worker) = tab_in("en", Some(2));

    harness.get_by_label("People working");
    harness.get_by_label("People working: 2");
    harness.get_by_role_and_label(Role::Button, "Fewer");
    harness.get_by_role_and_label(Role::Button, "More");
    harness.get_by_label_contains("This many calendar entries that need a team member can run at the same time.");
}
