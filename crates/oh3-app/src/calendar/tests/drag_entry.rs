//! Dragging an entry in the day and week grid to another time or day, or one of its edges.

use super::app::app;
use super::drag::{button, point};
use super::entry_sheet::{answer, week_watch};
use super::*;
use crate::app::OH3App;
use crate::test_support::content_buttons;
use oh3_core::TypePattern;
use oh3_core::{EntryLink, NewEntry};
use oh3_ui::store::{FakeWorker, StoreCommand, StoreEvent, Watch};
use oh3_ui::test_support::{cursor, quarter};
use oh3_ui::test_support::{drag, filled_rects, pointer_button, press_and_move};

fn entry_id(n: u128) -> EntryId {
    EntryId(uuid::Uuid::from_u128(n))
}

pub(super) fn range(day: Date, start: &str, end: &str) -> TimeRange {
    TimeRange::new(at(day, quarter(start)), at(day, quarter(end))).unwrap()
}

/// "Shooting" of studio B on Monday from 10:00 to 12:00, for a customer and with every detail filled in.
pub(super) fn shooting() -> CalendarEntry {
    let mut stored = entry(7, 2, TODAY, "10:00", "12:00", "Shooting", Some(1));
    stored.details = EntryDetails::parse(&RawDetails {
        title: "Shooting".to_owned(),
        note: "Nebelmaschine".to_owned(),
    })
    .unwrap();
    stored.link = EntryLink::Standalone(Some(oh3_ui::test_support::customer_id(5)));
    stored
}

/// The app in the combined Week with `entries` confirmed and the commands so far drained.
pub(super) fn app_showing(entries: Vec<CalendarEntry>) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "Event", TypePattern::Plain)]));
    answer(&mut harness, &worker, week_watch(), entries);
    worker.commands();
    (harness, worker)
}

/// The update that gives [`shooting`] another time and changes nothing else.
fn update(time: TimeRange) -> StoreCommand {
    update_of(shooting(), time)
}

/// The update that gives `stored` the time `time` and changes nothing else.
pub(super) fn update_of(stored: CalendarEntry, time: TimeRange) -> StoreCommand {
    StoreCommand::UpdateEntry(
        stored.id,
        Box::new(NewEntry {
            studio: stored.studio,
            kind: stored.kind,
            time,
            link: stored.link,
            details: stored.details,
        }),
        TODAY,
    )
}

/// The fill of studio A's blocks.
fn blue<S>(harness: &Harness<'static, S>) -> Color32 {
    oh3_ui::studio_colors::fill(StudioColor::Blue, harness.ctx.global_style().visuals.dark_mode)
}

/// Whether the one block named `label` is in the column headed `header`.
fn block_in(harness: &Harness<'static, OH3App>, label: &str, header: &str) -> bool {
    let blocks = content_buttons(harness, label);
    let column = rect_of(harness, Role::Label, header);
    blocks.len() == 1 && column.x_range().contains(blocks[0].rect().center().x)
}

#[rstest::rstest]
#[case::later_the_same_day("Mo 14.12.", "14:10", TODAY, "13:30", "15:30")]
#[case::another_day("Do 17.12.", "09:55", date(2026, 12, 17), "09:15", "11:15")]
fn a_moved_entry_is_sent_once_with_only_its_time_changed_and_shown_there_at_once(
    #[case] header: &str,
    #[case] drop: &str,
    #[case] day: Date,
    #[case] start: &str,
    #[case] end: &str,
) {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (point(&harness, "Mo 14.12.", "10:40"), point(&harness, header, drop));

    drag(&mut harness, from, to);

    assert_eq!(worker.commands(), [update(range(day, start, end))]);
    let label = format!("Shooting, {start}–{end}, B, Event");
    assert!(block_in(&harness, &label, header), "{label} not in {header}");
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}

