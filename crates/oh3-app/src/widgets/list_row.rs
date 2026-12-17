//! What the rows of the lists and of the table share (ADR 0009): their place on the card, the separator under them, the
//! look of their highlight, the pencil and the trash at their right end, and the row that adds something.

use egui::accesskit::Role;
use egui::{Color32, FontId, Id, Rect, Response, Sense, Stroke, TextStyle, TextWrapMode, WidgetInfo, WidgetText};
use egui::{pos2, vec2};
use egui_phosphor::regular::{PENCIL_SIMPLE, TRASH};

use crate::style::{
    BODY, HIGHLIGHT_CORNER, HIGHLIGHT_INSET, ICON_HIGHLIGHT_GAP, MIN_TOUCH, ROW_HEIGHT, destructive,
    keep_focus_in_view, leading_slot_at_least, plus,
};

/// Space between the row's left edge and the text, and the separator's inset (as in iOS, it starts at the text).
pub(crate) const TEXT_INDENT: f32 = 16.0;
/// Width of an icon button's hit area; its height too.
const ICON_SIZE: f32 = MIN_TOUCH;
/// Width of the pencil and the trash side by side.
pub(crate) const ICONS_WIDTH: f32 = 2.0 * ICON_SIZE;

/// What the user did with a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowAction {
    Open,
    Edit,
    Delete,
}

/// `value`'s hash: egui wants ids to be `Debug`, which a row's key need not be.
pub(crate) fn hashed(value: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher as _;
    let mut hasher = std::hash::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// A row count or index as a coordinate factor; nobody has 65 535 rows.
pub(crate) fn as_f32(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// The `index`th row of `card`.
pub(crate) fn row_rect(card: Rect, index: usize) -> Rect {
    let top = card.top() + ROW_HEIGHT * as_f32(index);
    Rect::from_min_size(pos2(card.left(), top), vec2(card.width(), ROW_HEIGHT))
}

/// The line under `row`, starting at the text.
pub(crate) fn separator(ui: &egui::Ui, row: Rect) {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let y = row.bottom() - stroke.width / 2.0;
    ui.painter().hline(
        (row.left() + TEXT_INDENT)..=row.right(),
        y,
        Stroke::new(stroke.width, stroke.color),
    );
}

/// Fills `rect`, the hit area of a button less the gap its highlight keeps, while the button is hovered or focused.
pub(crate) fn highlight(ui: &egui::Ui, button: &Response, rect: Rect) {
    if button.hovered() || button.has_focus() {
        let fill = ui.style().interact(button).weak_bg_fill;
        ui.painter().rect_filled(rect, HIGHLIGHT_CORNER, fill);
    }
}

/// Where a row's pencil and trash lie.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IconRects {
    pub(crate) edit: Rect,
    pub(crate) delete: Rect,
}

impl IconRects {
    /// The pencil and, right of it, the trash of `row`, ending at `right`.
    pub(crate) fn ending_at(right: f32, row: Rect) -> Self {
        let button = |right: f32| {
            Rect::from_center_size(
                pos2(right - ICON_SIZE / 2.0, row.center().y),
                vec2(ICON_SIZE, ICON_SIZE),
            )
        };
        Self {
            edit: button(right - ICON_SIZE),
            delete: button(right),
        }
    }
}

/// The ids of the pencil and the trash of the row with the id `row`.
fn icon_ids(row: Id) -> [Id; 2] {
    [row.with("edit"), row.with("delete")]
}

/// Whether the row with the id `row`, its pencil or its trash gained the keyboard focus in this frame.
pub(crate) fn gained_focus(ui: &egui::Ui, row: Id) -> bool {
    let [edit, delete] = icon_ids(row);
    ui.memory(|memory| {
        let focused = memory.focused();
        focused.is_some_and(|id| [row, edit, delete].contains(&id) && !memory.had_focus_last_frame(id))
    })
}

/// The pencil and the trash of the row with the id `row`, with their accessible names; returns the one clicked.
pub(crate) fn edit_and_delete(
    ui: &egui::Ui,
    row: Id,
    rects: IconRects,
    edit_label: &str,
    delete_label: &str,
) -> Option<RowAction> {
    let [edit, delete] = icon_ids(row);
    let edit = icon_button(ui, edit, rects.edit, PENCIL_SIMPLE, None, edit_label);
    let red = destructive(ui.visuals());
    let delete = icon_button(ui, delete, rects.delete, TRASH, Some(red), delete_label);
    if delete {
        Some(RowAction::Delete)
    } else if edit {
        Some(RowAction::Edit)
    } else {
        None
    }
}

/// A square icon button over `rect` in `color` (the text colour when `None`) named `label`; returns whether it was
/// clicked.
fn icon_button(ui: &egui::Ui, id: Id, rect: Rect, icon: &str, color: Option<Color32>, label: &str) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(rect) {
        highlight(ui, &response, rect.shrink(ICON_HIGHLIGHT_GAP));
        let visuals = ui.style().interact(&response);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            FontId::proportional(BODY),
            color.unwrap_or_else(|| visuals.text_color()),
        );
    }
    response.clicked()
}

/// Fills `rect` as the row of an open list that Enter takes; returns the colour of the text on it.
pub(crate) fn chosen_fill(ui: &egui::Ui, rect: Rect) -> Color32 {
    let selection = ui.visuals().selection;
    ui.painter().rect_filled(rect, HIGHLIGHT_CORNER, selection.bg_fill);
    selection.stroke.color
}

/// `text` and, unless it is empty, the `small` one below it, each with its colour, centred on the height of `rect` and cut
/// with "…" where they do not fit.
pub(crate) fn two_lines(ui: &egui::Ui, rect: Rect, text: (&str, Color32), small: (&str, Color32)) {
    let width = rect.width() - 2.0 * TEXT_INDENT;
    let lines = [(text, TextStyle::Button), (small, TextStyle::Small)].map(|((text, color), style)| {
        let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, style);
        (galley, color)
    });
    let shown = if small.0.is_empty() { 1 } else { 2 };
    let height: f32 = lines[..shown].iter().map(|(galley, _)| galley.size().y).sum();
    let mut top = rect.center().y - height / 2.0;
    for (galley, color) in lines.into_iter().take(shown) {
        let next = top + galley.size().y;
        ui.painter().galley(pos2(rect.left() + TEXT_INDENT, top), galley, color);
        top = next;
    }
}

/// The last row of a list, over `row`, that adds something: a button with a plus and `text` in the accent colour, or
/// filled when it is the one Enter takes (`chosen`).
pub(crate) fn add_row(ui: &egui::Ui, id: Id, row: Rect, text: &str, chosen: bool) -> Response {
    add_row_with_slot(ui, id, row, text, chosen, 0.0)
}

/// [`add_row`] whose leading slot (the plus's) is at least `slot` wide, to line up with the rows above it.
pub(crate) fn add_row_with_slot(ui: &egui::Ui, id: Id, row: Rect, text: &str, chosen: bool, slot: f32) -> Response {
    let response = ui.interact(row, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(row) {
        let area = row.shrink2(HIGHLIGHT_INSET);
        let color = if chosen {
            chosen_fill(ui, area)
        } else {
            highlight(ui, &response, area);
            ui.visuals().hyperlink_color
        };
        let (center, left) = leading_slot_at_least(ui, row.left() + TEXT_INDENT, row.center().y, slot);
        plus(ui, center, color);
        let width = (row.right() - TEXT_INDENT - left).max(0.0);
        let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
        let top = row.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(left, top), galley, color);
    }
    response
}
