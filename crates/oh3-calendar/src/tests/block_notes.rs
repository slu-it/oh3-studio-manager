//! The notes of an entry, its booking and its customer below a block's time: which, in what order, in what colour and
//! how much of the block they may fill.

use super::booking_look::in_booking;
use super::*;
use crate::block::notes::NOTE_GAP;
use oh3_core::{BookingInfo, CustomerDetails, RawBooking, RawCustomer, RawDetails};
use oh3_ui::studio_colors::{contrast_mark, fill};
use oh3_ui::test_support::{booking, customer};
use rstest::rstest;

const LONG_TITLE: &str = "Illi, Lili, Lilli, Ilil, Lill, Illi, Lili, Lilli, Ilil, Lill, Illi, Lili, Lilli";

const ENTRY_NOTE: &str = "Entry note";
const BOOKING_NOTE: &str = "Booking note";
const CUSTOMER_NOTE: &str = "Customer note";

/// A booking 5 of Anna's with the note `booking_note`, Anna having the notes `customer_notes`.
fn directory(booking_note: &str, customer_notes: &str) -> Directory {
    let mut anna = customer(1, "Anna", "", "");
    anna.details = CustomerDetails::parse(&RawCustomer {
        name: "Anna".to_owned(),
        email: String::new(),
        phone: String::new(),
        notes: customer_notes.to_owned(),
    })
    .unwrap();
    let mut summary = booking(5, 1, TODAY);
    summary.booking.details = BookingInfo::parse(&RawBooking {
        title: String::new(),
        note: booking_note.to_owned(),
        people: String::new(),
    })
    .unwrap();
    Directory::of(vec![anna], vec![summary])
}

/// "Shooting" of the booking 5 from 10:00 to `end` with the note `note`.
fn shooting(end: &str, note: &str) -> CalendarEntry {
    let entry = in_booking(1, "10:00", end, None);
    CalendarEntry {
        details: oh3_core::EntryDetails::parse(&RawDetails {
            title: "Shooting".to_owned(),
            note: note.to_owned(),
        })
        .unwrap(),
        ..entry
    }
}

fn block_rect(harness: &Harness<'static, Fixture>) -> Rect {
    let found: Vec<_> = harness.query_all_by_label_contains("Shooting, ").collect();
    assert_eq!(found.len(), 1);
    found[0].rect()
}

fn dark(harness: &Harness<'static, Fixture>) -> bool {
    harness.ctx.global_style().visuals.dark_mode
}

#[test]
fn a_tall_block_shows_the_notes_of_its_entry_booking_and_customer_below_its_time_in_the_mark_colour() {
    let harness = Fixture {
        directory: directory(BOOKING_NOTE, CUSTOMER_NOTE),
        ..Fixture::new().span(4.0).entries(vec![shooting("14:00", ENTRY_NOTE)])
    }
    .harness("de");
    let rect = block_rect(&harness);
    let mark = contrast_mark(fill(StudioColor::Blue, dark(&harness)));

    let lines =
        ["Shooting", "10:00–14:00", ENTRY_NOTE, BOOKING_NOTE, CUSTOMER_NOTE].map(|text| painted_one(&harness, text));

    let inside = rect.shrink2(block::TEXT_PADDING);
    for (text, color, clip) in &lines[2..] {
        assert!(inside.contains_rect(*text), "{text:?} outside {inside:?}");
        assert!(rect.contains_rect(*clip), "{clip:?} reaches out of {rect:?}");
        assert_eq!(*color, mark);
    }
    assert!(lines[0].0.bottom() <= lines[1].0.top(), "{lines:?}");
    for pair in lines[1..].windows(2) {
        assert!(pair[0].0.bottom() + NOTE_GAP <= pair[1].0.top() + 0.01, "{pair:?}");
    }
}

#[test]
fn an_empty_note_takes_no_line_and_no_gap() {
    let harness = Fixture {
        directory: directory("", CUSTOMER_NOTE),
        ..Fixture::new().span(4.0).entries(vec![shooting("14:00", "")])
    }
    .harness("de");

    let time = painted_one(&harness, "10:00–14:00").0;
    let note = painted_one(&harness, CUSTOMER_NOTE).0;

    assert!(
        (note.top() - time.bottom() - NOTE_GAP).abs() < 0.01,
        "{note:?} {time:?}"
    );
}

/// The calendar of "Shooting" from 10:00 to 11:00 with the notes `texts` (entry, booking, customer), in a block `room`
/// points taller than its padding, its title, its time and the `shown` first of the notes (each with its gap) need;
/// `room` is given the height of a text in a block that shows them all.
fn sized(texts: [&str; 3], shown: usize, room: impl FnOnce(&dyn Fn(&str) -> f32) -> f32) -> Harness<'static, Fixture> {
    let fixture = |end, span| Fixture {
        directory: directory(texts[1], texts[2]),
        ..Fixture::new().span(span).entries(vec![shooting(end, texts[0])])
    };
    let tall = fixture("14:00", 4.0).harness("de");
    let height = |text: &str| painted_one(&tall, text).0.height();
    let mut need = block::TEXT_PADDING.y * 2.0 + height("Shooting") + height("10:00–14:00");
    for text in &texts[..shown] {
        need += NOTE_GAP + height(text);
    }
    let room = room(&height);
    let body = tall.state().state.hour_height() * 4.0;
    let hour_height = need + room + 2.0 * crate::style::BLOCK_INSET;
    let harness = fixture("11:00", body / hour_height).harness("de");
    let rect = block_rect(&harness);
    assert!((rect.height() - need - room).abs() < 0.1, "{rect:?}, need {need}");
    harness
}

// The block has room for the entry's note and, after it, one point more than a line of the customer's: the booking's
// two lines do not fit, so they end the notes, though the customer's line would fit after them.
#[test]
fn the_first_note_that_does_not_fit_whole_ends_the_notes() {
    let two_lines = "Booking one\nBooking two";
    let harness = sized([ENTRY_NOTE, two_lines, CUSTOMER_NOTE], 1, |height| {
        NOTE_GAP + height(CUSTOMER_NOTE) + 1.0
    });

    painted_one(&harness, ENTRY_NOTE);
    assert!(
        painted(&harness, two_lines).is_empty(),
        "the booking's note does not fit"
    );
    assert!(
        painted(&harness, CUSTOMER_NOTE).is_empty(),
        "no note after one that does not fit"
    );
}

// A note of several lines, one of them wrapped, shows whole or not at all.
#[rstest]
#[case::just_fits(1.0, 1)]
#[case::a_point_short(-1.0, 0)]
fn a_note_is_shown_whole_or_not_at_all(#[case] room: f32, #[case] shown: usize) {
    let note = format!("First line\n{LONG_TITLE}");
    let harness = sized([&note, "", ""], 1, |_| room);

    assert_eq!(painted(&harness, &note).len(), shown);
    assert!(
        painted(&harness, &note)
            .iter()
            .all(|(rect, ..)| block_rect(&harness).contains_rect(*rect))
    );
}

#[test]
fn a_block_whose_time_does_not_fit_shows_no_note() {
    let harness = Fixture {
        directory: directory(BOOKING_NOTE, CUSTOMER_NOTE),
        ..Fixture::new().entries(vec![shooting("10:15", ENTRY_NOTE)])
    }
    .harness("de");

    assert!(painted(&harness, "10:00–10:15").is_empty(), "the time does not fit");
    for note in [ENTRY_NOTE, BOOKING_NOTE, CUSTOMER_NOTE] {
        assert!(painted(&harness, note).is_empty(), "{note}");
    }
}
