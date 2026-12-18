//! Tests of the staffing marks' geometry: which bars a block part gets, where, and inside the rounded block.

use super::*;
use crate::staffing_colors::ConflictKind::{BackToBack, Overlap};
use egui::vec2;
use jiff::Timestamp;
use jiff::civil::date;
use oh3_core::{EntryId, Quarter, at, day_range};
use rstest::rstest;

/// Monday 14 December 2026.
const DAY: Date = date(2026, 12, 14);

/// The instant the Berlin wall clock shows `hm` ("HH:MM", on the quarter) on `day`.
fn wall(day: Date, hm: &str) -> Timestamp {
    let (hour, minute) = hm.split_once(':').unwrap();
    at(
        day,
        Quarter::from_hm(hour.parse().unwrap(), minute.parse().unwrap()).unwrap(),
    )
}

fn span(start: (Date, &str), end: (Date, &str)) -> TimeRange {
    TimeRange::new(wall(start.0, start.1), wall(end.0, end.1)).unwrap()
}

/// Some partner: which one does not matter to the bars.
fn partner() -> Vec<EntryId> {
    vec![EntryId(uuid::Uuid::from_u128(9))]
}

/// Conflicts that start too close (`top`), end too close (`bottom`), and overlap over `overlaps`.
fn conflicts(top: bool, bottom: bool, overlaps: Vec<TimeRange>) -> EntryConflicts {
    let partners = |marked: bool| if marked { partner() } else { Vec::new() };
    EntryConflicts {
        overlap_partners: partners(!overlaps.is_empty()),
        overlaps,
        ends_too_close: partners(bottom),
        starts_too_close: partners(top),
    }
}

/// One point a minute, from y 0 at the day's midnight.
fn y_at(minutes: u16) -> f32 {
    f32::from(minutes)
}

/// The block of a part from `start` to `end` minutes, 100 pt wide at x 100, inset 1 pt top and bottom as the grid does.
fn block(start: u16, end: u16) -> Rect {
    Rect::from_min_max(pos2(100.0, y_at(start) + 1.0), pos2(200.0, y_at(end) - 1.0))
}

fn bar(kind: ConflictKind, [left, top, right, bottom]: [f32; 4]) -> Bar {
    Bar {
        rect: Rect::from_min_max(pos2(left, top), pos2(right, bottom)),
        kind,
    }
}

/// The bars of the part on `day` of an entry running `time` with `conflicts`, its block from `start` to `end` minutes.
fn bars_of(conflicts: &EntryConflicts, time: TimeRange, day: Date, (start, end): (u16, u16)) -> Vec<Bar> {
    let marks = part_marks(conflicts, &time, &day_range(day));
    bars(block(start, end), &marks, y_at)
}

#[rstest]
#[case::whole_day_has_both(DAY, (600, 720), vec![
    bar(BackToBack, [100.0, 601.0, 200.0, 607.0]),
    bar(BackToBack, [100.0, 713.0, 200.0, 719.0]),
])]
fn a_part_holding_the_start_and_the_end_gets_the_top_and_the_bottom_bar(
    #[case] day: Date,
    #[case] part: (u16, u16),
    #[case] expected: Vec<Bar>,
) {
    let time = span((DAY, "10:00"), (DAY, "12:00"));

    assert_eq!(bars_of(&conflicts(true, true, vec![]), time, day, part), expected);
}

#[rstest]
#[case::the_first_part_holds_the_start(DAY.yesterday().unwrap(), (1320, 1440), vec![
    bar(BackToBack, [100.0, 1321.0, 200.0, 1327.0]),
])]
#[case::a_middle_part_holds_neither(DAY, (0, 1440), vec![])]
#[case::the_last_part_holds_the_end(DAY.tomorrow().unwrap(), (0, 120), vec![
    bar(BackToBack, [100.0, 113.0, 200.0, 119.0]),
])]
fn of_an_entry_across_two_midnights_the_first_part_gets_the_top_bar_and_the_last_the_bottom_bar(
    #[case] day: Date,
    #[case] part: (u16, u16),
    #[case] expected: Vec<Bar>,
) {
    let time = span((DAY.yesterday().unwrap(), "22:00"), (DAY.tomorrow().unwrap(), "02:00"));

    assert_eq!(bars_of(&conflicts(true, true, vec![]), time, day, part), expected);
}

