//! How a booking's data is written: the entry sheet and the booking's page use it.

use rust_i18n::t;

/// "4 Personen" / "4 people".
pub(crate) fn people(count: u16) -> String {
    if count == 1 {
        t!("booking.people_one").into_owned()
    } else {
        t!("booking.people_many", count = count).into_owned()
    }
}
