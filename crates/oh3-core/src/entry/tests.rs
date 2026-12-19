//! Tests of entry ids, entry type names and patterns, and the seed types.

use rstest::rstest;
use uuid::{Uuid, Variant};

use super::*;

#[rstest]
#[case::entry(|| EntryId::new().0)]
#[case::entry_type(|| EntryTypeId::new().0)]
fn new_ids_are_uuid_version_7(#[case] new: fn() -> Uuid) {
    assert_eq!(new().get_version_num(), 7);
}

// uuid's now_v7 orders the ids one process makes, even in the same millisecond (see StudioId's test).
#[rstest]
#[case::entry(|| EntryId::new().0)]
#[case::entry_type(|| EntryTypeId::new().0)]
fn ids_made_later_compare_greater(#[case] new: fn() -> Uuid) {
    let ids: Vec<Uuid> = (0..1000).map(|_| new()).collect();

    assert_eq!(ids.windows(2).find(|pair| pair[0] >= pair[1]), None);
}

const SOME_ID: u128 = 0x0193_b3c4_8f5e_7a3b_9c4d_1234_5678_9abc;

#[rstest]
#[case::entry(EntryId(Uuid::from_u128(SOME_ID)).to_string())]
#[case::entry_type(EntryTypeId(Uuid::from_u128(SOME_ID)).to_string())]
fn an_id_reads_as_the_hyphenated_uuid(#[case] text: String) {
    assert_eq!(text, "0193b3c4-8f5e-7a3b-9c4d-123456789abc");
}

#[test]
fn the_seed_types_are_the_five_studio_types_in_order() {
    let names: Vec<&str> = SEED_ENTRY_TYPES.iter().map(|(_, name)| *name).collect();

    assert_eq!(
        names,
        ["Fotoshooting", "Mietstudio", "All-You-Can-Shoot", "Blockiert", "Event"]
    );
}

#[test]
fn the_seed_ids_are_uuid_version_7_of_2026_12_13() {
    for (id, _) in SEED_ENTRY_TYPES {
        // 1_797_120_000 s since the epoch is 2026-12-13 00:00:00 UTC.
        let made = id.0.get_timestamp().map(|ts| ts.to_unix());
        assert_eq!(
            (id.0.get_version_num(), id.0.get_variant(), made),
            (7, Variant::RFC4122, Some((1_797_120_000, 0)))
        );
    }
}

#[test]
fn the_seed_ids_are_distinct_and_in_order() {
    let ids: Vec<EntryTypeId> = SEED_ENTRY_TYPES.iter().map(|(id, _)| *id).collect();

    assert_eq!(ids.windows(2).find(|pair| pair[0] >= pair[1]), None);
}

#[rstest]
#[case::empty("")]
#[case::only_spaces("   ")]
#[case::only_control_chars("\0\t\n")]
fn blank_type_names_are_empty(#[case] input: &str) {
    assert_eq!(TypeName::parse(input), Err(NameError::Empty));
}

#[rstest]
#[case::surrounding_spaces("  Event  ", "Event")]
#[case::newline_inside("Mini\nShooting", "Mini Shooting")]
#[case::nul_inside("a\0b", "a b")]
#[case::at_the_limit("ä".repeat(MAX_TYPE_NAME_CHARS), "ä".repeat(MAX_TYPE_NAME_CHARS))]
fn type_names_are_one_trimmed_line(#[case] input: String, #[case] stored: String) {
    assert_eq!(TypeName::parse(&input).map(|n| n.as_str().to_owned()), Ok(stored));
}

#[rstest]
#[case::ascii("a".repeat(MAX_TYPE_NAME_CHARS + 1))]
#[case::two_byte_chars("ä".repeat(MAX_TYPE_NAME_CHARS + 1))]
fn type_names_over_50_characters_are_too_long(#[case] input: String) {
    assert_eq!(
        TypeName::parse(&input),
        Err(NameError::TooLong {
            max: MAX_TYPE_NAME_CHARS
        })
    );
}

#[test]
fn every_pattern_is_found_again_by_its_key() {
    for pattern in TypePattern::ALL {
        assert_eq!(TypePattern::from_key(pattern.key()), Some(pattern));
    }
}

#[test]
fn the_pattern_keys_are_the_patterns_in_order() {
    let keys: Vec<&str> = TypePattern::ALL.iter().map(|p| p.key()).collect();

    assert_eq!(keys, ["plain", "stripes", "reverse_stripes", "dots", "wide_stripes"]);
}

#[rstest]
#[case::capitalised("Stripes")]
#[case::empty("")]
#[case::unknown("grey")]
#[case::leading_space(" plain")]
fn other_texts_are_no_pattern_key(#[case] key: &str) {
    assert_eq!(TypePattern::from_key(key), None);
}

