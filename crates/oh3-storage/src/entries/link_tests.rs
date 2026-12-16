//! Tests of who an entry is for: a customer, nobody, or a booking.

use oh3_core::{EntryLink, NewEntry};
use rstest::rstest;

use super::tests::{add_booking, add_customer, add_studio, everything, new_entry, open, ten_to_eleven};

#[rstest]
#[case::nobody(|_, _| EntryLink::Standalone(None))]
#[case::a_customer(|customer, _| EntryLink::Standalone(Some(customer)))]
#[case::a_booking(|_, booking| EntryLink::Booking(booking))]
fn an_entry_reads_back_with_its_link(
    #[case] link: fn(oh3_core::CustomerId, oh3_core::BookingId) -> EntryLink,
    #[values(false, true)] by_update: bool,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let customer = add_customer(&db, "Anna");
    let link = link(customer, add_booking(&db, customer));
    let new = NewEntry {
        link,
        ..new_entry(studio, None, ten_to_eleven())
    };

    if by_update {
        // From another link, so a save that leaves the link alone shows.
        let other = match link {
            EntryLink::Standalone(None) => EntryLink::Standalone(Some(customer)),
            _ => EntryLink::Standalone(None),
        };
        let stored = db
            .add_entry(&NewEntry {
                link: other,
                ..new.clone()
            })
            .unwrap();
        db.update_entry(stored.id, &new).unwrap();
    } else {
        assert_eq!(db.add_entry(&new).unwrap().link, link);
    }

    let links: Vec<EntryLink> = db
        .entries_in(&everything())
        .unwrap()
        .iter()
        .map(|entry| entry.link)
        .collect();
    assert_eq!(links, [link]);
}
