//! The touch-ready look (ADR 0009): text sizes, minimum hit areas and spacing, and the icon font. Views take their
//! sizes from the constants here.

use egui::{FontId, TextStyle, vec2};
use egui_phosphor::regular::PLUS;

/// Width of the sidebar, in points.
pub(crate) const SIDEBAR_WIDTH: f32 = 280.0;
/// Space between the Overview's unpaid panel's edges and its content, left and right.
const UNPAID_MARGIN_X: i8 = 12;
/// Space between the unpaid panel's edges and its content: 12 pt left and right, 8 pt top and bottom.
pub(crate) const UNPAID_MARGIN: egui::Margin = egui::Margin::symmetric(UNPAID_MARGIN_X, 8);
/// Width of the line egui draws between a side panel and the page, inside the panel's width: egui's noninteractive
/// stroke, which the themes keep.
const PANEL_SEPARATOR: f32 = 1.0;
/// Width of the collapsed unpaid panel: its expand button, the margins beside it and the line beside the page.
pub(crate) const UNPAID_STRIP_WIDTH: f32 = MIN_TOUCH + 2.0 * UNPAID_MARGIN_X as f32 + PANEL_SEPARATOR;
/// Gap between two cards of the unpaid panel.
pub(crate) const UNPAID_CARD_GAP: f32 = 8.0;
/// Space between an unpaid card's edges and its text, on every side.
pub(crate) const CARD_PADDING: f32 = 10.0;
/// Height of a top-level sidebar row.
pub(crate) const ROW_HEIGHT: f32 = 48.0;
/// Height of a submenu row.
pub(crate) const SUB_ROW_HEIGHT: f32 = 44.0;
/// Margin around a page in the content area: 24 pt left and right, 20 pt top and bottom.
pub(crate) const CONTENT_MARGIN: egui::Margin = egui::Margin::symmetric(24, 20);
/// Corner radius of a rounded container: the segmented control, the error banner, the studio list's card.
pub(crate) const CARD_CORNER: f32 = 10.0;
/// Corner radius of a row's or button's hover and selection highlight.
pub(crate) const HIGHLIGHT_CORNER: f32 = 8.0;
/// Gap between a row's highlight and its container's edges (x) and the next row's highlight (y, each side).
pub(crate) const HIGHLIGHT_INSET: egui::Vec2 = vec2(8.0, 2.0);
/// Gap between an icon button's hover highlight and the edges of its hit area, so neighbouring highlights do not
/// touch.
pub(crate) const ICON_HIGHLIGHT_GAP: f32 = 4.0;
/// Smallest width and height of anything the user taps (Apple HIG).
pub(crate) const MIN_TOUCH: f32 = 44.0;
/// Body and button text.
pub(crate) const BODY: f32 = 17.0;
/// Page titles.
pub(crate) const TITLE: f32 = 28.0;
/// Secondary text.
pub(crate) const SMALL: f32 = 13.0;
/// Technical text (error details).
const MONOSPACE: f32 = 15.0;

/// How far the sidebar's background moves from the panel colour toward the text colour.
const SIDEBAR_TINT: f32 = 0.08;

