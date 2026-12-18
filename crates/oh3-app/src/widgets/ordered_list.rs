//! An inset-grouped list (ADR 0009) of rows in the user's order with an add row last, shared by the Studios page and
//! the entry types tab. A row's pencil edits it, its trash deletes it, dragging its grip moves it; a row can also
//! open its item by a click on its name. The whole list, its header included, scrolls.

use egui::accesskit::Role;
use egui::{
    Color32, Id, Rect, Response, RichText, Sense, TextStyle, TextWrapMode, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};
use oh3_core::TypePattern;

mod drag;

use drag::Drag;

use super::list_row::{
    ICONS_WIDTH, IconRects, RowAction, TEXT_INDENT, add_row_with_slot, as_f32, edit_and_delete, hashed, highlight,
    row_rect, separator,
};
use crate::studio_colors;
use crate::style::{
    CARD_CORNER, HIGHLIGHT_CORNER, HIGHLIGHT_INSET, MIN_TOUCH, ROW_HEIGHT, keep_focus_in_view, leading_slot_at_least,
    sidebar_fill,
};
use crate::type_patterns;

/// Width of the drag grip at the row's right end.
const GRIP_WIDTH: f32 = MIN_TOUCH;
/// Diameter of the colour dot before a row's label.
const DOT: f32 = 12.0;
/// Size of the pattern swatch before a row's label.
const SWATCH: Vec2 = vec2(28.0, 18.0);
/// Corner radius of the pattern swatch.
const SWATCH_CORNER: f32 = 3.0;

/// Space between a row's label and its trailing icon.
const ICON_GAP: f32 = 6.0;

/// What stands in a row's leading slot.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Leading {
    /// A round dot of this colour.
    Dot(Color32),
    /// A small grey swatch with this pattern (flat for plain).
    Pattern(TypePattern),
}

/// One row of the list: what it shows and the accessible names of its buttons.
#[derive(Debug, Clone)]
pub(crate) struct Row<'a, Id> {
    /// Tells the row from the others; what the outcome names.
    pub(crate) id: Id,
    /// The text, truncated with "…" when it does not fit.
    pub(crate) label: &'a str,
    /// What stands before the label: a studio's colour dot, an entry type's pattern swatch, or nothing.
    pub(crate) leading: Leading,
    /// Text a screen reader hears after the label, though nothing shows it.
    pub(crate) accessible_suffix: Option<&'a str>,
    /// A Phosphor glyph painted after the label, in its colour, with no node of its own (a screen reader hears what the
    /// `accessible_suffix` says instead).
    pub(crate) trailing_icon: Option<&'a str>,
    /// Whether a click on the label opens the item (the row's name is a button); else it is plain text.
    pub(crate) opens: bool,
    /// Accessible names of the pencil, the trash and the grip.
    pub(crate) edit_label: String,
    pub(crate) delete_label: String,
    pub(crate) move_label: String,
}

/// What the user did with the list this frame.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Outcome<Id> {
    /// The row's button that was clicked.
    pub(crate) action: Option<(Id, RowAction)>,
    /// Whether the add row was clicked.
    pub(crate) add: bool,
    /// The new order of all row ids when the user dropped a row in a new place.
    pub(crate) reordered: Option<Vec<Id>>,
}

impl Leading {
    /// How wide the item is: what the list's leading slot has to hold.
    fn width(self) -> f32 {
        match self {
            Self::Dot(_) => DOT,
            Self::Pattern(_) => SWATCH.x,
        }
    }
}

impl<Id> Default for Outcome<Id> {
    fn default() -> Self {
        Self {
            action: None,
            add: false,
            reordered: None,
        }
    }
}

/// The parts of a row, from its rectangle.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Parts {
    /// The clickable name area: from the left edge up to the first icon button.
    pub(crate) name: Rect,
    pub(crate) edit: Rect,
    pub(crate) delete: Rect,
    /// The drag grip: the row's right end, `GRIP_WIDTH` wide and as tall as the row.
    pub(crate) grip: Rect,
}

impl Parts {
    pub(crate) fn of(row: Rect) -> Self {
        let grip_left = row.right() - GRIP_WIDTH;
        let IconRects { edit, delete } = IconRects::ending_at(grip_left, row);
        Self {
            name: Rect::from_min_max(row.min, pos2(grip_left - ICONS_WIDTH, row.bottom())),
            edit,
            delete,
            grip: Rect::from_min_max(pos2(grip_left, row.top()), row.max),
        }
    }
}

/// Draws the list in a scroll area filling `ui`: first what `header` draws, then `empty` (weak) when there are no rows,
/// then the card with the rows and the add row `add_label`.
pub(crate) fn show<Id: Copy + Eq + std::hash::Hash>(
    ui: &mut egui::Ui,
    rows: &[Row<'_, Id>],
    add_label: &str,
    empty: &str,
    header: impl FnOnce(&mut egui::Ui),
) -> Outcome<Id> {
    ui.scope(|ui| {
        // A solid scroll bar takes its own room right of the card; egui's default floating one lies over the grips.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                header(ui);
                if rows.is_empty() {
                    ui.label(RichText::new(empty).weak());
                    ui.add_space(ui.spacing().item_spacing.y);
                }
                let count = rows.len() + 1;
                let (card, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT * as_f32(count)), Sense::hover());
                if ui.is_rect_visible(card) {
                    ui.painter().rect_filled(card, CARD_CORNER, sidebar_fill(ui.visuals()));
                }
                // As wide as the widest leading item, so the labels and the add row's text start on one x.
                let slot = rows.iter().map(|row| row.leading.width()).fold(0.0, f32::max);
                let mut outcome = Outcome::default();
                let mut drag = None;
                for (index, item) in rows.iter().enumerate() {
                    let row = row_rect(card, index);
                    let (action, grip) = item_row(ui, item, row, slot);
                    if let Some(action) = action {
                        outcome.action = Some((item.id, action));
                    }
                    separator(ui, row);
                    if grip.dragged() || grip.drag_stopped() {
                        drag = Some(Drag { from: index, grip });
                    }
                }
                let id = ui.scope_id().with("add row");
                outcome.add = add_row_with_slot(ui, id, row_rect(card, rows.len()), add_label, false, slot).clicked();
                let Some(drag) = drag else {
                    return outcome;
                };
                if drag.interrupted(ui) {
                    ui.ctx().stop_dragging();
                    return outcome;
                }
                drag.paint_line(ui, card, rows.len());
                let ids: Vec<Id> = rows.iter().map(|row| row.id).collect();
                outcome.reordered = drag.dropped(ui, card, &ids);
                outcome
            })
            .inner
    })
    .inner
}

