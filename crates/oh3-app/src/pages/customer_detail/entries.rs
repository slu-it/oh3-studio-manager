//! The entries' table of a customer's page: its columns, what a cell says and the order of the rows.

use std::borrow::Cow;
use std::cmp::Ordering;

use egui::Context;
use jiff::Timestamp;
use oh3_core::{BookingStatus, CalendarEntry, EntryId, EntryType, Studio, clip_to_day, local, sort_key};
use rust_i18n::t;

use crate::app::directory::Directory;
use crate::booking_status;
use crate::calendar::format;
use crate::names::studio_name;
use crate::pages::bookings;
use crate::style::TABLE_CELL_PADDING;
use crate::widgets::table::{self, Cell, Direction, Icon, Sort, Width};

/// A column of the entries' table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum EntryColumn {
    Status,
    /// The date and the time in one.
    When,
    Studio,
    Kind,
    Title,
}

/// How a visit starts: the newest entry first.
pub(super) const NEWEST_FIRST: Sort<EntryColumn> = Sort {
    column: EntryColumn::When,
    direction: Direction::Descending,
};

/// What the columns of an entry say, but for the date and the time: one place for the text of a cell and the key of its sort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Facts<'a> {
    /// The status of the entry's booking; `None` for a standalone entry or one whose booking is not known.
    pub(super) status: Option<BookingStatus>,
    pub(super) studio: Cow<'a, str>,
    /// The type's name; empty without a type.
    pub(super) kind: &'a str,
    /// As the calendar's block does: the entry's title, else its booking's (the customer is the page's own); empty if none.
    pub(super) title: &'a str,
}

impl<'a> Facts<'a> {
    pub(super) fn of(
        entry: &'a CalendarEntry,
        directory: &'a Directory,
        studios: &'a [Studio],
        kinds: &'a [EntryType],
    ) -> Self {
        let booking = directory.booking_of(entry.link);
        Facts {
            status: booking.map(|booking| booking.status),
            studio: studio_name(studios, entry.studio),
            kind: kinds
                .iter()
                .find(|kind| Some(kind.id) == entry.kind)
                .map_or("", |kind| kind.name.as_str()),
            title: Some(entry.details.title())
                .filter(|title| !title.is_empty())
                .or_else(|| booking.map(|booking| booking.details.title()))
                .unwrap_or_default(),
        }
    }
}

/// An entry on its way to its place: what the order needs of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Row<'a> {
    pub(super) id: EntryId,
    pub(super) start: Timestamp,
    pub(super) facts: Facts<'a>,
}

/// The entries' columns: the booking's status, date and time, studio, type and title. The status is an icon alone, as
/// wide as on the bookings' table, and is empty for a standalone entry; all sort.
pub(super) fn columns(ctx: &Context) -> Vec<table::Column<EntryColumn>> {
    let column = |key, title: String, width, rank| table::Column {
        key,
        title,
        width,
        rank,
        sortable: true,
        centered: false,
    };
    let status = t!("booking.status_title").into_owned();
    vec![
        table::Column {
            centered: true,
            ..column(
                EntryColumn::Status,
                status.clone(),
                Width::Fixed(bookings::title_width(ctx, &status)),
                0,
            )
        },
        // Both widths hold the padding of both sides: with one taken off, one is left as the gap between date and time.
        column(
            EntryColumn::When,
            t!("customer.date_time").into_owned(),
            Width::Fixed(bookings::date_width(ctx) + bookings::time_width(ctx) - TABLE_CELL_PADDING),
            0,
        ),
        column(
            EntryColumn::Studio,
            t!("entry.studio").into_owned(),
            Width::Share { weight: 1.0, min: 80.0 },
            1,
        ),
        column(
            EntryColumn::Kind,
            t!("entry.kind").into_owned(),
            Width::Share { weight: 1.0, min: 90.0 },
            2,
        ),
        column(
            EntryColumn::Title,
            t!("entry.title").into_owned(),
            Width::Share {
                weight: 2.0,
                min: 120.0,
            },
            0,
        ),
    ]
}

