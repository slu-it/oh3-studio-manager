//! The widths of the columns: an icon alone for the status, a date that is never cut, and the room that is left for the
//! customer, the title and the entries.

use super::super::widths;
use super::*;
use crate::booking_status;
use crate::test_support::shapes;
use egui_phosphor::regular::CURRENCY_EUR;

/// The painted texts equal to `text`, each with whether it was cut.
fn painted(harness: &Harness<'static, OH3App>, text: &str) -> Vec<(egui::Rect, bool)> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(t) if t.galley.text() == text => {
                Some((t.galley.rect.translate(t.pos.to_vec2()), t.galley.elided))
            }
            _ => None,
        })
        .collect()
}

/// The app's default window: the People column does not fit in it any more.
const DEFAULT: egui::Vec2 = vec2(1200.0, 800.0);
/// Wide enough for every column.
const DESKTOP: egui::Vec2 = super::WIDE;

#[test]
fn the_status_cell_is_the_icon_alone_and_its_name_is_in_the_rows_name_and_on_hover() {
    let (mut harness, _worker) = page_at("de", DESKTOP, bookings());

    assert_eq!(painted(&harness, booking_status::glyph(Confirmed)).len(), 1, "the icon");
    assert_eq!(painted(&harness, "Bestätigt"), [], "the name as a text of the cell");
    harness.get_by_role_and_label(Role::Button, HOCHZEIT);
    let icon = painted(&harness, booking_status::glyph(Confirmed))[0].0;
    harness.hover_at(icon.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    assert_eq!(painted(&harness, "Bestätigt").len(), 1, "the hover text");
}

#[test]
fn the_status_column_is_as_wide_as_its_title_with_the_padding_and_its_icon_is_under_the_titles_middle() {
    let (harness, _worker) = page_at("de", DESKTOP, bookings());

    let title = harness.get_by_role_and_label(Role::Button, "Status").rect();
    assert_eq!(title.width(), widths::title_width(&harness.ctx, "Status"));
    let icon = painted(&harness, booking_status::glyph(Confirmed))[0].0;
    let text = painted(&harness, "Status")[0].0;
    assert!(
        (icon.center().x - title.center().x).abs() < 1.0,
        "{icon:?} in {title:?}"
    );
    assert!(
        (text.center().x - title.center().x).abs() < 1.0,
        "{text:?} in {title:?}"
    );
}

#[rstest::rstest]
#[case::desktop(DESKTOP)]
#[case::small(vec2(800.0, 500.0))]
fn the_status_column_stays_in_every_window(#[case] size: egui::Vec2) {
    let (harness, _worker) = page_at("de", size, bookings());

    harness.get_by_role_and_label(Role::Button, "Status");
    assert_ne!(painted(&harness, booking_status::glyph(Confirmed)), []);
}

#[rstest::rstest]
#[case::german("de", "Mi., 16.12.2026")]
#[case::english("en", "Wed 16 Dec 2026")]
fn the_date_of_today_is_not_cut(#[case] locale: &str, #[case] text: &str) {
    let (harness, _worker) = page_at(locale, DESKTOP, bookings());

    let found = painted(&harness, text);
    assert_eq!(found.len(), 1, "{text}");
    assert!(!found[0].1, "{text} is cut");
}

#[rstest::rstest]
#[case::german("de")]
#[case::english("en")]
fn the_date_column_fits_the_widest_date_of_the_language_and_is_no_wider_than_that(#[case] locale: &str) {
    rust_i18n::set_locale(locale);
    let (harness, _worker) = page_at(locale, DESKTOP, bookings());
    let font = egui::TextStyle::Button.resolve(&harness.ctx.global_style());
    let width = |text: &str| {
        harness.ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE)
                .size()
                .x
        })
    };
    let mut widest = 0.0f32;
    let mut day = date(2026, 1, 1);
    while day.year() < 2031 {
        widest = widest.max(width(&crate::calendar::format::table_day(day)));
        day = day.tomorrow().unwrap();
    }

    let column = widths::date_width(&harness.ctx);

    assert!(column >= widest + 16.0, "{column} for {widest}");
    assert!(column <= widest + 16.0 + 1.0, "{column} for {widest}");
}

