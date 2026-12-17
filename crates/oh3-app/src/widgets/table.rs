//! A sortable table (docs/ui-conventions.md, "Tables"): a header that stays in place over a card of rows that scrolls.
//! Only the rows in view are drawn, and columns are dropped when the width is short. The table neither sorts nor
//! filters: it reports what the user asked for.

use std::borrow::Cow;
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;

use egui::accesskit::Role;
use egui::scroll_area::{ScrollBarVisibility, State as ScrollState};
use egui::style::ScrollStyle;
use egui::{
    Color32, Id, IdSalt, Rangef, Rect, Response, RichText, Sense, TextStyle, TextWrapMode, UiBuilder, WidgetInfo,
    WidgetText, pos2, vec2,
};
use egui_phosphor::regular::{CARET_DOWN, CARET_UP};
use rust_i18n::t;

use super::list_row::{RowAction, TEXT_INDENT, as_f32, gained_focus, hashed, highlight, row_rect, separator};
use crate::style::{
    CARD_CORNER, HIGHLIGHT_INSET, MIN_TOUCH, ROW_HEIGHT, TABLE_CARET_GAP, TABLE_CELL_PADDING, sidebar_fill,
};
use layout::layout;

mod layout;
mod row;

/// Rows drawn above and below the visible ones, so that Tab can move the focus out of view; the row then scrolls in.
const OVERSCAN: usize = 2;

/// A column of the table.
#[derive(Debug, Clone)]
pub(crate) struct Column<C> {
    /// Tells the column from the others; what `Sort` and the cells name.
    pub(crate) key: C,
    /// The text of its header cell.
    pub(crate) title: String,
    pub(crate) width: Width,
    /// When the columns do not fit, the one with the highest rank is dropped first; rank 0 is never dropped.
    pub(crate) rank: u8,
    /// Whether a click on the title asks to sort by the column.
    pub(crate) sortable: bool,
    /// Whether the title (with its caret) stands in the middle of the column, over a cell that is an icon alone.
    pub(crate) centered: bool,
}

/// How wide a column is, in points, the padding of its cells included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Width {
    Fixed(f32),
    /// A share of the room the fixed columns leave, by `weight` (more than 0) among the shares, never below `min`.
    Share {
        weight: f32,
        min: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Direction {
    Ascending,
    Descending,
}

/// The order of the rows: by which column, and which way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Sort<C> {
    pub(crate) column: C,
    pub(crate) direction: Direction,
}

/// A table: what it shows but for the cells, which [`show`] asks for.
#[derive(Debug)]
pub(crate) struct Table<'a, C> {
    /// Tells the table from the others of the app; its scroll position is kept by it.
    pub(crate) id: &'a str,
    pub(crate) columns: &'a [Column<C>],
    /// The order the rows are in.
    pub(crate) sort: Sort<C>,
    /// Stands for what is listed: `list_row::hashed` of the search text, the filters, the period, whatever picks the
    /// records. When it changes, the table starts at the top.
    pub(crate) listing: u64,
    /// How many rows there are.
    pub(crate) rows: usize,
    /// Shown instead of the rows when there are none.
    pub(crate) empty: &'a str,
    /// Whether each row has a pencil and a trash at its right end.
    pub(crate) row_actions: bool,
}

/// What a cell shows: an icon, a text, or both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Cell {
    pub(crate) text: String,
    /// The icon before the text.
    pub(crate) icon: Option<Icon>,
    /// Whether the cell is in the weak text colour.
    pub(crate) weak: bool,
}

/// An icon of the icon font and what a screen reader says for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Icon {
    pub(crate) glyph: &'static str,
    pub(crate) name: String,
}

/// The accessible names of a row's pencil and trash.
#[derive(Debug, Clone)]
pub(crate) struct RowLabels {
    pub(crate) edit: String,
    pub(crate) delete: String,
}

