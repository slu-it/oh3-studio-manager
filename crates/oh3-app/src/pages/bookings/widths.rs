//! The widths of the table's columns that depend on text: a date as wide as the widest of its language, and a title with
//! its padding and the caret of a sorted column.

use egui::{Color32, Context, FontId, Id, TextStyle};
use egui_phosphor::regular::CARET_UP;
use jiff::civil::Date;

use crate::calendar::format;
use crate::style::{TABLE_CARET_GAP, TABLE_CELL_PADDING};

/// The width of `text` on one line in the font of the table's cells.
fn text_width(ctx: &Context, text: &str, font: &FontId) -> f32 {
    ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    })
}

/// The width of the date column: the widest date the language can show (every weekday with every month, and every
/// two-digit day) and the padding of both sides, rounded up. Measured once per language and style.
pub(in crate::pages) fn date_width(ctx: &Context) -> f32 {
    let font = TextStyle::Button.resolve(&ctx.global_style());
    let id = Id::unique(("bookings_date_width", rust_i18n::locale().to_string(), font.clone()));
    if let Some(width) = ctx.data(|data| data.get_temp::<f32>(id)) {
        return width;
    }
    // Two years hold each weekday with each month; the days 10 to 31 hold every two-digit day.
    let widest = (1..=12i8)
        .flat_map(|month| (10..=31i8).map(move |day| (month, day)))
        .filter_map(|(month, day)| Date::new(2027, month, day).ok())
        .chain((1..=12i8).flat_map(|month| (10..=28i8).filter_map(move |day| Date::new(2026, month, day).ok())))
        .map(|day| text_width(ctx, &format::table_day(day), &font))
        .fold(0.0, f32::max);
    let width = (widest + 2.0 * TABLE_CELL_PADDING).ceil();
    ctx.data_mut(|data| data.insert_temp(id, width));
    width
}

/// The width of a column that holds an icon or a short number: its `title`, the padding of both sides and room for the
/// caret that shows the column is the order of the rows, rounded up.
pub(in crate::pages) fn title_width(ctx: &Context, title: &str) -> f32 {
    let style = ctx.global_style();
    let title = text_width(ctx, title, &TextStyle::Button.resolve(&style));
    let caret = text_width(ctx, CARET_UP, &TextStyle::Small.resolve(&style));
    (title + 2.0 * TABLE_CELL_PADDING + TABLE_CARET_GAP + caret).ceil()
}

/// The width of a column of times "10:00–12:00": the widest such span of the font (any digits) and the padding of both
/// sides, rounded up.
pub(in crate::pages) fn time_width(ctx: &Context) -> f32 {
    let font = TextStyle::Button.resolve(&ctx.global_style());
    (text_width(ctx, "00:00–00:00", &font) + 2.0 * TABLE_CELL_PADDING).ceil()
}
