//! The entry sheet while a save waits for the worker's answer: it stays open and locked until the answer, shows
//! a failure and can try again.

use rstest::rstest;

use super::flow_tests::{edit_sheet, is_open, save_of, sent};
use super::tests::*;
use super::warning_tests::crowded;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::RawDetails;
use oh3_ui::store::{Failure, FailureKind, SaveId, SavedId};
use oh3_ui::test_support::{click_button, opacity_of, press, save_is_disabled};

use super::super::tests::{Fixture, focused};

const DAY_BUTTON: &str = "Datum, Montag, 14. Dezember 2026";
const FAILED: &str = "Der Kalendereintrag konnte nicht gespeichert werden.";

fn refused() -> Failure {
    Failure::new(FailureKind::Save, "database is locked")
}

/// A new sheet with a title typed, Save pressed once: the sheet waits for the answer to attempt 1.
fn saving_sheet() -> Harness<'static, Fixture> {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", "Shooting");
    click_button(&mut harness, "Speichern");
    harness
}

/// The worker's answer to the attempt `attempt`, then the frames that follow.
fn answer(harness: &mut Harness<'static, Fixture>, attempt: u64, result: Result<SavedId, Failure>) {
    harness.state_mut().dialogs.saved(SaveId(attempt), result);
    harness.run();
}

fn disabled(harness: &Harness<'static, Fixture>, role: Role, label: &str) -> bool {
    harness
        .get_by_role_and_label(role, label)
        .accesskit_node()
        .is_disabled()
}

#[test]
fn saving_sends_the_command_once_and_keeps_the_sheet_open_with_what_was_typed() {
    let harness = saving_sheet();

    let mut expected = new_draft();
    expected.details = RawDetails {
        title: "Shooting".to_owned(),
        ..RawDetails::default()
    };
    assert_eq!(
        sent(&harness),
        [save_of(1, None, super::flow_tests::checked(&expected))]
    );
    assert!(is_open(&harness), "closed before the answer");
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting"));
    assert!(harness.state().dialogs.pending_saves().next().is_some());
}

#[rstest]
#[case::a_field(Role::TextInput, "Titel")]
#[case::a_dropdown(Role::ComboBox, "Studio")]
#[case::the_date_button(Role::Button, DAY_BUTTON)]
#[case::the_customer(Role::Button, "Kunde, Kein Kunde")]
#[case::cancel(Role::Button, "Abbrechen")]
#[case::save(Role::Button, "Speichern")]
fn everything_is_locked_while_saving(#[case] role: Role, #[case] label: &str) {
    let harness = saving_sheet();

    assert!(disabled(&harness, role, label));
}

#[test]
fn delete_is_locked_while_saving_an_edit() {
    let stored = entry(5, 1, "10:00", "11:00", "Old");
    let mut harness = edit_sheet(&stored, Vec::new());
    type_into(&mut harness, "Titel", " new");
    click_button(&mut harness, "Speichern");

    assert!(disabled(&harness, Role::Button, "Löschen"));
}

#[test]
fn a_second_click_on_save_sends_nothing_more() {
    let mut harness = saving_sheet();

    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.run();

    assert_eq!(sent(&harness).len(), 1);
}

#[test]
fn enter_while_saving_sends_nothing_more() {
    let mut harness = new_sheet("de", new_draft());
    text_field(&harness, "Titel").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);
    assert_eq!(sent(&harness).len(), 1, "setup");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness).len(), 1);
    assert!(is_open(&harness));
}

#[test]
fn escape_while_saving_does_not_close_the_sheet() {
    let mut harness = saving_sheet();

    press(&mut harness, egui::Key::Escape);

    assert!(is_open(&harness));
    assert_eq!(sent(&harness).len(), 1);
}

#[test]
fn the_answer_closes_the_sheet() {
    let mut harness = saving_sheet();
    assert!(is_open(&harness), "setup: waiting for the answer");

    answer(&mut harness, 1, Ok(oh3_ui::test_support::saved_entry()));

    assert!(!is_open(&harness));
    assert!(harness.state().dialogs.pending_saves().next().is_none());
}