#[test]
fn an_entry_moves_in_a_studios_column_of_the_combined_day_and_never_to_another_studio() {
    let (mut harness, worker) = app();
    click(&mut harness, "Tag");
    let watch = Watch {
        calendar: Some(super::app::day_of(TODAY)),
        sheet_day: None,
        booking: None,
        customer: None,
    };
    answer(&mut harness, &worker, watch, vec![shooting()]);
    worker.commands();
    let (from, to) = (point(&harness, "B", "10:40"), point(&harness, "A", "14:10"));

    drag(&mut harness, from, to);

    let commands = worker.commands();
    let [StoreCommand::UpdateEntry(id, new, _)] = &commands[..] else {
        panic!("{commands:?}")
    };
    assert_eq!(
        (*id, new.studio, new.time),
        (entry_id(7), super::id(2), range(TODAY, "13:30", "15:30"))
    );
}

#[test]
fn the_workers_list_replaces_the_moved_entry() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:40"),
        point(&harness, "Mo 14.12.", "14:10"),
    );
    drag(&mut harness, from, to);
    assert!(block_in(&harness, "Shooting, 13:30–15:30, B, Event", "Mo 14.12."));

    // As after a failed save: the entry where it was.
    answer(&mut harness, &worker, week_watch(), vec![shooting()]);

    assert!(block_in(&harness, "Shooting, 10:00–12:00, B, Event", "Mo 14.12."));
}

/// Clicks Save in the open sheet. Its fields scroll in this window, and their scroll bar takes some frames to fade.
fn save(harness: &mut Harness<'static, OH3App>) {
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.run_steps(8);
}

#[test]
fn a_drop_before_the_worker_sent_the_lists_after_a_save_keeps_what_the_sheet_changed() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    content_buttons(&harness, "Shooting, 10:00–12:00, B, Event")[0].click();
    harness.run();
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel");
    title.focus();
    title.type_text(" im Freien");
    harness.run();
    save(&mut harness);
    let saved = worker.commands();
    let edited = saved.iter().find_map(|command| match command {
        StoreCommand::SaveEntry { entry, .. } => Some(entry.details.clone()),
        _ => None,
    });
    let edited = edited.unwrap();
    assert_ne!(edited, shooting().details);
    // The worker confirms the save (the sheet closes) but its lists have not arrived yet.
    worker.emit(StoreEvent::Saved(
        oh3_ui::store::SaveId(1),
        Ok(oh3_ui::test_support::saved_entry()),
    ));
    harness.run();

    let (from, to) = (
        point(&harness, "Mo 14.12.", "11:00"),
        point(&harness, "Mo 14.12.", "14:30"),
    );
    drag(&mut harness, from, to);

    let expected = NewEntry {
        studio: shooting().studio,
        kind: shooting().kind,
        time: range(TODAY, "13:30", "15:30"),
        link: shooting().link,
        details: edited,
    };
    let commands: Vec<_> = worker
        .commands()
        .into_iter()
        .filter(|command| !matches!(command, StoreCommand::Watch(_)))
        .collect();
    assert_eq!(
        commands,
        [StoreCommand::UpdateEntry(shooting().id, Box::new(expected), TODAY)]
    );
}

#[test]
fn the_moved_entry_takes_its_place_in_the_order_the_worker_sends() {
    let same_start = entry(3, 1, TODAY, "14:00", "15:00", "Low id", None);
    let later = entry(9, 1, TODAY, "14:00", "15:00", "High id", None);
    let (mut harness, _worker) = app_showing(vec![shooting(), same_start.clone(), later.clone()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:30"),
        point(&harness, "Mo 14.12.", "14:30"),
    );

    drag(&mut harness, from, to);

    let ids: Vec<EntryId> = harness.state().entries().iter().map(|entry| entry.id).collect();
    assert_eq!(ids, [same_start.id, entry_id(7), later.id]);
}

#[test]
fn a_drop_on_the_entries_own_place_sends_nothing() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let from = point(&harness, "Mo 14.12.", "11:00");

    press_and_move(&mut harness, from, from + vec2(20.0, 60.0));
    oh3_ui::test_support::move_to(&mut harness, from + vec2(20.0, 0.0));
    pointer_button(&mut harness, from + vec2(20.0, 0.0), false);

    assert_eq!(worker.commands(), []);
    assert!(block_in(&harness, "Shooting, 10:00–12:00, B, Event", "Mo 14.12."));
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}