/// Width of the calendar's time axis, left of the columns.
pub(crate) const TIME_AXIS_WIDTH: f32 = 56.0;
/// Height of the calendar's header row above the columns: a touch target.
pub(crate) const CALENDAR_HEADER_HEIGHT: f32 = MIN_TOUCH;
/// Space above 00:00 and below 24:00 in the day and week grid: half a Small text row (13 pt text, a row of 15 to 16 pt)
/// rounded up, so an axis label centred on the first or last hour line shows whole at the body's edge.
pub(crate) const DAY_EDGE: f32 = 8.0;
/// Lowest an hour gets in the day and week grid, however low the window: room for its axis label (a Small text row of
/// 15 to 16 pt). What no longer fits scrolls.
pub(crate) const MIN_HOUR_HEIGHT: f32 = 18.0;
/// Narrowest a studio's column gets in the combined Day view; more studios than fit scroll sideways.
pub(crate) const MIN_STUDIO_COLUMN: f32 = 120.0;
/// Lowest the day grid on a booking's page gets, however much is above it: the page scrolls instead.
pub(crate) const MIN_DAY_VIEW: f32 = 300.0;
/// Gap between an entry block and its lane's edges, on every side.
pub(crate) const BLOCK_INSET: f32 = 1.0;
/// Corner radius of an entry block.
pub(crate) const BLOCK_CORNER: f32 = 4.0;
/// Distance between two stripes of a block with stripes, measured across them.
pub(crate) const STRIPE_SPACING: f32 = 8.0;
/// Width of one stripe.
pub(crate) const STRIPE_WIDTH: f32 = 3.0;
/// Distance between two stripes of a wide-striped block, measured across them.
pub(crate) const WIDE_STRIPE_SPACING: f32 = 16.0;
/// Width of one wide stripe.
pub(crate) const WIDE_STRIPE_WIDTH: f32 = 7.0;
/// Distance between two dots in a row of a dotted block; the rows lie on a hex grid, so they are `DOT_SPACING * √3 / 2`
/// apart and every second one is moved right by half of it.
pub(crate) const DOT_SPACING: f32 = 8.0;
/// Radius of one dot of a dotted block.
pub(crate) const DOT_RADIUS: f32 = 1.75;
/// Diameter of the colour dot before a studio's name in the calendar's header row.
pub(crate) const CALENDAR_DOT: f32 = 10.0;
/// Width of the line marking the current time.
pub(crate) const NOW_LINE_WIDTH: f32 = 2.0;
/// Diameter of the dot at the now line's left end.
pub(crate) const NOW_DOT: f32 = 8.0;
/// Height of the month view's weekday header row.
pub(crate) const MONTH_HEADER_HEIGHT: f32 = 32.0;
/// Height of the row at the top of a month cell that holds the day number.
pub(crate) const MONTH_NUMBER_ROW: f32 = 28.0;
/// Diameter of the circle behind today's day number.
pub(crate) const MONTH_NUMBER_CIRCLE: f32 = 24.0;
/// Space between a month cell's edges and its day number and chips.
pub(crate) const MONTH_CELL_PADDING: f32 = 4.0;
/// Height of an entry chip in a month cell, and the gap between two chips.
pub(crate) const MONTH_CHIP_HEIGHT: f32 = 20.0;
pub(crate) const MONTH_CHIP_GAP: f32 = 2.0;
/// Height of a studio filter chip on the Overview: a touch target.
pub(crate) const FILTER_CHIP_HEIGHT: f32 = MIN_TOUCH;
/// Gap between the filter chips, across and down, and between a chip's edge and its dot and its text and its dot.
pub(crate) const FILTER_CHIP_GAP: f32 = 8.0;
/// Space between a filter chip's edge and its dot (left) and its text (right).
pub(crate) const FILTER_CHIP_PADDING: f32 = 14.0;
/// Widest a filter chip's name gets before it is truncated.
pub(crate) const FILTER_CHIP_MAX_TEXT: f32 = 240.0;
/// Space between a table cell's left and right edges and its text.
pub(crate) const TABLE_CELL_PADDING: f32 = 8.0;
/// Gap between a table column's title and the caret of the sort direction after it.
pub(crate) const TABLE_CARET_GAP: f32 = 4.0;
/// Height of the zones at the top and the bottom of an entry block that a drag changes its start or end by; at most a
/// quarter of the block, so every block keeps a middle to move it by.
pub(crate) const RESIZE_HANDLE: f32 = 8.0;
/// How opaque the accent tint of a range being selected in the grid is.
const SELECTION_OPACITY: f32 = 0.3;
/// How opaque an entry's block at its old place is while it is dragged.
pub(crate) const FADED_OPACITY: f32 = 0.4;
/// How far an entry that is none of the booking whose page it is on moves from the panel toward its own colours: far
/// enough to see its studio, faint enough that the booking's own entries stand out.
pub(crate) const BEHIND_OPACITY: f32 = 0.25;
/// How far the calendar's hours outside the core hours move from the light panel colour toward the text colour.
const OFF_HOURS_TINT: f32 = 0.04;
/// How far they move from the dark panel colour toward black.
const OFF_HOURS_DARKENING: f32 = 1.0 / 3.0;

