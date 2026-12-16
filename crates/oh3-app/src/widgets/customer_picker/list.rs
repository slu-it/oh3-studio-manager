//! The picker's list: which rows there are, how the highlight moves over them, and how they are drawn.

use std::borrow::Cow;
use std::ops::Range;

use egui::accesskit::Role;
use egui::containers::scroll_area::{ScrollBarVisibility, State as ScrollState};
use egui::style::ScrollStyle;
use egui::{Align, Layout, RichText, StrokeKind, pos2, vec2};
use egui::{
    Color32, EventFilter, Id, IdSalt, Rangef, Rect, Sense, TextStyle, TextWrapMode, Ui, UiBuilder, WidgetInfo,
    WidgetText,
};
use oh3_core::{Customer, CustomerId};
use rust_i18n::t;

use crate::style::{HIGHLIGHT_CORNER, HIGHLIGHT_INSET, MIN_TOUCH};
use crate::widgets::list_row::{TEXT_INDENT, as_f32, chosen_fill, highlight};

/// The most rows in view; the others are scrolled to.
const MAX_ROWS: usize = 6;

/// A row that can be picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Row {
    /// "No customer".
    Nobody,
    Customer(CustomerId),
    /// The last row, below the scrolling ones, which adds a customer.
    Add,
}

/// The rows from top to bottom: nobody, where that is allowed, the customers found, and the one that adds a customer.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rows<'a> {
    pub(super) nobody: bool,
    pub(super) customers: &'a [Customer],
    /// The places in `customers` of those found, in order.
    pub(super) found: &'a [usize],
}

impl<'a> Rows<'a> {
    /// How many rows scroll: all but the one that adds a customer.
    pub(super) fn scrolling(&self) -> usize {
        usize::from(self.nobody) + self.found.len()
    }

    /// How many rows there are.
    pub(super) fn len(&self) -> usize {
        self.scrolling() + 1
    }

    /// The customer in the row `index`; `None` for the other rows and past the end.
    pub(super) fn customer(&self, index: usize) -> Option<&'a Customer> {
        let found = self.found.get(index.checked_sub(usize::from(self.nobody))?)?;
        self.customers.get(*found)
    }

    /// The row `index`.
    pub(super) fn at(&self, index: usize) -> Option<Row> {
        if self.nobody && index == 0 {
            return Some(Row::Nobody);
        }
        if index == self.scrolling() {
            return Some(Row::Add);
        }
        self.customer(index).map(|customer| Row::Customer(customer.id))
    }

    /// Where `row` is; `None` if it is not among the rows (any more).
    pub(super) fn place(&self, row: Row) -> Option<usize> {
        (0..self.len()).find(|index| self.at(*index) == Some(row))
    }

    /// The row for what was typed: the first customer found, else the one that adds them.
    pub(super) fn first_found(&self) -> Option<Row> {
        self.at(usize::from(self.nobody))
    }
}

/// Where the highlight of `rows` rows goes from the row `from` after `down` presses of the arrow down and `up` of the
/// arrow up. It stops at both ends; without a highlight, the first press down takes the first row and up does nothing.
pub(super) fn moved(from: Option<usize>, (down, up): (usize, usize), rows: usize) -> Option<usize> {
    let last = rows.checked_sub(1)?;
    let after_down = from.map_or_else(|| down.checked_sub(1), |from| Some(from + down))?;
    Some(after_down.min(last).saturating_sub(up))
}

/// The list as it is drawn in one frame.
#[derive(Debug)]
pub(super) struct List<'a> {
    pub(super) id: Id,
    pub(super) rows: Rows<'a>,
    /// How many lines there are while nothing is searched for. The list is as tall as these whatever is found, so that
    /// the search field does not move while the user types (the popup may stand on the button's upper edge).
    pub(super) most: usize,
    /// Whether to start at the top: the list was opened or searches for another text.
    pub(super) anew: bool,
    /// The row Enter picks.
    pub(super) highlighted: Option<usize>,
    /// Whether to scroll the highlighted row into view.
    pub(super) reveal: bool,
    /// What the list says when it has no customer.
    pub(super) nobody_found: Cow<'static, str>,
}

