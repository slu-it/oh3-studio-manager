//! Tests of the rows' filter, order and cache.

use super::*;
use crate::test_support::{booked, customer, customer_id};
use crate::widgets::table::Direction::{Ascending, Descending};
use jiff::civil::date;
use oh3_core::BookingStatus;
use oh3_core::Customer;
use rstest::rstest;

/// The rows of `customers` without any bookings.
fn plain(customers: &[Customer], query: &str, sort: Sort<Column>) -> Vec<usize> {
    visible_rows(customers, &HashMap::new(), query, sort)
}

/// The names of `rows` of `customers`, in order.
fn names<'a>(customers: &'a [Customer], rows: &[usize]) -> Vec<&'a str> {
    rows.iter().map(|at| customers[*at].details.name()).collect()
}

fn sorted(customers: &[Customer], column: Column, direction: crate::widgets::table::Direction) -> Vec<&str> {
    names(customers, &plain(customers, "", Sort { column, direction }))
}

#[test]
fn archived_customers_never_appear() {
    let mut gone = customer(2, "Bert", "", "");
    gone.archived = true;
    let customers = [customer(1, "Anna", "", ""), gone, customer(3, "Cleo", "", "")];

    assert_eq!(names(&customers, &plain(&customers, "", BY_NAME)), ["Anna", "Cleo"]);
}

#[rstest]
#[case::name_ignoring_case("ANNA", &["Anna Weber"])]
#[case::an_umlaut("ärzte", &["Ärzte Nord"])]
#[case::email("example.org", &["Bert Braun"])]
#[case::every_word_in_some_field("weber example", &["Anna Weber"])]
#[case::phone_as_a_phone_in_other_grouping("170-123", &["Cleo Claus"])]
#[case::phone_with_its_leading_zero("0170", &["Cleo Claus"])]
#[case::nothing("zzz", &[])]
#[case::blank("   ", &["Anna Weber", "Bert Braun", "Cleo Claus", "Ärzte Nord"])]
fn the_search_matches_name_and_email_as_text_and_the_phone_as_a_phone(#[case] query: &str, #[case] found: &[&str]) {
    let customers = [
        customer(1, "Anna Weber", "anna@example.com", ""),
        customer(2, "Bert Braun", "bert@example.org", ""),
        customer(3, "Cleo Claus", "", "0170 1234567"),
        customer(4, "Ärzte Nord", "", ""),
    ];

    let mut rows = names(&customers, &plain(&customers, query, BY_NAME));
    rows.sort_unstable();
    let mut found = found.to_vec();
    found.sort_unstable();

    assert_eq!(rows, found);
}

#[test]
fn a_phone_search_needs_three_digits_and_skips_customers_without_a_phone() {
    let customers = [customer(1, "Anna", "", "0170 1234567"), customer(2, "Bert", "", "")];

    assert_eq!(plain(&customers, "123", BY_NAME), [0]);
    assert_eq!(
        plain(&customers, "12", BY_NAME),
        Vec::<usize>::new(),
        "two digits: too few for a phone"
    );
}

#[rstest]
#[case::ascending(Ascending, &["Arzt", "Ärzte", "Auto", "Zoe"])]
#[case::descending(Descending, &["Zoe", "Auto", "Ärzte", "Arzt"])]
fn names_sort_ignoring_case_and_umlauts(#[case] direction: crate::widgets::table::Direction, #[case] order: &[&str]) {
    let customers = [
        customer(1, "Zoe", "", ""),
        customer(2, "Auto", "", ""),
        customer(3, "Ärzte", "", ""),
        customer(4, "Arzt", "", ""),
    ];

    assert_eq!(sorted(&customers, Column::Name, direction), order);
}

