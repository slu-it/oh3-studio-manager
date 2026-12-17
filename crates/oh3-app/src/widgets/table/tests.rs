//! Tests of the table.

use std::cell::RefCell;

use super::*;
use crate::style::{CARD_CORNER, HIGHLIGHT_CORNER, HIGHLIGHT_INSET, sidebar_fill};
use crate::test_support::{click_button, filled, filled_rects, has, pointer_button, press, shapes};
use Direction::{Ascending, Descending};
use egui::accesskit::Role;
use egui::{Color32, Rangef, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_phosphor::regular::{CARET_DOWN, CARET_UP, CHECK};
use rstest::rstest;

#[rstest]
#[case::another_column(('a', Descending), 'b', ('b', Ascending))]
#[case::the_current_one(('a', Ascending), 'a', ('a', Descending))]
#[case::the_current_one_again(('a', Descending), 'a', ('a', Ascending))]
fn a_click_on_a_title_asks_for_it_ascending_or_turns_the_current_one_around(
    #[case] (column, direction): (char, Direction),
    #[case] clicked: char,
    #[case] (next_column, next_direction): (char, Direction),
) {
    assert_eq!(
        next_sort(Sort { column, direction }, clicked),
        Sort {
            column: next_column,
            direction: next_direction
        }
    );
}

// View tests: a table like the Customers page's, "Name 0" to "Name n", at the content widths of a 1200 and an 800 points
// wide window.

const WIDE: f32 = 872.0;
const NARROW: f32 = 472.0;
const HEIGHT: f32 = 400.0;

/// What the test page shows and what the user did with its table.
// Independent switches of one test page, not the states of a machine.
#[allow(clippy::struct_excessive_bools)]
struct State {
    rows: usize,
    /// The records shown, when they are not the numbers from 0 to `rows`.
    records: Option<Vec<usize>>,
    sort: Sort<char>,
    listing: u64,
    row_actions: bool,
    /// Replaces the name in row 0.
    name: Option<String>,
    /// Makes the state column one of icons alone, its title in the middle.
    icon_only: bool,
    weak: bool,
    /// Replaces the title of the phone column.
    title: Option<&'static str>,
    /// The table's id.
    id: &'static str,
    /// Shows another page instead.
    away: bool,
    /// Where the table was drawn.
    area: Rect,
    /// What the table reported but for the focus.
    outcomes: Vec<Outcome<char>>,
    /// In how many frames the table reported that it gained the focus.
    gained_focus: usize,
    /// The rows `cell` was asked for in the last frame.
    asked: RefCell<Vec<usize>>,
    /// The rows `key` was asked for in the last frame.
    asked_keys: RefCell<Vec<usize>>,
    /// The rows `labels` was asked for in the last frame.
    asked_labels: RefCell<Vec<usize>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            rows: 3,
            records: None,
            sort: Sort {
                column: 'n',
                direction: Ascending,
            },
            listing: 0,
            row_actions: true,
            name: None,
            icon_only: false,
            weak: false,
            title: None,
            id: "people",
            away: false,
            area: Rect::NOTHING,
            outcomes: Vec::new(),
            gained_focus: 0,
            asked: RefCell::default(),
            asked_keys: RefCell::default(),
            asked_labels: RefCell::default(),
        }
    }
}

fn columns() -> [Column<char>; 4] {
    let column = |key, title: &str, width, rank| Column {
        key,
        title: title.to_owned(),
        width,
        rank,
        sortable: key != 's',
        centered: false,
    };
    let share = |min| Width::Share { weight: 1.0, min };
    [
        column('n', "Name", share(160.0), 0),
        column('e', "Email", share(180.0), 2),
        column('p', "Phone", Width::Fixed(150.0), 1),
        column('s', "State", Width::Fixed(120.0), 3),
    ]
}

/// The record in row `row`.
fn record(state: &State, row: usize) -> usize {
    state.records.as_ref().map_or(row, |records| records[row])
}