/// The sidebar's background: the panel colour moved a little toward the text colour, so it is a shade lighter than
/// the content area in the dark theme and a shade darker in the light one.
pub(crate) fn sidebar_fill(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.panel_fill.lerp_to_gamma(visuals.text_color(), SIDEBAR_TINT)
}

/// The shade of the calendar's hours outside the core hours, one value per theme: in the dark theme the panel colour
/// moved a third of the way toward black (egui's 27 becomes 18, nine grey levels), so the night hours read as night and
/// stay distinct from the lighter sidebar; in the light theme the panel colour moved slightly toward the text colour,
/// half as far as the sidebar's.
pub(crate) fn off_hours_fill(visuals: &egui::Visuals) -> egui::Color32 {
    if visuals.dark_mode {
        visuals
            .panel_fill
            .lerp_to_gamma(egui::Color32::BLACK, OFF_HOURS_DARKENING)
    } else {
        visuals.panel_fill.lerp_to_gamma(visuals.text_color(), OFF_HOURS_TINT)
    }
}

/// The tint of a range being selected in the calendar: the accent colour, see-through so the blocks below stay visible.
pub(crate) fn selection_fill(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.hyperlink_color.gamma_multiply(SELECTION_OPACITY)
}

/// The colour of destructive actions and error accents (Delete, the error banner): iOS-like system red, one value per
/// theme, softer than egui's pure `error_fg_color` and readable on both panel colours.
pub(crate) fn destructive(visuals: &egui::Visuals) -> egui::Color32 {
    if visuals.dark_mode {
        egui::Color32::from_rgb(255, 69, 58)
    } else {
        egui::Color32::from_rgb(255, 59, 48)
    }
}

/// Space between a list row's leading slot (a studio's dot or the add row's plus) and its text.
const SLOT_GAP: f32 = 8.0;

/// A list row's leading slot starting at `left`, shared by a studio's dot and the add row's plus: as wide as the plus in
/// button text, so the dot and the plus centre on one x and the texts after them start on one x. Returns the slot's
/// centre (at `center_y`) and where the text after it starts.
pub(crate) fn leading_slot(ui: &egui::Ui, left: f32, center_y: f32) -> (egui::Pos2, f32) {
    leading_slot_at_least(ui, left, center_y, 0.0)
}

/// [`leading_slot`], at least `min_width` wide: a list whose rows lead with something wider than the plus (the entry
/// types' swatches) gives every row and the add row that width, so their texts still start on one x.
pub(crate) fn leading_slot_at_least(ui: &egui::Ui, left: f32, center_y: f32, min_width: f32) -> (egui::Pos2, f32) {
    let width = leading_slot_width(ui).max(min_width);
    (egui::pos2(left + width / 2.0, center_y), left + width + SLOT_GAP)
}

/// Width of a list row's leading slot: the plus in button text.
fn leading_slot_width(ui: &egui::Ui) -> f32 {
    egui::WidgetText::from(PLUS)
        .into_galley(ui, None, f32::INFINITY, TextStyle::Button)
        .size()
        .x
}

/// Paints the add row's plus in `color`, centred on `center`, in button text.
pub(crate) fn plus(ui: &egui::Ui, center: egui::Pos2, color: egui::Color32) {
    let font = TextStyle::Button.resolve(ui.style());
    ui.painter()
        .text(center, egui::Align2::CENTER_CENTER, PLUS, font, color);
}

/// The width of a button with the text `text`.
pub(crate) fn button_width(ui: &egui::Ui, text: &str) -> f32 {
    let text = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Button,
    );
    text.size().x + 2.0 * ui.spacing().button_padding.x
}

/// Scrolls the enclosing scroll area to `response`'s widget when it has just gained keyboard focus, so Tab never
/// moves the focus out of view.
pub(crate) fn keep_focus_in_view(response: &egui::Response) {
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
}

