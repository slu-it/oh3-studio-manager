//! Tests of the backup file names.

use jiff::ZonedDateTime;
use jiff::civil::date;
use rstest::rstest;

use super::{BackupKind, BackupName};

fn at(tz: &str, y: i16, mo: i8, d: i8, h: i8, mi: i8, s: i8) -> ZonedDateTime {
    date(y, mo, d).at(h, mi, s, 0).in_tz(tz).unwrap()
}

fn winter() -> ZonedDateTime {
    at("Europe/Berlin", 2026, 12, 19, 14, 0, 5)
}

#[rstest]
#[case(BackupKind::Interval, "interval")]
#[case(BackupKind::Manual, "manual")]
#[case(BackupKind::Exit, "exit")]
#[case(BackupKind::PreUpdate, "pre-update")]
#[case(BackupKind::PreRestore, "pre-restore")]
fn a_kind_has_its_code_and_is_found_again_by_it(#[case] kind: BackupKind, #[case] code: &str) {
    assert_eq!(kind.code(), code);
    assert_eq!(BackupKind::from_code(code), Some(kind));
}

#[rstest]
#[case("Interval")]
#[case("pre_update")]
#[case("")]
#[case("interval ")]
#[case("pre-update-2")]
fn a_code_that_is_not_exactly_a_kind_is_refused(#[case] code: &str) {
    assert_eq!(BackupKind::from_code(code), None);
}

#[rstest]
#[case(BackupKind::Interval, Some(12))]
#[case(BackupKind::Manual, None)]
#[case(BackupKind::Exit, Some(1))]
#[case(BackupKind::PreUpdate, None)]
#[case(BackupKind::PreRestore, None)]
fn a_kind_keeps_its_number_of_backups(#[case] kind: BackupKind, #[case] keep: Option<usize>) {
    assert_eq!(kind.keep(), keep);
}

#[test]
fn all_lists_each_kind_once() {
    for (i, a) in BackupKind::ALL.iter().enumerate() {
        for b in &BackupKind::ALL[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

#[rstest]
#[case::berlin_winter(
    winter(),
    BackupKind::Interval,
    1,
    "oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3"
)]
#[case::berlin_summer(
    at("Europe/Berlin", 2026, 7, 1, 9, 5, 0),
    BackupKind::Manual,
    1,
    "oh3-backup_2026-07-01_09-05-00+0200_manual.sqlite3"
)]
#[case::utc(
    at("UTC", 2026, 1, 2, 3, 4, 5),
    BackupKind::Exit,
    1,
    "oh3-backup_2026-01-02_03-04-05+0000_exit.sqlite3"
)]
#[case::negative_offset(
    at("America/New_York", 2026, 12, 19, 8, 0, 0),
    BackupKind::PreUpdate,
    1,
    "oh3-backup_2026-12-19_08-00-00-0500_pre-update.sqlite3"
)]
#[case::half_hour_offset(
    at("Asia/Kolkata", 2026, 12, 19, 8, 0, 0),
    BackupKind::PreRestore,
    1,
    "oh3-backup_2026-12-19_08-00-00+0530_pre-restore.sqlite3"
)]
#[case::suffix_2(
    winter(),
    BackupKind::Interval,
    2,
    "oh3-backup_2026-12-19_14-00-05+0100_interval-2.sqlite3"
)]
#[case::suffix_17(
    winter(),
    BackupKind::PreUpdate,
    17,
    "oh3-backup_2026-12-19_14-00-05+0100_pre-update-17.sqlite3"
)]
fn the_file_name_has_the_fixed_form(
    #[case] zoned: ZonedDateTime,
    #[case] kind: BackupKind,
    #[case] n: u32,
    #[case] expected: &str,
) {
    let name = BackupName::new(&zoned, kind).with_n(n);
    assert_eq!(name.file_name(), expected);
    assert_eq!(name.kind(), kind);
    assert_eq!(name.n(), n);
}

#[test]
fn with_n_1_means_no_suffix() {
    let name = BackupName::new(&winter(), BackupKind::Exit).with_n(5).with_n(1);
    assert_eq!(name.file_name(), "oh3-backup_2026-12-19_14-00-05+0100_exit.sqlite3");
}

