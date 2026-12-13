//! Tests of booking ids, booking type names and the seed types.

use rstest::rstest;
use uuid::{Uuid, Variant};

use super::*;

#[rstest]
#[case::booking(|| BookingId::new().0)]
#[case::booking_type(|| BookingTypeId::new().0)]
fn new_ids_are_uuid_version_7(#[case] new: fn() -> Uuid) {
    assert_eq!(new().get_version_num(), 7);
}

// uuid's now_v7 orders the ids one process makes, even in the same millisecond (see StudioId's test).
#[rstest]
#[case::booking(|| BookingId::new().0)]
#[case::booking_type(|| BookingTypeId::new().0)]
fn ids_made_later_compare_greater(#[case] new: fn() -> Uuid) {
    let ids: Vec<Uuid> = (0..1000).map(|_| new()).collect();

    assert_eq!(ids.windows(2).find(|pair| pair[0] >= pair[1]), None);
}

const SOME_ID: u128 = 0x0193_b3c4_8f5e_7a3b_9c4d_1234_5678_9abc;

#[rstest]
#[case::booking(BookingId(Uuid::from_u128(SOME_ID)).to_string())]
#[case::booking_type(BookingTypeId(Uuid::from_u128(SOME_ID)).to_string())]
fn an_id_reads_as_the_hyphenated_uuid(#[case] text: String) {
    assert_eq!(text, "0193b3c4-8f5e-7a3b-9c4d-123456789abc");
}

#[test]
fn the_seed_types_are_the_five_studio_types_in_order() {
    let names: Vec<&str> = SEED_BOOKING_TYPES.iter().map(|(_, name)| *name).collect();

    assert_eq!(
        names,
        ["Fotoshooting", "Mietstudio", "All-You-Can-Shoot", "Blockiert", "Event"]
    );
}

#[test]
fn the_seed_ids_are_uuid_version_7_of_2026_12_13() {
    for (id, _) in SEED_BOOKING_TYPES {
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
    let ids: Vec<BookingTypeId> = SEED_BOOKING_TYPES.iter().map(|(id, _)| *id).collect();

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
