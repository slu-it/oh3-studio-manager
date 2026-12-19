//! The staffing marks while an entry is dragged in the day and week grid (ADR 0018): the preview and every other block
//! show the marks they would have after the drop, the old place shows none.

use super::nobody_free::rented_between;
use super::staffing::{TUESDAY, amber, event, overlapping, polygons, red, staffed, tuesday};
use super::*;
use crate::block::TEXT_PADDING;
use crate::style::{BLOCK_INSET, FADED_OPACITY};
use oh3_ui::test_support::{drag, pointer_button, press_and_move};

const MONDAY: &str = "Mo 14.12.";

/// The block named `label` of the German week.
fn block(harness: &Harness<'static, Fixture>, label: &str) -> Rect {
    rect_of(harness, Role::Button, label)
}

/// Portrait of B from 09:00 to 10:00, and Shooting of A on the same Monday from 14:00 to 15:00, far from it.
fn apart() -> Fixture {
    staffed(vec![
        event(1, 1, TODAY, "14:00", "15:00", "Shooting"),
        event(2, 2, TODAY, "09:00", "10:00", "Portrait"),
    ])
}

const SHOOTING: &str = "Shooting, 14:00–15:00, A, Event";
const PORTRAIT: &str = "Portrait, 09:00–10:00, B, Event";

#[test]
fn moved_next_to_another_the_preview_and_the_other_block_show_the_bar_before_the_drop() {
    let mut harness = apart().harness("de");
    assert_eq!(polygons(&harness, amber(&harness)), [], "setup: nothing marked");
    let from = block(&harness, SHOOTING).center();

    // Shooting's preview starts at 10:00, where Portrait ends.
    let to = point(&harness, MONDAY, "10:30");
    press_and_move(&mut harness, from, to);

    let portrait = block(&harness, "Portrait, 09:00–10:00, B, Event, Personalkonflikt");
    let ten = point(&harness, MONDAY, "10:00").y + BLOCK_INSET;
    let bars = polygons(&harness, amber(&harness));
    let bottom = Rect::from_min_max(pos2(portrait.left(), portrait.bottom() - 6.0), portrait.max);
    let top = Rect::from_min_max(pos2(portrait.left(), ten), pos2(portrait.right(), ten + 6.0));
    assert_eq!(bars.len(), 2, "{bars:?}");
    // The scroll position moves the time lines by a fraction of a point against the block.
    let near = |bar: &Rect, rect: Rect| {
        (bar.min - rect.min).abs().max_elem() < 0.5 && (bar.max - rect.max).abs().max_elem() < 0.5
    };
    assert!(bars.iter().any(|bar| near(bar, bottom)), "{bars:?} has no {bottom:?}");
    assert!(bars.iter().any(|bar| near(bar, top)), "{bars:?} has no {top:?}");
    // The old place, faded, keeps none of the bars the entry has at its target.
    let faded = amber(&harness).gamma_multiply(FADED_OPACITY);
    assert_eq!(polygons(&harness, faded), []);
    harness.get_by_label(SHOOTING);
}

#[rstest::rstest]
#[case::with_a_top_bar_it_starts_below_the_bar("10:30", "10:00–11:00", "10:00", 6.0)]
#[case::without_one_it_starts_at_the_previews_top("12:30", "12:00–13:00", "12:00", 0.0)]
fn the_previews_time_tag_starts_below_its_top_bar(
    #[case] to: &str,
    #[case] tag: &str,
    #[case] start: &str,
    #[case] below: f32,
) {
    let mut harness = apart().harness("de");
    let from = block(&harness, SHOOTING).center();
    let to = point(&harness, MONDAY, to);

    // Shooting's preview starts at 10:00, where Portrait ends (a top bar), or at 12:00.
    press_and_move(&mut harness, from, to);

    let preview_top = point(&harness, MONDAY, start).y + BLOCK_INSET;
    let (text, _, _) = painted_one(&harness, tag);
    // The tag's text lies inside its padding.
    let tag_top = text.top() - TEXT_PADDING.y;
    assert!(
        (tag_top - preview_top - below).abs() < 0.5,
        "tag at {tag_top}, preview at {preview_top}"
    );
}

#[test]
fn moved_away_from_a_conflict_the_partners_bars_are_gone_before_the_drop() {
    let mut harness = staffed(overlapping(TODAY)).harness("de");
    assert_eq!(polygons(&harness, red(&harness)).len(), 4, "setup");
    let from = block(&harness, "Shooting, 10:00–12:00, A, Event, Personalkonflikt").center();

    let to = point(&harness, MONDAY, "16:30");
    press_and_move(&mut harness, from, to);

    harness.get_by_label("Portrait, 11:00–13:00, B, Event");
    assert_eq!(polygons(&harness, red(&harness)), []);
}

