//! Tests of searching and sorting by text. The cleaning and the checks of single fields are tested through the models
//! that use them.

use rstest::rstest;

use super::*;

#[rstest]
#[case::start_of_a_field("anna", true)]
#[case::inside_a_field("ülle", true)]
#[case::upper_case_query("MÜLLER", true)]
#[case::words_in_different_fields("example müller", true)]
#[case::words_in_any_order("müller anna", true)]
#[case::words_split_at_any_whitespace("\tanna \n müller ", true)]
#[case::one_word_in_no_field("anna schmidt", false)]
#[case::in_no_field("schmidt", false)]
// Searching folds as sorting does: ü is found as u.
#[case::without_the_umlaut("muller", true)]
#[case::right_to_left_override("an\u{202E}na", false)]
#[case::nul("an\0na", false)]
fn every_word_must_be_in_some_field(#[case] query: &str, #[case] found: bool) {
    assert_eq!(matches(query, &["Anna Müller", "am@EXAMPLE.de"], &[]), found);
}

// The query and the fields fold alike (`sort_key`): case, accents and ß do not count, nor whether a letter with a mark is
// one character or the letter followed by a combining mark (as macOS gives in names of files, for example).
#[rstest]
#[case::without_the_umlaut("muller", "Anna Müller")]
#[case::upper_case_without_the_umlaut("MULLER", "Anna Müller")]
#[case::ss_for_sharp_s("strasse", "Hauptstraße")]
#[case::upper_case_ss_for_sharp_s("STRASSE", "Hauptstraße")]
#[case::sharp_s_for_ss("straße", "Hauptstrasse")]
#[case::without_the_accent("elodie", "Élodie Martin")]
#[case::a_decomposed_umlaut_in_the_query("a\u{308}nne", "Änne")]
#[case::a_decomposed_umlaut_in_the_field("ÄNNE", "A\u{308}nne")]
#[case::turkish_without_marks("sahin yildiz", "Şahin Yıldız")]
#[case::polish_without_marks("lukasz", "Łukasz")]
#[case::a_caron_typed_or_decomposed("Šimon", "S\u{30C}imon")]
fn query_and_fields_fold_alike(#[case] query: &str, #[case] field: &str) {
    assert!(matches(query, &[field], &[]));
}

// The words may not join across two fields, nor two fields into one.
#[test]
fn a_word_does_not_match_across_two_fields() {
    assert!(!matches("annamüller", &["Anna", "Müller"], &[]));
}

#[rstest]
#[case::empty("")]
#[case::spaces("   ")]
#[case::other_whitespace("\t\r\n\u{a0}")]
fn a_blank_query_matches_everything(#[case] query: &str) {
    assert_eq!((matches(query, &["Anna"], &[]), matches(query, &[], &[])), (true, true));
}

#[rstest]
#[case::same_grouping("030 123", true)]
#[case::other_grouping("0301-23/45", true)]
#[case::every_separator("+49 (30) 12-3/4", true)]
#[case::end_of_the_number("3456", true)]
#[case::three_digits("234", true)]
#[case::two_digits("23", false)]
#[case::two_digits_and_separators("+2-3", false)]
#[case::other_digits("999", false)]
#[case::digits_in_another_order("321", false)]
#[case::with_a_letter("030 123 x", false)]
#[case::with_a_dot("030.123", false)]
#[case::arabic_indic_digits("\u{661}\u{662}\u{663}", false)]
fn a_query_like_a_phone_number_is_compared_by_digits(#[case] query: &str, #[case] found: bool) {
    assert_eq!(
        matches(query, &["Anna"], &["", "0049 (30) 12 34-56", "030 123 456"]),
        found
    );
}

#[rstest]
#[case::name_and_number("anna 0170", true)]
#[case::number_and_name("0170 anna", true)]
#[case::the_number_grouped_in_another_way("anna 01-701", true)]
#[case::the_number_in_several_words("anna +49 170 11", true)]
#[case::the_numbers_start_in_a_short_word("anna 0170 1", true)]
#[case::two_parts_of_the_number_around_the_name("0170 anna 222", true)]
#[case::a_number_in_the_name_and_the_phone_number("2026 0170", true)]
#[case::another_name("berta 0170", false)]
#[case::another_number("anna 0171", false)]
#[case::one_of_two_numbers_is_another("0170 anna 999", false)]
#[case::two_digits_beside_the_name("anna 70", false)]
#[case::digits_in_a_word_with_letters("anna x0170", false)]
fn a_number_beside_other_words_is_compared_with_the_phone_by_digits(#[case] query: &str, #[case] found: bool) {
    assert_eq!(
        matches(query, &["Anna 2026", ""], &["0170 111 222", "+49 170 11"]),
        found
    );
}

// The digits of two phones are not one number.
#[test]
fn a_phone_query_does_not_match_across_two_phones() {
    assert!(!matches("3344", &[], &["1133", "4455"]));
}

#[test]
fn a_query_of_digits_is_found_in_a_field_too() {
    assert_eq!(
        (
            matches("2026", &["Hochzeit 2026"], &[]),
            matches("26", &["Hochzeit 2026"], &[])
        ),
        (true, true)
    );
}

#[test]
fn a_query_of_10000_characters_is_compared_whole() {
    let long = "x".repeat(10_000);

    assert_eq!(
        (
            matches(&long, &[&long], &[]),
            matches(&format!("{long}y"), &[&long], &[])
        ),
        (true, false)
    );
}

#[rstest]
#[case::lower_case("Anna MÜLLER", "anna muller")]
#[case::umlauts("äöüÄÖÜ", "aouaou")]
#[case::sharp_s("Straße", "strasse")]
#[case::capital_sharp_s("STRAẞE", "strasse")]
#[case::e("éèê", "eee")]
#[case::a("áàâ", "aaa")]
#[case::o("óòô", "ooo")]
#[case::u("úùû", "uuu")]
#[case::i("íìî", "iii")]
#[case::c_and_n("çñÇÑ", "cncn")]
#[case::other_letters_stay("Þór 📸 1\0", "þor 📸 1\0")]
#[case::combining_marks_go("A\u{308}rzte e\u{301}\u{300}", "arzte e")]
#[case::turkish("Şahin Yıldız Ğ", "sahin yildiz g")]
#[case::polish("Łukasz Świątek Żółć Ńń", "lukasz swiatek zolc nn")]
#[case::czech_and_slovak("Šimon Čapek Žák Řeř Ďť Ňů Ľĺ", "simon capek zak rer dt nu ll")]
#[case::nordic("Åse Ørjan Æbel", "ase orjan aebel")]
#[case::french_and_others("Noël Ïle Œuvre Ÿ ã õ", "noel ile oeuvre y a o")]
#[case::hungarian_and_romanian("Őr Űr Ștefan Țară", "or ur stefan tara")]
fn the_sort_key_is_lower_case_with_base_letters(#[case] text: &str, #[case] key: &str) {
    assert_eq!(sort_key(text), key);
}

#[test]
fn sorting_by_the_key_puts_umlauts_beside_their_base_letter() {
    let mut names = ["Zoe", "Ärzte", "auto", "Arzt", "Özil", "Otto"];

    names.sort_by_key(|name| sort_key(name));

    assert_eq!(names, ["Arzt", "Ärzte", "auto", "Otto", "Özil", "Zoe"]);
}