fn cell(state: &State, row: usize, column: char) -> Cell {
    state.asked.borrow_mut().push(row);
    let row = record(state, row);
    let text = match column {
        'n' => match &state.name {
            Some(name) if row == 0 => name.clone(),
            _ => format!("Name {row}"),
        },
        'e' => format!("mail{row}@example.com"),
        'p' if row == 1 => String::new(),
        'p' => format!("0{row}"),
        _ => "since May".to_owned(),
    };
    let text = if column == 's' && state.icon_only {
        String::new()
    } else {
        text
    };
    Cell {
        text,
        icon: (column == 's').then(|| Icon {
            glyph: CHECK,
            name: "active".to_owned(),
        }),
        weak: state.weak,
    }
}

fn page(ui: &mut egui::Ui, state: &mut State) {
    for asked in [&state.asked, &state.asked_keys, &state.asked_labels] {
        asked.borrow_mut().clear();
    }
    if state.away {
        ui.label("Another page");
        return;
    }
    state.area = ui.available_rect_before_wrap();
    let mut columns = columns();
    columns[3].centered = state.icon_only;
    if let Some(title) = state.title {
        columns[2].title = title.to_owned();
    }
    let table = Table {
        id: state.id,
        columns: &columns,
        sort: state.sort,
        listing: state.listing,
        rows: state.records.as_ref().map_or(state.rows, Vec::len),
        empty: "No people yet",
        row_actions: state.row_actions,
    };
    let mut outcome = show(
        ui,
        &table,
        |row| {
            state.asked_keys.borrow_mut().push(row);
            record(state, row)
        },
        |row, column| cell(state, row, column),
        |row| {
            state.asked_labels.borrow_mut().push(row);
            let record = record(state, row);
            RowLabels {
                edit: format!("Edit {record}"),
                delete: format!("Delete {record}"),
            }
        },
    );
    state.gained_focus += usize::from(std::mem::take(&mut outcome.gained_focus));
    if outcome != Outcome::default() {
        state.outcomes.push(outcome);
    }
}

/// The page with a table `width` points wide.
fn table(width: f32, state: State) -> Harness<'static, State> {
    table_with_frames(width, state, 0.25)
}

/// [`table`] with `seconds` between two frames.
fn table_with_frames(width: f32, state: State, seconds: f32) -> Harness<'static, State> {
    rust_i18n::set_locale("en");
    // kittest draws the page with a margin of 8 points.
    let mut harness = Harness::builder()
        .with_size(vec2(width + 16.0, HEIGHT + 16.0))
        .with_step_dt(seconds)
        .with_max_steps(60)
        .with_context_setup(crate::style::apply)
        .build_ui_state(page, state);
    harness.run();
    assert_eq!(harness.state().area.size(), vec2(width, HEIGHT));
    harness
}

fn button(harness: &Harness<'static, State>, name: &str) -> Rect {
    harness.get_by_role_and_label(Role::Button, name).rect()
}

/// The focused button's accessible name and place.
fn focused(harness: &Harness<'static, State>) -> (String, Rect) {
    let node = harness
        .query_all_by_role(Role::Button)
        .find(|node| node.accesskit_node().is_focused())
        .expect("a focused button");
    (node.accesskit_node().label().unwrap_or_default(), node.rect())
}

/// The narrow table with `rows` rows.
fn long_table(rows: usize) -> Harness<'static, State> {
    table(
        NARROW,
        State {
            rows,
            ..State::default()
        },
    )
}

/// Scrolls the rows down by `points` (up if negative) with the mouse wheel.
fn scroll(harness: &mut Harness<'static, State>, points: f32) {
    harness.hover_at(harness.state().area.center());
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, -points),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30); // the scroll animates
}

/// Where rows show: the table below its header.
fn body(harness: &Harness<'static, State>) -> Rect {
    let area = harness.state().area;
    Rect::from_min_max(area.min + vec2(0.0, 44.0), area.max)
}

/// Where scroll bars are painted: their backgrounds.
fn scroll_bars(harness: &Harness<'static, State>) -> Vec<Rect> {
    filled_rects(harness, harness.ctx.global_style().visuals.extreme_bg_color)
}