#[rstest]
#[case::only_the_start(true, false, vec![bar(BackToBack, [100.0, 601.0, 200.0, 607.0])])]
#[case::only_the_end(false, true, vec![bar(BackToBack, [100.0, 713.0, 200.0, 719.0])])]
#[case::neither(false, false, vec![])]
fn the_top_bar_says_the_start_is_too_close_and_the_bottom_bar_the_end(
    #[case] top: bool,
    #[case] bottom: bool,
    #[case] expected: Vec<Bar>,
) {
    let time = span((DAY, "10:00"), (DAY, "12:00"));

    assert_eq!(
        bars_of(&conflicts(top, bottom, vec![]), time, DAY, (600, 720)),
        expected
    );
}

#[rstest]
#[case::starting_at_its_midnight((DAY, "00:00"), (DAY, "02:00"), (true, false), (0, 120), vec![
    bar(BackToBack, [100.0, 1.0, 200.0, 7.0]),
])]
#[case::ending_at_the_next_midnight((DAY, "22:00"), (DAY.tomorrow().unwrap(), "00:00"), (false, true), (1320, 1440), vec![
    bar(BackToBack, [100.0, 1433.0, 200.0, 1439.0]),
])]
fn an_entry_starting_or_ending_at_midnight_has_its_bar_on_that_days_part(
    #[case] start: (Date, &str),
    #[case] end: (Date, &str),
    #[case] (top, bottom): (bool, bool),
    #[case] part: (u16, u16),
    #[case] expected: Vec<Bar>,
) {
    let time = span(start, end);

    assert_eq!(bars_of(&conflicts(top, bottom, vec![]), time, DAY, part), expected);
}

#[test]
fn side_bars_cover_each_overlap_span_only() {
    let time = span((DAY, "10:00"), (DAY, "12:00"));
    let overlaps = vec![
        span((DAY, "10:30"), (DAY, "11:00")),
        span((DAY, "11:15"), (DAY, "11:30")),
    ];

    assert_eq!(
        bars_of(&conflicts(false, false, overlaps), time, DAY, (600, 720)),
        [
            bar(Overlap, [100.0, 630.0, 106.0, 660.0]),
            bar(Overlap, [194.0, 630.0, 200.0, 660.0]),
            bar(Overlap, [100.0, 675.0, 106.0, 690.0]),
            bar(Overlap, [194.0, 675.0, 200.0, 690.0]),
        ]
    );
}

#[rstest]
#[case::up_to_midnight(DAY, (1320, 1440), vec![
    bar(Overlap, [100.0, 1380.0, 106.0, 1439.0]),
    bar(Overlap, [194.0, 1380.0, 200.0, 1439.0]),
])]
#[case::from_midnight(DAY.tomorrow().unwrap(), (0, 120), vec![
    bar(Overlap, [100.0, 1.0, 106.0, 60.0]),
    bar(Overlap, [194.0, 1.0, 200.0, 60.0]),
])]
fn an_overlap_across_midnight_is_cut_to_each_parts_day_and_block(
    #[case] day: Date,
    #[case] part: (u16, u16),
    #[case] expected: Vec<Bar>,
) {
    let time = span((DAY, "22:00"), (DAY.tomorrow().unwrap(), "02:00"));
    let overlaps = vec![span((DAY, "23:00"), (DAY.tomorrow().unwrap(), "01:00"))];

    assert_eq!(bars_of(&conflicts(false, false, overlaps), time, day, part), expected);
}

#[test]
fn both_kinds_on_one_block_put_red_after_amber() {
    let time = span((DAY, "10:00"), (DAY, "12:00"));
    let overlaps = vec![span((DAY, "10:00"), (DAY, "11:00"))];

    assert_eq!(
        bars_of(&conflicts(true, true, overlaps), time, DAY, (600, 720)),
        [
            bar(BackToBack, [100.0, 601.0, 200.0, 607.0]),
            bar(BackToBack, [100.0, 713.0, 200.0, 719.0]),
            bar(Overlap, [100.0, 601.0, 106.0, 660.0]),
            bar(Overlap, [194.0, 601.0, 200.0, 660.0]),
        ]
    );
}

