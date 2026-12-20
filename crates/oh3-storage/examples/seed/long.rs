//! The `long` scenario: texts at the length limits and enough rows to scroll every list.

use oh3_core::{
    BookingStatus, EntryLink, MAX_NAME_CHARS, MAX_TYPE_NAME_CHARS, StaffingRole, StudioColor, TypeFields, TypeName,
    TypePattern,
};

use crate::Failure;
use crate::kit::{Kit, Person, Reservation, Slot, storage};

// The core's limits on texts that `oh3_core` keeps private (names have `MAX_NAME_CHARS`, entry types
// `MAX_TYPE_NAME_CHARS`); the seed writes exactly this many characters, and a test checks them against the core.
pub(crate) const EMAIL: usize = 200;
pub(crate) const PHONE: usize = 40;
pub(crate) const TITLE: usize = 100;
pub(crate) const NOTE: usize = 2000;
const SPREAD_DAYS: i32 = 60;
const MANY: i32 = 200;

const WORDS: [&str; 8] = [
    "Außergewöhnlich",
    "lange",
    "Beschreibung",
    "mit",
    "Zeilenumbruch",
    "und",
    "Donaudampfschifffahrt",
    "Fotografie",
];

/// Exactly `count` characters of words with spaces between them, neither starting nor ending with a space.
fn words(count: usize) -> String {
    let mut text: String = WORDS.iter().flat_map(|word| [*word, " "]).collect();
    while text.chars().count() < count {
        text.push_str(&text.clone());
    }
    let mut cut: String = text.chars().take(count).collect();
    if cut.ends_with(' ') {
        cut.pop();
        cut.push('x');
    }
    cut
}

/// Like [`words()`], but every seventh space is a line break.
fn lines(count: usize) -> String {
    let mut spaces = 0;
    words(count)
        .chars()
        .map(|c| {
            if c != ' ' {
                return c;
            }
            spaces += 1;
            if spaces % 7 == 0 { '\n' } else { ' ' }
        })
        .collect()
}

/// An email address of exactly `count` characters.
fn email(count: usize) -> String {
    const DOMAIN: &str = "@beispiel.example";
    format!("{}{DOMAIN}", "l".repeat(count - DOMAIN.len()))
}

/// A phone number of exactly `count` characters: digit groups with spaces, ending in a digit.
fn phone(count: usize) -> String {
    let groups: String = "0171 5550123 ".repeat(count / 13 + 1);
    let mut cut: String = groups.chars().take(count).collect();
    if cut.ends_with(' ') {
        cut.pop();
        cut.push('7');
    }
    cut
}

