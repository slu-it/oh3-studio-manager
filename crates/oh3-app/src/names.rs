//! How customers and studios are named wherever the app shows one.

use std::borrow::Cow;

use oh3_core::{Customer, CustomerId, Studio, StudioId};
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

/// The name of the studio `id` in `studios`; "–" for one the app does not know.
pub(crate) fn studio_name(studios: &[Studio], id: StudioId) -> Cow<'_, str> {
    let studio = studios.iter().find(|studio| studio.id == id);
    studio.map_or_else(|| t!("entry.studio_none"), |studio| studio.name.as_str().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{id, studio};

    #[test]
    fn a_studio_is_named_by_its_id_and_an_unknown_one_by_a_dash() {
        rust_i18n::set_locale("de");
        let studios = [studio(1, "A"), studio(2, "B")];

        assert_eq!([2, 3].map(|n| studio_name(&studios, id(n))), ["B", "–"]);
    }
}