#[test]
fn a_narrow_block_keeps_its_bars_inside_it() {
    let time = span((DAY, "10:00"), (DAY, "12:00"));
    let overlaps = vec![span((DAY, "10:00"), (DAY, "12:00"))];
    let marks = part_marks(&conflicts(true, false, overlaps), &time, &day_range(DAY));
    let narrow = Rect::from_min_max(pos2(100.0, 601.0), pos2(110.0, 719.0));

    assert_eq!(
        bars(narrow, &marks, y_at),
        [
            bar(BackToBack, [100.0, 601.0, 110.0, 607.0]),
            bar(Overlap, [100.0, 601.0, 106.0, 719.0]),
            bar(Overlap, [104.0, 601.0, 110.0, 719.0]),
        ]
    );
}

#[test]
fn a_quarter_hour_block_gets_all_its_bars() {
    // 45 pt an hour, as at the default zoom: the block is 9.25 pt tall.
    let y_at = |minutes: u16| f32::from(minutes) * 0.75;
    let time = span((DAY, "10:00"), (DAY, "10:15"));
    let marks = part_marks(&conflicts(true, true, vec![time]), &time, &day_range(DAY));
    let short = Rect::from_min_max(pos2(100.0, y_at(600) + 1.0), pos2(200.0, y_at(615) - 1.0));

    assert_eq!(
        bars(short, &marks, y_at),
        [
            bar(BackToBack, [100.0, 451.0, 200.0, 457.0]),
            bar(BackToBack, [100.0, 454.25, 200.0, 460.25]),
            bar(Overlap, [100.0, 451.0, 106.0, 460.25]),
            bar(Overlap, [194.0, 451.0, 200.0, 460.25]),
        ]
    );
}

#[rstest]
#[case::yesterday(DAY.yesterday().unwrap(), false)]
#[case::today(DAY, true)]
#[case::tomorrow(DAY.tomorrow().unwrap(), true)]
fn the_marks_show_from_today_on(#[case] day: Date, #[case] shown: bool) {
    assert_eq!(shown_on(day, DAY), shown);
}

/// Whether `point` lies in `block` with its corners rounded by `BLOCK_CORNER` (a little beyond, for the arc's polygon).
fn in_rounded(block: Rect, point: Pos2) -> bool {
    let inner = block.shrink(BLOCK_CORNER);
    let nearest = pos2(
        point.x.clamp(inner.left(), inner.right()),
        point.y.clamp(inner.top(), inner.bottom()),
    );
    block.expand(0.001).contains(point) && point.distance(nearest) <= BLOCK_CORNER + 0.001
}

fn bounds(points: &[Pos2]) -> Rect {
    Rect::from_points(points)
}

#[test]
fn a_bar_along_the_top_is_cut_to_the_rounded_corners() {
    let block = block(600, 720);
    let top = Rect::from_min_max(block.min, pos2(block.right(), block.top() + BAR));

    let points = clipped(block, top);

    assert!(points.iter().all(|point| in_rounded(block, *point)), "{points:?}");
    assert_eq!(bounds(&points), top);
    // The corner itself is cut away.
    assert!(!points.contains(&block.min), "{points:?}");
}

#[test]
fn a_bar_away_from_the_corners_keeps_its_four_corners() {
    let block = block(600, 720);
    let side = Rect::from_min_max(pos2(100.0, 630.0), pos2(104.0, 660.0));

    let mut points = clipped(block, side);
    points.sort_by(|a, b| (a.x, a.y).partial_cmp(&(b.x, b.y)).unwrap());

    assert_eq!(
        points,
        [
            pos2(100.0, 630.0),
            pos2(100.0, 660.0),
            pos2(104.0, 630.0),
            pos2(104.0, 660.0)
        ]
    );
}

const fn inset(left: f32, top: f32, right: f32, bottom: f32) -> Inset {
    Inset {
        left,
        top,
        right,
        bottom,
    }
}