#[test]
fn the_time_column_of_a_customers_entries_fits_the_widest_time_span_and_is_no_wider_than_that() {
    let (harness, _worker) = page_at("de", DESKTOP, bookings());
    let font = egui::TextStyle::Button.resolve(&harness.ctx.global_style());
    let widest = ["00:00–00:00", "10:00–12:00", "20:45–23:30", "08:08–24:00"]
        .into_iter()
        .map(|text| {
            harness.ctx.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            })
        })
        .fold(0.0f32, f32::max);

    let column = super::super::time_width(&harness.ctx);

    assert!(column >= widest + 16.0, "{column} for {widest}");
    assert!(column <= widest + 16.0 + 1.0, "{column} for {widest}");
}

#[test]
fn the_date_column_follows_a_change_of_the_language_on_the_open_page() {
    let (mut harness, _worker) = page_at("de", DESKTOP, bookings());
    let german = widths::date_width(&harness.ctx);

    rust_i18n::set_locale("en");
    harness.run();

    let found = painted(&harness, "Wed 16 Dec 2026");
    assert_eq!(found.len(), 1);
    assert!(!found[0].1, "the date is cut");
    let english = widths::date_width(&harness.ctx);
    assert!(english > german, "{english} in English, {german} in German");
}

fn long_row_customers() -> Vec<oh3_core::Customer> {
    vec![customer(1, "Änne Özdemir", "", "")]
}

#[test]
fn at_1200_a_name_and_an_entry_of_that_length_show_uncut() {
    let list = vec![with_entry(
        booked(1, 1, date(2026, 12, 16), Confirmed, "", ""),
        1,
        14,
        16,
    )];
    let (mut harness, worker) = page_of("de", DEFAULT, list, long_row_customers());
    worker.emit(StoreEvent::Studios(vec![studio(1, "STUDIO 1")]));
    harness.run();

    for text in ["Änne Özdemir", "STUDIO 1 14:00–16:00"] {
        let found = painted(&harness, text);
        assert_eq!(found.len(), 1, "{text}");
        assert!(!found[0].1, "{text} is cut");
    }
}

#[rstest::rstest]
#[case::german("de", "Personen")]
#[case::english("en", "People")]
fn the_people_column_is_as_wide_as_its_title_needs(#[case] locale: &str, #[case] title: &str) {
    let (harness, _worker) = page_at(locale, DESKTOP, bookings());

    let button = harness.get_by_role_and_label(Role::Button, title).rect();
    assert_eq!(button.width(), widths::title_width(&harness.ctx, title));
    assert!(!painted(&harness, title)[0].1, "the title is cut");
}

/// The booking 1 of Anna: confirmed on the 16th, paid; the booking 2 of Bert: requested on the 20th, unpaid.
fn paid_and_unpaid() -> Vec<BookingSummary> {
    let mut paid = booked(1, 1, date(2026, 12, 16), Confirmed, "Hochzeit", "");
    paid.booking.paid = true;
    vec![paid, booked(2, 2, date(2026, 12, 20), Requested, "Taufe", "")]
}

#[test]
fn the_paid_column_follows_the_status_and_is_as_wide_as_its_title_with_the_padding() {
    let (harness, _worker) = page_at("de", DESKTOP, bookings());

    let status = harness.get_by_role_and_label(Role::Button, "Status").rect();
    let paid = harness.get_by_role_and_label(Role::Button, "Bezahlt").rect();
    let date = harness
        .get_by_role_and_label(Role::Button, "Datum, aufsteigend sortiert")
        .rect();
    assert!(
        status.right() <= paid.left() && paid.right() <= date.left(),
        "{status:?} {paid:?} {date:?}"
    );
    assert_eq!(paid.width(), widths::title_width(&harness.ctx, "Bezahlt"));
}

