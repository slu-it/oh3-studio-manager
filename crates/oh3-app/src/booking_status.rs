//! How a booking looks: its status as an icon and a name, and the payment values the Bookings page filters by. The
//! bookings page, the sheets and the calendar's blocks and chips use them (ADR 0014).

use egui_phosphor::regular::{CALENDAR_CHECK, CHECK, MAGIC_WAND, PROHIBIT, QUESTION};
use oh3_core::BookingStatus;
use rust_i18n::t;

/// The icon font's glyph for `status`.
pub(crate) fn glyph(status: BookingStatus) -> &'static str {
    match status {
        BookingStatus::Requested => QUESTION,
        BookingStatus::Confirmed => CALENDAR_CHECK,
        BookingStatus::Editing => MAGIC_WAND,
        BookingStatus::Done => CHECK,
        BookingStatus::Cancelled => PROHIBIT,
    }
}

/// The name of `status` in the current language, which a screen reader says for the icon.
pub(crate) fn name(status: BookingStatus) -> String {
    match status {
        BookingStatus::Requested => t!("booking.status.requested"),
        BookingStatus::Confirmed => t!("booking.status.confirmed"),
        BookingStatus::Editing => t!("booking.status.editing"),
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
        BookingStatus::Editing => t!("booking.has_status.editing"),
        BookingStatus::Done => t!("booking.has_status.done"),
        BookingStatus::Cancelled => t!("booking.has_status.cancelled"),
    }
    .into_owned()
}

/// A choice of statuses, such as the bookings page's filter: which of [`BookingStatus::ALL`] are ticked, a bit each.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct StatusSet(u8);

impl StatusSet {
    /// Every status: no filter.
    pub(crate) const ALL: Self = Self(0b1_1111);
    /// No status at all.
    pub(crate) const NONE: Self = Self(0);

    /// What the bookings page starts with: every status but Cancelled.
    pub(crate) fn default_filter() -> Self {
        Self(Self::ALL.0 & !bit(BookingStatus::Cancelled))
    }

    /// Whether `status` is ticked.
    pub(crate) fn contains(self, status: BookingStatus) -> bool {
        self.0 & bit(status) != 0
    }

    /// Ticks `status` if it was not, else unticks it.
    pub(crate) fn toggle(&mut self, status: BookingStatus) {
        self.0 ^= bit(status);
    }

    /// The ticked statuses in the order of [`BookingStatus::ALL`].
    pub(crate) fn iter(self) -> impl Iterator<Item = BookingStatus> {
        BookingStatus::ALL
            .into_iter()
            .filter(move |status| self.contains(*status))
    }

    /// The set of `statuses`.
    #[cfg(test)]
    pub(crate) fn of(statuses: &[BookingStatus]) -> Self {
        let mut set = Self::NONE;
        for status in statuses {
            set.toggle(*status);
        }
        set
    }
}

/// The statuses, `{Requested, Editing}`, not the bits.
impl std::fmt::Debug for StatusSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

/// The bit of `status` in a [`StatusSet`].
fn bit(status: BookingStatus) -> u8 {
    match status {
        BookingStatus::Requested => 1,
        BookingStatus::Confirmed => 1 << 1,
        BookingStatus::Editing => 1 << 2,
        BookingStatus::Done => 1 << 3,
        BookingStatus::Cancelled => 1 << 4,
    }
}

/// Which bookings by whether they are paid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) enum Payment {
    #[default]
    All,
    Paid,
    Unpaid,
}

