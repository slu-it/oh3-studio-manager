//! The sheet's sizes: its width, the fields' widths, the area the fields scroll in, and the note's height.

use super::tests::*;
use super::warning_tests::{staffed, staffing_sheet};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::TypePattern;
use oh3_ui::style::MIN_TOUCH;
use rstest::rstest;

use super::super::sheet::{PADDING, WINDOW_GAP};
use super::super::tests::Fixture;

fn sheet_of(size: egui::Vec2) -> Harness<'static, Fixture> {
    let mut harness = sheet_in("de", size, |d| d.open_new_entry(new_draft()), Vec::new());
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
fn studio_and_type_share_a_row_in_two_equal_columns_like_start_and_end() {
    let harness = sheet_of(egui::vec2(800.0, 1400.0));
    let of = |label| rect(&harness, Role::ComboBox, label);

    assert_eq!(of("Studio").y_range(), of("Eintragsart").y_range());
    for (above, below) in [("Studio", "Beginn"), ("Eintragsart", "Ende")] {
        assert_eq!(of(above).x_range(), of(below).x_range(), "{above} over {below}");
    }
}

// The sheet is 32 points narrower than the window.
#[rstest]
#[case::wide_enough(392.0, true)]
#[case::narrower(391.0, false)]
fn below_360_points_studio_and_type_are_under_each_other(#[case] window: f32, #[case] beside: bool) {
    let harness = sheet_of(egui::vec2(window, 1400.0));
    let of = |label| rect(&harness, Role::ComboBox, label);

    assert_eq!(of("Studio").y_range() == of("Eintragsart").y_range(), beside);
    if !beside {
        assert!(of("Studio").bottom() < of("Eintragsart").top());
        assert_eq!(of("Studio").x_range(), of("Eintragsart").x_range());
        assert_eq!(of("Studio").width(), rect(&harness, Role::TextInput, "Titel").width());
    }
}

#[test]
fn long_names_of_the_studio_and_the_type_are_cut_to_one_row_in_their_columns() {
    let (studio, kind) = (
        "Halle mit Tageslicht im Hinterhof",
        "Besichtigung mit dem Eigentümer vor Ort",
    );
    let mut draft = new_draft();
    draft.kind = Some(oh3_ui::test_support::type_id(3));
    let mut harness = sheet_in("de", egui::vec2(800.0, 1400.0), |d| d.open_new_entry(draft), Vec::new());
    harness.state_mut().studios[0].name = oh3_ui::test_support::name(studio);
    let long = oh3_ui::test_support::kind(3, kind, TypePattern::Plain);
    harness.state_mut().types.push(long);
    harness.run_steps(5);

    for (label, name) in [("Studio", studio), ("Eintragsart", kind)] {
        let dropdown = harness.get_by_role_and_label(Role::ComboBox, label);
        assert_eq!(dropdown.value().as_deref(), Some(name));
        assert_eq!(dropdown.rect().size(), egui::vec2(214.0, MIN_TOUCH), "{label}");
    }
}

/// Asserts that the mouse wheel over the fields moves nothing in the sheet, up or down.
fn assert_wheel_moves_nothing(harness: &mut Harness<'static, Fixture>) {
    let places = |harness: &Harness<'static, Fixture>| {
        let labels = ["Studio", "Buchung", "Notiz"].map(|label| rect(harness, Role::Label, label));
        (labels, rect(harness, Role::Button, "Speichern"))
    };
    let before = places(harness);
    for delta in [-200.0, 200.0] {
        harness.hover_at(before.0[1].center());
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            source: egui::MouseWheelSource::Wheel,
            delta: egui::vec2(0.0, delta),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(10);
        assert_eq!(places(harness), before, "scrolled by {delta}");
    }
}

#[test]
fn the_sheet_of_a_new_entry_does_not_scroll_in_the_default_window_nor_while_it_says_that_it_is_saving() {
    let mut harness = sheet_of(egui::vec2(1200.0, 800.0));
    assert_wheel_moves_nothing(&mut harness);

    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.run_steps(10);

    assert!(has_text(&harness, "Wird gespeichert …"), "setup");
    assert_wheel_moves_nothing(&mut harness);
    let save = rect(&harness, Role::Button, "Speichern");
    assert!(save.bottom() <= 800.0 - WINDOW_GAP - PADDING, "{save:?}");
}

#[test]
fn the_title_fills_the_sheet() {
    let harness = sheet_of(egui::vec2(800.0, 1400.0));

    assert_eq!(rect(&harness, Role::TextInput, "Titel").width(), 440.0);
}

