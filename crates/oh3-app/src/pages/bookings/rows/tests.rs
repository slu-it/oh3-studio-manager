//! The rows' rules: which bookings show, in which order, and what their cells say.

use super::*;
use jiff::civil::date;
use oh3_core::{BookingInfo, BookingStatus, EntryId, Quarter, RawBooking, TimeRange};
use oh3_ui::booking_status::{Payment, StatusSet};
use oh3_ui::test_support::{booking, customer, id, studio, with_entry};
use oh3_ui::widgets::table::Direction::{Ascending, Descending};
use rstest::rstest;

const TODAY: Date = date(2026, 12, 16);

fn day(d: i8) -> Date {
    date(2026, 12, d)
}

/// The booking `n` of customer 1 on December `d`, with `title`, `note` and `people` (all may be empty).
fn on(n: u128, d: i8, title: &str, note: &str, people: &str) -> BookingSummary {
    let mut summary = booking(n, 1, day(d));
    summary.booking.details = BookingInfo::parse(&RawBooking {
        title: title.to_owned(),
        note: note.to_owned(),
        people: people.to_owned(),
    })
    .unwrap();
    summary
}

fn with_status(mut summary: BookingSummary, status: BookingStatus) -> BookingSummary {
    summary.booking.status = status;
    summary
}

fn of_customer(mut summary: BookingSummary, customer: u128) -> BookingSummary {
    summary.booking.customer = oh3_ui::test_support::customer_id(customer);
    summary
}

fn directory(bookings: Vec<BookingSummary>) -> Directory {
    Directory::of(
        vec![
            customer(1, "Anna Weber", "", ""),
            customer(2, "Ärzte Nord", "", ""),
            customer(3, "Bert Braun", "Bert@Example.com", "030 555 12"),
        ],
        bookings,
    )
}

fn listing(period: Period) -> Listing {
    Listing {
        period,
        ..Listing::default()
    }
}

const BY_DATE: Sort<Column> = Sort {
    column: Column::Date,
    direction: Ascending,
};

/// The numbers of the bookings in the rows.
fn shown(directory: &Directory, today: Date, listing: &Listing, sort: Sort<Column>) -> Vec<u128> {
    visible_rows(directory, today, listing, sort)
        .into_iter()
        .map(|at| directory.bookings()[at].booking.id.0.as_u128())
        .collect()
}

fn by(column: Column, direction: oh3_ui::widgets::table::Direction) -> Sort<Column> {
    Sort { column, direction }
}

#[rstest]
#[case::upcoming(Period::Upcoming, &[3, 4, 5])]
#[case::past(Period::Past, &[1, 2])]
#[case::all(Period::All, &[1, 2, 3, 4, 5])]
fn the_period_picks_the_bookings_by_their_day_against_today(#[case] period: Period, #[case] expected: &[u128]) {
    // Today's booking is upcoming, yesterday's is past.
    let list = directory(vec![
        booking(1, 1, day(1)),
        booking(2, 1, day(15)),
        booking(3, 1, day(16)),
        booking(4, 1, day(17)),
        booking(5, 1, date(2027, 1, 3)),
    ]);

    assert_eq!(shown(&list, TODAY, &listing(period), BY_DATE), expected);
}

#[test]
fn the_period_follows_today_past_midnight() {
    let list = directory(vec![booking(1, 1, day(16)), booking(2, 1, day(17))]);
    let upcoming = listing(Period::Upcoming);

    assert_eq!(shown(&list, day(16), &upcoming, BY_DATE), [1, 2], "on the 16th");
    assert_eq!(shown(&list, day(17), &upcoming, BY_DATE), [2], "on the 17th");
    assert_eq!(
        shown(&list, day(17), &listing(Period::Past), BY_DATE),
        [1],
        "past on the 17th"
    );
}

#[rstest]
#[case::upcoming(Period::Upcoming, Column::Date, Ascending)]
#[case::past(Period::Past, Column::Date, Descending)]
#[case::all(Period::All, Column::Date, Ascending)]
fn each_period_starts_in_its_order(
    #[case] period: Period,
    #[case] column: Column,
    #[case] direction: oh3_ui::widgets::table::Direction,
) {
    assert_eq!(period.sort(), Sort { column, direction });
}