#[rstest]
#[case::the_top_bar_moves_the_text_down(true, false, false, inset(0.0, 6.0, 0.0, 0.0))]
#[case::the_bottom_bar_ends_the_text_sooner(false, true, false, inset(0.0, 0.0, 0.0, 6.0))]
#[case::side_bars_narrow_it_on_both_sides(false, false, true, inset(6.0, 0.0, 6.0, 0.0))]
#[case::all_three_together(true, true, true, inset(6.0, 6.0, 6.0, 6.0))]
fn the_text_keeps_a_bar_thickness_from_each_edge_that_carries_a_bar(
    #[case] top: bool,
    #[case] bottom: bool,
    #[case] overlap: bool,
    #[case] expected: Inset,
) {
    let time = span((DAY, "10:00"), (DAY, "12:00"));
    let overlaps = if overlap {
        vec![span((DAY, "10:30"), (DAY, "11:00"))]
    } else {
        vec![]
    };

    let marked = marked(
        &conflicts(top, bottom, overlaps),
        (&time, &day_range(DAY)),
        block(600, 720),
        y_at,
        false,
    );

    assert_eq!(marked.map(|marked| marked.inset), Some(expected));
}

#[test]
fn a_chips_stripe_is_4_wide_and_its_text_keeps_that_from_the_left_edge() {
    let chip = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 36.0));
    let marks = PartMarks {
        overlaps: vec![(0, 60)],
        ..PartMarks::default()
    };

    let stripe = stripe(chip, &marks, false).unwrap();

    assert_eq!(stripe.bars, [bar(Overlap, [10.0, 20.0, 14.0, 36.0])]);
    assert_eq!(stripe.inset, inset(4.0, 0.0, 0.0, 0.0));
}

#[test]
fn an_inset_moves_each_edge_of_a_rect_in() {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 120.0));

    assert_eq!(
        inset(1.0, 2.0, 3.0, 4.0).apply(rect),
        Rect::from_min_max(pos2(11.0, 22.0), pos2(107.0, 116.0))
    );
}

/// `points` as whole thousandths of a point, sorted: polygons are the same when their corners are, wherever they start.
fn corners(points: &[Pos2]) -> Vec<(i32, i32)> {
    // Coordinates of a few hundred points: thousandths fit an i32 whole.
    #[allow(clippy::cast_possible_truncation)]
    let thousandths = |value: f32| (value * 1000.0).round() as i32;
    let mut corners: Vec<(i32, i32)> = points
        .iter()
        .map(|point| (thousandths(point.x), thousandths(point.y)))
        .collect();
    corners.sort_unstable();
    corners
}

fn expected(points: &[[f32; 2]]) -> Vec<(i32, i32)> {
    corners(&points.iter().map(|[x, y]| pos2(*x, *y)).collect::<Vec<_>>())
}

/// A block 160 × 100 at (100, 101): its stripes run along x + y = 201 + 8 n, 4 pt wide.
fn wide_block() -> Rect {
    Rect::from_min_max(pos2(100.0, 101.0), pos2(260.0, 201.0))
}

#[test]
fn the_stripes_of_a_top_bar_are_4_wide_8_apart_and_rise_to_the_right() {
    // 60 × 6, from x 126: the stripe from 225 to 229 starts in the bar's top left corner, the next is whole.
    let bar = Rect::from_min_max(pos2(126.0, 101.0), pos2(186.0, 107.0));

    let stripes = tape_stripes(bar, wide_block());

    assert_eq!(
        stripes.iter().take(2).map(|stripe| corners(stripe)).collect::<Vec<_>>(),
        [
            expected(&[[126.0, 101.0], [128.0, 101.0], [126.0, 103.0]]),
            expected(&[[132.0, 101.0], [136.0, 101.0], [130.0, 107.0], [126.0, 107.0]]),
        ]
    );
    // From x + y = 227 to 293: stripes of 225, 233, ..., 289.
    assert_eq!(stripes.len(), 9);
}