#[test]
fn an_end_resized_into_an_overlap_shows_red_side_bars_over_the_overlap_on_both() {
    let mut harness = staffed(vec![
        event(1, 1, TODAY, "10:00", "11:00", "Shooting"),
        event(2, 2, TODAY, "11:30", "12:30", "Portrait"),
    ])
    .harness("de");
    let shooting = block(&harness, "Shooting, 10:00–11:00, A, Event");
    let from = pos2(shooting.center().x, shooting.bottom() - 2.0);
    let hour = point(&harness, MONDAY, "12:00").y - point(&harness, MONDAY, "11:00").y;

    // The end moves from 11:00 to 12:00: it overlaps Portrait from 11:30.
    press_and_move(&mut harness, from, from + vec2(0.0, hour));

    let (from, to) = (point(&harness, MONDAY, "11:30").y, point(&harness, MONDAY, "12:00").y);
    let bars = polygons(&harness, red(&harness));
    assert_eq!(bars.len(), 4, "{bars:?}");
    for bar in &bars {
        assert!(
            bar.top() >= from - 0.5 && bar.bottom() <= to + 0.5,
            "{bar:?} off {from}..{to}"
        );
        assert_eq!(bar.width(), 6.0, "{bar:?}");
    }
    let portrait = block(&harness, "Portrait, 11:30–12:30, B, Event, Personalkonflikt");
    assert_eq!(
        bars.iter().filter(|bar| portrait.contains_rect(**bar)).count(),
        2,
        "{bars:?}"
    );
}

#[test]
fn dragged_onto_yesterday_the_preview_has_no_bars_while_other_blocks_of_today_keep_theirs() {
    let mut entries = vec![
        event(1, 1, TUESDAY, "14:00", "15:00", "Shooting"),
        event(2, 2, TODAY, "09:00", "10:00", "Portrait"),
    ];
    entries.extend([
        event(3, 1, TUESDAY, "16:00", "17:00", "Eins"),
        event(4, 2, TUESDAY, "16:00", "17:00", "Zwei"),
    ]);
    let mut fixture = staffed(entries);
    fixture.now = tuesday();
    let mut harness = fixture.harness("de");
    let from = block(&harness, "Shooting, 14:00–15:00, A, Event").center();
    let monday_ten = pos2(point(&harness, MONDAY, "10:30").x, point(&harness, MONDAY, "10:30").y);

    // Monday is yesterday: Shooting would start in Portrait's break, but yesterday shows nothing.
    press_and_move(&mut harness, from, monday_ten);

    assert_eq!(polygons(&harness, amber(&harness)), []);
    let tuesday = rect_of(&harness, Role::Label, "Di 15.12.").x_range();
    let bars = polygons(&harness, red(&harness));
    assert_eq!(bars.len(), 4, "{bars:?}");
    assert!(bars.iter().all(|bar| tuesday.contains(bar.center().x)), "{bars:?}");
}

#[test]
fn a_range_selected_for_a_new_entry_changes_no_bars() {
    let mut harness = staffed(overlapping(TODAY)).harness("de");
    let before = polygons(&harness, red(&harness));
    assert_eq!(before.len(), 4, "setup");

    let (from, to) = (point(&harness, MONDAY, "16:00"), point(&harness, MONDAY, "18:00"));
    press_and_move(&mut harness, from, to);

    assert_eq!(polygons(&harness, red(&harness)), before);
}

#[test]
fn a_press_that_has_not_become_a_drag_changes_no_bars() {
    // Portrait ends at 13:45: a quarter hour earlier Shooting would start with no break after it.
    let mut harness = staffed(vec![
        event(1, 1, TODAY, "14:00", "15:00", "Shooting"),
        event(2, 2, TODAY, "13:00", "13:45", "Portrait"),
    ])
    .harness("de");
    let from = block(&harness, SHOOTING).center();

    // A press and a small move: less than egui takes for a drag, more than half a quarter hour of the entry's time.
    harness.hover_at(from);
    harness.run();
    pointer_button(&mut harness, from, true);
    harness.hover_at(from - vec2(0.0, 5.0));
    harness.step();

    assert_eq!(polygons(&harness, amber(&harness)), []);
    harness.get_by_label(SHOOTING);
}