#[test]
fn the_past_in_its_order_has_the_newest_day_first() {
    let list = directory(vec![
        booking(1, 1, day(1)),
        booking(2, 1, day(15)),
        booking(3, 1, day(9)),
    ]);
    let past = listing(Period::Past);

    assert_eq!(shown(&list, TODAY, &past, Period::Past.sort()), [2, 3, 1]);
}

#[test]
fn a_customers_listing_keeps_their_bookings_only_and_otherwise_every_customers_show() {
    let list = directory(vec![
        of_customer(booking(1, 1, day(1)), 2),
        booking(2, 1, day(20)),
        of_customer(booking(3, 1, day(10)), 2),
        of_customer(booking(4, 1, day(5)), 3),
    ]);
    let of = |customer| Listing {
        customer,
        ..listing(Period::All)
    };
    let customer = oh3_ui::test_support::customer_id;

    assert_eq!(shown(&list, TODAY, &of(Some(customer(2))), BY_DATE), [1, 3]);
    assert_eq!(shown(&list, TODAY, &of(Some(customer(1))), BY_DATE), [2]);
    assert_eq!(shown(&list, TODAY, &of(Some(customer(9))), BY_DATE), Vec::<u128>::new());
    assert_eq!(shown(&list, TODAY, &of(None), BY_DATE), [1, 4, 3, 2]);
}

#[rstest]
#[case::the_bookings_pages_start_hides_the_cancelled(StatusSet::default_filter(), &[1, 3, 4])]
#[case::cancelled_ticked_too(StatusSet::of(&[BookingStatus::Requested, BookingStatus::Editing, BookingStatus::Cancelled]), &[1, 2, 3, 4])]
#[case::cancelled_alone(StatusSet::of(&[BookingStatus::Cancelled]), &[2])]
#[case::editing_alone(StatusSet::of(&[BookingStatus::Editing]), &[1, 3])]
#[case::none_ticked_hides_all(StatusSet::NONE, &[])]
#[case::all(StatusSet::ALL, &[1, 2, 3, 4])]
fn the_status_filter_keeps_the_ticked_statuses_only(#[case] status: StatusSet, #[case] expected: &[u128]) {
    let list = directory(vec![
        with_status(booking(1, 1, day(20)), BookingStatus::Editing),
        with_status(booking(2, 1, day(21)), BookingStatus::Cancelled),
        with_status(booking(3, 1, day(22)), BookingStatus::Editing),
        with_status(booking(4, 1, day(23)), BookingStatus::Requested),
    ]);
    let listing = Listing {
        status,
        ..listing(Period::All)
    };

    assert_eq!(shown(&list, TODAY, &listing, BY_DATE), expected);
}

fn with_paid(mut summary: BookingSummary, paid: bool) -> BookingSummary {
    summary.booking.paid = paid;
    summary
}

#[test]
fn a_default_listing_has_no_payment_filter() {
    assert_eq!(Listing::default().payment, Payment::All);
}

#[rstest]
#[case::all(Payment::All, &[1, 2, 3])]
#[case::paid(Payment::Paid, &[1, 3])]
#[case::unpaid(Payment::Unpaid, &[2])]
fn the_payment_filter_alone_decides_by_the_paid_flag(#[case] payment: Payment, #[case] expected: &[u128]) {
    // Every booking is in the period and has a ticked status, so that only the payment can leave one out.
    let list = directory(vec![
        with_paid(booking(1, 1, day(20)), true),
        with_paid(booking(2, 1, day(21)), false),
        with_paid(booking(3, 1, day(22)), true),
    ]);
    let listing = Listing {
        payment,
        ..listing(Period::All)
    };

    assert_eq!(shown(&list, TODAY, &listing, BY_DATE), expected);
}

#[test]
fn the_paid_column_sorts_unpaid_first_ascending_and_ties_go_by_day_then_first_start_then_id() {
    let list = directory(vec![
        with_paid(booking(1, 1, day(20)), true),
        with_paid(booking(2, 1, day(22)), false),
        with_paid(with_entry(booking(3, 1, day(20)), 1, 12, 13), false),
        with_paid(with_entry(booking(4, 1, day(20)), 1, 8, 9), false),
        with_paid(booking(5, 1, day(19)), true),
    ]);
    let all = listing(Period::All);

    // Unpaid: the 20th (the earlier entry first), then the 22nd; paid: the 19th, then the 20th.
    assert_eq!(shown(&list, TODAY, &all, by(Column::Paid, Ascending)), [4, 3, 2, 5, 1]);
    // Descending turns paid and unpaid around, not the ties.
    assert_eq!(shown(&list, TODAY, &all, by(Column::Paid, Descending)), [5, 1, 4, 3, 2]);
}