/// What the user did with the table this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Outcome<C> {
    /// The order a click on a title asked for; the caller sorts.
    pub(crate) sort: Option<Sort<C>>,
    /// The index of the row clicked, and what with.
    pub(crate) action: Option<(usize, RowAction)>,
    /// Whether a title, a row or one of its icons gained the keyboard focus. The table scrolls the row into its own view; a
    /// page that scrolls as a whole has to bring the table into its own.
    pub(crate) gained_focus: bool,
}

impl<C> Default for Outcome<C> {
    fn default() -> Self {
        Self {
            sort: None,
            action: None,
            gained_focus: false,
        }
    }
}

/// Draws the table over the room left in `ui`. `key` tells a row's record from all others, as its id does: a press or
/// the focus stays with the record when the rows change, and the index in the outcome is the one it has now. `key`,
/// `cell` and `labels` are asked only for the rows drawn.
pub(crate) fn show<C: Copy + Eq + Hash + Debug, K: Hash>(
    ui: &mut egui::Ui,
    table: &Table<'_, C>,
    key: impl Fn(usize) -> K,
    cell: impl Fn(usize, C) -> Cell,
    labels: impl Fn(usize) -> RowLabels,
) -> Outcome<C> {
    let area = ui.available_rect_before_wrap();
    let id = Id::unique(("table", table.id));
    ui.scope_builder(UiBuilder::new().scope_id(id).max_rect(area), |ui| {
        // A solid scroll bar takes its own room right of the card; egui's default floating one lies over the icons.
        ui.spacing_mut().scroll = ScrollStyle::solid();
        let body = Rect::from_min_max(pos2(area.left(), area.top() + MIN_TOUCH), area.max);
        let bar = if overflows(table.rows, body.height()) {
            ui.spacing().scroll.allocated_width()
        } else {
            0.0
        };
        let width = area.width() - bar;
        let shown = layout(width, table.columns, table.row_actions);
        let header = Rect::from_min_size(area.min, vec2(width, MIN_TOUCH));
        // The titles first: Tab goes from them to the rows.
        let (sort, title_focused) = header_row(ui, table, &shown, header);
        let (action, row_focused) = ui
            .scope_builder(UiBuilder::new().max_rect(body), |ui| {
                rows(ui, table, &shown, width, key, cell, labels)
            })
            .inner;
        Outcome {
            sort,
            action,
            gained_focus: title_focused || row_focused,
        }
    })
    .inner
}

/// Whether `count` rows need a scroll bar in a body `height` points tall; rounded up, as egui does.
fn overflows(count: usize, height: f32) -> bool {
    rows_height(count) > height.ceil()
}

/// The height of `count` rows.
fn rows_height(count: usize) -> f32 {
    ROW_HEIGHT * as_f32(count)
}