#[test]
fn with_two_sheets_waiting_an_answer_reaches_only_the_one_that_waits_for_it() {
    let mut harness = saving_sheet();
    let second = harness.state_mut().dialogs.open_waiting_customer(0.0);
    assert_eq!(second, SaveId(2), "setup: numbered on from the first sheet's attempt");

    answer(&mut harness, 2, Err(refused()));

    assert!(!has_text(&harness, FAILED), "the entry sheet shows another's failure");
    assert_eq!(harness.state().dialogs.customer_sheet_failure(), Some(&refused()));
    let pending: Vec<SaveId> = harness.state().dialogs.pending_saves().collect();
    assert_eq!(pending, [SaveId(1)]);

    answer(&mut harness, 1, Ok(oh3_ui::test_support::saved_entry()));

    assert!(
        !has_text(&harness, "Neuer Kalendereintrag"),
        "the entry sheet is still open"
    );
    assert_eq!(
        harness.state().dialogs.customer_sheet_failure(),
        Some(&refused()),
        "the other sheet closed too"
    );
}

#[rstest]
#[case::an_earlier_attempt(1)]
#[case::one_that_never_was(9)]
fn an_answer_to_another_attempt_changes_nothing(#[case] attempt: u64) {
    let mut harness = saving_sheet();
    answer(&mut harness, 1, Err(refused()));
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.run();
    assert_eq!(sent(&harness).len(), 2, "setup: the retry");

    answer(&mut harness, attempt, Ok(oh3_ui::test_support::saved_entry()));

    assert!(is_open(&harness));
    assert!(harness.state().dialogs.pending_saves().next().is_some());
}

#[test]
fn a_failure_keeps_every_field_unlocks_the_sheet_and_shows_both_texts() {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", "Shooting");
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    note.focus();
    note.type_text("Bitte früh");
    harness.run();
    click_button(&mut harness, "Speichern");

    answer(&mut harness, 1, Err(refused()));

    assert!(is_open(&harness));
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting"));
    assert_eq!(
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Notiz")
            .value()
            .as_deref(),
        Some("Bitte früh")
    );
    assert!(has_text(&harness, FAILED));
    assert!(has_text(&harness, "database is locked"));
    assert!(!disabled(&harness, Role::TextInput, "Titel"));
    assert!(!save_is_disabled(&harness));
    assert!(harness.state().dialogs.pending_saves().next().is_none());
}

#[test]
fn the_failure_is_worded_in_english_too() {
    let mut harness = new_sheet("en", new_draft());
    click_button(&mut harness, "Save");

    answer(&mut harness, 1, Err(refused()));

    assert!(has_text(&harness, "The calendar entry could not be saved."));
}