impl List<'_> {
    /// Draws the list as wide as `ui`; returns the row clicked.
    pub(super) fn show(&self, ui: &mut Ui) -> Option<Row> {
        // A solid scroll bar takes its own room right of the rows, as in the table.
        ui.spacing_mut().scroll = ScrollStyle::solid();
        let lines = self.rows.scrolling() + usize::from(self.rows.found.is_empty());
        let height = MIN_TOUCH * as_f32(self.most.min(MAX_ROWS));
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let list = ui.interact(area, self.id, Sense::focusable_noninteractive());
        list.widget_info(|| WidgetInfo::labeled(Role::ListBox, ui.is_enabled(), t!("nav.customers")));
        // The arrow keys move the highlight, not the focus.
        let arrows = EventFilter {
            vertical_arrows: true,
            ..EventFilter::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(self.id, arrows));
        let (bar, room) = if lines > MAX_ROWS {
            (
                ScrollBarVisibility::AlwaysVisible,
                ui.spacing().scroll.allocated_width(),
            )
        } else {
            (ScrollBarVisibility::AlwaysHidden, 0.0)
        };
        let clicked = ui.scope_builder(UiBuilder::new().scope_id(self.id.with("rows")).max_rect(area), |ui| {
            if self.anew {
                // A new state, not only a new offset: rows set in motion by a flick would go on.
                ScrollState::default().store(ui.ctx(), ui.make_persistent_id(IdSalt::new("rows")));
            }
            egui::ScrollArea::vertical()
                .id_salt("rows")
                .auto_shrink([false, false])
                .max_height(height)
                .min_scrolled_height(height)
                .scroll_bar_visibility(bar)
                .animated(false)
                .show_viewport(ui, |ui, viewport| {
                    let size = vec2(area.width() - room, MIN_TOUCH * as_f32(lines));
                    let (card, _) = ui.allocate_exact_size(size, Sense::hover());
                    if let Some(index) = self
                        .highlighted
                        .filter(|index| self.reveal && *index < self.rows.scrolling())
                    {
                        ui.scroll_to_rect(line_rect(card, index), None);
                    }
                    if self.rows.found.is_empty() {
                        let rect = line_rect(card, self.rows.scrolling()).shrink2(vec2(TEXT_INDENT, 0.0));
                        let left = UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::left_to_right(Align::Center));
                        ui.scope_builder(left, |ui| ui.label(RichText::new(&*self.nobody_found).weak()));
                    }
                    let mut clicked = None;
                    for index in visible(viewport.y_range(), self.rows.scrolling()) {
                        if self.row(ui, index, line_rect(card, index)) {
                            clicked = self.rows.at(index);
                        }
                    }
                    clicked
                })
                .inner
        });
        if list.has_focus() {
            let stroke = ui.visuals().selection.stroke;
            ui.painter()
                .rect_stroke(area, HIGHLIGHT_CORNER, stroke, StrokeKind::Inside);
        }
        clicked.inner
    }

    /// The row `index` over `rect`: the name and below it, small and weak, how to reach the customer. Returns
    /// whether it was clicked.
    fn row(&self, ui: &Ui, index: usize, rect: Rect) -> bool {
        let customer = self.rows.customer(index);
        let (name, contact) = customer.map_or_else(
            || (t!("customer.none").into_owned(), ""),
            |customer| (customer.details.name().to_owned(), contact(customer)),
        );
        let highlighted = self.highlighted == Some(index);
        // Not a stop of the Tab key: the list is one, and the arrow keys move in it.
        let id = self.id.with(customer.map(|customer| customer.id));
        let response = ui.interact(rect, id, Sense::CLICK);
        response.widget_info(|| {
            let name = if contact.is_empty() {
                name.clone()
            } else {
                format!("{name}, {contact}")
            };
            WidgetInfo::selected(Role::Button, ui.is_enabled(), highlighted, name)
        });
        if ui.is_rect_visible(rect) {
            let area = rect.shrink2(HIGHLIGHT_INSET);
            let (color, weak) = if highlighted {
                let color = chosen_fill(ui, area);
                (color, color)
            } else {
                highlight(ui, &response, area);
                let color = ui.style().interact(&response).text_color();
                (color, ui.visuals().weak_text_color())
            };
            paint_lines(ui, rect, (&name, color), (contact, weak));
        }
        response.clicked()
    }
}

/// The phone number of `customer`, else the email address, else nothing.
fn contact(customer: &Customer) -> &str {
    let details = &customer.details;
    if details.phone().is_empty() {
        details.email()
    } else {
        details.phone()
    }
}

/// The line `index` of `card`.
fn line_rect(card: Rect, index: usize) -> Rect {
    let top = card.top() + MIN_TOUCH * as_f32(index);
    Rect::from_min_size(pos2(card.left(), top), vec2(card.width(), MIN_TOUCH))
}

/// The rows, of `rows`, that are in view while the heights `shown` of the list are.
fn visible(shown: Rangef, rows: usize) -> Range<usize> {
    // Whole numbers from zero up (a negative one becomes zero), far below the limits of both types: the casts lose
    // nothing.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (first, end) = (
        (shown.min / MIN_TOUCH).floor() as usize,
        (shown.max / MIN_TOUCH).ceil() as usize,
    );
    first..end.min(rows)
}