#[test]
fn the_instant_is_the_zoned_time_itself() {
    for zoned in [
        winter(),
        at("America/New_York", 2026, 12, 19, 8, 0, 0),
        at("UTC", 2026, 1, 2, 3, 4, 5),
    ] {
        assert_eq!(
            BackupName::new(&zoned, BackupKind::Interval).instant(),
            zoned.timestamp()
        );
    }
}

#[rstest]
#[case::berlin_winter(winter())]
#[case::berlin_summer(at("Europe/Berlin", 2026, 7, 1, 9, 5, 0))]
#[case::utc(at("UTC", 2026, 1, 2, 3, 4, 5))]
#[case::negative(at("America/New_York", 2026, 12, 19, 8, 0, 0))]
#[case::half_hour(at("Asia/Kolkata", 2026, 12, 19, 8, 0, 0))]
fn a_formatted_name_parses_back_for_every_kind_and_suffix(#[case] zoned: ZonedDateTime) {
    for kind in BackupKind::ALL {
        for n in [1, 2, 17, u32::MAX] {
            let name = BackupName::new(&zoned, kind).with_n(n);
            let parsed = BackupName::parse(&name.file_name()).unwrap();
            assert_eq!(parsed, name);
            assert_eq!(parsed.instant(), zoned.timestamp());
            assert_eq!(parsed.kind(), kind);
            assert_eq!(parsed.n(), n);
        }
    }
}

#[test]
fn a_name_without_suffix_has_n_1() {
    let parsed = BackupName::parse("oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3").unwrap();
    assert_eq!(parsed.n(), 1);
}

