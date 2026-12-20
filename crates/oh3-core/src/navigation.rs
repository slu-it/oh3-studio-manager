//! Where the user is in the app: the open page and which sidebar section is expanded.

use crate::{BookingId, BookingSummary, Customer, CustomerId, Studio, StudioId};

/// A tab of the Configuration page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigTab {
    /// Language and theme.
    Display,
    /// The entry types: their names and patterns.
    EntryTypes,
    /// The planning: how many people work.
    Planning,
    /// The backups: folder, interval and "Back up now".
    Backup,
    /// The website calendars: their folder, the last result and "Jetzt erzeugen".
    Website,
}

/// A page of the content area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Page {
    /// The start page.
    #[default]
    Overview,
    /// The list of all bookings.
    Bookings,
    /// One booking's page.
    Booking(BookingId),
    /// The list of all customers.
    Customers,
    /// One customer's page.
    Customer(CustomerId),
    /// The list of all studios.
    Studios,
    /// One studio's detail page.
    Studio(StudioId),
    /// The Configuration page on one of its tabs.
    Configuration(ConfigTab),
}

/// A sidebar entry with a submenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Studios,
    Configuration,
}

impl Page {
    /// The sidebar section the page belongs to; the Overview, the Bookings, a booking, the Customers and a customer belong
    /// to none.
    fn section(self) -> Option<Section> {
        match self {
            Page::Overview | Page::Bookings | Page::Booking(_) | Page::Customers | Page::Customer(_) => None,
            Page::Studios | Page::Studio(_) => Some(Section::Studios),
            Page::Configuration(_) => Some(Section::Configuration),
        }
    }
}

/// The open page and the expanded sidebar section (at most one: the sidebar is an accordion), and where a booking's
/// page was opened from, for its way back. Starts on the Overview with every section collapsed and the way back at the
/// Bookings; not persisted. Otherwise there is no history: the one exception is that way back (ADR 0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Navigation {
    page: Page,
    expanded: Option<Section>,
    /// [`Page::Overview`], [`Page::Bookings`], a [`Page::Customer`] or [`Page::Customers`] (what a customer's page
    /// becomes when that customer is removed or deleted); only read while a booking's page is open.
    back: Page,
}

impl Default for Navigation {
    fn default() -> Self {
        Navigation {
            page: Page::Overview,
            expanded: None,
            back: Page::Bookings,
        }
    }
}

impl Navigation {
    /// The open page.
    pub fn page(&self) -> Page {
        self.page
    }

    /// The expanded sidebar section, if any.
    pub fn expanded(&self) -> Option<Section> {
        self.expanded
    }

    /// The page a booking's way back opens: [`Page::Overview`] if the booking's page was opened from the Overview,
    /// a [`Page::Customer`] if it was opened from that customer's page (a [`Page::Customers`] once that customer is
    /// removed or deleted, [`Self::customers_changed()`]), otherwise [`Page::Bookings`]. Only meaningful while a
    /// booking's page is open.
    pub fn back(&self) -> Page {
        self.back
    }

    /// Opens `page` and expands the section it belongs to (Studios and Studio(_) → Studios; Configuration(_) →
    /// Configuration; Overview, Bookings, Booking(_), Customers and Customer(_) → none, collapsing any).
    ///
    /// Opening a booking's page also sets the way back: [`Page::Overview`] if the page open before is the Overview,
    /// that customer's page if it is a customer's page, unchanged if it is another booking's page, [`Page::Bookings`]
    /// from any other page. Opening any other page leaves the way back as it is.
    pub fn go(&mut self, page: Page) {
        if matches!(page, Page::Booking(_)) {
            match self.page {
                Page::Overview => self.back = Page::Overview,
                Page::Customer(_) => self.back = self.page,
                Page::Booking(_) => {}
                _ => self.back = Page::Bookings,
            }
        }
        self.page = page;
        self.expanded = page.section();
    }

    /// Chevron: opens `section` (collapsing the other) or closes it if open. Never changes the page.
    pub fn toggle(&mut self, section: Section) {
        self.expanded = if self.expanded == Some(section) {
            None
        } else {
            Some(section)
        };
    }