/// One row; returns what the user did with it and its grip's response.
fn item_row<Id: Copy + Eq + std::hash::Hash>(
    ui: &mut egui::Ui,
    item: &Row<'_, Id>,
    row: Rect,
    slot: f32,
) -> (Option<RowAction>, Response) {
    let parts = Parts::of(row);
    let id = ui.scope_id().with(("row", hashed(&item.id)));
    let grip_id = id.with("grip");
    // While its grip is dragged the row stays in place, dimmed: filled like a hovered row, its name weak.
    let dimmed = ui.ctx().is_being_dragged(grip_id);
    if dimmed {
        let fill = ui.visuals().widgets.hovered.weak_bg_fill;
        ui.painter()
            .rect_filled(row.shrink2(HIGHLIGHT_INSET), HIGHLIGHT_CORNER, fill);
    }
    let mut action = None;
    if name_area(ui, id, parts.name, item, slot, dimmed) {
        action = Some(RowAction::Open);
    }
    let icons = IconRects {
        edit: parts.edit,
        delete: parts.delete,
    };
    if let Some(clicked) = edit_and_delete(ui, id, icons, &item.edit_label, &item.delete_label) {
        action = Some(clicked);
    }
    let grip = drag::grip(ui, grip_id, parts.grip, &item.move_label);
    (action, grip)
}

/// The row's leading item (a colour dot or a pattern swatch, if any) and label over `rect`, the label truncated with
/// "…". When the row opens, the area is a button, highlighted when hovered or focused; else it is plain text. When
/// `dimmed`, the dot or swatch is at half opacity and the label in the weak text colour. Returns whether it was
/// activated.
fn name_area<Item>(ui: &egui::Ui, id: Id, rect: Rect, item: &Row<'_, Item>, slot: f32, dimmed: bool) -> bool {
    let (sense, role) = if item.opens {
        (Sense::click(), Role::Button)
    } else {
        (Sense::hover(), Role::Label)
    };
    let response = ui.interact(rect, id, sense);
    // A screen reader hears the suffix after the label: "Shooting, Punkte".
    response.widget_info(|| {
        let name = [Some(item.label), item.accessible_suffix]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");
        WidgetInfo::labeled(role, ui.is_enabled(), name)
    });
    if item.opens {
        keep_focus_in_view(&response);
    }
    if ui.is_rect_visible(rect) {
        // A plain-text label keeps the colour of a resting button label: egui's plain-text colour is dimmer, so these
        // names would look weaker than the studio names.
        let visuals = if item.opens {
            ui.style().interact(&response)
        } else {
            &ui.visuals().widgets.inactive
        };
        if item.opens {
            highlight(ui, &response, rect.shrink2(HIGHLIGHT_INSET));
        }
        // The leading slot is as wide as the list's widest item, so every label starts where the add row's text does.
        let (center, left) = leading_slot_at_least(ui, rect.left() + TEXT_INDENT, rect.center().y, slot);
        match item.leading {
            Leading::Dot(dot) => {
                let dot = if dimmed { dot.gamma_multiply(0.5) } else { dot };
                studio_colors::dot(ui.painter(), center, DOT, dot);
            }
            Leading::Pattern(pattern) => {
                let mut painter = ui.painter().clone();
                if dimmed {
                    painter.multiply_opacity(0.5);
                }
                let rect = Rect::from_center_size(center, SWATCH);
                type_patterns::swatch(&painter, rect, SWATCH_CORNER, pattern, ui.visuals().dark_mode);
            }
        }
        let color = if dimmed {
            ui.visuals().weak_text_color()
        } else {
            visuals.text_color()
        };
        // The icon is as wide as its glyph; the label is cut to leave it room after a gap.
        let icon = item.trailing_icon.map(|glyph| {
            let font = TextStyle::Button.resolve(ui.style());
            ui.painter().layout_no_wrap(glyph.to_owned(), font, color)
        });
        let reserved = icon.as_ref().map_or(0.0, |icon| icon.size().x + ICON_GAP);
        let width = (rect.right() - TEXT_INDENT - left - reserved).max(0.0);
        let galley =
            WidgetText::from(item.label).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
        let top = rect.center().y - galley.size().y / 2.0;
        let after = left + galley.size().x + ICON_GAP;
        ui.painter().galley(pos2(left, top), galley, color);
        if let Some(icon) = icon {
            let top = rect.center().y - icon.size().y / 2.0;
            ui.painter().galley(pos2(after, top), icon, color);
        }
    }
    response.clicked()
}

#[cfg(test)]
mod tests;