#[rstest]
#[case::ascending(Ascending, &["Anna", "Cleo", "Bert", "Dora"])]
#[case::descending(Descending, &["Cleo", "Anna", "Bert", "Dora"])]
fn empty_values_come_last_in_both_directions(
    #[case] direction: crate::widgets::table::Direction,
    #[case] order: &[&str],
) {
    let customers = [
        customer(1, "Anna", "a@example.com", ""),
        customer(2, "Bert", "", ""),
        customer(3, "Cleo", "c@example.com", ""),
        customer(4, "Dora", "", ""),
    ];

    assert_eq!(sorted(&customers, Column::Email, direction), order);
}

#[rstest]
#[case::by_email(Column::Email, &["Cleo", "Anna", "Dora"])]
#[case::by_phone(Column::Phone, &["Dora", "Cleo", "Anna"])]
fn every_column_sorts_by_its_own_text(#[case] column: Column, #[case] order: &[&str]) {
    let customers = [
        customer(1, "Anna", "b@example.com", "0300"),
        customer(2, "Cleo", "a@example.com", "0200"),
        customer(3, "Dora", "c@example.com", "0100"),
    ];

    assert_eq!(sorted(&customers, column, Ascending), order);
}

#[rstest]
#[case::ascending(Ascending)]
#[case::descending(Descending)]
fn equal_texts_keep_the_order_of_the_ids_in_both_directions(#[case] direction: crate::widgets::table::Direction) {
    let customers = [
        customer(9, "Anna", "nine@example.com", ""),
        customer(2, "anna", "two@example.com", ""),
        customer(5, "Anna", "five@example.com", ""),
    ];

    let rows = plain(
        &customers,
        "",
        Sort {
            column: Column::Name,
            direction,
        },
    );

    assert_eq!(rows, [1, 2, 0], "ids 2, 5, 9");
}

const BY_EMAIL_DESCENDING: Sort<Column> = Sort {
    column: Column::Email,
    direction: Descending,
};

/// A directory of `customers` and no bookings.
fn directory(customers: Vec<Customer>) -> Directory {
    Directory::of_customers(customers)
}

const BY_BOOKINGS: Sort<Column> = Sort {
    column: Column::Bookings,
    direction: Ascending,
};

#[test]
fn the_rows_are_worked_out_once_while_nothing_changed() {
    let list = directory(vec![customer(1, "Anna", "", ""), customer(2, "Bert", "", "")]);
    let mut cache = RowCache::default();

    let first = cache.rows(&list, "an", BY_NAME).to_vec();
    let second = cache.rows(&list, "an", BY_NAME).to_vec();

    assert_eq!((first, second, cache.computed()), (vec![0], vec![0], 1));
}

#[rstest]
#[case::another_search("be", BY_NAME)]
#[case::another_sort("an", BY_EMAIL_DESCENDING)]
fn the_rows_are_worked_out_again_when_the_search_or_the_sort_changed(#[case] query: &str, #[case] sort: Sort<Column>) {
    let list = directory(vec![customer(1, "Anna", "", ""), customer(2, "Bert", "", "")]);
    let mut cache = RowCache::default();
    cache.rows(&list, "an", BY_NAME);

    let rows = cache.rows(&list, query, sort).to_vec();

    assert_eq!(
        (rows, cache.computed()),
        (visible_rows(list.customers(), &HashMap::new(), query, sort), 2)
    );
}

#[test]
fn a_new_list_shows_in_the_rows_although_search_and_sort_stayed() {
    let mut list = directory(vec![customer(1, "Anna", "", "")]);
    let mut cache = RowCache::default();
    cache.rows(&list, "", BY_NAME);

    list.replace_customers(vec![customer(1, "Anna", "", ""), customer(2, "Bert", "", "")]);
    let rows = cache.rows(&list, "", BY_NAME).to_vec();

    assert_eq!((rows, cache.computed()), (vec![0, 1], 2));
}