/// What a column of the entries' table says of `entry`.
pub(super) fn cell(entry: &CalendarEntry, facts: &Facts<'_>, column: EntryColumn) -> Cell {
    let text = match column {
        EntryColumn::Status => {
            let icon = facts.status.map(|status| Icon {
                glyph: booking_status::glyph(status),
                name: booking_status::name(status),
            });
            return Cell {
                icon,
                ..Cell::default()
            };
        }
        EntryColumn::When => {
            let day = local(entry.time.start()).0;
            let (start, end) = clip_to_day(&entry.time, day).unwrap_or_default();
            format!("{} {}", format::table_day(day), format::time_span(start, end))
        }
        EntryColumn::Studio => facts.studio.clone().into_owned(),
        EntryColumn::Kind => facts.kind.to_owned(),
        EntryColumn::Title => facts.title.to_owned(),
    };
    Cell {
        text,
        ..Cell::default()
    }
}

/// The places in `rows` in the order `sort` asks for. An empty value (no status, type or title) comes last in both
/// directions; equal values sort by start, newest first, then by id.
pub(super) fn order(rows: &[Row<'_>], sort: Sort<EntryColumn>) -> Vec<usize> {
    // The keys are built once, not in the comparator.
    let keys: Vec<Option<Key>> = rows.iter().map(|row| key(row, sort.column)).collect();
    let mut places: Vec<usize> = (0..rows.len()).collect();
    places.sort_by(|&a, &b| {
        let by_value = match (&keys[a], &keys[b]) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => match sort.direction {
                Direction::Ascending => a.cmp(b),
                Direction::Descending => b.cmp(a),
            },
        };
        by_value
            .then_with(|| rows[b].start.cmp(&rows[a].start))
            .then_with(|| rows[a].id.cmp(&rows[b].id))
    });
    places
}

/// What a column sorts an entry by.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Number(i64),
    Text(String),
}