/// The rows of `table`, `width` points wide, in a scroll area filling `ui`; returns the row clicked, and what with,
/// and whether one of them gained the focus.
fn rows<C: Copy + Eq + Hash + Debug, K: Hash>(
    ui: &mut egui::Ui,
    table: &Table<'_, C>,
    shown: &[(C, Rangef)],
    width: f32,
    key: impl Fn(usize) -> K,
    cell: impl Fn(usize, C) -> Cell,
    labels: impl Fn(usize) -> RowLabels,
) -> (Option<(usize, RowAction)>, bool) {
    let mut area = egui::ScrollArea::vertical().id_salt("rows");
    if let Some(offset) = follow_change(ui, table, ui.make_persistent_id(IdSalt::new("rows"))) {
        area = area.vertical_scroll_offset(offset);
    }
    // Not left to the area: it would show the bar by its state of the last frame, which a new order resets.
    let bar = if overflows(table.rows, ui.available_height()) {
        ScrollBarVisibility::AlwaysVisible
    } else {
        ScrollBarVisibility::AlwaysHidden
    };
    area.auto_shrink([false, false])
        .scroll_bar_visibility(bar)
        // A row that gets the focus is in view at once: with Tab held down, an animated scroll lags behind the focus.
        .animated(false)
        .show_viewport(ui, |ui, viewport| {
            if table.rows == 0 {
                let inset = vec2(TEXT_INDENT, ui.spacing().item_spacing.y);
                let rect = ui.max_rect().shrink2(inset);
                ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                    ui.label(RichText::new(table.empty).weak());
                });
                return (None, false);
            }
            let (card, _) = ui.allocate_exact_size(vec2(width, rows_height(table.rows)), Sense::hover());
            let drawn = drawn_rows(viewport.y_range(), table.rows);
            // Only the part of the card behind the rows drawn; its corners show only where the card ends, as the rows
            // above and below the visible ones are taller than a corner.
            let part = Rect::from_min_size(row_rect(card, drawn.start).min, vec2(width, rows_height(drawn.len())));
            ui.painter().rect_filled(part, CARD_CORNER, sidebar_fill(ui.visuals()));
            let (mut action, mut focused) = (None, false);
            for index in drawn {
                let row = row_rect(card, index);
                let id = ui.scope_id().with(("row", hashed(&key(index))));
                let cells: Vec<Cell> = shown.iter().map(|(column, _)| cell(index, *column)).collect();
                let labels = table.row_actions.then(|| labels(index));
                if let Some(done) = row::show(ui, id, row, shown, &cells, labels.as_ref()) {
                    action = Some((index, done));
                }
                focused |= gained_focus(ui, id);
                if index + 1 < table.rows {
                    separator(ui, row);
                }
            }
            (action, focused)
        })
        .inner
}

/// What of a table its scroll position depends on.
#[derive(Debug, Clone, Copy)]
struct Seen {
    /// Stands for what is listed and in which order.
    content: Id,
    rows: usize,
}

/// Moves the scroll area `scroll_id` after a change of `table` since it was last shown, on whichever page. With
/// another order or listing it starts anew at the top; a new state, not only a new offset, as rows set in motion by a
/// flick would go on. With only fewer rows (a record was deleted), returns the offset to draw at, the old one or the end:
/// egui itself would first draw a frame past it.
fn follow_change<C: Copy + Hash + Debug>(ui: &egui::Ui, table: &Table<'_, C>, scroll_id: Id) -> Option<f32> {
    let id = ui.scope_id();
    let seen = Seen {
        content: id.with((table.sort, table.listing)),
        rows: table.rows,
    };
    let last: Option<Seen> = ui.data(|data| data.get_temp(id));
    ui.data_mut(|data| data.insert_temp(id, seen));
    let last = last?;
    if last.content != seen.content {
        ScrollState::default().store(ui.ctx(), scroll_id);
        return None;
    }
    if last.rows <= seen.rows {
        return None;
    }
    let end = (rows_height(table.rows) - ui.available_height()).max(0.0);
    let offset = ScrollState::load(ui.ctx(), scroll_id)?.clamped_offset().y;
    Some(offset.min(end))
}

/// The rows to draw of `rows` while the heights `visible` of the card are in view: the visible ones and `OVERSCAN` above
/// and below.
fn drawn_rows(visible: Rangef, rows: usize) -> Range<usize> {
    // Whole numbers from zero up (a negative one becomes zero), far below the limits of both types: the casts lose
    // nothing.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (first, end) = (
        (visible.min / ROW_HEIGHT).floor() as usize,
        (visible.max / ROW_HEIGHT).ceil() as usize,
    );
    first.saturating_sub(OVERSCAN)..(end + OVERSCAN).min(rows)
}

/// The titles of the columns `shown`, over `row`; returns the order a click on one asks for, and whether one of them gained
/// the focus.
fn header_row<C: Copy + Eq + Hash + Debug>(
    ui: &egui::Ui,
    table: &Table<'_, C>,
    shown: &[(C, Rangef)],
    row: Rect,
) -> (Option<Sort<C>>, bool) {
    let (mut sort, mut focused) = (None, false);
    for column in table.columns {
        let Some(rect) = cell_rect(shown, column.key, row) else {
            continue;
        };
        let direction = (table.sort.column == column.key).then_some(table.sort.direction);
        let title = title(ui, column, direction, rect);
        if title.clicked() {
            sort = Some(next_sort(table.sort, column.key));
        }
        focused |= title.gained_focus();
    }
    (sort, focused)
}

