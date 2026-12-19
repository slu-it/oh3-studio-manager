//! Tests of what the entry type sheet's Save does (`save_outcome`) and of `shared_with`.

use super::type_sheet::{Mode, Problem, SaveOutcome, save_outcome, shared_with};
use oh3_core::{EntryType, StaffingRole, TypeFields, TypePattern};
use oh3_ui::store::StoreCommand;
use oh3_ui::test_support::{kind, type_fields, type_id};
use rstest::rstest;

fn types() -> Vec<EntryType> {
    vec![
        kind(1, "Ärger", TypePattern::Plain),
        kind(2, "Shooting", TypePattern::Stripes),
    ]
}

#[rstest]
#[case::empty("", Problem::Empty)]
#[case::blank("   ", Problem::Empty)]
#[case::too_long(&"x".repeat(51), Problem::TooLong)]
#[case::same_name("Shooting", Problem::Taken)]
#[case::same_name_in_another_case("ÄRGER", Problem::Taken)]
#[case::same_name_trimmed("  ärger ", Problem::Taken)]
fn a_new_name_that_is_empty_too_long_or_taken_is_invalid(#[case] text: &str, #[case] problem: Problem) {
    assert_eq!(
        save_outcome(&Mode::New, text, TypePattern::Plain, StaffingRole::NeedsFree, &types()),
        SaveOutcome::Invalid(problem)
    );
}

#[test]
fn exactly_the_longest_name_is_valid() {
    let text = "x".repeat(50);

    assert_eq!(
        save_outcome(&Mode::New, &text, TypePattern::Plain, StaffingRole::NeedsFree, &types()),
        SaveOutcome::Send(StoreCommand::AddType(type_fields(&text, TypePattern::Plain, false)))
    );
}

#[rstest]
#[case::plain(TypePattern::Plain)]
#[case::stripes(TypePattern::Stripes)]
#[case::reverse_stripes(TypePattern::ReverseStripes)]
#[case::dots(TypePattern::Dots)]
#[case::wide_stripes(TypePattern::WideStripes)]
fn a_new_type_is_added_with_the_trimmed_name_and_the_pattern(#[case] pattern: TypePattern) {
    assert_eq!(
        save_outcome(&Mode::New, "  Umbau ", pattern, StaffingRole::NeedsFree, &types()),
        SaveOutcome::Send(StoreCommand::AddType(type_fields("Umbau", pattern, false)))
    );
}

/// Shooting (2) with the planning role `staffing`.
fn shooting(staffing: StaffingRole) -> EntryType {
    EntryType {
        staffing,
        ..kind(2, "Shooting", TypePattern::Stripes)
    }
}

/// What updating Shooting (2) to `text` with stripes and `staffing` sends.
fn update(text: &str, staffing: StaffingRole) -> SaveOutcome {
    SaveOutcome::Send(StoreCommand::UpdateType(
        type_id(2),
        TypeFields {
            staffing,
            ..type_fields(text, TypePattern::Stripes, false)
        },
    ))
}

#[rstest]
#[case::binding(StaffingRole::Binds)]
#[case::needing_somebody_free(StaffingRole::NeedsFree)]
#[case::marking(StaffingRole::Marker)]
fn a_changed_name_updates_the_type_and_keeps_its_planning_role(#[case] staffing: StaffingRole) {
    assert_eq!(
        save_outcome(
            &Mode::Edit(shooting(staffing)),
            "Fotoshooting",
            TypePattern::Stripes,
            staffing,
            &types()
        ),
        update("Fotoshooting", staffing)
    );
}

#[rstest]
#[case::free_to_binds(StaffingRole::NeedsFree, StaffingRole::Binds)]
#[case::binds_to_free(StaffingRole::Binds, StaffingRole::NeedsFree)]
#[case::marker_to_binds(StaffingRole::Marker, StaffingRole::Binds)]
#[case::binds_to_marker(StaffingRole::Binds, StaffingRole::Marker)]
fn a_changed_role_alone_updates_the_type(#[case] before: StaffingRole, #[case] after: StaffingRole) {
    assert_eq!(
        save_outcome(
            &Mode::Edit(shooting(before)),
            "Shooting",
            TypePattern::Stripes,
            after,
            &types()
        ),
        update("Shooting", after)
    );
}