/// Applies the touch-ready style to both themes, installs the Phosphor icon font and switches off egui's zoom of the
/// whole UI by Cmd +/-/0 (the calendar zooms with those keys) and its limit on how long a click may take: only moving
/// makes a press a drag, and there is no long touch. Called once at startup; view tests call it the same way.
pub(crate) fn apply(ctx: &egui::Context) {
    ctx.options_mut(|options| {
        options.zoom_with_keyboard = false;
        options.input_options.max_click_duration = f64::INFINITY;
    });
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Body, FontId::proportional(BODY)),
            (TextStyle::Button, FontId::proportional(BODY)),
            (TextStyle::Heading, FontId::proportional(TITLE)),
            (TextStyle::Small, FontId::proportional(SMALL)),
            (TextStyle::Monospace, FontId::monospace(MONOSPACE)),
        ]
        .into();
        let spacing = &mut style.spacing;
        spacing.interact_size = vec2(MIN_TOUCH, MIN_TOUCH);
        spacing.button_padding = vec2(14.0, 8.0);
        spacing.item_spacing = vec2(12.0, 10.0);
        spacing.icon_width = 22.0;
        spacing.icon_width_inner = 12.0;
        spacing.icon_spacing = 8.0;
    });
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_sets_the_touch_sizes_in_both_themes() {
        let ctx = egui::Context::default();

        apply(&ctx);

        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let style = ctx.style_of(theme);
            let size = |text_style: TextStyle| style.text_styles[&text_style].size;
            assert_eq!(
                [
                    size(TextStyle::Body),
                    size(TextStyle::Button),
                    size(TextStyle::Heading),
                    size(TextStyle::Small),
                    size(TextStyle::Monospace),
                ],
                [BODY, BODY, TITLE, SMALL, MONOSPACE],
                "{theme:?}"
            );
            assert_eq!(style.spacing.interact_size, vec2(MIN_TOUCH, MIN_TOUCH), "{theme:?}");
        }
    }

    #[test]
    fn apply_turns_off_egui_s_zoom_by_keyboard() {
        let ctx = egui::Context::default();
        assert!(ctx.options(|options| options.zoom_with_keyboard), "egui's default");

        apply(&ctx);

        assert!(!ctx.options(|options| options.zoom_with_keyboard));
    }

    #[test]
    fn apply_lets_a_press_of_any_length_be_a_click() {
        let ctx = egui::Context::default();

        apply(&ctx);

        assert_eq!(
            ctx.options(|options| options.input_options.max_click_duration),
            f64::INFINITY
        );
    }

    #[test]
    fn destructive_is_the_system_red_of_the_theme() {
        assert_eq!(
            destructive(&egui::Visuals::dark()),
            egui::Color32::from_rgb(255, 69, 58)
        );
        assert_eq!(
            destructive(&egui::Visuals::light()),
            egui::Color32::from_rgb(255, 59, 48)
        );
    }

    #[test]
    fn the_sidebar_is_lighter_than_the_content_in_dark_and_darker_in_light() {
        let (dark, light) = (egui::Visuals::dark(), egui::Visuals::light());
        let grey = |color: egui::Color32| color.r();

        assert!(grey(sidebar_fill(&dark)) > grey(dark.panel_fill), "dark");
        assert!(grey(sidebar_fill(&light)) < grey(light.panel_fill), "light");
    }

    #[test]
    fn the_off_hours_are_darker_than_the_panel_in_dark_and_a_faint_shade_toward_the_text_in_light() {
        let (dark, light) = (egui::Visuals::dark(), egui::Visuals::light());
        let distance =
            |visuals: &egui::Visuals, color: egui::Color32| i16::from(color.r()) - i16::from(visuals.panel_fill.r());

        let night = distance(&dark, off_hours_fill(&dark));
        let day = distance(&light, off_hours_fill(&light));

        // Darker, and clearly so, but calmer than a black band.
        assert!((-12..=-8).contains(&night), "dark: {night}");
        // Toward the text (darker), nearer than the sidebar.
        assert!(day < 0, "light: {day}");
        assert!(day.abs() < distance(&light, sidebar_fill(&light)).abs(), "light: {day}");
    }

    #[test]
    fn apply_installs_the_phosphor_icons() {
        let ctx = egui::Context::default();
        let caret = egui_phosphor::regular::CARET_RIGHT.chars().next().unwrap();

        apply(&ctx);
        // New fonts take effect with the next pass; its font texture is not uploaded anywhere.
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();

        assert!(ctx.fonts_mut(|fonts| fonts.has_glyph(&FontId::proportional(BODY), caret)));
    }
}
