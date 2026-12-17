//! How customers are named wherever the app shows one.

use oh3_core::{Customer, CustomerId};
use rust_i18n::t;

use crate::app::directory::Directory;

/// The customer's name as the app shows it: marked if the customer was deleted.
pub(crate) fn shown_name(customer: &Customer) -> String {
    let name = customer.details.name();
    if customer.archived {
        t!("customer.deleted", name = name).into_owned()
    } else {
        name.to_owned()
    }
}

/// The name of `customer` as the app shows it; "–" when there is none or the app does not know them.
pub(crate) fn name_of(directory: &Directory, customer: Option<CustomerId>) -> String {
    customer
        .and_then(|id| directory.customer(id))
        .map_or_else(|| t!("customer.unknown").into_owned(), shown_name)
}
