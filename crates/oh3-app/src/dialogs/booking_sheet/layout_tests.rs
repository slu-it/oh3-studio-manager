//! The sheet's sizes: its width, the fields' widths, the area the fields scroll in, and the note's height.

use super::tests::*;
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::super::tests::Fixture;

fn sheet_of(size: egui::Vec2) -> Harness<'static, Fixture> {
    let mut harness = sheet_in("de", size, |d| d.open_new_booking(new_draft()), Vec::new());
    harness.run_steps(5);
    harness
}

fn rect(harness: &Harness<'static, Fixture>, role: Role, label: &str) -> egui::Rect {
    harness.get_by_role_and_label(role, label).rect()
}

#[test]
fn the_sheet_is_480_wide_or_narrower_in_a_narrow_window() {
    let wide = sheet_of(egui::vec2(800.0, 1400.0));
    let narrow = sheet_of(egui::vec2(400.0, 1400.0));

    let title = |h: &Harness<'static, Fixture>| rect(h, Role::TextInput, "Titel");
    let save = |h: &Harness<'static, Fixture>| rect(h, Role::Button, "Speichern");
    assert!((title(&wide).width() - 440.0).abs() < 1.0, "{:?}", title(&wide));
    assert!((save(&wide).right() - 620.0).abs() < 1.0, "{:?}", save(&wide));
    // 400 less 16 on each side, less the padding.
    assert!((title(&narrow).width() - 328.0).abs() < 1.0, "{:?}", title(&narrow));
    assert!((save(&narrow).right() - 364.0).abs() < 1.0, "{:?}", save(&narrow));
}

#[test]
fn the_title_fills_the_sheet_and_the_people_field_is_120_wide() {
    let harness = sheet_of(egui::vec2(800.0, 1400.0));

    assert_eq!(rect(&harness, Role::TextInput, "Titel").width(), 440.0);
    assert_eq!(rect(&harness, Role::TextInput, "Personen").width(), 120.0);
}

#[test]
fn a_window_too_short_for_everything_still_gives_the_fields_three_rows_of_room() {
    let harness = sheet_of(egui::vec2(800.0, 240.0));

    let heading = rect(&harness, Role::Label, "Neuer Termin");
    let save = rect(&harness, Role::Button, "Speichern");

    assert!(
        save.top() - heading.bottom() >= 3.0 * MIN_TOUCH,
        "{heading:?} {save:?}: less than {} between them",
        3.0 * MIN_TOUCH
    );
}

#[test]
fn in_a_short_window_the_buttons_end_at_the_windows_edge_less_the_gap_and_the_padding() {
    let harness = sheet_of(egui::vec2(800.0, 420.0));

    let save = rect(&harness, Role::Button, "Speichern");

    assert!(
        (save.bottom() - (420.0 - WINDOW_GAP - PADDING)).abs() <= 1.0,
        "{save:?}"
    );
}

#[test]
fn errors_that_appear_make_the_fields_area_grow_with_them() {
    let mut harness = sheet_of(egui::vec2(800.0, 1400.0));
    let height = |h: &Harness<'static, Fixture>| {
        rect(h, Role::Button, "Speichern").top() - rect(h, Role::Label, "Neuer Termin").bottom()
    };
    let before = height(&harness);

    type_into(&mut harness, "Telefon", "abc");
    type_into(&mut harness, "E-Mail", "anna");
    harness.run_steps(5);

    // Two error lines of the small text and their spacing.
    assert!(
        height(&harness) > before + 2.0 * 15.0,
        "{before} -> {}",
        height(&harness)
    );
}

/// The note typed `lines` lines of text, in a tall window.
fn note_of(lines: usize) -> Harness<'static, Fixture> {
    let mut harness = sheet_of(egui::vec2(800.0, 1400.0));
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    note.focus();
    note.type_text(&vec!["x"; lines].join("\n"));
    harness.run_steps(15);
    harness
}

#[test]
fn the_note_shows_eight_lines_fully_and_scrolls_beyond_that() {
    let few = note_of(1);
    let eight = note_of(8);
    let twenty = note_of(20);

    // The field's rect is its whole text; the fields' area is what shows of it.
    let area = |h: &Harness<'static, Fixture>| {
        rect(h, Role::Button, "Speichern").top() - rect(h, Role::Label, "Neuer Termin").bottom()
    };
    let note_bottom = |h: &Harness<'static, Fixture>| rect(h, Role::MultilineTextInput, "Notiz").bottom();
    let save_top = |h: &Harness<'static, Fixture>| rect(h, Role::Button, "Speichern").top();
    // Four rows when short, the eight lines fully visible, and no more room for twenty.
    assert!(area(&eight) > area(&few) + 50.0, "{} {}", area(&eight), area(&few));
    assert!(note_bottom(&eight) <= save_top(&eight), "eight lines are cut off");
    assert!(
        (area(&twenty) - area(&eight)).abs() < 1.0,
        "{} {}",
        area(&twenty),
        area(&eight)
    );
    assert!(
        note_bottom(&twenty) <= save_top(&twenty),
        "the note grew over the buttons"
    );
}

#[test]
fn a_short_window_scrolls_the_fields_and_keeps_the_buttons_in_view() {
    let mut harness = sheet_in(
        "de",
        egui::vec2(800.0, 420.0),
        |d| d.open_new_booking(new_draft()),
        Vec::new(),
    );
    harness.run();

    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let heading = harness.get_by_role_and_label(Role::Label, "Neuer Termin").rect();
    let note = harness.get_by_role_and_label(Role::Label, "Notiz").rect();

    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 420.0));
    assert!(
        window.contains_rect(save) && window.contains_rect(cancel),
        "{save:?} {cancel:?}"
    );
    assert!(window.contains_rect(heading), "{heading:?}");
    assert!(
        note.top() > save.bottom(),
        "the note is below the buttons, scrolled out: {note:?}"
    );
}

#[test]
fn a_tall_window_shows_all_fields_without_scrolling_and_the_buttons_stay_put() {
    let mut harness = new_sheet("de", new_draft());
    let before = harness.get_by_role_and_label(Role::Button, "Speichern").rect();

    harness.run_steps(3);

    assert_eq!(harness.get_by_role_and_label(Role::Button, "Speichern").rect(), before);
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").rect();
    // The note ends just above the buttons: the fields' area is no taller than they are.
    let gap = before.top() - note.bottom();
    assert!((0.0..40.0).contains(&gap), "{note:?} {before:?}");
}