#[test]
fn the_stripes_of_a_side_bar_are_4_wide_8_apart_along_it_and_rise_to_the_right() {
    // 6 × 60, from y 127.
    let bar = Rect::from_min_max(pos2(100.0, 127.0), pos2(106.0, 187.0));

    let stripes = tape_stripes(bar, wide_block());

    assert_eq!(
        stripes.iter().take(2).map(|stripe| corners(stripe)).collect::<Vec<_>>(),
        [
            expected(&[[100.0, 127.0], [102.0, 127.0], [100.0, 129.0]]),
            expected(&[[100.0, 133.0], [100.0, 137.0], [106.0, 131.0], [106.0, 127.0]]),
        ]
    );
}

#[test]
fn a_stripe_across_the_blocks_rounded_corner_is_cut_to_it() {
    let block = wide_block();
    let top = Rect::from_min_max(block.min, pos2(block.left() + 60.0, block.top() + BAR));

    let stripes = tape_stripes(top, block);

    // The first stripe holds the corner point, the others lie clear of it.
    let first = stripes.first().expect("a stripe at the corner");
    assert!(first.iter().all(|point| in_rounded(block, *point)), "{first:?}");
    assert!(!first.contains(&block.min), "{first:?}");
    assert!(first.len() > 3, "the arc is part of it: {first:?}");
    for stripe in &stripes {
        assert!(stripe.iter().all(|point| in_rounded(block, *point)), "{stripe:?}");
    }
}

#[test]
fn a_bar_outside_the_block_has_no_stripes() {
    let bar = Rect::from_min_max(pos2(300.0, 101.0), pos2(360.0, 107.0));

    assert_eq!(tape_stripes(bar, wide_block()), Vec::<Vec<Pos2>>::new());
}

#[rstest]
#[case::sideways(vec2(13.5, 0.0))]
#[case::to_the_origin_where_the_anchor_is_0(vec2(-100.0, -101.0))]
#[case::above_it_where_the_anchor_is_negative(vec2(-100.0, -401.0))]
fn the_stripes_keep_their_place_on_a_block_that_moves(#[case] by: egui::Vec2) {
    let bar = Rect::from_min_max(pos2(126.0, 101.0), pos2(186.0, 107.0));

    let before = tape_stripes(bar, wide_block());
    let after = tape_stripes(bar.translate(by), wide_block().translate(by));

    let moved: Vec<_> = before
        .iter()
        .map(|stripe| corners(&stripe.iter().map(|point| *point + by).collect::<Vec<_>>()))
        .collect();
    assert_eq!(after.iter().map(|stripe| corners(stripe)).collect::<Vec<_>>(), moved);
    assert_eq!(moved.len(), 9);
}

/// Partner `n`, titled `title`, in studio "B" from `start` to `end`.
fn partner_entry(n: u128, title: &str, start: (Date, &str), end: (Date, &str)) -> oh3_core::CalendarEntry {
    oh3_core::CalendarEntry {
        id: EntryId(uuid::Uuid::from_u128(n)),
        studio: crate::test_support::id(2),
        kind: None,
        time: span(start, end),
        link: oh3_core::EntryLink::Standalone(None),
        details: oh3_core::EntryDetails::parse(&oh3_core::RawDetails {
            title: title.to_owned(),
            ..oh3_core::RawDetails::default()
        })
        .unwrap(),
    }
}

fn ids(ns: &[u128]) -> Vec<EntryId> {
    ns.iter().map(|n| EntryId(uuid::Uuid::from_u128(*n))).collect()
}

/// The hover text on `DAY` of an entry with `conflicts` among `entries`, in `locale`.
fn hover(locale: &str, conflicts: &EntryConflicts, entries: &[oh3_core::CalendarEntry]) -> Vec<String> {
    rust_i18n::set_locale(locale);
    let studios = [crate::test_support::studio(1, "A"), crate::test_support::studio(2, "B")];
    let directory = crate::app::directory::Directory::default();
    let data = CalendarData {
        studios: &studios,
        entry_types: &[],
        entries,
        directory: &directory,
        hidden: None,
        booking: None,
        people_working: None,
    };
    hover_text(conflicts, DAY, &data).lines().map(str::to_owned).collect()
}