#[test]
fn in_the_frame_a_drag_is_cancelled_the_bars_are_as_stored() {
    let mut harness = apart().harness("de");
    let from = block(&harness, SHOOTING).center();
    let to = point(&harness, MONDAY, "10:30");
    press_and_move(&mut harness, from, to);
    assert_eq!(
        polygons(&harness, amber(&harness)).len(),
        2,
        "setup: marks while dragging"
    );

    // One event, one frame: the one in which the drag is cancelled.
    harness.event(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();

    assert_eq!(polygons(&harness, amber(&harness)), []);
    harness.get_by_label(SHOOTING);
    harness.get_by_label(PORTRAIT);
}

#[test]
fn after_the_drop_the_marks_follow_the_stored_time() {
    let mut harness = apart().harness("de");
    let from = block(&harness, SHOOTING).center();

    let to = point(&harness, MONDAY, "10:30");
    drag(&mut harness, from, to);

    // Not stored yet: the entry is back at 14:00 and nothing is marked.
    harness.get_by_label(SHOOTING);
    assert_eq!(polygons(&harness, amber(&harness)), []);
    let Some(CalendarAction::Reschedule { id, time }) = harness.state().actions.last().copied() else {
        panic!("no drop: {:?}", harness.state().actions);
    };
    let stored = harness
        .state_mut()
        .entries
        .iter_mut()
        .find(|entry| entry.id == id)
        .unwrap();
    stored.time = time;
    harness.run();

    harness.get_by_label("Shooting, 10:00–11:00, A, Event, Personalkonflikt");
    harness.get_by_label("Portrait, 09:00–10:00, B, Event, Personalkonflikt");
    assert_eq!(polygons(&harness, amber(&harness)).len(), 2);
}

#[test]
fn the_first_frame_the_pointer_reaches_the_conflicting_place_already_shows_the_bars() {
    let mut harness = apart().harness("de");
    let from = block(&harness, SHOOTING).center();
    harness.hover_at(from);
    harness.run();
    pointer_button(&mut harness, from, true);

    // One jump, one frame: the drag begins in it and its target is the place that conflicts.
    harness.hover_at(point(&harness, MONDAY, "10:30"));
    harness.step();

    assert_eq!(polygons(&harness, amber(&harness)).len(), 2);
}

const MIET_APART: &str = "Miet, 14:00–15:00, B, Mietstudio";

#[test]
fn a_watched_entry_dragged_into_the_time_everybody_is_busy_shows_the_bars_on_its_preview_and_out_of_it_none() {
    let mut harness = rented_between("14:00", "15:00").harness("de");
    assert_eq!(polygons(&harness, red(&harness)), [], "setup: nobody is warned");
    let from = block(&harness, MIET_APART).center();

    // Miet's preview starts at 10:30, while the shooting and its break keep her busy until 11:30.
    let to = point(&harness, MONDAY, "11:00");
    press_and_move(&mut harness, from, to);

    let bars = polygons(&harness, red(&harness));
    assert_eq!(bars.len(), 2, "{bars:?}");
    let (top, bottom) = (point(&harness, MONDAY, "10:30").y, point(&harness, MONDAY, "11:30").y);
    assert!(
        bars.iter()
            .all(|bar| bar.top() >= top - 0.5 && bar.bottom() <= bottom + 0.5),
        "{bars:?}"
    );

    // Moved on, out of that time, the bars go.
    let away = point(&harness, MONDAY, "16:30");
    harness.hover_at(away);
    harness.run();
    assert_eq!(polygons(&harness, red(&harness)), []);
}

#[test]
fn a_bound_entry_dragged_into_a_watched_ones_time_marks_it_before_the_drop() {
    let mut harness = staffed(vec![
        event(1, 1, TODAY, "14:00", "15:00", "Shooting"),
        entry(2, 2, TODAY, "10:30", "12:00", "Miet", Some(3)),
    ])
    .harness("de");
    harness.state_mut().types.push(oh3_ui::test_support::kind(
        3,
        "Mietstudio",
        oh3_core::TypePattern::Plain,
    ));
    harness.state_mut().planning = Some(super::staffing::planning(1, 30));
    harness.run();
    assert_eq!(polygons(&harness, red(&harness)), [], "setup: nobody is warned");
    let from = block(&harness, "Shooting, 14:00–15:00, A, Event").center();

    // Shooting's preview starts at 10:00.
    let to = point(&harness, MONDAY, "10:30");
    press_and_move(&mut harness, from, to);

    let miet = block(&harness, "Miet, 10:30–12:00, B, Mietstudio, Personalkonflikt");
    let bars = polygons(&harness, red(&harness));
    assert_eq!(bars.len(), 2, "{bars:?}");
    assert!(bars.iter().all(|bar| miet.contains_rect(*bar)), "{bars:?}");
}