#[test]
fn a_default_listing_has_every_status() {
    assert_eq!(Listing::default().status, StatusSet::ALL);
}

#[rstest]
#[case::customer_name("weber", &[1, 4])]
#[case::customer_name_ignoring_case_and_umlaut_words("ÄRZTE", &[2])]
#[case::customer_name_without_the_umlaut("arzte", &[2])]
#[case::customer_email_ignoring_case("BERT@EXAMPLE", &[3])]
#[case::customer_phone_by_its_digits("030-55512", &[3])]
#[case::title("hochzeit", &[3])]
#[case::note("Rechnung", &[4])]
#[case::every_word_in_some_field("anna hochzeit", &[])]
#[case::words_in_different_fields("weber rechnung", &[4])]
#[case::nothing_found("zzz", &[])]
#[case::a_blank_query_finds_all("  ", &[1, 2, 3, 4])]
fn the_search_looks_at_the_customers_name_email_and_phone_the_title_and_the_note(
    #[case] query: &str,
    #[case] expected: &[u128],
) {
    let list = directory(vec![
        booking(1, 1, day(20)),
        of_customer(booking(2, 1, day(21)), 2),
        of_customer(on(3, 22, "Hochzeit", "", ""), 3),
        on(4, 23, "", "Rechnung folgt", ""),
    ]);
    let search = Listing {
        query: query.to_owned(),
        ..listing(Period::All)
    };

    assert_eq!(shown(&list, TODAY, &search, BY_DATE), expected);
}

#[test]
fn period_status_and_search_combine_and_the_search_also_finds_a_deleted_customer() {
    let mut gone = customer(2, "Dora Gone", "", "");
    gone.archived = true;
    let list = Directory::of(
        vec![customer(1, "Anna Weber", "", ""), gone],
        vec![
            booking(1, 1, day(20)),
            of_customer(booking(2, 1, day(1)), 2),
            of_customer(booking(3, 1, day(21)), 2),
            with_status(of_customer(booking(4, 1, day(22)), 2), BookingStatus::Editing),
        ],
    );
    let all_dora = Listing {
        query: "dora".to_owned(),
        ..listing(Period::All)
    };
    let upcoming_dora = Listing {
        query: "dora".to_owned(),
        ..listing(Period::Upcoming)
    };
    let upcoming_editing_dora = Listing {
        status: StatusSet::of(&[BookingStatus::Editing]),
        ..upcoming_dora.clone()
    };

    assert_eq!(shown(&list, TODAY, &all_dora, BY_DATE), [2, 3, 4]);
    assert_eq!(shown(&list, TODAY, &upcoming_dora, BY_DATE), [3, 4]);
    assert_eq!(shown(&list, TODAY, &upcoming_editing_dora, BY_DATE), [4]);
}

#[test]
fn the_status_sorts_in_the_enums_order_either_way_and_ties_go_by_day_then_first_start_then_id() {
    let list = directory(vec![
        with_status(booking(1, 1, day(20)), BookingStatus::Done),
        with_status(booking(2, 1, day(20)), BookingStatus::Requested),
        with_status(with_entry(booking(3, 1, day(21)), 1, 9, 10), BookingStatus::Requested),
        with_status(with_entry(booking(4, 1, day(20)), 1, 12, 13), BookingStatus::Requested),
        with_status(with_entry(booking(5, 1, day(20)), 1, 8, 9), BookingStatus::Requested),
        with_status(booking(6, 1, day(20)), BookingStatus::Cancelled),
    ]);
    let all = listing(Period::All);

    // Requested first: the 20th (no entry: its start is unknown, so after those with one), then the 21st.
    assert_eq!(
        shown(&list, TODAY, &all, by(Column::Status, Ascending)),
        [5, 4, 2, 3, 1, 6]
    );
    // Descending turns the status around, not the ties.
    assert_eq!(
        shown(&list, TODAY, &all, by(Column::Status, Descending)),
        [6, 1, 5, 4, 2, 3]
    );
}