/// The cell of the column `key` in `row`, if the column is among those `shown`.
fn cell_rect<C: Copy + Eq>(shown: &[(C, Rangef)], key: C, row: Rect) -> Option<Rect> {
    let (_, x) = shown.iter().find(|(shown, _)| *shown == key)?;
    Some(Rect::from_x_y_ranges(
        row.left() + x.min..=row.left() + x.max,
        row.y_range(),
    ))
}

/// The header cell of `column` over `rect`: a button if the column is sortable, else plain text. `direction` is set if
/// the rows are sorted by the column.
fn title<C: Hash + Debug>(ui: &egui::Ui, column: &Column<C>, direction: Option<Direction>, rect: Rect) -> Response {
    let id = ui.scope_id().with(("title", &column.key));
    let (sense, role) = if column.sortable {
        (Sense::click(), Role::Button)
    } else {
        (Sense::hover(), Role::Label)
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| {
        let name = match direction {
            Some(Direction::Ascending) => t!("table.sorted_ascending", title = column.title),
            Some(Direction::Descending) => t!("table.sorted_descending", title = column.title),
            None => Cow::from(&column.title),
        };
        WidgetInfo::labeled(role, ui.is_enabled(), name)
    });
    if column.sortable {
        highlight(ui, &response, rect.shrink2(vec2(0.0, HIGHLIGHT_INSET.y)));
    }
    let color = ui.visuals().text_color();
    let mut rect = rect.shrink2(vec2(TABLE_CELL_PADDING, 0.0));
    let caret = direction.map(|direction| {
        let caret = match direction {
            Direction::Ascending => CARET_UP,
            Direction::Descending => CARET_DOWN,
        };
        WidgetText::from(caret).into_galley(ui, None, f32::INFINITY, TextStyle::Small)
    });
    let caret_width = caret.as_ref().map_or(0.0, |caret| TABLE_CARET_GAP + caret.size().x);
    if column.centered {
        // The title and its caret as a group in the middle of the cell, as far as they fit.
        let natural = WidgetText::from(&column.title).into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Button,
        );
        let spare = rect.width() - natural.size().x - caret_width;
        rect.min.x += (spare / 2.0).max(0.0);
    }
    rect.max.x -= caret_width;
    let end = text_line(ui, id.with("text"), &column.title, color, rect);
    if let Some(caret) = caret {
        let top = rect.center().y - caret.size().y / 2.0;
        ui.painter().galley(pos2(end + TABLE_CARET_GAP, top), caret, color);
    }
    response
}

/// `text` on one line in `color`, starting at the left edge of `rect` and centred on its height. When it does not fit, it
/// is cut with "…" and shows whole on hover (`id` is for that). Returns where it ends.
fn text_line(ui: &egui::Ui, id: Id, text: &str, color: Color32, rect: Rect) -> f32 {
    let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), rect.width(), TextStyle::Button);
    if galley.elided {
        ui.interact(rect, id, Sense::hover()).on_hover_text(text);
    }
    let top = rect.center().y - galley.size().y / 2.0;
    let end = rect.left() + galley.size().x;
    ui.painter().galley(pos2(rect.left(), top), galley, color);
    end
}

/// What a click on the title of `clicked` asks for while the rows are in the order `sort`: the column ascending, or the
/// other direction if it is the current one.
fn next_sort<C: Copy + PartialEq>(sort: Sort<C>, clicked: C) -> Sort<C> {
    let direction = if sort.column == clicked && sort.direction == Direction::Ascending {
        Direction::Descending
    } else {
        Direction::Ascending
    };
    Sort {
        column: clicked,
        direction,
    }
}

#[cfg(test)]
mod tests;