impl Payment {
    /// Whether a booking that is `paid` (or not) belongs to the filter.
    pub(crate) fn contains(self, paid: bool) -> bool {
        match self {
            Payment::All => true,
            Payment::Paid => paid,
            Payment::Unpaid => !paid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::requested(BookingStatus::Requested, QUESTION)]
    #[case::confirmed(BookingStatus::Confirmed, CALENDAR_CHECK)]
    #[case::editing(BookingStatus::Editing, MAGIC_WAND)]
    #[case::done(BookingStatus::Done, CHECK)]
    #[case::cancelled(BookingStatus::Cancelled, PROHIBIT)]
    fn each_status_has_its_icon(#[case] status: BookingStatus, #[case] icon: &str) {
        assert_eq!(glyph(status), icon);
    }

    #[rstest]
    #[case::requested(BookingStatus::Requested, "Buchung angefragt", "booking requested")]
    #[case::confirmed(BookingStatus::Confirmed, "Buchung bestätigt", "booking confirmed")]
    #[case::editing(BookingStatus::Editing, "Buchung in Nachbearbeitung", "booking in editing")]
    #[case::done(BookingStatus::Done, "Buchung abgeschlossen", "booking done")]
    #[case::cancelled(BookingStatus::Cancelled, "Buchung storniert", "booking cancelled")]
    fn an_entry_says_the_status_of_its_booking_in_both_languages(
        #[case] status: BookingStatus,
        #[case] de: &str,
        #[case] en: &str,
    ) {
        rust_i18n::set_locale("de");
        assert_eq!(of_booking(status), de);
        rust_i18n::set_locale("en");
        assert_eq!(of_booking(status), en);
    }

    #[rstest]
    #[case::requested(BookingStatus::Requested, "Angefragt", "Requested")]
    #[case::confirmed(BookingStatus::Confirmed, "Bestätigt", "Confirmed")]
    #[case::editing(BookingStatus::Editing, "Nachbearbeitung", "Editing")]
    #[case::done(BookingStatus::Done, "Abgeschlossen", "Done")]
    #[case::cancelled(BookingStatus::Cancelled, "Storniert", "Cancelled")]
    fn each_status_has_its_name_in_both_languages(#[case] status: BookingStatus, #[case] de: &str, #[case] en: &str) {
        rust_i18n::set_locale("de");
        assert_eq!(name(status), de);
        rust_i18n::set_locale("en");
        assert_eq!(name(status), en);
    }

    #[test]
    fn the_default_filter_has_every_status_but_cancelled() {
        let set = StatusSet::default_filter();
        let expected = [
            BookingStatus::Requested,
            BookingStatus::Confirmed,
            BookingStatus::Editing,
            BookingStatus::Done,
        ];
        assert_eq!(set.iter().collect::<Vec<_>>(), expected);
        assert_eq!(set.iter().count(), 4);
        assert!(!set.contains(BookingStatus::Cancelled));
    }

    #[test]
    fn all_has_every_status_in_the_enums_order_and_none_has_none() {
        assert_eq!(StatusSet::ALL.iter().collect::<Vec<_>>(), BookingStatus::ALL);
        assert_eq!(StatusSet::ALL.iter().count(), BookingStatus::ALL.len());
        assert!(BookingStatus::ALL.iter().all(|status| StatusSet::ALL.contains(*status)));
        assert_eq!(StatusSet::NONE.iter().count(), 0);
        assert!(
            !BookingStatus::ALL
                .iter()
                .any(|status| StatusSet::NONE.contains(*status))
        );
    }

    #[rstest]
    fn a_toggle_flips_only_its_status_and_a_second_one_undoes_it(
        #[values(
            BookingStatus::Requested,
            BookingStatus::Confirmed,
            BookingStatus::Editing,
            BookingStatus::Done,
            BookingStatus::Cancelled
        )]
        status: BookingStatus,
    ) {
        let start = StatusSet::default_filter();
        let mut set = start;
        set.toggle(status);
        for other in BookingStatus::ALL {
            assert_eq!(
                set.contains(other),
                start.contains(other) != (other == status),
                "{other:?}"
            );
        }
        set.toggle(status);
        assert_eq!(set, start);
    }

    #[test]
    fn a_set_debugs_as_its_statuses() {
        assert_eq!(
            format!("{:?}", StatusSet::default_filter()),
            "{Requested, Confirmed, Editing, Done}"
        );
        assert_eq!(format!("{:?}", StatusSet::NONE), "{}");
    }

    #[test]
    fn the_set_lists_its_statuses_in_the_enums_order_whatever_order_they_were_ticked_in() {
        let set = StatusSet::of(&[
            BookingStatus::Cancelled,
            BookingStatus::Editing,
            BookingStatus::Requested,
        ]);
        assert_eq!(
            set.iter().collect::<Vec<_>>(),
            [
                BookingStatus::Requested,
                BookingStatus::Editing,
                BookingStatus::Cancelled
            ]
        );
        assert_eq!(set.iter().count(), 3);
    }

    #[rstest]
    #[case::all_takes_a_paid_one(Payment::All, true, true)]
    #[case::all_takes_an_unpaid_one(Payment::All, false, true)]
    #[case::paid_takes_a_paid_one(Payment::Paid, true, true)]
    #[case::paid_leaves_an_unpaid_one(Payment::Paid, false, false)]
    #[case::unpaid_leaves_a_paid_one(Payment::Unpaid, true, false)]
    #[case::unpaid_takes_an_unpaid_one(Payment::Unpaid, false, true)]
    fn a_payment_filter_contains_the_bookings_it_names(
        #[case] payment: Payment,
        #[case] paid: bool,
        #[case] expected: bool,
    ) {
        assert_eq!(payment.contains(paid), expected);
    }
}