#[test]
fn the_date_sorts_by_day_with_ties_by_first_start_then_id_also_descending() {
    let list = directory(vec![
        with_entry(booking(1, 1, day(20)), 1, 14, 15),
        with_entry(booking(2, 1, day(20)), 1, 9, 10),
        booking(4, 1, day(20)),
        booking(3, 1, day(20)),
        booking(5, 1, day(18)),
    ]);
    let all = listing(Period::All);

    assert_eq!(shown(&list, TODAY, &all, by(Column::Date, Ascending)), [5, 2, 1, 3, 4]);
    assert_eq!(shown(&list, TODAY, &all, by(Column::Date, Descending)), [2, 1, 3, 4, 5]);
}

#[test]
fn the_customer_sorts_by_the_name_ignoring_case_and_umlauts_and_an_unknown_customer_comes_last_both_ways() {
    let list = directory(vec![
        of_customer(booking(1, 1, day(20)), 3),
        of_customer(booking(2, 1, day(20)), 2),
        of_customer(booking(3, 1, day(20)), 9),
        booking(4, 1, day(20)),
    ]);
    let all = listing(Period::All);

    // Anna, Ärzte Nord, Bert; the customer 9 is not in the directory.
    assert_eq!(shown(&list, TODAY, &all, by(Column::Customer, Ascending)), [4, 2, 1, 3]);
    assert_eq!(
        shown(&list, TODAY, &all, by(Column::Customer, Descending)),
        [1, 2, 4, 3]
    );
}

#[test]
fn the_title_sorts_by_text_and_bookings_without_one_come_last_both_ways() {
    let list = directory(vec![
        on(1, 20, "Zelt", "", ""),
        on(2, 20, "", "", ""),
        on(3, 20, "Ärger", "", ""),
        on(4, 20, "apfel", "", ""),
    ]);
    let all = listing(Period::All);

    assert_eq!(shown(&list, TODAY, &all, by(Column::Title, Ascending)), [4, 3, 1, 2]);
    assert_eq!(shown(&list, TODAY, &all, by(Column::Title, Descending)), [1, 3, 4, 2]);
}

#[test]
fn the_people_sort_as_numbers_and_an_unknown_number_comes_last_both_ways() {
    let list = directory(vec![
        on(1, 20, "", "", "12"),
        on(2, 20, "", "", ""),
        on(3, 20, "", "", "5"),
        on(4, 20, "", "", "100"),
    ]);
    let all = listing(Period::All);

    assert_eq!(shown(&list, TODAY, &all, by(Column::People, Ascending)), [3, 1, 4, 2]);
    assert_eq!(shown(&list, TODAY, &all, by(Column::People, Descending)), [4, 1, 3, 2]);
}

#[test]
fn the_entries_sort_by_the_first_start_and_bookings_without_entries_come_last_both_ways() {
    let list = directory(vec![
        with_entry(with_entry(booking(1, 1, day(20)), 1, 14, 15), 2, 8, 9),
        booking(2, 1, day(20)),
        with_entry(booking(3, 1, day(20)), 1, 10, 11),
        with_entry(booking(4, 1, day(19)), 1, 12, 13),
    ]);
    let all = listing(Period::All);

    // The first start decides, whatever the time of day: the 19th at 12:00 is before the 20th at 08:00.
    assert_eq!(shown(&list, TODAY, &all, by(Column::Entries, Ascending)), [4, 1, 3, 2]);
    assert_eq!(shown(&list, TODAY, &all, by(Column::Entries, Descending)), [3, 1, 4, 2]);
}

#[test]
fn the_first_start_does_not_depend_on_the_order_the_entries_come_in() {
    let list = directory(vec![
        with_entry(with_entry(booking(1, 1, day(20)), 1, 14, 15), 2, 8, 9),
        with_entry(booking(2, 1, day(20)), 1, 10, 11),
    ]);

    assert_eq!(
        shown(&list, TODAY, &listing(Period::All), by(Column::Entries, Ascending)),
        [1, 2]
    );
}

#[test]
fn a_customer_is_named_marked_when_deleted_and_a_dash_when_unknown() {
    rust_i18n::set_locale("de");
    let mut gone = customer(2, "Dora Gone", "", "");
    gone.archived = true;
    let list = Directory::of(vec![customer(1, "Anna Weber", "", ""), gone], Vec::new());

    let text = |n| customer_text(&list, &of_customer(booking(1, 1, day(20)), n));
    assert_eq!(text(1), "Anna Weber");
    assert_eq!(text(2), "Dora Gone (gelöscht)");
    assert_eq!(text(9), "–");
    rust_i18n::set_locale("en");
    assert_eq!(text(2), "Dora Gone (deleted)");
}