#[test]
fn an_entry_across_midnight_neither_moves_nor_selects_a_range_but_still_opens() {
    let across = entry_between(7, 2, (TODAY, "20:00"), (date(2026, 12, 15), "02:00"), "Nacht", None);
    let (mut harness, worker) = app_showing(vec![across.clone()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "21:30"),
        point(&harness, "Mi 16.12.", "12:00"),
    );

    drag(&mut harness, from, to);

    assert_eq!(worker.commands(), []);
    assert_eq!(harness.state().entries(), [across]);
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");

    click(&mut harness, "Nacht, 20:00–24:00, B");

    harness.get_by_role_and_label(Role::Label, "Kalendereintrag bearbeiten");
}

#[test]
fn a_drop_into_the_spring_forward_gap_sends_nothing_and_the_entry_stays() {
    // Sunday 29 March 2026: 02:00 to 03:00 does not exist.
    let sunday = date(2026, 3, 29);
    let stored = entry(7, 2, sunday, "10:00", "11:00", "Shooting", None);
    let mut fixture = Fixture::new().mode(CalendarMode::Day).entries(vec![stored]);
    fixture.state.view.go_to(sunday);
    let mut harness = fixture.harness("de");
    wheel(&mut harness, pos2(400.0, 400.0), -300.0);
    let (from, into, below) = (
        point(&harness, "B", "10:30"),
        point(&harness, "B", "02:30"),
        point(&harness, "B", "04:30"),
    );
    assert!(into.y > rect_of(&harness, Role::Label, "B").bottom(), "not in view");

    press_and_move(&mut harness, from, into);
    assert_eq!(painted(&harness, "02:00–03:00").len(), 1, "no preview there");
    pointer_button(&mut harness, into, false);

    assert_eq!(harness.state().actions, []);

    // An hour that exists does report.
    drag(&mut harness, from, below);

    assert_eq!(
        harness.state().actions,
        [CalendarAction::Reschedule {
            id: entry_id(7),
            time: range(sunday, "04:00", "05:00")
        }]
    );
}

#[test]
fn while_moving_the_entry_is_shown_at_its_new_place_over_the_others_and_faded_at_its_old_one() {
    let mut harness = Fixture::new()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Moved", None),
            entry(2, 1, TODAY, "10:00", "12:00", "Beside", None),
            entry(3, 2, TODAY, "14:00", "16:00", "Below", None),
        ])
        .harness("de");
    let dark = harness.ctx.global_style().visuals.dark_mode;
    let blue = blue(&harness);
    let before = rect_of(&harness, Role::Button, "Moved, 10:00–12:00, A");
    let grab = before.center();
    let hour = harness.state().state.hour_height();

    press_and_move(&mut harness, grab, grab + vec2(0.0, 4.0 * hour));

    assert_eq!(rect_of(&harness, Role::Button, "Moved, 10:00–12:00, A"), before);
    let faded: Vec<Rect> = filled_rects(&harness, blue.gamma_multiply(oh3_ui::style::FADED_OPACITY));
    assert_eq!(faded, [before], "the old place");
    let column = rect_of(&harness, Role::Label, "Mo 14.12.");
    let there = Rect::from_x_y_ranges(
        column.x_range(),
        point(&harness, "Mo 14.12.", "14:00").y..=point(&harness, "Mo 14.12.", "16:00").y,
    )
    .shrink(oh3_ui::style::BLOCK_INSET);
    let near = |a: Rect, b: Rect| a.min.distance(b.min) < 0.5 && a.max.distance(b.max) < 0.5;
    assert!(
        filled_rects(&harness, blue).iter().any(|&rect| near(rect, there)),
        "{:?}, none at {there:?}",
        filled_rects(&harness, blue)
    );
    // Painted after the block it covers, with its time in the colour readable on the fill.
    let order = |fill: Color32, rect: Rect| {
        oh3_ui::test_support::shapes(&harness)
            .iter()
            .position(|shape| matches!(shape, egui::Shape::Rect(drawn) if drawn.fill == fill && near(drawn.rect, rect)))
    };
    let below = rect_of(&harness, Role::Button, "Below, 14:00–16:00, B");
    let orange = oh3_ui::studio_colors::fill(StudioColor::Orange, dark);
    assert!(order(orange, below) < order(blue, there), "under the other block");
    let times = painted(&harness, "14:00–16:00");
    assert_eq!(times.len(), 2, "{times:?}");
    assert!(times[1].0.left() < column.left() + 10.0, "{times:?}");
    assert_eq!(times[1].1, oh3_ui::studio_colors::contrast_mark(blue));
}