#[test]
fn a_retry_sends_a_new_attempt_clears_the_message_and_the_answer_closes_the_sheet() {
    let mut harness = saving_sheet();
    answer(&mut harness, 1, Err(refused()));

    click_button(&mut harness, "Speichern");

    let attempts: Vec<_> = sent(&harness)
        .into_iter()
        .map(|command| match command {
            oh3_ui::store::StoreCommand::SaveEntry { save, .. } => save,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(attempts, [SaveId(1), SaveId(2)]);
    assert!(!has_text(&harness, FAILED), "the message stays into the next attempt");
    answer(&mut harness, 2, Ok(oh3_ui::test_support::saved_entry()));
    assert!(!is_open(&harness));
}

#[rstest]
#[case::cancel(false)]
#[case::escape(true)]
fn after_a_failure_cancel_and_escape_close_the_sheet_without_a_command(#[case] escape: bool) {
    let mut harness = saving_sheet();
    answer(&mut harness, 1, Err(refused()));
    assert!(is_open(&harness), "setup: failed, still open");

    if escape {
        press(&mut harness, egui::Key::Escape);
    } else {
        click_button(&mut harness, "Abbrechen");
    }

    assert!(!is_open(&harness));
    assert_eq!(sent(&harness).len(), 1);
}

/// Steps the harness `steps` times: each is a quarter of a second of the harness's clock.
fn after(harness: &mut Harness<'static, Fixture>, steps: u64) {
    harness.run_steps(usize::try_from(steps).unwrap());
}

#[test]
fn saving_shows_a_line_only_when_the_answer_takes_half_a_second() {
    let mut harness = new_sheet("de", new_draft());
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.step();
    assert!(!has_text(&harness, "Wird gespeichert …"), "at once");

    after(&mut harness, 1);
    assert!(!has_text(&harness, "Wird gespeichert …"), "after a quarter second");

    after(&mut harness, 1);
    assert!(has_text(&harness, "Wird gespeichert …"), "after half a second");
}

#[test]
fn the_saving_line_is_english_and_goes_when_the_answer_comes() {
    let mut harness = new_sheet("en", new_draft());
    harness.get_by_role_and_label(Role::Button, "Save").click();
    after(&mut harness, 4);
    assert!(has_text(&harness, "Saving …"));

    answer(&mut harness, 1, Err(refused()));

    assert!(!has_text(&harness, "Saving …"));
}

#[test]
fn the_buttons_stay_where_they_were_while_saving() {
    let mut harness = new_sheet("de", new_draft());
    let before = harness.get_by_role_and_label(Role::Button, "Speichern").rect();

    // The frames right after the click, while the answer is not yet half a second late.
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.step();
    harness.step();

    assert!(disabled(&harness, Role::Button, "Speichern"), "setup: saving");
    let during = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    assert_eq!(during, before);
}

#[test]
fn a_failure_and_the_overlap_warning_together_keep_the_buttons_in_a_short_window() {
    let mut harness = crowded(egui::vec2(800.0, 500.0), 6);
    click_button(&mut harness, "Speichern");

    answer(&mut harness, 1, Err(refused()));
    harness.run_steps(8);

    assert!(has_text(&harness, FAILED));
    for label in ["Speichern", "Abbrechen"] {
        let rect = harness.get_by_role_and_label(Role::Button, label).rect();
        assert!(rect.bottom() <= 500.0 && rect.top() >= 0.0, "{label} at {rect:?}");
    }
    let failure = harness.get_by_label(FAILED).rect();
    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    assert!(failure.bottom() <= save.top(), "{failure:?} {save:?}");
}

#[test]
fn an_idle_sheet_asks_for_no_repaint() {
    let harness = new_sheet("de", new_draft());

    let delay = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;

    assert_eq!(delay, std::time::Duration::MAX);
}

#[test]
fn a_fast_save_does_not_dim_the_sheet_and_a_slow_one_does() {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", "Shooting");
    let before = (opacity_of(&harness, "Shooting"), opacity_of(&harness, "Speichern"));

    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.step();
    harness.step();
    assert!(disabled(&harness, Role::Button, "Speichern"), "setup: saving");

    assert_eq!(
        (opacity_of(&harness, "Shooting"), opacity_of(&harness, "Speichern")),
        before
    );
    after(&mut harness, 2);
    assert!(opacity_of(&harness, "Shooting") < before.0);
    assert!(opacity_of(&harness, "Speichern") < before.1);
}

#[rstest]
#[case::dropdown(Role::ComboBox, "Studio", "B")]
#[case::month_picker(Role::Button, DAY_BUTTON, "Nächster Monat")]
fn a_popup_open_when_save_is_pressed_is_closed_and_takes_no_pick(
    #[case] role: Role,
    #[case] opener: &str,
    #[case] item: &str,
) {
    let mut harness = new_sheet("de", new_draft());
    point_at(&mut harness, role, opener);
    assert!(has_text(&harness, item), "setup: popup open");

    harness.get_by_role_and_label(Role::Button, "Speichern").focus();
    harness.run();
    press(&mut harness, egui::Key::Space);

    assert_eq!(sent(&harness).len(), 1);
    assert!(!has_text(&harness, item), "the popup stays open over the locked sheet");
}

#[rstest]
#[case::escape(egui::Key::Escape)]
#[case::enter(egui::Key::Enter)]
fn the_frame_a_failure_arrives_in_ignores_escape_and_enter(#[case] key: egui::Key) {
    let mut harness = saving_sheet();
    harness.state_mut().dialogs.saved(SaveId(1), Err(refused()));

    press(&mut harness, key);

    assert!(is_open(&harness), "closed or saved unseen");
    assert_eq!(sent(&harness).len(), 1);
    assert!(has_text(&harness, FAILED));
}

#[test]
fn after_a_failure_the_focus_is_back_in_the_field_enter_saved_from() {
    let mut harness = new_sheet("de", new_draft());
    text_field(&harness, "Titel").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);
    assert_eq!(sent(&harness).len(), 1, "setup");

    answer(&mut harness, 1, Err(refused()));
    harness.event(egui::Event::Text("x".to_owned()));
    harness.run();

    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("x"));
}

