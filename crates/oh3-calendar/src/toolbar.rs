//! The calendar's toolbar: Today, back and forward and the mode at the left, the range label in the middle, the zoom
//! and New entry at the right.

use egui::accesskit::Role;
use egui::{Button, Rect, RichText, WidgetInfo, WidgetText, pos2, vec2};
use egui_phosphor::regular::{CARET_LEFT, CARET_RIGHT, MAGNIFYING_GLASS_MINUS, MAGNIFYING_GLASS_PLUS, PLUS};
use jiff::civil::Date;
use oh3_core::{CalendarMode, CalendarView};
use rust_i18n::t;

use oh3_ui::format;
use oh3_ui::style::{MIN_TOUCH, keep_focus_in_view};
use oh3_ui::widgets::{month_picker, segmented};

/// What a click in the toolbar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ToolbarAction {
    Today,
    Previous,
    Next,
    Mode(CalendarMode),
    ZoomOut,
    ZoomIn,
    NewEntry,
    /// A day picked in the month picker the range label opens.
    GoTo(Date),
}

/// Space between the toolbar's controls and the text buttons' side padding: tighter than the page's, for the same
/// reason. Back and forward sit closer still, as a pair.
const SPACING: f32 = 6.0;
const BUTTON_PADDING: f32 = 8.0;
/// Space kept free left and right of a label in the mode control's segments.
const MODE_PADDING: f32 = 6.0;
pub(super) const ARROW_GAP: f32 = 2.0;
/// Width of the two zoom buttons.
const ZOOM_WIDTH: f32 = 2.0 * MIN_TOUCH + SPACING;
/// Room for the range label's text between the two button groups: the smallest round width that holds every label in
/// both languages (a test checks it against every label of two years). The label's button is 16 pt wider and may reach
/// into the spacing. Narrower, the label gets a row of its own.
pub(super) const LABEL_ROOM: f32 = 260.0;

/// The width of `text` in the label's font (a button's text style, strong).
pub(super) fn label_width(ui: &egui::Ui, text: &str) -> f32 {
    WidgetText::from(RichText::new(text).strong())
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        )
        .size()
        .x
}

/// Draws the toolbar for `view` on `today`; New entry is enabled when `can_add`. With `rest` the range label's day is a
/// rest day that nothing below says so: the label says it after the date, or as its hover text where that does not fit.
/// The rows and buttons are the same either way. Returns what was clicked.
///
/// The left group (Today, back, forward, the mode) sits at the left edge, the right group (zoom, New entry) at the
/// right edge and the range label in the middle of the space between them, so no button moves when the label's width
/// changes. Where that space is smaller than [`LABEL_ROOM`] (and the spacing on both sides) the label gets a row of its
/// own under the buttons, centred. The right group's width is measured from its texts before anything is drawn; the
/// groups are placed in rects computed from the widths, in the order of the keyboard focus.
pub(super) fn show(
    ui: &mut egui::Ui,
    view: CalendarView,
    today: Date,
    rest: bool,
    can_add: bool,
) -> Option<ToolbarAction> {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = BUTTON_PADDING;
        ui.spacing_mut().item_spacing.x = SPACING;
        let area = ui.available_rect_before_wrap();
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let action = toolbar(&mut bar, view, today, rest, can_add);
        ui.allocate_rect(bar.min_rect(), egui::Sense::hover());
        action
    })
    .inner
}

/// The toolbar of a booking's page: the zoom at the right edge and, left of it, the `note`, which wraps where it has too
/// little room. Returns what was clicked.
pub(super) fn show_zoom(ui: &mut egui::Ui, note: Option<&str>) -> Option<ToolbarAction> {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = BUTTON_PADDING;
        ui.spacing_mut().item_spacing.x = SPACING;
        let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), MIN_TOUCH));
        let zoom = Rect::from_min_max(pos2(row.right() - ZOOM_WIDTH, row.top()), row.max);
        let mut bottom = row.bottom();
        if let Some(note) = note {
            let left = Rect::from_min_max(row.min, pos2(zoom.left() - SPACING, row.bottom()));
            let left = egui::UiBuilder::new()
                .max_rect(left)
                .layout(egui::Layout::left_to_right(egui::Align::Center));
            let shown = ui.new_child(left).add(egui::Label::new(note).wrap()).rect;
            bottom = bottom.max(shown.bottom());
        }
        // An id of its own: the note before it would change a counted one, and take the focus from the buttons.
        let zoom = egui::UiBuilder::new()
            .scope_id(ui.scope_id().with("zoom"))
            .max_rect(zoom)
            .layout(egui::Layout::left_to_right(egui::Align::Center));
        let action = zoom_buttons(&mut ui.new_child(zoom));
        ui.allocate_rect(
            Rect::from_min_max(row.min, pos2(row.right(), bottom)),
            egui::Sense::hover(),
        );
        action
    })
    .inner
}