#[rstest]
#[case::upper_case_kind("oh3-backup_2026-12-19_14-00-05+0100_Interval.sqlite3")]
#[case::upper_case_prefix("OH3-backup_2026-12-19_14-00-05+0100_interval.sqlite3")]
#[case::upper_case_extension("oh3-backup_2026-12-19_14-00-05+0100_interval.SQLITE3")]
#[case::unknown_kind("oh3-backup_2026-12-19_14-00-05+0100_daily.sqlite3")]
#[case::space_before_copy("oh3-backup_2026-12-19_14-00-05+0100_interval Kopie.sqlite3")]
#[case::space_inside("oh3-backup_2026-12-19 14-00-05+0100_interval.sqlite3")]
#[case::text_after("oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3.bak")]
#[case::text_before("x oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3")]
#[case::dot_before(".oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3")]
#[case::suffix_1("oh3-backup_2026-12-19_14-00-05+0100_interval-1.sqlite3")]
#[case::suffix_0("oh3-backup_2026-12-19_14-00-05+0100_interval-0.sqlite3")]
#[case::suffix_with_leading_zero("oh3-backup_2026-12-19_14-00-05+0100_interval-02.sqlite3")]
#[case::suffix_beyond_u32("oh3-backup_2026-12-19_14-00-05+0100_interval-4294967296.sqlite3")]
#[case::suffix_empty("oh3-backup_2026-12-19_14-00-05+0100_interval-.sqlite3")]
#[case::suffix_signed("oh3-backup_2026-12-19_14-00-05+0100_interval-+2.sqlite3")]
#[case::suffix_not_digits("oh3-backup_2026-12-19_14-00-05+0100_interval-x.sqlite3")]
#[case::suffix_on_pre_update_unknown("oh3-backup_2026-12-19_14-00-05+0100_pre-update-x.sqlite3")]
#[case::invalid_date("oh3-backup_2026-02-30_14-00-05+0100_interval.sqlite3")]
#[case::month_13("oh3-backup_2026-13-01_14-00-05+0100_interval.sqlite3")]
#[case::hour_24("oh3-backup_2026-12-19_24-00-05+0100_interval.sqlite3")]
#[case::minute_60("oh3-backup_2026-12-19_14-60-05+0100_interval.sqlite3")]
#[case::second_60("oh3-backup_2026-12-19_14-00-60+0100_interval.sqlite3")]
#[case::missing_offset("oh3-backup_2026-12-19_14-00-05_interval.sqlite3")]
#[case::z_instead_of_offset("oh3-backup_2026-12-19_14-00-05Z_interval.sqlite3")]
#[case::offset_hour_24("oh3-backup_2026-12-19_14-00-05+2400_interval.sqlite3")]
#[case::offset_minute_60("oh3-backup_2026-12-19_14-00-05+0160_interval.sqlite3")]
#[case::offset_with_colon("oh3-backup_2026-12-19_14-00-05+01:00_interval.sqlite3")]
#[case::offset_without_sign("oh3-backup_2026-12-19_14-00-05 0100_interval.sqlite3")]
#[case::negative_zero_offset("oh3-backup_2026-12-19_14-00-05-0000_interval.sqlite3")]
#[case::short_year("oh3-backup_26-12-19_14-00-05+0100_interval.sqlite3")]
#[case::short_day("oh3-backup_2026-12-9_14-00-05+0100_interval.sqlite3")]
#[case::plus_in_date("oh3-backup_+026-12-19_14-00-05+0100_interval.sqlite3")]
#[case::arabic_indic_digits("oh3-backup_٢٠٢٦-12-19_14-00-05+0100_interval.sqlite3")]
#[case::fullwidth_digits("oh3-backup_2026-12-19_１4-00-05+0100_interval.sqlite3")]
#[case::non_ascii_kind("oh3-backup_2026-12-19_14-00-05+0100_interva\u{ef}.sqlite3")]
#[case::instant_beyond_the_range("oh3-backup_9999-12-31_23-59-59-2359_interval.sqlite3")]
#[case::non_ascii_char_across_the_split_point("oh3-backup_2026-12-1\u{e9}_14-00-05+0100_interval.sqlite3")]
#[case::far_too_short("oh3-backup_2026.sqlite3")]
#[case::nothing_between_prefix_and_suffix("oh3-backup_.sqlite3")]
#[case::sign_inside_the_offset_digits("oh3-backup_2026-12-19_14-00-05+-100_interval.sqlite3")]
#[case::second_plus_inside_the_offset_digits("oh3-backup_2026-12-19_14-00-05++100_interval.sqlite3")]
#[case::empty("")]
#[case::only_prefix("oh3-backup_")]
#[case::no_kind("oh3-backup_2026-12-19_14-00-05+0100_.sqlite3")]
fn a_name_that_is_not_exactly_a_backups_is_not_a_backup(#[case] file_name: &str) {
    assert_eq!(BackupName::parse(file_name), None);
}

#[test]
fn the_latest_valid_offset_and_seconds_are_still_a_backup() {
    let parsed = BackupName::parse("oh3-backup_2026-12-19_23-59-59-2359_interval.sqlite3").unwrap();
    assert_eq!(
        parsed.file_name(),
        "oh3-backup_2026-12-19_23-59-59-2359_interval.sqlite3"
    );
}

#[test]
fn an_instant_after_the_fall_back_is_newer_though_its_clock_reads_earlier() {
    // 2026-10-25: 02:30+0200 is 00:30Z, 02:15+0100 is 01:15Z.
    let first = BackupName::parse("oh3-backup_2026-10-25_02-30-00+0200_interval.sqlite3").unwrap();
    let second = BackupName::parse("oh3-backup_2026-10-25_02-15-00+0100_interval.sqlite3").unwrap();
    assert!(first < second);
    assert!(second > first);
}

#[test]
fn the_same_second_is_ordered_by_n() {
    let one = BackupName::parse("oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3").unwrap();
    let two = BackupName::parse("oh3-backup_2026-12-19_14-00-05+0100_interval-2.sqlite3").unwrap();
    let ten = BackupName::parse("oh3-backup_2026-12-19_14-00-05+0100_interval-10.sqlite3").unwrap();
    assert!(one < two);
    assert!(two < ten);
}

