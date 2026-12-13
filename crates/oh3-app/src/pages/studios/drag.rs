//! Reordering the Studios page's rows by dragging a row's grip: the grip and where a drop lands.

use egui::accesskit::Role;
use egui::{CursorIcon, Id, Rect, Response, Sense, WidgetInfo};
use egui_phosphor::regular::DOTS_SIX_VERTICAL;
use oh3_core::{Studio, StudioId, moved};
use rust_i18n::t;

use super::row_rect;
use crate::style::BODY;

/// The drag grip of the studio `name` over `rect`: six dots in the colour and size of the pencil, an open hand cursor
/// over it and a closed one while dragging. It senses only drags, so a press starts the drag at once, and it is no Tab
/// stop (there is no keyboard reorder).
pub(super) fn grip(ui: &egui::Ui, id: Id, rect: Rect, name: &str) -> Response {
    let response = ui.interact(rect, id, Sense::DRAG);
    let label = t!("studio.move_label", name = name);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label));
    if response.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if ui.is_rect_visible(rect) {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            DOTS_SIX_VERTICAL,
            egui::FontId::proportional(BODY),
            ui.style().interact(&response).text_color(),
        );
    }
    response
}

/// The studio row whose grip is being dragged or was released this frame.
#[derive(Debug)]
pub(super) struct Drag {
    /// The row's index.
    pub(super) from: usize,
    /// The grip's response.
    pub(super) grip: Response,
}

/// Width of the insertion line.
const LINE_WIDTH: f32 = 2.0;

impl Drag {
    /// Whether the drag lost the press that started it: the window lost the focus (Alt/Cmd-Tab; its release goes
    /// elsewhere), or a new press came while dragging, so the release ending the drag never arrived (the button was
    /// released outside the window). Such a drag is cancelled, never dropped. egui keeps the drag in both cases.
    pub(super) fn interrupted(&self, ui: &egui::Ui) -> bool {
        ui.input(|i| {
            let focus_lost = i
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::WindowFocused(false)));
            focus_lost || (!self.grip.drag_started() && i.pointer.any_pressed())
        })
    }

    /// While the grip is dragged: a line in the accent colour across `card` at the gap the studio would be dropped at,
    /// unless dropping there would not change the order.
    pub(super) fn paint_line(&self, ui: &egui::Ui, card: Rect, len: usize) {
        if !self.grip.dragged() {
            return;
        }
        let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let gap = drop_gap(pointer.y, card, len);
        if new_index(self.from, gap).is_none() {
            return;
        }
        let y = row_rect(card, gap).top();
        ui.painter().hline(
            card.x_range(),
            y,
            egui::Stroke::new(LINE_WIDTH, ui.visuals().hyperlink_color),
        );
    }

    /// The new order of all studio ids if the grip was dropped this frame over `card` in a place that changes the
    /// order. A drag egui ended without a release (Escape) is no drop.
    pub(super) fn dropped(&self, ui: &egui::Ui, card: Rect, studios: &[Studio]) -> Option<Vec<StudioId>> {
        if !(self.grip.drag_stopped() && ui.input(|i| i.pointer.primary_released())) {
            return None;
        }
        let y = ui.input(|i| i.pointer.interact_pos())?.y;
        let to = new_index(self.from, drop_gap(y, card, studios.len()))?;
        let ids: Vec<StudioId> = studios.iter().map(|studio| studio.id).collect();
        Some(moved(&ids, self.from, to))
    }
}

/// The gap between rows nearest to the pointer at `y` over `card`, which holds `len` studio rows: gap `i` lies at the
/// top of studio row `i`, gap `len` below the last one. A pointer above the card is at gap 0; one over the add row or
/// below the card at gap `len` (a studio never lands after the add row).
pub(super) fn drop_gap(y: f32, card: Rect, len: usize) -> usize {
    (0..len).filter(|&index| row_rect(card, index).center().y < y).count()
}

/// The index a studio dragged from index `from` gets in the new order when dropped at `gap`; `None` when the drop
/// would not change the order (the gaps right above and below the studio itself).
pub(super) fn new_index(from: usize, gap: usize) -> Option<usize> {
    if gap < from {
        Some(gap)
    } else if gap > from + 1 {
        // The studio itself no longer counts above the gap.
        Some(gap - 1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::ROW_HEIGHT;
    use egui::{pos2, vec2};
    use rstest::rstest;

    /// A card at y = 100 with three studio rows and the add row.
    fn card() -> Rect {
        Rect::from_min_size(pos2(10.0, 100.0), vec2(400.0, 4.0 * ROW_HEIGHT))
    }

    #[rstest]
    #[case::above_the_card(50.0, 0)]
    #[case::upper_half_of_row_0(110.0, 0)]
    #[case::lower_half_of_row_0(140.0, 1)]
    #[case::upper_half_of_row_1(150.0, 1)]
    #[case::centre_of_row_1_counts_as_upper(172.0, 1)]
    #[case::lower_half_of_row_1(173.0, 2)]
    #[case::upper_half_of_row_2(200.0, 2)]
    #[case::lower_half_of_row_2(230.0, 3)]
    #[case::upper_half_of_the_add_row(250.0, 3)]
    #[case::lower_half_of_the_add_row(285.0, 3)]
    #[case::below_the_card(900.0, 3)]
    fn the_drop_gap_is_the_nearest_gap_between_studio_rows(#[case] y: f32, #[case] gap: usize) {
        assert_eq!(drop_gap(y, card(), 3), gap);
    }

    #[test]
    fn without_studios_the_only_gap_is_0() {
        assert_eq!(drop_gap(900.0, card(), 0), 0);
    }

    #[rstest]
    #[case::own_top(2, 2, None)]
    #[case::own_bottom(2, 3, None)]
    #[case::to_the_top(2, 0, Some(0))]
    #[case::one_up(2, 1, Some(1))]
    #[case::one_down(1, 3, Some(2))]
    #[case::to_the_end(0, 3, Some(2))]
    fn the_new_index_counts_without_the_moved_studio(
        #[case] from: usize,
        #[case] gap: usize,
        #[case] index: Option<usize>,
    ) {
        assert_eq!(new_index(from, gap), index);
    }
}