#[rstest]
#[case::binding(StaffingRole::Binds)]
#[case::needing_somebody_free(StaffingRole::NeedsFree)]
#[case::marking(StaffingRole::Marker)]
fn a_new_type_is_added_with_the_role_it_is_given(#[case] staffing: StaffingRole) {
    assert_eq!(
        save_outcome(&Mode::New, "Umbau", TypePattern::Plain, staffing, &types()),
        SaveOutcome::Send(StoreCommand::AddType(TypeFields {
            staffing,
            ..type_fields("Umbau", TypePattern::Plain, false)
        }))
    );
}

#[test]
fn a_changed_pattern_alone_updates_the_type() {
    assert_eq!(
        save_outcome(
            &Mode::Edit(kind(2, "Shooting", TypePattern::Stripes)),
            "Shooting",
            TypePattern::Plain,
            StaffingRole::NeedsFree,
            &types()
        ),
        SaveOutcome::Send(StoreCommand::UpdateType(
            type_id(2),
            type_fields("Shooting", TypePattern::Plain, false)
        ))
    );
}

#[rstest]
#[case::stripes(TypePattern::Stripes)]
#[case::dots(TypePattern::Dots)]
fn nothing_changed_closes_without_a_command(#[case] pattern: TypePattern) {
    assert_eq!(
        save_outcome(
            &Mode::Edit(kind(2, "Shooting", pattern)),
            " Shooting ",
            pattern,
            StaffingRole::NeedsFree,
            &types()
        ),
        SaveOutcome::Unchanged
    );
}

#[test]
fn a_type_may_change_its_own_name_to_another_case() {
    assert_eq!(
        save_outcome(
            &Mode::Edit(kind(1, "Ärger", TypePattern::Plain)),
            "ÄRGER",
            TypePattern::Plain,
            StaffingRole::NeedsFree,
            &types()
        ),
        SaveOutcome::Send(StoreCommand::UpdateType(
            type_id(1),
            type_fields("ÄRGER", TypePattern::Plain, false)
        ))
    );
}

#[test]
fn an_edited_type_cannot_take_another_types_name() {
    assert_eq!(
        save_outcome(
            &Mode::Edit(kind(1, "Ärger", TypePattern::Plain)),
            "shooting",
            TypePattern::Plain,
            StaffingRole::NeedsFree,
            &types()
        ),
        SaveOutcome::Invalid(Problem::Taken)
    );
}

#[test]
fn an_edited_type_with_an_emptied_name_is_invalid() {
    assert_eq!(
        save_outcome(
            &Mode::Edit(kind(1, "Ärger", TypePattern::Plain)),
            "",
            TypePattern::Plain,
            StaffingRole::NeedsFree,
            &types()
        ),
        SaveOutcome::Invalid(Problem::Empty)
    );
}

fn shared(pattern: TypePattern, editing: Option<u128>) -> Vec<String> {
    let types = vec![
        kind(1, "Ärger", TypePattern::Plain),
        kind(2, "Shooting", TypePattern::Stripes),
        kind(3, "Mietstudio", TypePattern::Dots),
        kind(4, "Event", TypePattern::Stripes),
        kind(5, "Umbau", TypePattern::Plain),
        kind(6, "Messe", TypePattern::Stripes),
    ];
    shared_with(pattern, editing.map(type_id), &types)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[test]
fn plain_is_shared_with_nobody_even_when_other_types_are_plain() {
    assert_eq!(shared(TypePattern::Plain, None), Vec::<String>::new());
}

#[test]
fn a_new_type_lists_every_type_with_the_pattern_in_list_order() {
    assert_eq!(shared(TypePattern::Stripes, None), ["Shooting", "Event", "Messe"]);
}

#[test]
fn an_edited_type_is_left_out_of_its_own_note() {
    assert_eq!(shared(TypePattern::Stripes, Some(2)), ["Event", "Messe"]);
    assert_eq!(shared(TypePattern::Dots, Some(3)), Vec::<String>::new());
}

#[test]
fn a_pattern_no_other_type_has_lists_nobody() {
    assert_eq!(shared(TypePattern::WideStripes, None), Vec::<String>::new());
}