#[test]
fn the_entries_read_studio_and_time_by_start_and_none_is_none() {
    let studios = [studio(1, "Studio 1"), studio(2, "Studio 2")];
    let summary = with_entry(with_entry(booking(1, 1, day(20)), 2, 14, 15), 1, 10, 12);

    assert_eq!(
        entries_text(&summary.entries, day(20), &studios).as_deref(),
        Some("Studio 1 10:00–12:00, Studio 2 14:00–15:00")
    );
    assert_eq!(entries_text(&[], day(20), &studios), None);
}

#[test]
fn an_entry_to_midnight_reads_24_00_and_a_studio_the_app_does_not_know_a_dash() {
    let mut summary = booking(1, 1, day(20));
    let day = summary.booking.day;
    summary.entries.push(BookedEntry {
        id: EntryId(uuid::Uuid::from_u128(1)),
        studio: id(7),
        time: TimeRange::new(
            oh3_core::at(day, Quarter::from_hm(22, 0).unwrap()),
            oh3_core::at(day, Quarter::END_OF_DAY),
        )
        .unwrap(),
    });

    assert_eq!(
        entries_text(&summary.entries, day, &[studio(1, "Studio 1")]).as_deref(),
        Some("– 22:00–24:00")
    );
}

/// The cache fed with `list` and the other inputs as they are in this call; returns how often it computed.
fn computed(cache: &mut RowCache, list: &Directory, today: Date, listing: &Listing, sort: Sort<Column>) -> u32 {
    cache.rows(list, today, listing, sort);
    cache.computed()
}

#[test]
fn the_cache_works_the_rows_out_again_only_when_something_they_depend_on_changed() {
    let mut list = directory(vec![booking(1, 1, day(20)), booking(2, 1, day(1))]);
    let mut cache = RowCache::default();
    let upcoming = listing(Period::Upcoming);
    assert_eq!(computed(&mut cache, &list, TODAY, &upcoming, BY_DATE), 1, "first");
    assert_eq!(computed(&mut cache, &list, TODAY, &upcoming, BY_DATE), 1, "the same");

    list.replace_bookings(vec![booking(1, 1, day(20))]);
    assert_eq!(
        computed(&mut cache, &list, TODAY, &upcoming, BY_DATE),
        2,
        "a new booking list"
    );

    list.replace_customers(vec![customer(1, "Anna", "", "")]);
    assert_eq!(
        computed(&mut cache, &list, TODAY, &upcoming, BY_DATE),
        3,
        "a new customer list"
    );

    assert_eq!(
        computed(&mut cache, &list, day(17), &upcoming, BY_DATE),
        4,
        "another today"
    );
    let past = listing(Period::Past);
    assert_eq!(
        computed(&mut cache, &list, day(17), &past, BY_DATE),
        5,
        "another period"
    );
    let editing = Listing {
        status: StatusSet::of(&[BookingStatus::Editing]),
        ..past.clone()
    };
    assert_eq!(
        computed(&mut cache, &list, day(17), &editing, BY_DATE),
        6,
        "another status"
    );
    let found = Listing {
        query: "a".to_owned(),
        ..editing
    };
    assert_eq!(
        computed(&mut cache, &list, day(17), &found, BY_DATE),
        7,
        "another search"
    );
    let paid = Listing {
        payment: Payment::Paid,
        ..found
    };
    assert_eq!(
        computed(&mut cache, &list, day(17), &paid, BY_DATE),
        8,
        "another payment filter"
    );
    let sort = by(Column::Title, Descending);
    assert_eq!(computed(&mut cache, &list, day(17), &paid, sort), 9, "another sort");
    assert_eq!(
        computed(&mut cache, &list, day(17), &paid, sort),
        9,
        "and again the same"
    );
}

#[test]
fn the_cache_returns_the_rows_of_the_visible_function() {
    let list = directory(vec![booking(1, 1, day(1)), booking(2, 1, day(20))]);
    let mut cache = RowCache::default();

    let rows = cache.rows(&list, TODAY, &listing(Period::Upcoming), BY_DATE).to_vec();

    assert_eq!(rows, visible_rows(&list, TODAY, &listing(Period::Upcoming), BY_DATE));
    assert_eq!(rows, [1]);
}
