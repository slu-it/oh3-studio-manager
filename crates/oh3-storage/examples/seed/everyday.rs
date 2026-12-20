//! The `everyday` scenario: a studio's normal week around today.

use oh3_core::{BookingStatus, CustomerId, EntryLink, EntryTypeId, StudioColor, StudioId};

use crate::Failure;
use crate::kit::{Kit, Person, Reservation, Slot};

/// Four studios, five customers, seven bookings and an entry or two on each day from two days before today to four
/// after it.
pub(crate) fn everyday(kit: &Kit<'_>) -> Result<(), Failure> {
    let types = kit.types()?;
    let kind = |n: usize| Some(types[n % types.len()].id);
    let studios = [
        kit.studio("Studio Nord", StudioColor::Blue)?,
        kit.studio("Studio Süd", StudioColor::Orange)?,
        kit.studio("Loft", StudioColor::Green)?,
        kit.studio("Zyklorama", StudioColor::Purple)?,
    ];
    let people = [
        Person {
            name: "Anna Becker",
            email: "anna.becker@example.org",
            phone: "+49 30 1234567",
            notes: "Bringt eigene Kostüme mit.\nBezahlt immer per Überweisung.",
        },
        Person {
            name: "Jonas Weber",
            email: "jonas.weber@example.org",
            phone: "0171 5550123",
            notes: "",
        },
        Person {
            name: "Mila Hoffmann",
            email: "mila@example.org",
            phone: "030 9876543",
            notes: "",
        },
        Person {
            name: "Tobias Klein",
            email: "t.klein@example.org",
            phone: "+49 151 5550999",
            notes: "",
        },
        Person {
            name: "Sofia Rossi",
            email: "sofia.rossi@example.org",
            phone: "0176 5550456",
            notes: "",
        },
    ];
    let mut customers = Vec::new();
    for person in &people {
        customers.push(kit.customer(person)?);
    }
    let reservation = |title, paid| Reservation {
        paid,
        title,
        ..Reservation::plain()
    };

    // One free entry on each day, in turn in every studio.
    for (n, offset) in (-2..=4).enumerate() {
        let day = kit.day(offset)?;
        let shift = [0, 1, 2][n % 3];
        let mut slot = Slot::new(studios[n % 4], day, (9 + shift, 0), (11 + shift, 0));
        slot.kind = kind(n);
        slot.title = "Freier Termin";
        kit.entry(&slot)?;
    }

    // Anna's shoot tomorrow takes two studios; the second entry is stored on its own first and linked after.
    let day = kit.day(1)?;
    let shoot = kit.booking(customers[0], day, &reservation("Portraitserie", false))?;
    let mut first = Slot::new(studios[0], day, (10, 0), (13, 0));
    first.kind = kind(0);
    first.link = EntryLink::Booking(shoot);
    first.title = "Portraits";
    kit.entry(&first)?;
    let mut second = Slot::new(studios[2], day, (13, 30), (15, 0));
    second.kind = kind(1);
    second.title = "Nachbearbeitung vor Ort";
    let second = kit.entry(&second)?;
    kit.db
        .link_entry(second, shoot, kit.today)
        .map_err(crate::kit::storage)?;

    // Jonas has two bookings: one over and unpaid, one still to come.
    let over = kit.booking(customers[1], kit.day(-2)?, &reservation("Bewerbungsfotos", false))?;
    let mut slot = Slot::new(studios[1], kit.day(-2)?, (14, 0), (16, 0));
    slot.kind = kind(0);
    slot.link = EntryLink::Booking(over);
    kit.entry(&slot)?;
    let coming = kit.booking(customers[1], kit.day(3)?, &reservation("Familienfoto", false))?;
    let mut slot = Slot::new(studios[3], kit.day(3)?, (11, 0), (12, 30));
    slot.kind = kind(0);
    slot.link = EntryLink::Booking(coming);
    kit.entry(&slot)?;

    // Mila's rental yesterday is over and unpaid.
    let rental = kit.booking(customers[2], kit.day(-1)?, &reservation("Mietstudio", false))?;
    let mut slot = Slot::new(studios[2], kit.day(-1)?, (9, 0), (17, 0));
    slot.kind = kind(1);
    slot.link = EntryLink::Booking(rental);
    kit.entry(&slot)?;

    // Tobias's booking today is paid.
    let paid = kit.booking(customers[3], kit.today, &reservation("Produktfotos", true))?;
    let mut slot = Slot::new(studios[0], kit.today, (14, 0), (16, 30));
    slot.kind = kind(0);
    slot.link = EntryLink::Booking(paid);
    kit.entry(&slot)?;

    in_editing(kit, &customers, studios[3], &kind)?;

    // Sofia's request is not confirmed yet.
    let requested = Reservation {
        status: BookingStatus::Requested,
        ..reservation("Hochzeitsreportage", false)
    };
    kit.booking(customers[4], kit.day(4)?, &requested)?;
    Ok(())
}