#[test]
fn a_paid_bookings_cell_is_the_euro_icon_alone_and_its_name_is_in_the_rows_name_and_on_hover() {
    let (mut harness, _worker) = page_at("de", DESKTOP, paid_and_unpaid());
    let name = "Bestätigt, Bezahlt, Mi., 16.12.2026, Anna Weber, Hochzeit, Noch keine Kalendereinträge";

    assert_eq!(
        painted(&harness, CURRENCY_EUR).len(),
        1,
        "the icon of the one paid booking"
    );
    let row = harness.get_by_role_and_label(Role::Button, name).rect();
    let icon = painted(&harness, CURRENCY_EUR)[0].0;
    assert_eq!(
        painted(&harness, "Bezahlt").len(),
        1,
        "only the title says it before the hover"
    );
    harness.hover_at(icon.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    assert_eq!(painted(&harness, "Bezahlt").len(), 2, "the title and the hover text");
    assert!(row.contains(icon.center()));
}

#[test]
fn an_unpaid_bookings_cell_shows_no_icon_but_says_unpaid_in_the_rows_name_and_on_hover() {
    let (mut harness, _worker) = page_at("de", DESKTOP, paid_and_unpaid());
    let name = "Angefragt, Nicht bezahlt, So., 20.12.2026, Bert Braun, Taufe, Noch keine Kalendereinträge";

    let row = harness.get_by_role_and_label(Role::Button, name).rect();
    let title = harness.get_by_role_and_label(Role::Button, "Bezahlt").rect();
    assert_eq!(
        painted(&harness, CURRENCY_EUR).len(),
        1,
        "only the paid booking has the icon"
    );
    assert_eq!(painted(&harness, "Nicht bezahlt"), [], "no text before the hover");
    harness.hover_at(egui::pos2(title.center().x, row.center().y));
    harness.run_steps(8); // a tooltip waits until the pointer rests

    assert_eq!(painted(&harness, "Nicht bezahlt").len(), 1, "the hover text");
}

#[test]
fn the_paid_column_is_named_in_english_too() {
    let (harness, _worker) = page_at("en", DESKTOP, paid_and_unpaid());

    harness.get_by_role_and_label(Role::Button, "Paid");
    harness.get_by_role_and_label(
        Role::Button,
        "Confirmed, Paid, Wed 16 Dec 2026, Anna Weber, Hochzeit, No calendar entries yet",
    );
    harness.get_by_role_and_label(
        Role::Button,
        "Requested, Unpaid, Sun 20 Dec 2026, Bert Braun, Taufe, No calendar entries yet",
    );
}

#[test]
fn a_cancelled_bookings_paid_cell_is_weak() {
    let mut cancelled = booked(1, 1, date(2026, 12, 20), Cancelled, "Abgesagt", "");
    cancelled.booking.paid = true;
    let (mut harness, _worker) = page_at("de", DESKTOP, vec![cancelled]);
    toggle_status(&mut harness, "Storniert");

    let weak = harness.ctx.global_style().visuals.weak_text_color();
    let colors: Vec<egui::Color32> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(t) if t.galley.text() == CURRENCY_EUR => {
                Some(t.override_text_color.unwrap_or(t.fallback_color))
            }
            _ => None,
        })
        .collect();
    assert_eq!(colors, [weak]);
}

#[test]
fn a_click_on_the_paid_title_sorts_by_it_unpaid_first() {
    let (mut harness, _worker) = page_at("de", DESKTOP, paid_and_unpaid());
    let paid = "Bestätigt, Bezahlt, Mi., 16.12.2026, Anna Weber, Hochzeit, Noch keine Kalendereinträge";
    let unpaid = "Angefragt, Nicht bezahlt, So., 20.12.2026, Bert Braun, Taufe, Noch keine Kalendereinträge";
    assert_eq!(shown(&harness, &[paid, unpaid]), [paid, unpaid], "by date");

    click(&mut harness, "Bezahlt");

    assert_eq!(shown(&harness, &[paid, unpaid]), [unpaid, paid], "unpaid first");
    harness.get_by_role_and_label(Role::Button, "Bezahlt, aufsteigend sortiert");
}