/// [`show`] with the toolbar's spacing applied, drawn into `bar`.
fn toolbar(bar: &mut egui::Ui, view: CalendarView, today: Date, rest: bool, can_add: bool) -> Option<ToolbarAction> {
    let area = bar.max_rect();
    let right_width = right_group_width(bar);
    let left_width = left_group_width(bar);
    let one_row = area.width() - left_width - right_width >= LABEL_ROOM + 2.0 * SPACING;
    let right = Rect::from_min_size(
        pos2(area.right() - right_width, area.top()),
        vec2(right_width, MIN_TOUCH),
    );
    let left_room = Rect::from_min_max(area.min, pos2(right.left() - SPACING, area.bottom()));

    let left = bar.scope_builder(egui::UiBuilder::new().max_rect(left_room), |ui| {
        ui.horizontal_wrapped(|ui| left_group(ui, view.mode)).inner
    });
    let range = format::range_label(view);
    let label = RangeLabel::new(range, rest, |text| {
        let text_width = label_width(bar, text);
        label_fits(text_width, area.width(), (left_width, right_width), one_row)
    });
    let label_width = label_width(bar, &label.shown) + 2.0 * BUTTON_PADDING;
    let centre = if one_row {
        pos2(
            (area.left() + left_width + right.left()) / 2.0,
            area.top() + MIN_TOUCH / 2.0,
        )
    } else {
        pos2(
            area.center().x,
            left.response.rect.bottom().max(right.bottom()) + bar.spacing().item_spacing.y + MIN_TOUCH / 2.0,
        )
    };
    let label_action = range_label(
        bar,
        view,
        today,
        &label,
        Rect::from_center_size(centre, vec2(label_width, MIN_TOUCH)),
    );
    let right_action = bar
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(right)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| right_group(ui, can_add),
        )
        .inner;
    right_action.or(label_action).or(left.inner)
}

/// The width of the left group: Today, back and forward (a pair), and the mode control.
fn left_group_width(ui: &egui::Ui) -> f32 {
    let today = text_button_width(ui, &t!("calendar.today"));
    let mode = mode_options();
    let widest = mode.iter().map(|(_, label)| text_width(ui, label)).fold(0.0, f32::max);
    today + SPACING + MIN_TOUCH + ARROW_GAP + MIN_TOUCH + SPACING + 3.0 * (widest + 2.0 * MODE_PADDING)
}

/// The width of the right group: the two zoom buttons and New entry.
fn right_group_width(ui: &egui::Ui) -> f32 {
    ZOOM_WIDTH + SPACING + text_button_width(ui, &new_entry_text())
}

/// The width of a [`text_button`] with `text`.
fn text_button_width(ui: &egui::Ui, text: &str) -> f32 {
    (text_width(ui, text) + 2.0 * ui.spacing().button_padding.x).max(MIN_TOUCH)
}

/// The width of `text` in a button's font.
fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    WidgetText::from(text)
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        )
        .size()
        .x
}

/// The text of the New entry button.
fn new_entry_text() -> String {
    format!("{PLUS} {}", t!("calendar.new_entry"))
}

fn mode_options() -> [(CalendarMode, String); 3] {
    [
        (CalendarMode::Day, t!("calendar.day").into_owned()),
        (CalendarMode::Week, t!("calendar.week").into_owned()),
        (CalendarMode::Month, t!("calendar.month_mode").into_owned()),
    ]
}

/// Today, back, forward and the mode control.
fn left_group(ui: &mut egui::Ui, mode: CalendarMode) -> Option<ToolbarAction> {
    let mut action = None;
    ui.spacing_mut().item_spacing.x = SPACING;
    if ui.add(text_button(&t!("calendar.today"))).clicked() {
        action = Some(ToolbarAction::Today);
    }
    if icon_button(ui, CARET_LEFT, &t!("calendar.previous")) {
        action = Some(ToolbarAction::Previous);
    }
    ui.add_space(ARROW_GAP - SPACING);
    if icon_button(ui, CARET_RIGHT, &t!("calendar.next")) {
        action = Some(ToolbarAction::Next);
    }
    let mut chosen = mode;
    if segmented::show_fitted(ui, "calendar mode", &mode_options(), &mut chosen, MODE_PADDING) {
        action = Some(ToolbarAction::Mode(chosen));
    }
    action
}