/// Three studios (one with a name of 100 characters), an entry type with a name of 50, one customer with every text at
/// its limit, one with a name of 100 characters without a space, one booking with an entry at every limit, and 200
/// customers and 200 bookings (each with an entry, every fifth in editing) spread over 60 days back and forward.
pub(crate) fn long(kit: &Kit<'_>) -> Result<(), Failure> {
    let long_type = TypeName::parse(&words(MAX_TYPE_NAME_CHARS)).map_err(|err| Failure::Storage(format!("{err}")))?;
    let long_type = kit
        .db
        .add_entry_type(&TypeFields {
            name: long_type,
            pattern: TypePattern::Dots,
            staffing: StaffingRole::NeedsFree,
        })
        .map_err(storage)?;
    let studios = [
        kit.studio(&words(MAX_NAME_CHARS), StudioColor::Teal)?,
        kit.studio("Studio Nord", StudioColor::Blue)?,
        kit.studio("Loft", StudioColor::Pink)?,
    ];
    let types = kit.types()?;

    let heavy = kit.customer(&Person {
        name: &words(MAX_NAME_CHARS),
        email: &email(EMAIL),
        phone: &phone(PHONE),
        notes: &lines(NOTE),
    })?;
    kit.customer(&Person {
        name: &"W".repeat(MAX_NAME_CHARS),
        email: "",
        phone: "",
        notes: "",
    })?;
    let day = kit.day(1)?;
    let booking = kit.booking(
        heavy,
        day,
        &Reservation {
            title: &words(TITLE),
            note: &lines(NOTE),
            people: "999",
            ..Reservation::plain()
        },
    )?;
    let mut slot = Slot::new(studios[0], day, (9, 0), (12, 0));
    slot.kind = Some(long_type.id);
    slot.link = EntryLink::Booking(booking);
    let (title, note) = (words(TITLE), lines(NOTE));
    slot.title = &title;
    slot.note = &note;
    kit.entry(&slot)?;

    let mut customers = Vec::new();
    for n in 0..MANY {
        customers.push(kit.customer(&Person {
            name: &format!("Kunde {:03} Mustermann", n + 1),
            email: &format!("kunde{:03}@beispiel.example", n + 1),
            phone: &format!("030 555{:04}", n + 1),
            notes: "",
        })?);
    }
    for n in 0..MANY {
        let day = kit.day(-SPREAD_DAYS + n * 2 * SPREAD_DAYS / (MANY - 1))?;
        let title = format!("Buchung {:03}", n + 1);
        let booking = kit.booking(
            customers[usize::try_from(n).unwrap_or_default()],
            day,
            &Reservation {
                title: &title,
                paid: n % 3 == 0,
                // Every fifth, paid or not, is in editing: both lists of the to-do panel scroll.
                status: if n % 5 == 1 {
                    BookingStatus::Editing
                } else {
                    BookingStatus::Confirmed
                },
                ..Reservation::plain()
            },
        )?;
        let pick = usize::try_from(n).unwrap_or_default();
        let hour = 8 + u8::try_from(n % 8).unwrap_or_default();
        let mut slot = Slot::new(studios[pick % 3], day, (hour, 0), (hour + 1, 0));
        slot.kind = Some(types[pick % types.len()].id);
        slot.link = EntryLink::Booking(booking);
        slot.title = &title;
        kit.entry(&slot)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use oh3_core::{
        BookingDraft, CustomerDetails, CustomerId, EntryDraft, MAX_NAME_CHARS, MAX_TYPE_NAME_CHARS, Quarter,
        RawCustomer, StudioId,
    };

    use super::{EMAIL, NOTE, PHONE, TITLE};
    use crate::Scenario;
    use crate::kit::planted;

    const TODAY: jiff::civil::Date = date(2026, 12, 18);

    fn chars(text: &str) -> usize {
        text.chars().count()
    }

    #[test]
    fn studio_and_entry_type_names_are_as_long_as_allowed_and_wrap() {
        let (_dir, db) = planted(Scenario::Long, TODAY);
        let studio = db
            .studios()
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .find(|n| chars(n.as_str()) == MAX_NAME_CHARS);
        assert!(studio.expect("a studio name at MAX_NAME_CHARS").as_str().contains(' '));
        let kind = db
            .entry_types()
            .unwrap()
            .into_iter()
            .map(|k| k.name)
            .find(|n| chars(n.as_str()) == MAX_TYPE_NAME_CHARS);
        assert!(
            kind.expect("an entry type name at MAX_TYPE_NAME_CHARS")
                .as_str()
                .contains(' ')
        );
    }

    #[test]
    fn one_customer_has_every_text_at_its_limit() {
        let (_dir, db) = planted(Scenario::Long, TODAY);
        let customers = db.customers().unwrap();
        let found = customers.iter().find(|c| {
            let d = &c.details;
            (chars(d.name()), chars(d.email()), chars(d.phone()), chars(d.notes()))
                == (MAX_NAME_CHARS, EMAIL, PHONE, NOTE)
        });
        let notes = found.expect("a customer at every limit").details.notes().to_owned();
        assert!(notes.contains('\n') && notes.contains(' '));
    }

    #[test]
    fn those_limits_are_the_cores() {
        let at = |name: usize, email: usize, phone: usize, notes: usize| RawCustomer {
            name: "n".repeat(name),
            email: format!("{}@example.org", "e".repeat(email - 12)),
            phone: "1".repeat(phone),
            notes: "x".repeat(notes),
        };
        assert!(CustomerDetails::parse(&at(MAX_NAME_CHARS, EMAIL, PHONE, NOTE)).is_ok());
        for over in [
            at(MAX_NAME_CHARS + 1, EMAIL, PHONE, NOTE),
            at(MAX_NAME_CHARS, EMAIL + 1, PHONE, NOTE),
            at(MAX_NAME_CHARS, EMAIL, PHONE + 1, NOTE),
            at(MAX_NAME_CHARS, EMAIL, PHONE, NOTE + 1),
        ] {
            assert!(CustomerDetails::parse(&over).is_err(), "{over:?}");
        }
    }

    #[test]
    fn the_title_limit_is_the_cores_for_bookings_and_entries() {
        let booking = |title: usize| {
            let mut draft = BookingDraft::on(TODAY);
            draft.customer = Some(CustomerId::new());
            draft.text.title = "t".repeat(title);
            draft.validate()
        };
        let entry = |title: usize| {
            let mut draft = EntryDraft::new_at(Some(StudioId::new()), TODAY, Quarter::from_hm(9, 0).unwrap());
            draft.details.title = "t".repeat(title);
            draft.validate()
        };
        assert!(booking(TITLE).is_ok() && entry(TITLE).is_ok());
        assert!(booking(TITLE + 1).is_err(), "a booking title of TITLE + 1");
        assert!(entry(TITLE + 1).is_err(), "an entry title of TITLE + 1");
    }

    #[test]
    fn a_name_of_max_name_chars_without_a_space_exists_too() {
        let (_dir, db) = planted(Scenario::Long, TODAY);
        let customers = db.customers().unwrap();
        assert!(
            customers
                .iter()
                .any(|c| chars(c.details.name()) == MAX_NAME_CHARS && !c.details.name().contains(' '))
        );
    }

    #[test]
    fn a_booking_and_its_entry_have_every_text_at_its_limit() {
        let (_dir, db) = planted(Scenario::Long, TODAY);
        let bookings = db.bookings().unwrap();
        let found = bookings.iter().find(|b| {
            let d = &b.booking.details;
            (chars(d.title()), chars(d.note()), d.people()) == (TITLE, NOTE, Some(999))
        });
        let booking = found.expect("a booking at every limit");
        let entries = db.entries_of_booking(booking.booking.id).unwrap();
        assert!(
            entries
                .iter()
                .any(|e| (chars(e.details.title()), chars(e.details.note())) == (TITLE, NOTE))
        );
    }

    #[test]
    fn two_hundred_customers_and_bookings_spread_over_sixty_days_each_way() {
        let (_dir, db) = planted(Scenario::Long, TODAY);
        assert!(db.customers().unwrap().len() >= 200);
        let bookings = db.bookings().unwrap();
        assert!(bookings.len() >= 200);
        let days: Vec<_> = bookings.iter().map(|b| b.booking.day).collect();
        let offset = |n: i32| TODAY.checked_add(jiff::Span::new().days(n)).unwrap();
        assert!(days.iter().all(|d| *d >= offset(-60) && *d <= offset(60)));
        assert!(days.iter().any(|d| *d <= offset(-55)));
        assert!(days.iter().any(|d| *d >= offset(55)));
    }

    #[test]
    fn every_fifth_booking_is_in_editing_paid_and_unpaid_ones_among_them() {
        let (_dir, db) = planted(Scenario::Long, TODAY);
        let bookings = db.bookings().unwrap();
        let listed = oh3_core::editing(&bookings);
        assert_eq!(listed.len(), 40);
        assert!(listed.iter().any(|b| b.booking.paid), "no paid one");
        assert!(listed.iter().any(|b| !b.booking.paid), "no unpaid one");
        assert!(
            oh3_core::unpaid(&bookings).len() > 100,
            "the unpaid list does not scroll"
        );
    }
}