/// Two bookings in editing since a day or two, each with an entry in `studio`: Anna's retouching is still unpaid,
/// Tobias's catalogue is paid.
fn in_editing(
    kit: &Kit<'_>,
    customers: &[CustomerId],
    studio: StudioId,
    kind: &dyn Fn(usize) -> Option<EntryTypeId>,
) -> Result<(), Failure> {
    let editing = |title, paid| Reservation {
        status: BookingStatus::Editing,
        paid,
        title,
        ..Reservation::plain()
    };
    let retouching = kit.booking(customers[0], kit.day(-1)?, &editing("Retusche Portraits", false))?;
    let mut slot = Slot::new(studio, kit.day(-1)?, (13, 0), (14, 30));
    slot.kind = kind(1);
    slot.link = EntryLink::Booking(retouching);
    kit.entry(&slot)?;
    let catalogue = kit.booking(customers[3], kit.day(-2)?, &editing("Katalogbilder", true))?;
    let mut slot = Slot::new(studio, kit.day(-2)?, (12, 0), (13, 30));
    slot.kind = kind(0);
    slot.link = EntryLink::Booking(catalogue);
    kit.entry(&slot)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use jiff::civil::date;
    use oh3_core::{BookingStatus, EntryLink, day_range, editing, unpaid};

    use crate::Scenario;
    use crate::kit::planted;

    const TODAY: jiff::civil::Date = date(2026, 12, 18);

    #[test]
    fn four_studios_in_four_colours() {
        let (_dir, db) = planted(Scenario::Everyday, TODAY);
        let studios = db.studios().unwrap();
        let colours: HashSet<_> = studios.iter().map(|studio| studio.color.key()).collect();
        assert_eq!((studios.len(), colours.len()), (4, 4));
    }

    #[test]
    fn entries_on_every_day_from_two_before_to_four_after_today() {
        let (_dir, db) = planted(Scenario::Everyday, TODAY);
        for offset in -2..=4 {
            let day = TODAY.checked_add(jiff::Span::new().days(offset)).unwrap();
            let entries = db.entries_in(&day_range(day)).unwrap();
            assert!(!entries.is_empty(), "no entry on {day} (today {offset:+})");
        }
    }

    #[test]
    fn some_entries_belong_to_a_booking_and_some_are_free() {
        let (_dir, db) = planted(Scenario::Everyday, TODAY);
        let from = TODAY.checked_add(jiff::Span::new().days(-2)).unwrap();
        let to = TODAY.checked_add(jiff::Span::new().days(4)).unwrap();
        let range = oh3_core::TimeRange::new(day_range(from).start(), day_range(to).end()).unwrap();
        let entries = db.entries_in(&range).unwrap();
        let booked = entries
            .iter()
            .filter(|e| matches!(e.link, EntryLink::Booking(_)))
            .count();
        assert!(
            booked >= 1 && booked < entries.len(),
            "{booked} of {} are booked",
            entries.len()
        );
    }

    #[test]
    fn five_customers_with_contact_data_and_one_with_notes() {
        let (_dir, db) = planted(Scenario::Everyday, TODAY);
        let customers = db.customers().unwrap();
        assert_eq!(customers.len(), 5);
        assert!(
            customers
                .iter()
                .all(|c| !c.details.email().is_empty() && !c.details.phone().is_empty())
        );
        assert_eq!(customers.iter().filter(|c| !c.details.notes().is_empty()).count(), 1);
    }

    #[test]
    fn bookings_span_two_studios_repeat_a_customer_and_include_a_paid_one() {
        let (_dir, db) = planted(Scenario::Everyday, TODAY);
        let bookings = db.bookings().unwrap();
        let two_studios = bookings
            .iter()
            .any(|b| b.entries.iter().map(|e| e.studio).collect::<HashSet<_>>().len() == 2);
        assert!(two_studios, "no booking with entries in two studios");
        let mut per_customer = std::collections::HashMap::new();
        for summary in &bookings {
            *per_customer.entry(summary.booking.customer).or_insert(0) += 1;
        }
        assert!(per_customer.values().any(|n| *n == 2), "no customer with two bookings");
        assert!(bookings.iter().any(|b| b.booking.paid), "no paid booking");
    }

    #[test]
    fn two_unpaid_bookings_not_in_editing_are_past_and_listed_as_unpaid() {
        let (_dir, db) = planted(Scenario::Everyday, TODAY);
        let bookings = db.bookings().unwrap();
        let past = unpaid(&bookings)
            .into_iter()
            .filter(|b| b.booking.day < TODAY && b.booking.status != BookingStatus::Editing)
            .count();
        assert!(past >= 2, "{past} past unpaid bookings");
    }

    #[test]
    fn two_past_bookings_are_in_editing_one_unpaid_and_one_paid() {
        let (_dir, db) = planted(Scenario::Everyday, TODAY);
        let bookings = db.bookings().unwrap();
        let listed = editing(&bookings);
        assert_eq!(listed.len(), 2, "{listed:?}");
        assert!(
            listed.iter().all(|b| b.booking.day < TODAY),
            "an editing booking is not past"
        );
        assert_eq!(listed.iter().filter(|b| b.booking.paid).count(), 1, "one is paid");
        assert!(
            listed.iter().all(|b| !b.entries.is_empty()),
            "an editing booking without an entry"
        );
        let both = unpaid(&bookings)
            .into_iter()
            .filter(|b| listed.iter().any(|e| e.booking.id == b.booking.id))
            .count();
        assert_eq!(both, 1, "one is in both lists");
    }
}