#[test]
fn a_moving_entry_of_a_striped_type_keeps_its_stripes() {
    let lines = |harness: &Harness<'static, Fixture>| {
        oh3_ui::test_support::shapes(harness)
            .iter()
            .filter(|shape| matches!(shape, egui::Shape::LineSegment { points: [a, b], .. } if (a.x - b.x).abs() > 1.0 && (a.y - b.y).abs() > 1.0))
            .count()
    };
    let mut harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Zu", Some(2))])
        .harness("de");
    let before = lines(&harness);
    assert!(before > 0, "no stripes at all");
    let from = point(&harness, "Mo 14.12.", "11:00");

    let to = point(&harness, "Mo 14.12.", "15:00");
    press_and_move(&mut harness, from, to);

    assert_eq!(lines(&harness), 2 * before, "the old place and the new one");
}

#[test]
fn a_press_on_a_thin_block_that_leaves_it_by_less_than_the_threshold_is_a_click() {
    // 24 hours in the body: a quarter hour is about 6 points tall, so the pointer is outside before it moved 6.
    let mut harness = Fixture::new()
        .span(24.0)
        .entries(vec![entry(7, 1, TODAY, "12:00", "12:15", "Kurz", None)])
        .harness("de");
    let block = rect_of(&harness, Role::Button, "Kurz, 12:00–12:15, A");
    let to = pos2(block.center().x, block.bottom() + 2.0);
    let from = to - vec2(0.0, 5.0);
    assert!(block.contains(from), "{from:?} not in {block:?}");

    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);
    harness.hover_at(to);
    harness.step();
    assert_eq!(filled_rects(&harness, blue(&harness)), [block], "a preview");
    button(&mut harness, to, false);
    harness.run();

    assert_eq!(harness.state().actions, [CalendarAction::OpenEntry(entry_id(7))]);
}

#[rstest::rstest]
#[case::top("10:03", "08:33", "08:30", "12:00")]
#[case::bottom("11:57", "13:12", "10:00", "13:15")]
fn a_drag_on_an_edge_sends_the_new_start_or_end_and_nothing_else(
    #[case] press: &str,
    #[case] drop: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (point(&harness, "Mo 14.12.", press), point(&harness, "Do 17.12.", drop));

    drag(&mut harness, from, to);

    assert_eq!(worker.commands(), [update(range(TODAY, start, end))]);
    let label = format!("Shooting, {start}–{end}, B, Event");
    assert!(block_in(&harness, &label, "Mo 14.12."), "{label} not on Monday");
}

#[test]
fn the_cursor_is_a_vertical_resize_only_over_the_edges_of_an_entry_that_can_be_dragged() {
    let across = entry_between(
        2,
        1,
        (date(2026, 12, 16), "20:00"),
        (date(2026, 12, 17), "02:00"),
        "Nacht",
        None,
    );
    let mut harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Tag", None), across])
        .harness("de");
    let mut over = |label: &str, at: fn(Rect) -> Pos2| {
        let pos = at(rect_of(&harness, Role::Button, label));
        harness.hover_at(pos);
        harness.run();
        cursor(&harness)
    };
    let top = |rect: Rect| rect.center_top() + vec2(0.0, 2.0);
    let bottom = |rect: Rect| rect.center_bottom() - vec2(0.0, 2.0);

    assert_eq!(over("Tag, 10:00–12:00, A", top), egui::CursorIcon::ResizeVertical);
    assert_eq!(
        over("Tag, 10:00–12:00, A", |rect| rect.center()),
        egui::CursorIcon::Default
    );
    assert_eq!(over("Tag, 10:00–12:00, A", bottom), egui::CursorIcon::ResizeVertical);
    assert_eq!(over("Nacht, 20:00–24:00, A", top), egui::CursorIcon::Default);
}