#[test]
fn after_a_failure_the_focus_is_back_on_save_when_save_had_it() {
    let mut harness = new_sheet("de", new_draft());
    harness.get_by_role_and_label(Role::Button, "Speichern").focus();
    harness.run();
    click_button(&mut harness, "Speichern");
    assert_eq!(sent(&harness).len(), 1, "setup");

    answer(&mut harness, 1, Err(refused()));

    assert_eq!(focused(&harness).as_deref(), Some("Speichern"));
}

#[test]
fn after_a_failure_the_focus_is_back_on_cancel_when_cancel_had_it_and_save_was_clicked() {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", "Shooting");
    harness.get_by_role_and_label(Role::Button, "Abbrechen").focus();
    harness.run();
    click_button(&mut harness, "Speichern");
    assert_eq!(sent(&harness).len(), 1, "setup");

    answer(&mut harness, 1, Err(refused()));

    assert_eq!(focused(&harness).as_deref(), Some("Abbrechen"));
}

#[test]
fn a_waiting_sheet_asks_for_a_repaint_when_the_half_second_is_up() {
    let mut harness = new_sheet("de", new_draft());
    // A frozen clock: the harness would move it 0.25 s a frame.
    let now = harness.ctx.input(|input| input.time);
    harness.input_mut().time = Some(now);
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.run_steps(4);

    let delay = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;

    assert_eq!(delay, std::time::Duration::from_millis(500));
}

/// A short window with a title typed and Enter pressed in the title: the save waits, unanswered.
fn short_saving_sheet() -> Harness<'static, Fixture> {
    let mut harness = sheet_in(
        "de",
        egui::vec2(800.0, 500.0),
        |dialogs| dialogs.open_new_entry(new_draft()),
        Vec::new(),
    );
    harness.run_steps(5);
    let title = text_field(&harness, "Titel");
    title.focus();
    title.type_text("Shooting");
    harness.run();
    press(&mut harness, egui::Key::Enter);
    assert_eq!(sent(&harness).len(), 1, "setup");
    harness
}

/// Whether the note field lies between the heading and the failure text, where the fields are shown.
fn note_is_shown(harness: &Harness<'static, Fixture>) -> Result<(), String> {
    let heading = harness
        .get_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
        .rect();
    let failure = harness.get_by_label(FAILED).rect();
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").rect();
    if note.top() >= heading.bottom() && note.bottom() <= failure.top() {
        Ok(())
    } else {
        Err(format!("{note:?} outside {}..{}", heading.bottom(), failure.top()))
    }
}

/// The note at the end of the fields has the focus in a short window and Save fails: the footer grows, and the note,
/// which gets the focus back, is not left below the area's new edge.
#[test]
fn the_field_that_gets_the_focus_back_is_shown_whole_above_the_failure_text() {
    let mut harness = sheet_in(
        "de",
        egui::vec2(800.0, 420.0),
        |dialogs| dialogs.open_new_entry(new_draft()),
        Vec::new(),
    );
    harness.run_steps(5);
    // Scrolled down to the note, the last field, as for a user who typed there.
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    note.focus();
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.run();
    assert_eq!(sent(&harness).len(), 1, "setup");

    answer(&mut harness, 1, Err(refused()));
    harness.run_steps(5);

    assert_eq!(note_is_shown(&harness), Ok(()));
}

#[test]
fn a_user_who_scrolls_after_a_failure_is_not_pulled_back() {
    let mut harness = short_saving_sheet();
    answer(&mut harness, 1, Err(refused()));
    harness.run_steps(5);
    let before = text_field(&harness, "Titel").rect().top();

    let at = harness
        .get_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
        .rect()
        .center()
        + egui::vec2(0.0, 80.0);
    harness.hover_at(at);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: egui::vec2(0.0, -400.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(10);

    let after = text_field(&harness, "Titel").rect().top();
    // The title is the first field now, so the user scrolls down, away from it.
    assert!(after < before - 100.0, "pulled back: {before} -> {after}");
}