/// The rectangles painted in the card's colour.
fn cards(harness: &Harness<'static, State>) -> Vec<(Rect, egui::CornerRadius)> {
    filled(harness, sidebar_fill(&harness.ctx.global_style().visuals))
}

/// A text or glyph painted in the last frame.
#[derive(Debug)]
struct Painted {
    /// As shown: cut with an ellipsis when it does not fit.
    shown: String,
    color: Color32,
    rect: Rect,
}

/// The painted texts that contain `needle`, whether cut or not.
fn painted(harness: &Harness<'static, State>, needle: &str) -> Vec<Painted> {
    let texts = shapes(harness).into_iter().filter_map(|shape| match shape {
        egui::Shape::Text(text) if text.galley.text().contains(needle) => {
            // `painter.text` puts the colour into the layout job, `painter.galley` passes it as the fallback.
            let color = text.galley.job.sections[0].format.color;
            Some(Painted {
                shown: text.galley.rows.iter().map(|row| row.text()).collect(),
                color: if color == Color32::PLACEHOLDER {
                    text.fallback_color
                } else {
                    color
                },
                rect: text.galley.rect.translate(text.pos.to_vec2()),
            })
        }
        _ => None,
    });
    texts.collect()
}

/// The only painted text that contains `needle`.
fn the_painted(harness: &Harness<'static, State>, needle: &str) -> Painted {
    let mut found = painted(harness, needle);
    assert_eq!(found.len(), 1, "texts with {needle}: {found:?}");
    found.remove(0)
}

// 3 rows need no scroll bar. Wide: 872 less 8 at each side and 88 for the icons is 768; 270 for phone and state leave
// 249 to the name and the email each. Narrow: 368; the state and the email are dropped, the name gets 218.
#[rstest]
#[case::wide(WIDE, &[("Email", 257.0, 506.0), ("Phone", 506.0, 656.0)])]
#[case::narrow(NARROW, &[("Phone", 226.0, 376.0)])]
fn the_header_has_a_button_over_the_whole_cell_of_each_sortable_column_shown(
    #[case] width: f32,
    #[case] titles: &[(&str, f32, f32)],
) {
    let harness = table(width, State::default());

    let area = harness.state().area;
    for (title, left, right) in titles {
        let expected = Rect::from_min_max(
            area.min + vec2(*left, 0.0),
            area.min + vec2(*right, crate::style::MIN_TOUCH),
        );
        assert_eq!(button(&harness, title), expected, "{title}");
    }
    assert_eq!(has(&harness, "Email"), width == WIDE);
}

#[rstest]
#[case::wide(WIDE)]
#[case::narrow(NARROW)]
fn a_click_on_a_title_reports_the_order_it_asks_for_once(#[case] width: f32) {
    let mut harness = table(width, State::default());

    click_button(&mut harness, "Phone");

    let sort = Sort {
        column: 'p',
        direction: Ascending,
    };
    assert_eq!(
        harness.state().outcomes,
        [Outcome {
            sort: Some(sort),
            ..Outcome::default()
        }]
    );
}

#[rstest]
#[case::en_ascending("en", Ascending, "Name, sorted ascending")]
#[case::en_descending("en", Descending, "Name, sorted descending")]
#[case::de_ascending("de", Ascending, "Name, aufsteigend sortiert")]
#[case::de_descending("de", Descending, "Name, absteigend sortiert")]
fn the_title_the_rows_are_sorted_by_says_so_in_its_accessible_name(
    #[case] locale: &str,
    #[case] direction: Direction,
    #[case] name: &str,
) {
    let mut harness = table(
        WIDE,
        State {
            sort: Sort { column: 'n', direction },
            ..State::default()
        },
    );
    rust_i18n::set_locale(locale);
    harness.run();

    let area = harness.state().area;
    assert_eq!(
        button(&harness, name),
        Rect::from_min_size(area.min + vec2(8.0, 0.0), vec2(249.0, crate::style::MIN_TOUCH))
    );
}

