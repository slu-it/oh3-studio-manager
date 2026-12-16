//! Tests of the drag's arithmetic.

use super::*;
use jiff::civil::{Date, date};
use oh3_core::StudioId;
use rstest::rstest;

const MONDAY: Date = date(2026, 12, 14);

fn quarter(text: &str) -> Quarter {
    let (hour, minute) = text.split_once(':').unwrap();
    Quarter::from_hm(hour.parse().unwrap(), minute.parse().unwrap()).unwrap()
}

/// "HH:MM" as minutes since midnight.
fn minutes(text: &str) -> f32 {
    let (hour, minute) = text.split_once(':').unwrap();
    hour.parse::<f32>().unwrap() * 60.0 + minute.parse::<f32>().unwrap()
}

/// The combined Week: Monday to Sunday, every studio in each.
fn week() -> Vec<Column> {
    (14..=20)
        .map(|day| Column {
            date: date(2026, 12, day),
            studio: None,
        })
        .collect()
}

/// The combined Day: Monday in studios 1 to 3.
fn day() -> Vec<Column> {
    (1..=3)
        .map(|n| Column {
            date: MONDAY,
            studio: Some(StudioId(uuid::Uuid::from_u128(n))),
        })
        .collect()
}

#[rstest]
#[case::down("10:00", "11:40", "10:00", "11:45")]
#[case::down_onto_a_quarters_start("10:00", "11:45", "10:00", "12:00")]
#[case::up("10:00", "08:20", "08:15", "10:15")]
#[case::within_the_quarter_pressed("10:00", "10:14", "10:00", "10:15")]
#[case::above_midnight("00:30", "-1:00", "00:00", "00:45")]
#[case::below_24("23:15", "25:00", "23:15", "24:00")]
#[case::the_last_quarter("23:45", "23:59", "23:45", "24:00")]
fn a_selection_covers_the_quarter_pressed_and_the_one_under_the_pointer(
    #[case] pressed: &str,
    #[case] pointer: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    let drag = Drag::Select {
        column: week()[2],
        pressed: quarter(pressed),
    };

    let target = drag.target(&week(), minutes(pointer));

    assert_eq!(
        target,
        Some(Target {
            column: 2,
            start: quarter(start),
            end: quarter(end)
        })
    );
}

#[test]
fn a_selection_stands_for_nothing_once_its_column_is_gone() {
    let columns = day();
    let drag = Drag::Select {
        column: columns[2],
        pressed: quarter("10:00"),
    };

    assert_eq!(drag.target(&columns[..2], 600.0), None);
}