#[test]
fn a_window_too_short_for_everything_still_gives_the_fields_three_rows_of_room() {
    let harness = sheet_of(egui::vec2(800.0, 240.0));

    let heading = rect(&harness, Role::Label, "Neuer Kalendereintrag");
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
fn an_error_that_appears_makes_the_fields_area_grow_with_it() {
    let mut harness = sheet_of(egui::vec2(800.0, 1400.0));
    let height = |h: &Harness<'static, Fixture>| {
        rect(h, Role::Button, "Speichern").top() - rect(h, Role::Label, "Neuer Kalendereintrag").bottom()
    };
    let before = height(&harness);

    type_into(&mut harness, "Titel", &"x".repeat(101));
    harness.run_steps(5);

    // One error line of the small text and its spacing.
    assert!(height(&harness) > before + 15.0, "{before} -> {}", height(&harness));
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
        rect(h, Role::Button, "Speichern").top() - rect(h, Role::Label, "Neuer Kalendereintrag").bottom()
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
        |d| d.open_new_entry(new_draft()),
        Vec::new(),
    );
    harness.run();

    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let heading = harness
        .get_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
        .rect();
    let title = harness.get_by_role_and_label(Role::Label, "Titel").rect();
    let note = harness.get_by_role_and_label(Role::Label, "Notiz").rect();

    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 420.0));
    assert!(
        window.contains_rect(save) && window.contains_rect(cancel),
        "{save:?} {cancel:?}"
    );
    assert!(window.contains_rect(heading), "{heading:?}");
    // The title, the first field, has the focus: the fields start at their top, and the note at their end is below the
    // window.
    assert!(
        title.top() >= heading.bottom() && title.bottom() <= save.top(),
        "the title is not in view below the heading: {title:?} {heading:?}"
    );
    assert!(
        note.top() > window.bottom(),
        "the note is not scrolled out below: {note:?}"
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

#[test]
fn the_info_icon_is_a_button_with_a_name_and_the_text_of_the_entry_title() {
    let harness = sheet_of(egui::vec2(800.0, 1400.0));

    let icon = harness.get_by_role_and_label(Role::Button, "Hinweis zum Titel");
    assert_eq!(
        icon.accesskit_node().description().as_deref(),
        Some("Optional. Ohne Titel zeigt der Kalendereintrag den Titel seiner Buchung, sonst den Namen des Kunden.")
    );
    let label = rect(&harness, Role::Label, "Titel");
    assert!(icon.rect().left() < label.right() + 12.0 && icon.rect().right() > label.right());
    assert!(icon.rect().bottom() <= rect(&harness, Role::TextInput, "Titel").top());
}

#[test]
fn both_warning_boxes_with_six_lines_each_fit_the_minimum_window_with_the_padding_intact() {
    let size = egui::vec2(800.0, 500.0);
    // Six entries of studio A in the flagged type, the same hour as the draft (studio A, type Event): six overlaps and
    // six staffing partners, each with a title that needs a whole row.
    let entries = (1..=6)
        .map(|n| staffed(n + 10, 1, "12:00", "13:00", &"x".repeat(100)))
        .collect();
    let harness = staffing_sheet(size, entries);

    let save = rect(&harness, Role::Button, "Speichern");

    for title in ["Überschneidet sich mit:", "Nicht genug Personen im Dienst (1):"] {
        let title = rect(&harness, Role::Label, title);
        let counts: Vec<egui::Rect> = harness
            .query_all_by_label("+5 weitere")
            .map(|node| node.rect())
            .filter(|count| (count.top() - title.top()).abs() < 1.0)
            .collect();
        assert_eq!(counts.len(), 1, "{title:?}: {counts:?}");
        assert!(counts[0].left() > title.right(), "{title:?} {counts:?}");
    }
    assert!(
        (save.bottom() - (size.y - WINDOW_GAP - PADDING)).abs() <= 1.0,
        "{save:?} is not at the sheet's bottom edge"
    );
}

#[test]
fn a_single_warning_box_keeps_three_lines() {
    let entries = (1..=6).map(|n| staffed(n + 10, 2, "12:00", "13:00", "T")).collect();
    let harness = staffing_sheet(egui::vec2(800.0, 1400.0), entries);

    // The count has a row of its own under the last line.
    let count = harness.get_by_label("+3 weitere").rect();
    let title = harness.get_by_label(super::warning_tests::STAFFING_TITLE).rect();
    assert!(count.top() > title.bottom(), "{count:?} is beside the title {title:?}");
    assert_eq!(harness.query_all_by_label_contains("12:00–13:00 T").count(), 3);
}