#[test]
fn the_title_of_a_column_that_is_not_sortable_is_plain_text() {
    let harness = table(WIDE, State::default());

    let area = harness.state().area;
    let title = harness.get_by_role_and_label(Role::Label, "State").rect();
    assert_eq!(title.left(), area.left() + 656.0);
    assert!(
        harness.query_by_role_and_label(Role::Button, "State").is_none(),
        "a button"
    );
}

// Row 1 has no phone number.
#[rstest]
#[case::wide(WIDE, &["Name 0, mail0@example.com, 00, active, since May", "Name 1, mail1@example.com, active, since May"])]
#[case::narrow(NARROW, &["Name 0, 00", "Name 1"])]
fn a_row_is_a_button_below_the_header_up_to_its_icons_named_by_the_cells_shown(
    #[case] width: f32,
    #[case] names: &[&str],
) {
    let harness = table(width, State::default());

    let area = harness.state().area;
    let first = Rect::from_min_size(
        area.min + vec2(0.0, crate::style::MIN_TOUCH),
        vec2(width - 88.0, crate::style::ROW_HEIGHT),
    );
    assert_eq!(button(&harness, names[0]), first);
    assert_eq!(
        button(&harness, names[1]),
        first.translate(vec2(0.0, crate::style::ROW_HEIGHT))
    );
}

fn opened(row: usize) -> Outcome<char> {
    Outcome {
        action: Some((row, RowAction::Open)),
        ..Outcome::default()
    }
}

#[rstest]
#[case::wide(WIDE, "Name 2, mail2@example.com, 02, active, since May")]
#[case::narrow(NARROW, "Name 2, 02")]
fn a_click_on_a_row_reports_that_it_opens_once(#[case] width: f32, #[case] row: &str) {
    let mut harness = table(width, State::default());

    click_button(&mut harness, row);

    assert_eq!(harness.state().outcomes, [opened(2)]);
}

#[rstest]
#[case::enter(egui::Key::Enter)]
#[case::space(egui::Key::Space)]
fn a_key_on_the_focused_row_reports_that_it_opens_once(#[case] key: egui::Key) {
    let mut harness = table(NARROW, State::default());
    harness.get_by_role_and_label(Role::Button, "Name 2, 02").focus();
    harness.run();

    press(&mut harness, key);

    assert_eq!(harness.state().outcomes, [opened(2)]);
}

#[rstest]
#[case::wide_pencil(WIDE, "Edit 1", 66.0, RowAction::Edit)]
#[case::wide_trash(WIDE, "Delete 1", 22.0, RowAction::Delete)]
#[case::narrow_pencil(NARROW, "Edit 1", 66.0, RowAction::Edit)]
#[case::narrow_trash(NARROW, "Delete 1", 22.0, RowAction::Delete)]
fn a_click_on_an_icon_at_the_right_end_of_a_row_reports_its_action_once_and_never_open(
    #[case] width: f32,
    #[case] label: &str,
    #[case] from_right: f32,
    #[case] action: RowAction,
) {
    let mut harness = table(width, State::default());
    let icon = button(&harness, label);
    let center = harness.state().area.right_top() + vec2(-from_right, 44.0 + 1.5 * 48.0);
    assert_eq!(icon, Rect::from_center_size(center, vec2(44.0, 44.0)));

    click_button(&mut harness, label);

    assert_eq!(
        harness.state().outcomes,
        [Outcome {
            action: Some((1, action)),
            ..Outcome::default()
        }]
    );
}

#[test]
fn without_row_actions_a_row_has_no_icons_and_spans_the_card() {
    let harness = table(
        NARROW,
        State {
            row_actions: false,
            ..State::default()
        },
    );

    let row = button(&harness, "Name 0, 00");
    assert_eq!(row.x_range(), harness.state().area.x_range());
    assert!(!has(&harness, "Edit 0") && !has(&harness, "Delete 0"));
}

mod look;
mod records;
mod scroll;