#[test]
fn the_same_instant_in_other_offsets_is_ordered_consistently_with_equality() {
    let a = BackupName::parse("oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3").unwrap();
    let b = BackupName::parse("oh3-backup_2026-12-19_13-00-05+0000_interval.sqlite3").unwrap();
    assert_ne!(a, b);
    assert_ne!(a.cmp(&b), std::cmp::Ordering::Equal);
    assert_eq!(a.cmp(&a.clone()), std::cmp::Ordering::Equal);
    let manual = BackupName::parse("oh3-backup_2026-12-19_14-00-05+0100_manual.sqlite3").unwrap();
    assert_ne!(a.cmp(&manual), std::cmp::Ordering::Equal);
}

#[test]
fn partial_cmp_agrees_with_cmp() {
    let a = BackupName::parse("oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3").unwrap();
    let b = BackupName::parse("oh3-backup_2026-12-19_14-00-06+0100_interval.sqlite3").unwrap();
    assert_eq!(a.partial_cmp(&b), Some(std::cmp::Ordering::Less));
}

#[test]
fn the_temp_name_is_a_hidden_nosync_file_of_the_final_name() {
    let name = BackupName::new(&winter(), BackupKind::Interval).with_n(2);
    assert_eq!(
        name.temp_name(),
        ".oh3-backup_2026-12-19_14-00-05+0100_interval-2.sqlite3.tmp.nosync"
    );
}

#[test]
fn a_temp_name_parses_back_to_its_final_name() {
    for kind in BackupKind::ALL {
        for n in [1, 3] {
            let name = BackupName::new(&winter(), kind).with_n(n);
            assert_eq!(BackupName::parse_temp(&name.temp_name()), Some(name));
        }
    }
}

#[rstest]
#[case::final_name("oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3")]
#[case::no_dot("oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3.tmp.nosync")]
#[case::no_suffix(".oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3")]
#[case::other_suffix(".oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3.tmp")]
#[case::broken_inner(".oh3-backup_2026-02-30_14-00-05+0100_interval.sqlite3.tmp.nosync")]
#[case::inner_with_copy(".oh3-backup_2026-12-19_14-00-05+0100_interval Kopie.sqlite3.tmp.nosync")]
#[case::inner_suffix_1(".oh3-backup_2026-12-19_14-00-05+0100_interval-1.sqlite3.tmp.nosync")]
#[case::double_dot("..oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3.tmp.nosync")]
#[case::text_after(".oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3.tmp.nosync.bak")]
#[case::empty("")]
#[case::dot_only(".")]
#[case::just_the_ends(".tmp.nosync")]
fn a_file_name_that_is_not_exactly_a_temp_of_a_backup_is_not_a_temp(#[case] file_name: &str) {
    assert_eq!(BackupName::parse_temp(file_name), None);
}

#[test]
fn parsing_hostile_variants_of_a_valid_name_never_panics() {
    for valid in [
        "oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3".to_string(),
        "oh3-backup_2026-12-19_14-00-05-0500_pre-update-17.sqlite3".to_string(),
    ] {
        let mut inputs: Vec<Vec<u8>> = Vec::new();
        let bytes = valid.as_bytes();
        for end in 0..=bytes.len() {
            inputs.push(bytes[..end].to_vec());
        }
        for pos in 0..bytes.len() {
            for replacement in [Some(b'0'), Some(b'x'), Some(b'-'), Some(b'_'), None] {
                let mut changed = bytes.to_vec();
                match replacement {
                    Some(b) => changed[pos] = b,
                    None => {
                        changed.remove(pos);
                    }
                }
                inputs.push(changed);
            }
        }
        for input in inputs {
            let Ok(text) = String::from_utf8(input) else { continue };
            for name in [
                BackupName::parse(&text),
                BackupName::parse_temp(&format!(".{text}.tmp.nosync")),
            ]
            .into_iter()
            .flatten()
            {
                assert_eq!(name.file_name(), text);
            }
        }
    }
}

#[test]
fn the_name_of_a_time_with_nanoseconds_equals_its_own_parsed_file_name() {
    for kind in BackupKind::ALL {
        let zoned = date(2026, 12, 19)
            .at(14, 0, 5, 123_456_789)
            .in_tz("Europe/Berlin")
            .unwrap();
        let name = BackupName::new(&zoned, kind);
        assert_eq!(BackupName::parse(&name.file_name()), Some(name));
    }
}
