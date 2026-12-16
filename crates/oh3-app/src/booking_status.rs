//! How a booking's status looks: its icon and its name. The bookings page, the sheets and the calendar's blocks and chips
//! use them (ADR 0014).

use egui_phosphor::regular::{CHECK, CURRENCY_EUR, FLAG_CHECKERED, PROHIBIT, QUESTION};
use oh3_core::BookingStatus;
use rust_i18n::t;

/// The icon font's glyph for `status`.
pub(crate) fn glyph(status: BookingStatus) -> &'static str {
    match status {
        BookingStatus::Requested => QUESTION,
        BookingStatus::Confirmed => CHECK,
        BookingStatus::Paid => CURRENCY_EUR,
        BookingStatus::Done => FLAG_CHECKERED,
        BookingStatus::Cancelled => PROHIBIT,
    }
}

/// The name of `status` in the current language, which a screen reader says for the icon.
pub(crate) fn name(status: BookingStatus) -> String {
    match status {
        BookingStatus::Requested => t!("booking.status.requested"),
        BookingStatus::Confirmed => t!("booking.status.confirmed"),
        BookingStatus::Paid => t!("booking.status.paid"),
        BookingStatus::Done => t!("booking.status.done"),
        BookingStatus::Cancelled => t!("booking.status.cancelled"),
    }
    .into_owned()
}

/// The status of a booking as a screen reader says it for one of its entries: "booking confirmed".
pub(crate) fn of_booking(status: BookingStatus) -> String {
    match status {
        BookingStatus::Requested => t!("booking.has_status.requested"),
        BookingStatus::Confirmed => t!("booking.has_status.confirmed"),
        BookingStatus::Paid => t!("booking.has_status.paid"),
        BookingStatus::Done => t!("booking.has_status.done"),
        BookingStatus::Cancelled => t!("booking.has_status.cancelled"),
    }
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::requested(BookingStatus::Requested, QUESTION)]
    #[case::confirmed(BookingStatus::Confirmed, CHECK)]
    #[case::paid(BookingStatus::Paid, CURRENCY_EUR)]
    #[case::done(BookingStatus::Done, FLAG_CHECKERED)]
    #[case::cancelled(BookingStatus::Cancelled, PROHIBIT)]
    fn each_status_has_its_icon(#[case] status: BookingStatus, #[case] icon: &str) {
        assert_eq!(glyph(status), icon);
    }

    #[rstest]
    fn an_entry_says_the_status_of_its_booking_in_both_languages(
        #[values(
            BookingStatus::Requested,
            BookingStatus::Confirmed,
            BookingStatus::Paid,
            BookingStatus::Done,
            BookingStatus::Cancelled
        )]
        status: BookingStatus,
    ) {
        for (locale, booking) in [("de", "Buchung"), ("en", "booking")] {
            rust_i18n::set_locale(locale);
            assert_eq!(of_booking(status), format!("{booking} {}", name(status).to_lowercase()));
        }
    }

    #[rstest]
    #[case::requested(BookingStatus::Requested, "Angefragt", "Requested")]
    #[case::confirmed(BookingStatus::Confirmed, "Bestätigt", "Confirmed")]
    #[case::paid(BookingStatus::Paid, "Bezahlt", "Paid")]
    #[case::done(BookingStatus::Done, "Abgeschlossen", "Done")]
    #[case::cancelled(BookingStatus::Cancelled, "Storniert", "Cancelled")]
    fn each_status_has_its_name_in_both_languages(#[case] status: BookingStatus, #[case] de: &str, #[case] en: &str) {
        rust_i18n::set_locale("de");
        assert_eq!(name(status), de);
        rust_i18n::set_locale("en");
        assert_eq!(name(status), en);
    }
}