/// The key of `row` in `column`; `None` where it has no value.
fn key(row: &Row<'_>, column: EntryColumn) -> Option<Key> {
    let text = |text: &str| {
        Some(text)
            .filter(|text| !text.is_empty())
            .map(|text| Key::Text(sort_key(text)))
    };
    match column {
        EntryColumn::Status => row.facts.status.and_then(|status| {
            let place = BookingStatus::ALL.iter().position(|other| *other == status)?;
            Some(Key::Number(i64::try_from(place).unwrap_or(i64::MAX)))
        }),
        EntryColumn::When => Some(Key::Number(row.start.as_second())),
        EntryColumn::Studio => text(&row.facts.studio),
        EntryColumn::Kind => text(row.facts.kind),
        EntryColumn::Title => text(row.facts.title),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{booked, entry_id, id, kind, quarter, studio, type_id};
    use jiff::civil::date;
    use oh3_core::BookingStatus::{Cancelled, Confirmed, Requested};
    use oh3_core::TypePattern;
    use oh3_core::{EntryDetails, EntryLink, RawDetails, TimeRange};
    use rstest::rstest;

    fn at(hours: i64) -> Timestamp {
        Timestamp::from_second(1_800_000_000 + hours * 3600).unwrap()
    }

    fn row(
        n: u128,
        hours: i64,
        status: Option<BookingStatus>,
        studio: &'static str,
        kind: &'static str,
        title: &'static str,
    ) -> Row<'static> {
        Row {
            id: entry_id(n),
            start: at(hours),
            facts: Facts {
                status,
                studio: Cow::Borrowed(studio),
                kind,
                title,
            },
        }
    }

    /// Ids 1 to 4 by start; 2 has no booking, no type and no title; "Event" is the type of 3 and 4, Requested the status of
    /// 1 and 4.
    fn rows() -> Vec<Row<'static>> {
        vec![
            row(1, 1, Some(Requested), "Bert", "Zelt", "Bert"),
            row(2, 2, None, "Anna", "", ""),
            row(3, 3, Some(Confirmed), "Ärger", "Event", "Ärger"),
            row(4, 4, Some(Requested), "Cora", "Event", "Anna"),
        ]
    }

    fn ids(rows: &[Row<'_>], order: Vec<usize>) -> Vec<u128> {
        order.into_iter().map(|at| rows[at].id.0.as_u128()).collect()
    }

    #[rstest]
    #[case::status_up(EntryColumn::Status, Direction::Ascending, [4, 1, 3, 2])]
    #[case::status_down(EntryColumn::Status, Direction::Descending, [3, 4, 1, 2])]
    #[case::when_up(EntryColumn::When, Direction::Ascending, [1, 2, 3, 4])]
    #[case::when_down(EntryColumn::When, Direction::Descending, [4, 3, 2, 1])]
    #[case::studio_up(EntryColumn::Studio, Direction::Ascending, [2, 3, 1, 4])]
    #[case::studio_down(EntryColumn::Studio, Direction::Descending, [4, 1, 3, 2])]
    #[case::kind_up(EntryColumn::Kind, Direction::Ascending, [4, 3, 1, 2])]
    #[case::kind_down(EntryColumn::Kind, Direction::Descending, [1, 4, 3, 2])]
    #[case::title_up(EntryColumn::Title, Direction::Ascending, [4, 3, 1, 2])]
    #[case::title_down(EntryColumn::Title, Direction::Descending, [1, 3, 4, 2])]
    fn a_column_sorts_in_both_directions_with_the_empty_last_and_ties_by_newest_start(
        #[case] column: EntryColumn,
        #[case] direction: Direction,
        #[case] expected: [u128; 4],
    ) {
        let rows = rows();

        let order = order(&rows, Sort { column, direction });

        assert_eq!(ids(&rows, order), expected);
    }

    #[test]
    fn the_status_sorts_by_the_order_of_all_statuses() {
        let rows = vec![
            row(1, 1, Some(Cancelled), "", "", ""),
            row(2, 2, Some(Requested), "", "", ""),
            row(3, 3, Some(Confirmed), "", "", ""),
        ];

        let order = order(
            &rows,
            Sort {
                column: EntryColumn::Status,
                direction: Direction::Ascending,
            },
        );

        assert_eq!(ids(&rows, order), [2, 3, 1]);
    }

    #[test]
    fn texts_equal_in_case_tie_by_newest_start_and_equal_starts_by_id() {
        let rows = vec![
            row(5, 3, None, "a", "", ""),
            row(3, 2, None, "A", "", ""),
            row(2, 2, None, "A", "", ""),
        ];

        let order = order(
            &rows,
            Sort {
                column: EntryColumn::Studio,
                direction: Direction::Ascending,
            },
        );

        assert_eq!(ids(&rows, order), [5, 2, 3]);
    }

    #[test]
    fn the_title_is_the_entrys_else_its_bookings_and_empty_without_either() {
        let booking = booked(1, 1, date(2026, 12, 18), Confirmed, "Hochzeit", "");
        let directory = Directory::of(vec![], vec![booking]);
        let studios = [studio(1, "A")];
        let kinds = [kind(1, "Event", TypePattern::Plain)];
        let make = |title: &str, link| {
            let at = |text| oh3_core::at(date(2026, 12, 18), quarter(text));
            CalendarEntry {
                id: entry_id(1),
                studio: id(1),
                kind: Some(type_id(1)),
                time: TimeRange::new(at("10:00"), at("11:00")).unwrap(),
                link,
                details: EntryDetails::parse(&RawDetails {
                    title: title.to_owned(),
                    ..RawDetails::default()
                })
                .unwrap(),
            }
        };
        let own = make(
            "Eigen",
            EntryLink::Booking(oh3_core::BookingId(uuid::Uuid::from_u128(1))),
        );
        let inherited = make("", EntryLink::Booking(oh3_core::BookingId(uuid::Uuid::from_u128(1))));
        let none = make("", EntryLink::Standalone(None));

        let (own, inherited, none) = (
            Facts::of(&own, &directory, &studios, &kinds),
            Facts::of(&inherited, &directory, &studios, &kinds),
            Facts::of(&none, &directory, &studios, &kinds),
        );

        assert_eq!(own.title, "Eigen");
        assert_eq!(inherited.title, "Hochzeit");
        assert_eq!(none.title, "");
        assert_eq!(
            (inherited.status, none.status, none.kind, &*none.studio),
            (Some(Confirmed), None, "Event", "A")
        );
    }
}
