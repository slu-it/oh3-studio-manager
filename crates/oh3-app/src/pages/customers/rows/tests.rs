//! Tests of the rows' filter, order and cache.

use super::*;
use crate::test_support::customer;
use crate::widgets::table::Direction::{Ascending, Descending};
use oh3_core::Customer;
use rstest::rstest;

const BY_NAME: Sort<Column> = Sort {
    column: Column::Name,
    direction: Ascending,
};

/// The names of `rows` of `customers`, in order.
fn names<'a>(customers: &'a [Customer], rows: &[usize]) -> Vec<&'a str> {
    rows.iter().map(|at| customers[*at].details.name()).collect()
}

fn sorted(customers: &[Customer], column: Column, direction: crate::widgets::table::Direction) -> Vec<&str> {
    names(customers, &visible_rows(customers, "", Sort { column, direction }))
}

#[test]
fn archived_customers_never_appear() {
    let mut gone = customer(2, "Bert", "", "");
    gone.archived = true;
    let customers = [customer(1, "Anna", "", ""), gone, customer(3, "Cleo", "", "")];

    assert_eq!(
        names(&customers, &visible_rows(&customers, "", BY_NAME)),
        ["Anna", "Cleo"]
    );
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

    let mut rows = names(&customers, &visible_rows(&customers, query, BY_NAME));
    rows.sort_unstable();
    let mut found = found.to_vec();
    found.sort_unstable();

    assert_eq!(rows, found);
}

#[test]
fn a_phone_search_needs_three_digits_and_skips_customers_without_a_phone() {
    let customers = [customer(1, "Anna", "", "0170 1234567"), customer(2, "Bert", "", "")];

    assert_eq!(visible_rows(&customers, "123", BY_NAME), [0]);
    assert_eq!(
        visible_rows(&customers, "12", BY_NAME),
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

    let rows = visible_rows(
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

#[test]
fn the_rows_are_worked_out_once_while_nothing_changed() {
    let customers = [customer(1, "Anna", "", ""), customer(2, "Bert", "", "")];
    let mut cache = RowCache::default();

    let first = cache.rows(1, &customers, "an", BY_NAME).to_vec();
    let second = cache.rows(1, &customers, "an", BY_NAME).to_vec();

    assert_eq!((first, second, cache.computed()), (vec![0], vec![0], 1));
}

#[rstest]
#[case::a_new_list(2, "an", BY_NAME)]
#[case::another_search(1, "be", BY_NAME)]
#[case::another_sort(1, "an", BY_EMAIL_DESCENDING)]
fn the_rows_are_worked_out_again_when_the_list_the_search_or_the_sort_changed(
    #[case] generation: u64,
    #[case] query: &str,
    #[case] sort: Sort<Column>,
) {
    let customers = [customer(1, "Anna", "", ""), customer(2, "Bert", "", "")];
    let mut cache = RowCache::default();
    cache.rows(1, &customers, "an", BY_NAME);

    let rows = cache.rows(generation, &customers, query, sort).to_vec();

    assert_eq!((rows, cache.computed()), (visible_rows(&customers, query, sort), 2));
}

#[test]
fn a_new_list_shows_in_the_rows_although_search_and_sort_stayed() {
    let mut cache = RowCache::default();
    cache.rows(1, &[customer(1, "Anna", "", "")], "", BY_NAME);

    let rows = cache.rows(
        2,
        &[customer(1, "Anna", "", ""), customer(2, "Bert", "", "")],
        "",
        BY_NAME,
    );

    assert_eq!(rows, [0, 1]);
}