/// What the range label says.
struct RangeLabel {
    /// The text on the button.
    shown: String,
    /// The button's name for screen readers, which always says the rest day.
    name: String,
    /// The hover text: the rest day, where the button's text could not say it.
    hover: Option<String>,
}

impl RangeLabel {
    /// The label of `range`, saying a rest day when `rest`: in the text where `fits` says it has room, else on hover.
    fn new(range: String, rest: bool, fits: impl FnOnce(&str) -> bool) -> RangeLabel {
        if !rest {
            return RangeLabel {
                name: range.clone(),
                shown: range,
                hover: None,
            };
        }
        let word = t!("calendar.rest_day").into_owned();
        let name = format!("{range} · {word}");
        let (shown, hover) = if fits(&name) {
            (name.clone(), None)
        } else {
            (range, Some(word))
        };
        RangeLabel { shown, name, hover }
    }
}

/// Whether a label's text `width` wide fits in its place: between the two groups less the spacing on both sides in one
/// row, else the whole row of the `area` less the padding of its button.
fn label_fits(width: f32, area: f32, (left, right): (f32, f32), one_row: bool) -> bool {
    let place = if one_row {
        area - left - right - 2.0 * SPACING
    } else {
        area - 2.0 * BUTTON_PADDING
    };
    width <= place
}

/// The range label `label` in `rect`; it opens the month picker below it.
fn range_label(
    ui: &mut egui::Ui,
    view: CalendarView,
    today: Date,
    label: &RangeLabel,
    rect: Rect,
) -> Option<ToolbarAction> {
    let button = Button::new(RichText::new(&label.shown).strong())
        .frame(false)
        .wrap_mode(egui::TextWrapMode::Extend)
        .min_size(rect.size());
    let mut range = ui.put(rect, button);
    range.widget_info(|| WidgetInfo::labeled(Role::Button, range.enabled(), &label.name));
    if let Some(hover) = &label.hover {
        // Not `on_hover_text`, which also makes it the button's description: the name says it already.
        range = range.on_hover_ui(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(hover);
        });
    }
    month_picker::popup(ui, &range, view.anchor, today).map(ToolbarAction::GoTo)
}

/// The zoom buttons.
fn zoom_buttons(ui: &mut egui::Ui) -> Option<ToolbarAction> {
    let mut action = None;
    if icon_button(ui, MAGNIFYING_GLASS_MINUS, &t!("calendar.zoom_out")) {
        action = Some(ToolbarAction::ZoomOut);
    }
    if icon_button(ui, MAGNIFYING_GLASS_PLUS, &t!("calendar.zoom_in")) {
        action = Some(ToolbarAction::ZoomIn);
    }
    action
}

/// The zoom buttons and New entry.
fn right_group(ui: &mut egui::Ui, can_add: bool) -> Option<ToolbarAction> {
    ui.spacing_mut().item_spacing.x = SPACING;
    let mut action = zoom_buttons(ui);
    let text = t!("calendar.new_entry");
    let response = ui.add_enabled(can_add, text_button(&new_entry_text()));
    // The accessible name is the text alone.
    response.widget_info(|| WidgetInfo::labeled(Role::Button, response.enabled(), &text));
    if response.clicked() {
        action = Some(ToolbarAction::NewEntry);
    }
    action
}

/// A button with `text`, at least a touch target in size.
fn text_button(text: &str) -> Button<'_> {
    Button::new(text)
        .wrap_mode(egui::TextWrapMode::Extend)
        .min_size(vec2(MIN_TOUCH, MIN_TOUCH))
}

/// A square icon button named `label` for screen readers; returns whether it was clicked.
fn icon_button(ui: &mut egui::Ui, icon: &str, label: &str) -> bool {
    let response = ui.add(text_button(icon));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    keep_focus_in_view(&response);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[rstest::rstest]
    #[case::one_row_exactly(188.0, true, true)]
    #[case::one_row_a_point_too_wide(189.0, true, false)]
    #[case::the_whole_row_exactly(584.0, false, true)]
    #[case::wider_than_the_row(585.0, false, false)]
    fn a_label_fits_between_the_groups_in_one_row_and_else_in_the_row(
        #[case] width: f32,
        #[case] one_row: bool,
        #[case] fits: bool,
    ) {
        // 600 less groups of 250 and 150 and the spacing on both sides of the label: 188; the whole row less the button's
        // padding: 584.
        assert_eq!(label_fits(width, 600.0, (250.0, 150.0), one_row), fits);
    }
}