/// `name` and, unless it is empty, the small `contact` below it, each with its colour, centred on the height of `rect`
/// and cut with "…" where they do not fit.
fn paint_lines(ui: &Ui, rect: Rect, name: (&str, Color32), contact: (&str, Color32)) {
    let width = rect.width() - 2.0 * TEXT_INDENT;
    let lines = [(name, TextStyle::Button), (contact, TextStyle::Small)].map(|((text, color), style)| {
        let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, style);
        (galley, color)
    });
    let shown = if contact.0.is_empty() { 1 } else { 2 };
    let height: f32 = lines[..shown].iter().map(|(galley, _)| galley.size().y).sum();
    let mut top = rect.center().y - height / 2.0;
    for (galley, color) in lines.into_iter().take(shown) {
        let next = top + galley.size().y;
        ui.painter().galley(pos2(rect.left() + TEXT_INDENT, top), galley, color);
        top = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::customer_rows::{BY_NAME, RowCache};
    use crate::test_support::{customer, customer_id};
    use rstest::rstest;

    fn customers() -> Vec<Customer> {
        let gone = Customer {
            archived: true,
            ..customer(4, "Anna Alt", "", "")
        };
        vec![
            customer(1, "Berta Klein", "berta@example.com", ""),
            customer(2, "Ärzte GmbH", "", "0170 222"),
            customer(3, "anna Weber", "", "0170 333"),
            gone,
        ]
    }

    const NOBODY: Row = Row::Nobody;

    fn who(n: u128) -> Row {
        Row::Customer(customer_id(n))
    }

    #[rstest]
    #[case::all_by_name("", true, &[NOBODY, who(3), who(2), who(1)])]
    #[case::all_without_nobody("", false, &[who(3), who(2), who(1)])]
    #[case::a_part_of_a_name("an", true, &[NOBODY, who(3)])]
    #[case::an_email("berta@", false, &[who(1)])]
    #[case::digits_of_a_phone("0170333", true, &[NOBODY, who(3)])]
    #[case::only_a_deleted_one("alt", true, &[NOBODY])]
    #[case::no_one("zzz", false, &[])]
    fn the_rows_are_nobody_where_allowed_the_customers_found_by_name_and_the_one_that_adds_one(
        #[case] query: &str,
        #[case] nobody: bool,
        #[case] expected: &[Row],
    ) {
        let customers = customers();
        let mut cache = RowCache::default();
        let rows = Rows {
            nobody,
            customers: &customers,
            found: cache.rows(1, &customers, query, BY_NAME),
        };

        let all: Vec<Row> = (0..rows.len()).filter_map(|index| rows.at(index)).collect();
        let expected = [expected, &[Row::Add]].concat();
        assert_eq!(all, expected);
        assert_eq!((rows.len(), rows.at(rows.len())), (expected.len(), None));
        assert_eq!(rows.scrolling(), expected.len() - 1);
        let first = expected.iter().find(|row| **row != NOBODY).copied();
        assert_eq!(rows.first_found(), first, "first found");
        for (index, row) in expected.iter().enumerate() {
            assert_eq!(rows.place(*row), Some(index), "{row:?}");
        }
        assert_eq!(rows.place(who(4)), None, "the deleted one");
        assert_eq!(rows.place(NOBODY).is_some(), nobody);
    }

    #[rstest]
    #[case::down(Some(1), (1, 0), Some(2))]
    #[case::up(Some(1), (0, 1), Some(0))]
    #[case::down_at_the_end(Some(3), (1, 0), Some(3))]
    #[case::up_at_the_top(Some(0), (0, 1), Some(0))]
    #[case::down_from_nowhere(None, (1, 0), Some(0))]
    #[case::twice_down_from_nowhere(None, (2, 0), Some(1))]
    #[case::up_from_nowhere(None, (0, 1), None)]
    #[case::far_down_and_one_up(Some(0), (9, 1), Some(2))]
    #[case::no_key(Some(2), (0, 0), Some(2))]
    #[case::no_key_from_nowhere(None, (0, 0), None)]
    fn the_highlight_moves_by_the_presses_and_stops_at_both_ends(
        #[case] from: Option<usize>,
        #[case] presses: (usize, usize),
        #[case] expected: Option<usize>,
    ) {
        assert_eq!(moved(from, presses, 4), expected);
    }

    #[test]
    fn without_rows_nothing_is_highlighted() {
        assert_eq!(moved(None, (1, 0), 0), None);
    }
}