#[rstest]
#[case::german("de", [
    "Überschneidung mit „O“ (B, 10:00–11:00)",
    "Keine 15 Minuten Pause nach „P“ (B, bis 09:00)",
    "Keine 15 Minuten Pause vor „Q“ (B, ab 12:00)",
])]
#[case::english("en", [
    "Overlaps \"O\" (B, 10:00–11:00)",
    "No 15-minute break after \"P\" (B, until 09:00)",
    "No 15-minute break before \"Q\" (B, from 12:00)",
])]
fn the_hover_text_names_the_overlaps_then_the_entry_before_then_the_entry_after(
    #[case] locale: &str,
    #[case] expected: [&str; 3],
) {
    let entries = [
        partner_entry(2, "O", (DAY, "10:00"), (DAY, "11:00")),
        partner_entry(3, "P", (DAY, "08:00"), (DAY, "09:00")),
        partner_entry(4, "Q", (DAY, "12:00"), (DAY, "13:00")),
    ];
    let conflicts = EntryConflicts {
        overlaps: vec![span((DAY, "10:00"), (DAY, "11:00"))],
        overlap_partners: ids(&[2]),
        ends_too_close: ids(&[4]),
        starts_too_close: ids(&[3]),
    };

    assert_eq!(hover(locale, &conflicts, &entries), expected);
}

#[rstest]
#[case::the_same_day((DAY, "10:00"), (DAY, "11:00"), "Überschneidung mit „O“ (B, 10:00–11:00)")]
#[case::up_to_midnight((DAY, "22:00"), (DAY.tomorrow().unwrap(), "00:00"), "Überschneidung mit „O“ (B, 22:00–24:00)")]
#[case::from_the_day_before(
    (DAY.yesterday().unwrap(), "23:00"),
    (DAY, "01:00"),
    "Überschneidung mit „O“ (B, So 13.12. 23:00–01:00)"
)]
#[case::into_the_next_day(
    (DAY, "23:00"),
    (DAY.tomorrow().unwrap(), "01:00"),
    "Überschneidung mit „O“ (B, 23:00–Di 15.12. 01:00)"
)]
fn a_partners_time_on_another_day_has_its_date(
    #[case] start: (Date, &str),
    #[case] end: (Date, &str),
    #[case] expected: &str,
) {
    let entries = [partner_entry(2, "O", start, end)];
    let conflicts = EntryConflicts {
        overlap_partners: ids(&[2]),
        ..EntryConflicts::default()
    };

    assert_eq!(hover("de", &conflicts, &entries), [expected]);
}

#[test]
fn a_partner_not_among_the_entries_is_left_out_and_one_without_a_text_is_an_entry() {
    let entries = [partner_entry(2, "", (DAY, "10:00"), (DAY, "11:00"))];
    let conflicts = EntryConflicts {
        overlap_partners: ids(&[9, 2]),
        ..EntryConflicts::default()
    };

    assert_eq!(
        hover("de", &conflicts, &entries),
        ["Überschneidung mit „Termin“ (B, 10:00–11:00)"]
    );
}

#[test]
fn three_partners_are_listed_without_a_line_of_more() {
    let entries: Vec<_> = (2..=4)
        .map(|n| partner_entry(n, "O", (DAY, "10:00"), (DAY, "11:00")))
        .collect();
    let conflicts = EntryConflicts {
        overlap_partners: ids(&[2, 3, 4]),
        ..EntryConflicts::default()
    };

    assert_eq!(hover("de", &conflicts, &entries).len(), 3);
}

#[test]
fn of_five_partners_three_are_listed_and_two_counted() {
    let entries: Vec<_> = (2..=6)
        .map(|n| partner_entry(n, "O", (DAY, "10:00"), (DAY, "11:00")))
        .collect();
    let conflicts = EntryConflicts {
        overlap_partners: ids(&[2, 3, 4, 5, 6]),
        ..EntryConflicts::default()
    };

    let lines = hover("de", &conflicts, &entries);

    assert_eq!((lines.len(), lines.last().map(String::as_str)), (4, Some("+2 weitere")));
}