#[test]
fn the_default_pattern_is_plain() {
    assert_eq!(TypePattern::default(), TypePattern::Plain);
}

#[test]
fn every_staffing_role_is_found_again_by_its_key() {
    let found: Vec<Option<StaffingRole>> = StaffingRole::ALL
        .iter()
        .map(|role| StaffingRole::from_key(role.key()))
        .collect();

    assert_eq!(found, StaffingRole::ALL.map(Some));
}

#[test]
fn the_staffing_role_keys_are_the_roles_in_order() {
    let keys: Vec<&str> = StaffingRole::ALL.iter().map(|role| role.key()).collect();

    assert_eq!(keys, ["binds", "free", "marker"]);
}

#[rstest]
#[case::empty("")]
#[case::capitalised("Binds")]
#[case::the_old_flag("needs_person")]
#[case::trailing_space("free ")]
fn other_texts_are_no_staffing_role_key(#[case] key: &str) {
    assert_eq!(StaffingRole::from_key(key), None);
}

#[test]
fn a_type_needs_somebody_free_by_default() {
    assert_eq!(StaffingRole::default(), StaffingRole::NeedsFree);
}

fn name(text: &str) -> TypeName {
    TypeName::parse(text).unwrap()
}

#[rstest]
#[case::identical("Event", "Event", true)]
#[case::upper_case("Event", "EVENT", true)]
#[case::umlaut("ÄRGER", "ärger", true)]
#[case::different("Event", "Events", false)]
// `to_lowercase` maps characters one to one: "ß" stays "ß", "SS" becomes "ss".
#[case::sharp_s_is_not_ss("Straße", "STRASSE", false)]
fn type_names_are_the_same_ignoring_case(#[case] a: &str, #[case] b: &str, #[case] same: bool) {
    assert_eq!((name(a).same_as(&name(b)), name(b).same_as(&name(a))), (same, same));
}

fn at_second(second: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(second).unwrap()
}

fn time(start: i64, end: i64) -> TimeRange {
    TimeRange::new(at_second(start), at_second(end)).unwrap()
}

fn stored(id: u128, studio: u128, start: i64, end: i64) -> CalendarEntry {
    CalendarEntry {
        id: EntryId(Uuid::from_u128(id)),
        studio: StudioId(Uuid::from_u128(studio)),
        kind: None,
        time: time(start, end),
        link: EntryLink::Standalone(None),
        details: EntryDetails::default(),
    }
}

fn ids(found: &[&CalendarEntry]) -> Vec<u128> {
    found.iter().map(|b| b.id.0.as_u128()).collect()
}

#[test]
fn overlapping_finds_the_entries_that_share_time() {
    let entries = [
        stored(1, 7, 0, 100),
        stored(2, 7, 50, 150),
        stored(3, 7, 150, 200),
        stored(4, 7, 120, 130),
        stored(5, 7, 300, 400),
    ];

    let found = overlapping(&time(100, 150), StudioId(Uuid::from_u128(7)), None, &entries);

    // 1 ends where the time starts and 3 starts where it ends: touching is no overlap.
    assert_eq!(ids(&found), [2, 4]);
}

#[test]
fn overlapping_lists_the_earliest_start_first() {
    let entries = [stored(1, 7, 60, 90), stored(2, 7, 40, 70), stored(3, 7, 50, 200)];

    let found = overlapping(&time(0, 100), StudioId(Uuid::from_u128(7)), None, &entries);

    assert_eq!(ids(&found), [2, 3, 1]);
}

#[test]
fn overlapping_leaves_out_other_studios() {
    let entries = [stored(1, 7, 0, 100), stored(2, 8, 0, 100)];

    let found = overlapping(&time(50, 60), StudioId(Uuid::from_u128(7)), None, &entries);

    assert_eq!(ids(&found), [1]);
}

#[test]
fn overlapping_leaves_out_the_edited_entry() {
    let entries = [stored(1, 7, 0, 100), stored(2, 7, 0, 100)];

    let found = overlapping(
        &time(50, 60),
        StudioId(Uuid::from_u128(7)),
        Some(EntryId(Uuid::from_u128(1))),
        &entries,
    );

    assert_eq!(ids(&found), [2]);
}

#[rstest]
#[case::standalone(EntryLink::Standalone(None), None)]
#[case::standalone_for_a_customer(EntryLink::Standalone(Some(CustomerId(Uuid::from_u128(4)))), None)]
#[case::of_a_booking(
    EntryLink::Booking(BookingId(Uuid::from_u128(5))),
    Some(BookingId(Uuid::from_u128(5)))
)]
fn a_link_names_its_booking(#[case] link: EntryLink, #[case] booking: Option<BookingId>) {
    assert_eq!(link.booking(), booking);
}
