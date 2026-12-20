//! The app's own sizes (ADR 0009): what only the app's shell, its sidebar, to-do panel and booking page use. The sizes
//! shared with other crates are in `oh3_ui::style`.

use oh3_ui::style::MIN_TOUCH;

/// Space between the Overview's to-do panel's edges and its content, left and right.
const TODO_MARGIN_X: i8 = 12;
/// Space between the to-do panel's edges and its content: 12 pt left and right, 8 pt top and bottom.
pub(crate) const TODO_MARGIN: egui::Margin = egui::Margin::symmetric(TODO_MARGIN_X, 8);
/// Width of the line egui draws between a side panel and the page, inside the panel's width: egui's noninteractive
/// stroke, which the themes keep.
const PANEL_SEPARATOR: f32 = 1.0;
/// Width of the collapsed to-do panel: its expand button, the margins beside it and the line beside the page.
pub(crate) const TODO_STRIP_WIDTH: f32 = MIN_TOUCH + 2.0 * TODO_MARGIN_X as f32 + PANEL_SEPARATOR;
/// Gap between two cards of the to-do panel.
pub(crate) const TODO_CARD_GAP: f32 = 8.0;
/// Gap between the open to-do panel's two halves.
pub(crate) const TODO_SECTION_GAP: f32 = 12.0;
/// Space between a card's edges and its text, on every side.
pub(crate) const CARD_PADDING: f32 = 10.0;
/// Height of a submenu row.
pub(crate) const SUB_ROW_HEIGHT: f32 = 44.0;
/// Margin around a page in the content area: 24 pt left and right, 20 pt top and bottom.
pub(crate) const CONTENT_MARGIN: egui::Margin = egui::Margin::symmetric(24, 20);
/// Lowest the day grid on a booking's page gets, however much is above it: the page scrolls instead.
pub(crate) const MIN_DAY_VIEW: f32 = 300.0;