    /// After a new confirmed list: if the open page is a studio that is no longer in `studios`, opens
    /// [`Page::Studios`].
    pub fn studios_changed(&mut self, studios: &[Studio]) {
        if let Page::Studio(id) = self.page
            && !studios.iter().any(|studio| studio.id == id)
        {
            self.page = Page::Studios;
        }
    }

    /// After a new confirmed list: if the open page is a booking that is no longer in `bookings`, opens its way back
    /// ([`Self::back()`]: the Overview, a customer's page, the Customers or the Bookings); the expanded section stays
    /// as the chevrons left it.
    pub fn bookings_changed(&mut self, bookings: &[BookingSummary]) {
        if let Page::Booking(id) = self.page
            && !bookings.iter().any(|summary| summary.booking.id == id)
        {
            self.page = self.back;
        }
    }

    /// After a new confirmed list: if the open page is a customer who is no longer in `customers`, or was deleted (the
    /// list keeps those, flagged `archived`), opens [`Page::Customers`]. Likewise a way back to such a customer becomes
    /// [`Page::Customers`], whatever page is open.
    pub fn customers_changed(&mut self, customers: &[Customer]) {
        let present = |id| customers.iter().any(|customer| customer.id == id && !customer.archived);
        if let Page::Customer(id) = self.back
            && !present(id)
        {
            self.back = Page::Customers;
        }
        if let Page::Customer(id) = self.page
            && !present(id)
        {
            self.page = Page::Customers;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StudioName;
    use rstest::rstest;

    /// A fixed id, readable in test cases.
    fn id(n: u128) -> StudioId {
        StudioId(uuid::Uuid::from_u128(n))
    }

    fn booking_id(n: u128) -> BookingId {
        BookingId(uuid::Uuid::from_u128(n))
    }

    fn studio(n: u128) -> Studio {
        Studio {
            id: id(n),
            name: StudioName::parse("A").unwrap(),
            color: crate::StudioColor::default(),
        }
    }

    /// A navigation on `page` with `expanded` open, built directly (not through `go`/`toggle`).
    fn at(page: Page, expanded: Option<Section>) -> Navigation {
        at_from(page, expanded, Page::Bookings)
    }

    /// A navigation on `page` with `expanded` open and `back` as the way back of a booking.
    fn at_from(page: Page, expanded: Option<Section>, back: Page) -> Navigation {
        Navigation { page, expanded, back }
    }

    #[test]
    fn starts_on_the_overview_with_every_section_collapsed() {
        let nav = Navigation::default();

        assert_eq!((nav.page(), nav.expanded()), (Page::Overview, None));
    }

    #[rstest]
    #[case::overview_collapses_studios(Some(Section::Studios), Page::Overview, None)]
    #[case::overview_collapses_configuration(Some(Section::Configuration), Page::Overview, None)]
    #[case::bookings_collapses_studios(Some(Section::Studios), Page::Bookings, None)]
    #[case::bookings_collapses_configuration(Some(Section::Configuration), Page::Bookings, None)]
    #[case::booking_collapses_studios(Some(Section::Studios), Page::Booking(booking_id(4)), None)]
    #[case::booking_collapses_configuration(Some(Section::Configuration), Page::Booking(booking_id(4)), None)]
    #[case::customers_collapses_studios(Some(Section::Studios), Page::Customers, None)]
    #[case::customers_collapses_configuration(Some(Section::Configuration), Page::Customers, None)]
    #[case::customer_collapses_studios(Some(Section::Studios), Page::Customer(customer_id(4)), None)]
    #[case::customer_collapses_configuration(Some(Section::Configuration), Page::Customer(customer_id(4)), None)]
    #[case::studios(None, Page::Studios, Some(Section::Studios))]
    #[case::studios_from_configuration(Some(Section::Configuration), Page::Studios, Some(Section::Studios))]
    #[case::studio(None, Page::Studio(id(4)), Some(Section::Studios))]
    #[case::studio_from_configuration(Some(Section::Configuration), Page::Studio(id(4)), Some(Section::Studios))]
    #[case::configuration(None, Page::Configuration(ConfigTab::Display), Some(Section::Configuration))]
    #[case::entry_types(None, Page::Configuration(ConfigTab::EntryTypes), Some(Section::Configuration))]
    #[case::planning(None, Page::Configuration(ConfigTab::Planning), Some(Section::Configuration))]
    #[case::planning_from_studios(
        Some(Section::Studios),
        Page::Configuration(ConfigTab::Planning),
        Some(Section::Configuration)
    )]
    #[case::entry_types_from_studios(
        Some(Section::Studios),
        Page::Configuration(ConfigTab::EntryTypes),
        Some(Section::Configuration)
    )]
    #[case::configuration_from_studios(
        Some(Section::Studios),
        Page::Configuration(ConfigTab::Display),
        Some(Section::Configuration)
    )]
    fn go_opens_the_page_and_expands_its_section(
        #[case] before: Option<Section>,
        #[case] page: Page,
        #[case] expanded: Option<Section>,
    ) {
        let mut nav = at(Page::Studio(id(9)), before);

        nav.go(page);

        assert_eq!((nav.page(), nav.expanded()), (page, expanded));
    }

    #[test]
    fn the_way_back_of_a_booking_starts_at_the_bookings() {
        assert_eq!(Navigation::default().back(), Page::Bookings);
    }

    #[rstest]
    #[case::from_the_overview(Page::Overview, Page::Bookings, Page::Overview)]
    #[case::from_the_bookings(Page::Bookings, Page::Overview, Page::Bookings)]
    #[case::from_the_customers(Page::Customers, Page::Overview, Page::Bookings)]
    #[case::from_a_customer(Page::Customer(customer_id(4)), Page::Overview, Page::Customer(customer_id(4)))]
    #[case::from_a_customer_after_the_bookings(
        Page::Customer(customer_id(4)),
        Page::Bookings,
        Page::Customer(customer_id(4))
    )]
    #[case::from_the_studios(Page::Studios, Page::Overview, Page::Bookings)]
    #[case::from_the_studios_after_a_customer(Page::Studios, Page::Customer(customer_id(4)), Page::Bookings)]
    #[case::from_the_customers_after_a_customer(Page::Customers, Page::Customer(customer_id(4)), Page::Bookings)]
    #[case::from_the_overview_after_a_customer(Page::Overview, Page::Customer(customer_id(4)), Page::Overview)]
    #[case::from_a_booking_that_came_from_a_customer(
        Page::Booking(booking_id(5)),
        Page::Customer(customer_id(4)),
        Page::Customer(customer_id(4))
    )]
    #[case::from_a_studio(Page::Studio(id(4)), Page::Overview, Page::Bookings)]
    #[case::from_the_configuration(Page::Configuration(ConfigTab::Display), Page::Overview, Page::Bookings)]
    #[case::from_the_planning(Page::Configuration(ConfigTab::Planning), Page::Overview, Page::Bookings)]
    #[case::from_a_booking_that_came_from_the_overview(Page::Booking(booking_id(5)), Page::Overview, Page::Overview)]
    #[case::from_a_booking_that_came_from_the_bookings(Page::Booking(booking_id(5)), Page::Bookings, Page::Bookings)]
    fn a_booking_opened_remembers_where_it_came_from(
        #[case] before: Page,
        #[case] back_before: Page,
        #[case] expected: Page,
    ) {
        let mut nav = at_from(before, None, back_before);

        nav.go(Page::Booking(booking_id(4)));

        assert_eq!(nav.back(), expected);
    }

    #[rstest]
    #[case::overview(Page::Overview)]
    #[case::bookings(Page::Bookings)]
    #[case::customers(Page::Customers)]
    #[case::studios(Page::Studios)]
    fn the_way_back_stays_while_other_pages_open(#[case] page: Page) {
        let mut nav = at_from(Page::Booking(booking_id(5)), None, Page::Overview);

        nav.go(page);
        nav.toggle(Section::Studios);

        assert_eq!(nav.back(), Page::Overview);
    }

    #[rstest]
    #[case::opens_studios(None, Section::Studios, Some(Section::Studios))]
    #[case::opens_configuration(None, Section::Configuration, Some(Section::Configuration))]
    #[case::closes_studios(Some(Section::Studios), Section::Studios, None)]
    #[case::closes_configuration(Some(Section::Configuration), Section::Configuration, None)]
    #[case::switches_to_studios(Some(Section::Configuration), Section::Studios, Some(Section::Studios))]
    #[case::switches_to_configuration(Some(Section::Studios), Section::Configuration, Some(Section::Configuration))]
    fn toggle_opens_closes_or_switches_without_changing_the_page(
        #[case] before: Option<Section>,
        #[case] section: Section,
        #[case] expanded: Option<Section>,
    ) {
        let page = Page::Configuration(ConfigTab::Display);
        let mut nav = at(page, before);

        nav.toggle(section);

        assert_eq!((nav.page(), nav.expanded()), (page, expanded));
    }

    #[rstest]
    #[case::open_studio_missing(Page::Studio(id(2)), &[1, 3], Page::Studios)]
    #[case::open_studio_present(Page::Studio(id(3)), &[1, 3], Page::Studio(id(3)))]
    #[case::empty_list_on_a_studio(Page::Studio(id(3)), &[], Page::Studios)]
    #[case::overview(Page::Overview, &[], Page::Overview)]
    #[case::bookings(Page::Bookings, &[], Page::Bookings)]
    #[case::customers(Page::Customers, &[], Page::Customers)]
    #[case::configuration(Page::Configuration(ConfigTab::Display), &[], Page::Configuration(ConfigTab::Display))]
    #[case::planning(Page::Configuration(ConfigTab::Planning), &[], Page::Configuration(ConfigTab::Planning))]
    fn a_deleted_open_studio_opens_the_studios_page(#[case] page: Page, #[case] ids: &[u128], #[case] expected: Page) {
        let studios: Vec<Studio> = ids.iter().map(|&n| studio(n)).collect();
        let mut nav = at(page, Some(Section::Studios));

        nav.studios_changed(&studios);

        assert_eq!(nav.page(), expected);
    }

    /// The booking `n`, without entries.
    fn booking(n: u128) -> BookingSummary {
        BookingSummary {
            booking: crate::Booking {
                id: booking_id(n),
                customer: crate::CustomerId(uuid::Uuid::from_u128(1)),
                day: jiff::civil::date(2026, 12, 16),
                status: crate::BookingStatus::Confirmed,
                paid: false,
                details: crate::BookingInfo::default(),
            },
            entries: Vec::new(),
        }
    }

    #[rstest]
    #[case::missing_from_the_bookings(Page::Booking(booking_id(2)), Page::Bookings, &[1, 3], Page::Bookings, None)]
    #[case::missing_from_the_overview(Page::Booking(booking_id(2)), Page::Overview, &[1, 3], Page::Overview, None)]
    #[case::present_from_the_bookings(Page::Booking(booking_id(3)), Page::Bookings, &[1, 3], Page::Booking(booking_id(3)), None)]
    #[case::present_from_the_overview(Page::Booking(booking_id(3)), Page::Overview, &[1, 3], Page::Booking(booking_id(3)), None)]
    #[case::empty_list_from_the_overview(Page::Booking(booking_id(3)), Page::Overview, &[], Page::Overview, None)]
    #[case::empty_list_from_the_bookings(Page::Booking(booking_id(3)), Page::Bookings, &[], Page::Bookings, None)]
    #[case::expanded_section_kept_when_gone(Page::Booking(booking_id(2)), Page::Overview, &[1], Page::Overview, Some(Section::Studios))]
    #[case::expanded_section_kept_when_present(Page::Booking(booking_id(2)), Page::Overview, &[2], Page::Booking(booking_id(2)), Some(Section::Studios))]
    #[case::missing_from_a_customer(Page::Booking(booking_id(2)), Page::Customer(customer_id(7)), &[1, 3], Page::Customer(customer_id(7)), None)]
    #[case::present_from_a_customer(Page::Booking(booking_id(3)), Page::Customer(customer_id(7)), &[1, 3], Page::Booking(booking_id(3)), None)]
    #[case::missing_from_the_customers_after_the_customer_went(Page::Booking(booking_id(2)), Page::Customers, &[1], Page::Customers, None)]
    #[case::bookings(Page::Bookings, Page::Overview, &[], Page::Bookings, None)]
    #[case::overview(Page::Overview, Page::Overview, &[], Page::Overview, None)]
    #[case::studio_with_the_same_number(Page::Studio(id(3)), Page::Overview, &[], Page::Studio(id(3)), None)]
    fn an_open_booking_that_is_gone_opens_the_page_it_came_from(
        #[case] page: Page,
        #[case] back: Page,
        #[case] ids: &[u128],
        #[case] expected: Page,
        #[case] expanded: Option<Section>,
    ) {
        let bookings: Vec<BookingSummary> = ids.iter().map(|&n| booking(n)).collect();
        let mut nav = at_from(page, expanded, back);

        nav.bookings_changed(&bookings);

        assert_eq!((nav.page(), nav.expanded(), nav.back()), (expected, expanded, back));
    }

    fn customer_id(n: u128) -> CustomerId {
        CustomerId(uuid::Uuid::from_u128(n))
    }

    /// The customer `n`, deleted if `archived`.
    fn customer(n: u128, archived: bool) -> Customer {
        let raw = crate::RawCustomer {
            name: "Anna".to_owned(),
            ..crate::RawCustomer::default()
        };
        Customer {
            id: customer_id(n),
            details: crate::CustomerDetails::parse(&raw).unwrap(),
            archived,
        }
    }

    #[rstest]
    #[case::open_customer_deleted(Page::Customer(customer_id(2)), &[(1, false), (2, true)], Page::Customers)]
    #[case::open_customer_missing(Page::Customer(customer_id(2)), &[(1, false)], Page::Customers)]
    #[case::open_customer_present(Page::Customer(customer_id(2)), &[(1, true), (2, false)], Page::Customer(customer_id(2)))]
    #[case::empty_list_on_a_customer(Page::Customer(customer_id(2)), &[], Page::Customers)]
    #[case::customers(Page::Customers, &[], Page::Customers)]
    #[case::deleted_customer_on_the_customers_page(Page::Customers, &[(1, true)], Page::Customers)]
    #[case::overview(Page::Overview, &[(1, true)], Page::Overview)]
    #[case::booking_of_a_deleted_customer(Page::Booking(booking_id(1)), &[(1, true)], Page::Booking(booking_id(1)))]
    fn an_open_customer_who_is_gone_or_deleted_opens_the_customers_page(
        #[case] page: Page,
        #[case] customers: &[(u128, bool)],
        #[case] expected: Page,
    ) {
        let customers: Vec<Customer> = customers.iter().map(|&(n, archived)| customer(n, archived)).collect();
        let mut nav = at(page, None);

        nav.customers_changed(&customers);

        assert_eq!((nav.page(), nav.expanded()), (expected, None));
    }

    #[rstest]
    #[case::origin_deleted(Page::Booking(booking_id(1)), &[(7, true)], Page::Customers)]
    #[case::origin_missing(Page::Booking(booking_id(1)), &[(8, false)], Page::Customers)]
    #[case::origin_missing_from_an_empty_list(Page::Booking(booking_id(1)), &[], Page::Customers)]
    #[case::origin_missing_on_another_page(Page::Studios, &[(8, false)], Page::Customers)]
    #[case::origin_present(Page::Booking(booking_id(1)), &[(7, false), (8, true)], Page::Customer(customer_id(7)))]
    #[case::another_customer_missing(Page::Studios, &[(7, false)], Page::Customer(customer_id(7)))]
    fn a_gone_or_deleted_origin_customer_turns_the_way_back_into_the_customers(
        #[case] page: Page,
        #[case] customers: &[(u128, bool)],
        #[case] expected: Page,
    ) {
        let customers: Vec<Customer> = customers.iter().map(|&(n, archived)| customer(n, archived)).collect();
        let mut nav = at_from(page, None, Page::Customer(customer_id(7)));

        nav.customers_changed(&customers);

        assert_eq!((nav.page(), nav.back()), (page, expected));
    }

    #[rstest]
    #[case::overview(Page::Overview)]
    #[case::bookings(Page::Bookings)]
    fn the_way_back_to_the_overview_or_bookings_ignores_the_customers(#[case] back: Page) {
        let mut nav = at_from(Page::Booking(booking_id(1)), None, back);

        nav.customers_changed(&[]);

        assert_eq!(nav.back(), back);
    }
}