#[rstest::rstest]
#[case::moving("11:00", egui::CursorIcon::Grabbing)]
#[case::the_start("10:03", egui::CursorIcon::ResizeVertical)]
#[case::the_end("11:57", egui::CursorIcon::ResizeVertical)]
#[case::selecting("13:00", egui::CursorIcon::Default)]
fn the_cursor_tells_what_a_drag_does_wherever_it_goes(#[case] press: &str, #[case] expected: egui::CursorIcon) {
    let mut harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Tag", None)])
        .harness("de");
    let (from, to) = (
        point(&harness, "Mo 14.12.", press),
        point(&harness, "Mi 16.12.", "16:00"),
    );

    press_and_move(&mut harness, from, to);

    assert_eq!(cursor(&harness), expected);
}

/// The app with [`shooting`]'s edit sheet open, " im Freien" typed in the title and Save pressed: the calendar shows the
/// edit while the save waits. The commands so far are drained.
fn saving_an_edit() -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    content_buttons(&harness, "Shooting, 10:00–12:00, B, Event")[0].click();
    harness.run();
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel");
    title.focus();
    title.type_text(" im Freien");
    harness.run();
    save(&mut harness);
    worker.commands();
    assert_eq!(
        harness.state().entries()[0].details.title(),
        "Shooting im Freien",
        "setup"
    );
    (harness, worker)
}

fn refused() -> oh3_ui::store::Failure {
    oh3_ui::store::Failure::new(oh3_ui::store::FailureKind::Save, "database is locked")
}

#[test]
fn an_edit_the_worker_never_answered_is_taken_back_when_the_worker_is_gone() {
    let (mut harness, worker) = saving_an_edit();

    drop(worker);
    harness.run();
    click(&mut harness, "Abbrechen");

    assert_eq!(harness.state().entries(), [shooting()]);
}

#[test]
fn an_entry_dragged_without_a_worker_goes_back_with_the_banner() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:40"),
        point(&harness, "Do 17.12.", "14:10"),
    );
    drop(worker);

    drag(&mut harness, from, to);

    assert_eq!(harness.state().entries(), [shooting()]);
    assert!(block_in(&harness, "Shooting, 10:00–12:00, B, Event", "Mo 14.12."));
    harness.get_by_label("Die Änderung konnte nicht gespeichert werden.");
}

#[test]
fn a_refused_edit_is_taken_back_even_when_no_list_follows() {
    let (mut harness, worker) = saving_an_edit();

    worker.emit(StoreEvent::Saved(oh3_ui::store::SaveId(1), Err(refused())));
    worker.emit(StoreEvent::Failed(oh3_ui::store::Failure::new(
        oh3_ui::store::FailureKind::Load,
        "cannot read",
    )));
    harness.run();
    click(&mut harness, "Abbrechen");

    assert_eq!(harness.state().entries(), [shooting()]);
}

#[test]
fn a_confirmed_edit_stays_shown_until_the_list_comes() {
    let (mut harness, worker) = saving_an_edit();

    worker.emit(StoreEvent::Saved(
        oh3_ui::store::SaveId(1),
        Ok(oh3_ui::test_support::saved_entry()),
    ));
    harness.run();

    assert_eq!(harness.state().entries()[0].details.title(), "Shooting im Freien");
}

#[test]
fn a_refused_edit_of_an_entry_that_left_the_list_brings_nothing_back() {
    let (mut harness, worker) = saving_an_edit();

    let with_sheet_day = Watch {
        sheet_day: Some(super::app::day_of(TODAY)),
        ..week_watch()
    };
    answer(&mut harness, &worker, with_sheet_day, Vec::new());
    worker.emit(StoreEvent::Saved(oh3_ui::store::SaveId(1), Err(refused())));
    harness.run();

    assert_eq!(harness.state().entries(), []);
}