/// Anna (2) with a confirmed, an editing and a cancelled booking, Bert (3) with one done, Cleo (1) with none: the ids run
/// against the names.
fn with_bookings() -> Directory {
    Directory::of(
        vec![
            customer(2, "Anna", "", ""),
            customer(3, "Bert", "", ""),
            customer(1, "Cleo", "", ""),
        ],
        vec![
            booked(1, 2, date(2026, 12, 18), BookingStatus::Confirmed, "", ""),
            booked(2, 2, date(2026, 12, 19), BookingStatus::Editing, "", ""),
            booked(3, 2, date(2026, 12, 20), BookingStatus::Cancelled, "", ""),
            booked(4, 3, date(2026, 12, 21), BookingStatus::Done, "", ""),
        ],
    )
}

#[test]
fn a_customers_count_is_their_bookings_that_are_not_cancelled_and_nothing_for_another_customers() {
    let list = with_bookings();
    let mut cache = RowCache::default();
    let (_, counts) = cache.rows_and_counts(&list, "", BY_NAME);

    let counts: Vec<u32> = [2, 3, 1, 4]
        .map(|n| counts.get(&customer_id(n)).copied().unwrap_or(0))
        .to_vec();

    assert_eq!(counts, [2, 1, 0, 0], "Anna, Bert, Cleo and nobody");
}

#[rstest]
#[case::fewest_first(Ascending, &["Cleo", "Bert", "Anna"])]
#[case::most_first(Descending, &["Anna", "Bert", "Cleo"])]
fn the_bookings_column_sorts_by_count(#[case] direction: crate::widgets::table::Direction, #[case] order: &[&str]) {
    let list = with_bookings();
    let mut cache = RowCache::default();

    let rows = cache
        .rows(
            &list,
            "",
            Sort {
                column: Column::Bookings,
                direction,
            },
        )
        .to_vec();

    assert_eq!(names(list.customers(), &rows), order);
}

#[rstest]
#[case::ascending(Ascending)]
#[case::descending(Descending)]
fn equal_counts_are_ordered_by_name_in_both_directions_then_id(#[case] direction: crate::widgets::table::Direction) {
    // Names and ids run against each other: by name it is anna (4), Anna (9), Bert (2), Cleo (1); the two Annas tie.
    let list = Directory::of(
        vec![
            customer(2, "Bert", "", ""),
            customer(9, "Anna", "", ""),
            customer(1, "Cleo", "", ""),
            customer(4, "anna", "", ""),
        ],
        [2, 9, 1, 4]
            .map(|n| booked(n, n, date(2026, 12, 18), BookingStatus::Confirmed, "", ""))
            .to_vec(),
    );
    let mut cache = RowCache::default();

    let rows = cache
        .rows(
            &list,
            "",
            Sort {
                column: Column::Bookings,
                direction,
            },
        )
        .to_vec();

    assert_eq!(names(list.customers(), &rows), ["anna", "Anna", "Bert", "Cleo"]);
    assert_eq!(rows, [3, 1, 0, 2], "ids 4, 9, 2, 1");
}

#[rstest]
#[case::a_new_bookings_list(true, 2)]
#[case::the_same_one(false, 1)]
fn the_rows_are_worked_out_again_for_a_new_bookings_list_and_not_for_the_same(
    #[case] changed: bool,
    #[case] computed: u32,
) {
    let mut list = with_bookings();
    let mut cache = RowCache::default();
    cache.rows(&list, "", BY_BOOKINGS);

    if changed {
        list.replace_bookings(vec![booked(1, 1, date(2026, 12, 18), BookingStatus::Confirmed, "", "")]);
    }
    let (rows, counts) = cache.rows_and_counts(&list, "", BY_BOOKINGS);
    let (rows, cleo) = (rows.to_vec(), counts.get(&customer_id(1)).copied());

    assert_eq!(cache.computed(), computed);
    if changed {
        assert_eq!(
            (cleo, rows),
            (Some(1), vec![0, 1, 2]),
            "Cleo counts now, equal counts by name"
        );
    }
}
