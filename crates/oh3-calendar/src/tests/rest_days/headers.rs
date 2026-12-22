//! Where the header cells put "Ruhetag" when the column is too narrow for it beside the date: under it, or nowhere.

use super::*;

/// A window whose week columns hold the label, but not after the date.
const NARROW: egui::Vec2 = vec2(900.0, 700.0);

#[rstest]
#[case::german("de", "Mo 14.12.", "Ruhetag")]
#[case::english("en", "Mon 14 Dec", "Rest day")]
fn a_label_without_room_after_the_date_stands_under_it(#[case] locale: &str, #[case] day: &str, #[case] word: &str) {
    let harness = resting(Fixture::new(), &[Weekday::Monday]).harness_sized(locale, NARROW);

    let cell = header(&harness, day);
    let (date, ..) = painted_one(&harness, day);
    let (label, color, _) = painted_one(&harness, word);
    assert!((label.left() - date.left()).abs() < 0.5, "{label:?} under {date:?}");
    assert!((label.top() - date.bottom()).abs() < 0.5, "{label:?} under {date:?}");
    assert!(
        (f32::midpoint(date.top(), label.bottom()) - cell.center().y).abs() < 0.5,
        "{date:?} and {label:?} in {cell:?}"
    );
    assert!(cell.contains_rect(date) && cell.contains_rect(label), "{cell:?}");
    assert_eq!(color, harness.ctx.global_style().visuals.weak_text_color());
    assert_eq!(header_name(&harness, day), format!("{day}, {word}"));
}

#[test]
fn a_day_beside_a_stacked_one_keeps_its_date_where_it_was() {
    let harness = resting(Fixture::new(), &[Weekday::Monday]).harness_sized("de", NARROW);
    let without = Fixture::new().harness_sized("de", NARROW);

    let tuesday = painted_one(&harness, "Di 15.12.").0;

    assert_eq!(tuesday, painted_one(&without, "Di 15.12.").0);
    assert!(
        painted_one(&harness, "Mo 14.12.").0.top() < tuesday.top(),
        "the rest day's date moved up"
    );
}

#[test]
fn every_rest_day_of_a_week_has_its_label_in_the_same_place() {
    let (mut beside, mut under) = (0, 0);
    // A step of a point is a seventh of one in a column: the widths at which only some dates have room are among them.
    for width in 950..=1150u16 {
        let size = vec2(f32::from(width), 700.0);
        let harness = resting(Fixture::new(), &EVERY_DAY).harness_sized("de", size);
        let dates: Vec<Rect> = WEEK.iter().map(|day| painted_one(&harness, day).0).collect();
        let stacked = labels(&harness, "Ruhetag")
            .iter()
            .filter(|(label, _)| dates.iter().any(|date| (label.left() - date.left()).abs() < 0.5))
            .count();

        assert_eq!(labels(&harness, "Ruhetag").len(), 7, "width {width}");
        match stacked {
            0 => beside += 1,
            7 => under += 1,
            _ => panic!("width {width}: {stacked} of 7 under their dates"),
        }
    }
    assert!(beside > 0 && under > 0, "{beside} beside, {under} under");
}

#[test]
fn only_the_rest_days_dates_decide_where_the_label_goes() {
    // At 1000 points only Friday's date leaves room after it.
    let size = vec2(1000.0, 700.0);
    let friday = resting(Fixture::new(), &[Weekday::Friday]).harness_sized("de", size);
    let every_day = resting(Fixture::new(), &EVERY_DAY).harness_sized("de", size);

    let date = painted_one(&friday, "Fr 18.12.").0;
    let label = painted_one(&friday, "Ruhetag").0;
    assert!(
        (label.left() - (date.right() + crate::grid::TEXT_GAP)).abs() < 0.5,
        "{label:?} after {date:?}"
    );
    for day in WEEK {
        let date = painted_one(&every_day, day).0;
        assert!(
            labels(&every_day, "Ruhetag")
                .iter()
                .any(|(label, _)| (label.left() - date.left()).abs() < 0.5),
            "{day}: no label under it"
        );
    }
}
