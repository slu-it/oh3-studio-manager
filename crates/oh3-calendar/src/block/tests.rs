//! Tests of a block's text, name and look.

use super::*;
use oh3_core::BookingStatus;
use oh3_core::TypePattern;
use oh3_core::{BookingId, Customer, CustomerId};
use oh3_ui::test_support::{booking, customer, customer_id};
use rstest::rstest;

/// Anna (1) and Carla (3), who was deleted, with the bookings 5, Anna's, 6, Carla's, and 7, Anna's "Hochzeit".
fn directory() -> Directory {
    let gone = Customer {
        archived: true,
        ..customer(3, "Carla Alt", "", "")
    };
    let day = jiff::civil::date(2026, 12, 14);
    Directory::of(
        vec![customer(1, "Anna Weber", "", ""), gone],
        vec![
            booking(5, 1, day),
            booking(6, 3, day),
            oh3_ui::test_support::booked(7, 1, day, BookingStatus::Confirmed, "Hochzeit", ""),
        ],
    )
}

const fn own(n: u128) -> EntryLink {
    EntryLink::Standalone(Some(customer_id(n)))
}

const fn booked(n: u128) -> EntryLink {
    EntryLink::Booking(BookingId(uuid::Uuid::from_u128(n)))
}

const NOBODY: EntryLink = EntryLink::Standalone(None::<CustomerId>);

#[rstest]
#[case::a_title("de", "Shooting", NOBODY, Some("Shooting"))]
#[case::a_title_before_the_customer("de", "Shooting", own(1), Some("Shooting"))]
#[case::a_title_before_the_bookings("de", "Shooting", booked(7), Some("Shooting"))]
#[case::the_bookings_title("de", "", booked(7), Some("Hochzeit"))]
#[case::the_customer("de", "", own(1), Some("Anna Weber"))]
#[case::the_bookings_customer("de", "", booked(5), Some("Anna Weber"))]
#[case::a_deleted_customer("de", "", own(3), Some("Carla Alt (gelöscht)"))]
#[case::a_booking_of_a_deleted_customer("en", "", booked(6), Some("Carla Alt (deleted)"))]
#[case::nobody("de", "", NOBODY, None)]
#[case::a_customer_not_in_the_list("de", "", own(9), None)]
#[case::a_booking_not_in_the_list("de", "", booked(9), None)]
fn the_main_text_is_the_title_else_the_bookings_title_else_the_name_of_the_customer(
    #[case] locale: &str,
    #[case] title: &str,
    #[case] link: EntryLink,
    #[case] expected: Option<&str>,
) {
    rust_i18n::set_locale(locale);

    assert_eq!(main_text(title, link, &directory()).as_deref(), expected);
}

#[rstest]
#[case::typed(
    "de",
    Some("Shooting"),
    Some("Event"),
    None,
    "Shooting, 10:00–12:00, Studio A, Event"
)]
#[case::untyped("de", Some("Anna"), None, None, "Anna, 10:00–12:00, Studio A")]
#[case::german_without_text("de", None, None, None, "Eintrag, 10:00–12:00, Studio A")]
#[case::english_without_text("en", None, Some("Event"), None, "Entry, 10:00–12:00, Studio A, Event")]
#[case::in_a_booking(
    "de",
    Some("Anna"),
    None,
    Some(BookingStatus::Confirmed),
    "Anna, 10:00–12:00, Studio A, Buchung bestätigt"
)]
#[case::typed_in_a_booking(
    "en",
    None,
    Some("Event"),
    Some(BookingStatus::Requested),
    "Entry, 10:00–12:00, Studio A, Event, booking requested"
)]
fn the_accessible_name_lists_text_time_studio_type_and_the_bookings_status(
    #[case] locale: &str,
    #[case] main: Option<&str>,
    #[case] kind: Option<&str>,
    #[case] status: Option<BookingStatus>,
    #[case] expected: &str,
) {
    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    rust_i18n::set_locale(locale);

    assert_eq!(
        accessible_label(main, "10:00–12:00", "Studio A", kind, status),
        expected
    );
}

const THEMES: [fn() -> egui::Visuals; 2] = [egui::Visuals::light, egui::Visuals::dark];

#[rstest]
fn an_entry_of_a_requested_booking_is_paler_with_an_outline_and_the_themes_text_colour(
    #[values(TypePattern::Plain, TypePattern::Stripes, TypePattern::Dots)] pattern: TypePattern,
) {
    // 45 % of the way from the panel (27 and 248) to the blue, per channel.
    let expected = [
        (egui::Visuals::dark(), Color32::from_rgb(19, 74, 130), Color32::WHITE),
        (egui::Visuals::light(), Color32::from_rgb(136, 191, 251), Color32::BLACK),
    ];
    for (visuals, fill, mark) in expected {
        let look = Look::new(StudioColor::Blue, pattern, Some(BookingStatus::Requested), &visuals);

        let outline = Some(Outline {
            color: studio_colors::fill(StudioColor::Blue, visuals.dark_mode),
            dashed: false,
        });
        assert_eq!(
            look,
            Look {
                fill,
                mark,
                outline,
                pattern: patterned(pattern, fill, mark),
            }
        );
    }
}

// Where such an entry is drawn at all: on its booking's page.
#[rstest]
fn an_entry_of_a_cancelled_booking_has_60_percent_of_its_colour_and_a_dashed_outline(
    #[values(TypePattern::Plain, TypePattern::ReverseStripes, TypePattern::WideStripes)] pattern: TypePattern,
) {
    // 60 % of the way from the panel (27 and 248) to the blue, per channel.
    let expected = [
        (egui::Visuals::dark(), Color32::from_rgb(17, 90, 164)),
        (egui::Visuals::light(), Color32::from_rgb(99, 172, 252)),
    ];
    for (visuals, fill) in expected {
        let look = Look::new(StudioColor::Blue, pattern, Some(BookingStatus::Cancelled), &visuals);

        let outline = Some(Outline {
            color: studio_colors::fill(StudioColor::Blue, visuals.dark_mode),
            dashed: true,
        });
        assert_eq!(
            look,
            Look {
                fill,
                mark: contrast_mark(fill),
                outline,
                pattern: patterned(pattern, fill, contrast_mark(fill)),
            }
        );
    }
}

#[rstest]
fn every_other_entry_has_its_studios_full_colour_without_an_outline(
    #[values(
        None,
        Some(BookingStatus::Confirmed),
        Some(BookingStatus::Editing),
        Some(BookingStatus::Done)
    )]
    status: Option<BookingStatus>,
    #[values(TypePattern::Plain, TypePattern::Stripes, TypePattern::Dots)] pattern: TypePattern,
) {
    for visuals in THEMES.map(|visuals| visuals()) {
        let fill = studio_colors::fill(StudioColor::Teal, visuals.dark_mode);
        let expected = Look {
            fill,
            mark: contrast_mark(fill),
            outline: None,
            pattern: patterned(pattern, fill, contrast_mark(fill)),
        };
        assert_eq!(Look::new(StudioColor::Teal, pattern, status, &visuals), expected);
    }
}

// A plain type has no pattern colour for anything to mistake for a pattern; every other one has the colour that moves
// the fill away from the mark.
#[rstest]
fn only_a_patterned_type_has_a_pattern_colour(
    #[values(None, Some(BookingStatus::Requested))] status: Option<BookingStatus>,
) {
    let visuals = egui::Visuals::light();
    for pattern in TypePattern::ALL {
        let look = Look::new(StudioColor::Teal, pattern, status, &visuals);

        let expected = (pattern != TypePattern::Plain).then(|| (pattern, type_patterns::color(look.fill, look.mark)));
        assert_eq!(look.pattern, expected, "{pattern:?}");
    }
}

/// Every look of a type with `pattern`, in every colour and status the looks tell apart.
fn looks(visuals: &egui::Visuals, pattern: TypePattern) -> Vec<(String, Look)> {
    let statuses = [None, Some(BookingStatus::Requested), Some(BookingStatus::Cancelled)];
    let of = |color: StudioColor| {
        statuses.map(|status| {
            let what = format!("{color:?}, {status:?}, {pattern:?}, dark: {}", visuals.dark_mode);
            (what, Look::new(color, pattern, status, visuals))
        })
    };
    StudioColor::ALL.into_iter().flat_map(of).collect()
}

// The text lies on the fill and crosses the pattern: APCA's |Lc| 50 for small text on both, in every look of an entry
// as it is (not one behind a booking's own, below). The lowest is teal's full fill in the light theme, Lc 55.
#[rstest]
fn the_text_of_every_own_look_reaches_the_contrast_for_small_text_on_its_fill_and_its_pattern(
    #[values(
        TypePattern::Stripes,
        TypePattern::ReverseStripes,
        TypePattern::Dots,
        TypePattern::WideStripes
    )]
    pattern: TypePattern,
) {
    for visuals in THEMES.map(|visuals| visuals()) {
        for (what, look) in looks(&visuals, pattern) {
            for under in [look.fill, look.pattern.expect("no pattern").1] {
                let lc = studio_colors::apca_lc(look.mark, under).abs();
                assert!(lc >= 50.0, "{lc:.1} on {under:?}: {what}");
            }
        }
    }
}

// Behind a booking's own entries the text is greyed too, so the others do not read as the booking's: as far toward the
// fill as it keeps 3:1 on the fill and the pattern (readable, but no more than that), in every colour and pattern.
#[rstest]
fn the_text_of_a_look_behind_others_is_greyed_to_3_to_1_on_its_fill_and_its_pattern(
    #[values(
        TypePattern::Plain,
        TypePattern::Stripes,
        TypePattern::ReverseStripes,
        TypePattern::Dots,
        TypePattern::WideStripes
    )]
    pattern: TypePattern,
) {
    for visuals in THEMES.map(|visuals| visuals()) {
        for (what, look) in looks(&visuals, pattern) {
            let look = look.behind(&visuals);
            assert_eq!(look.pattern.is_some(), pattern != TypePattern::Plain, "{what}");
            let lowest = std::iter::once(look.fill)
                .chain(look.pattern.map(|(_, color)| color))
                .map(|under| studio_colors::contrast_ratio(look.mark, under))
                .fold(f32::MAX, f32::min);
            assert!((3.0..3.2).contains(&lowest), "{lowest:.2}: {what}");
        }
    }
}

#[test]
fn a_look_behind_others_is_an_opaque_mix_of_25_percent_with_the_panel_in_all_its_parts() {
    // A quarter of the way from the panel (27 and 248) to the blue (10, 132, 255 and 0, 122, 255), per channel, rounded
    // half up as egui does: 216.5 becomes 217.
    let expected = [
        (egui::Visuals::dark(), Color32::from_rgb(23, 53, 84)),
        (egui::Visuals::light(), Color32::from_rgb(186, 217, 250)),
    ];
    for (visuals, fill) in expected {
        let look = Look::new(StudioColor::Blue, TypePattern::Stripes, None, &visuals).behind(&visuals);
        assert_eq!((look.fill, look.outline), (fill, None));
    }
    for visuals in THEMES.map(|visuals| visuals()) {
        let mix = |color| visuals.panel_fill.lerp_to_gamma(color, 0.25);
        for (what, look) in looks(&visuals, TypePattern::Dots) {
            let behind = look.behind(&visuals);

            assert_eq!(behind.fill, mix(look.fill), "{what}");
            assert_eq!(
                behind.pattern,
                look.pattern.map(|(pattern, color)| (pattern, mix(color))),
                "{what}"
            );
            let outline = look.outline.map(|outline| Outline {
                color: mix(outline.color),
                ..outline
            });
            assert_eq!(behind.outline, outline, "{what}");
        }
    }
}

// One icon 12 wide and the gap of 4, one line; narrower than `least` the text is cut to the "…" alone.
#[rstest]
#[case::room_for_both(24.0, 8.0, Some((0, Place::Beside)))]
#[case::room_for_the_text_alone(23.9, 8.0, None)]
#[case::the_text_just_fits(20.0, 20.0, None)]
#[case::the_text_would_be_dots(19.9, 20.0, Some((0, Place::Alone)))]
#[case::the_icon_just_fits(12.0, 20.0, Some((0, Place::Alone)))]
#[case::not_even_the_icon(11.9, 20.0, None)]
fn the_icon_is_beside_the_text_or_stands_for_one_that_would_be_dots(
    #[case] room: f32,
    #[case] least: f32,
    #[case] expected: Option<(usize, Place)>,
) {
    let found = choose(room, 100.0, &[egui::vec2(12.0, 15.0)], &[16.0], |_, room| room < least);
    assert_eq!(found, expected);
}

/// A large icon (26 × 30) and a small one (13 × 15), tried in that order, beside a type's line in small text (16 high,
/// more than dots from 17 wide), a title in body text (20 high, from 22) and the time (16 high, from 60).
fn chosen(width: f32, height: f32) -> Option<(usize, Place)> {
    let least = [17.0, 22.0, 60.0];
    choose(
        width,
        height,
        &[egui::vec2(26.0, 30.0), egui::vec2(13.0, 15.0)],
        &[16.0, 20.0, 16.0],
        |line, room| room < least[line],
    )
}

// The large icon reaches down beside the title too: it is taken only where neither line beside it would be nothing but
// dots; else the small one, beside the first line alone, is tried. The time starts below the large icon (at 36).
#[rstest]
#[case::room_for_the_large_one(100.0, 100.0, Some((0, Place::Beside)))]
#[case::the_large_one_leaves_both_lines_text(52.0, 100.0, Some((0, Place::Beside)))]
#[case::the_large_one_would_leave_the_title_dots(51.9, 100.0, Some((1, Place::Beside)))]
#[case::the_large_one_would_leave_the_type_dots(46.9, 100.0, Some((1, Place::Beside)))]
#[case::just_high_enough_for_the_large_one(100.0, 30.0, Some((0, Place::Beside)))]
#[case::too_low_for_the_large_one(100.0, 29.9, Some((1, Place::Beside)))]
#[case::too_low_for_both(100.0, 14.9, None)]
#[case::the_small_one_alone_for_dots(16.9, 100.0, Some((1, Place::Alone)))]
fn a_block_takes_the_largest_icon_that_leaves_each_line_beside_it_more_than_dots(
    #[case] width: f32,
    #[case] height: f32,
    #[case] expected: Option<(usize, Place)>,
) {
    assert_eq!(chosen(width, height), expected);
}

#[test]
fn the_dashes_go_around_in_the_middle_of_the_outline_with_the_blocks_corners() {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 60.0));

    let path = dash_path(rect);

    // Half the outline's 1.5 inside the edge; the corners of 4 are that much smaller there.
    let middle = Rect::from_min_max(pos2(10.75, 20.75), pos2(109.25, 59.25));
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    let top: Vec<f32> = path
        .iter()
        .filter(|at| near(at.y, middle.top()))
        .map(|at| at.x)
        .collect();
    let (first, last) = (
        top.iter().copied().fold(f32::MAX, f32::min),
        top.iter().copied().fold(f32::MIN, f32::max),
    );
    assert!(
        near(first, middle.left() + 3.25) && near(last, middle.right() - 3.25),
        "{top:?}"
    );
    assert!(path.iter().all(|at| middle.expand(1e-3).contains(*at)), "{path:?}");
    assert_eq!(path.first(), path.last(), "not closed");
}

#[test]
fn an_icon_reaches_down_by_its_height_and_takes_its_width_and_the_gap() {
    assert_eq!(
        Beside::new(10.0, egui::vec2(26.0, 30.0)),
        Beside {
            bottom: 40.0,
            room: 30.0
        }
    );
}

// Each line beside the large icon counts, the first too: here the type's line would be dots beside it, the title not.
#[test]
fn the_first_line_beside_the_large_icon_counts_too() {
    let least = [30.0, 22.0, 60.0];
    let found = choose(
        59.9,
        100.0,
        &[egui::vec2(26.0, 30.0), egui::vec2(13.0, 15.0)],
        &[16.0, 20.0, 16.0],
        |line, room| room < least[line],
    );

    assert_eq!(found, Some((1, Place::Beside)));
}

/// The narrowest room, by half points, in which `text` in `style` shows more than the "…".
fn least_room(ui: &egui::Ui, text: &str, style: &TextStyle) -> f32 {
    (0..1000_u16)
        .map(|half| f32::from(half) / 2.0)
        .find(|room| !cut_to_dots(ui, text, style, *room))
        .expect("a room in which the text shows")
}

// With the real fonts, at a width where the large icon would leave the type's line some text but the title nothing but the
// "…": the block takes the small icon, so the title keeps some of its text.
#[test]
fn a_block_takes_the_small_icon_where_the_large_one_would_leave_its_title_dots() {
    let mut chosen = None;
    let mut setup = None;
    let mut harness = egui_kittest::Harness::new_ui(|ui| {
        oh3_ui::style::apply(ui.ctx());
        let lines = [
            ("Fotoshooting", TextStyle::Small),
            ("Wedding", TextStyle::Body),
            ("10:00–13:00", TextStyle::Small),
        ];
        let large = icon_galley(ui, BookingStatus::Editing, BLOCK_ICON_SIZES[0]).size().x;
        let (kind, title) = (
            least_room(ui, lines[0].0, &lines[0].1),
            least_room(ui, lines[1].0, &lines[1].1),
        );
        // Just under what the title needs beside the large icon, and still enough for the type's line.
        let width = title + icon_room(large) - 0.5;
        setup = Some((kind < title, width));
        chosen = block_icon(ui, BookingStatus::Editing, egui::vec2(width, 200.0), &lines)
            .map(|(icon, place)| (icon.size().y, place));
    });
    harness.run();
    drop(harness);

    let (title_needs_more, width) = setup.expect("drawn");
    assert!(
        title_needs_more,
        "setup: the title in body text needs more room than the type in small text"
    );
    let small = BLOCK_ICON_SIZES[1];
    let (height, place) = chosen.expect("an icon");
    assert_eq!(place, Place::Beside, "{width}");
    assert!(height < 1.5 * small, "the large icon ({height}) at {width}");
}

// A line that starts right at the icon's bottom is below it: it may be cut to dots by the icon's room, as it gets none.
#[test]
fn a_line_starting_at_the_icons_bottom_is_not_beside_it() {
    let dots = |line: usize, room: f32| line == 1 && room < 100.0;

    let found = choose(100.0, 100.0, &[egui::vec2(26.0, 30.0)], &[30.0, 20.0], dots);

    assert_eq!(found, Some((0, Place::Beside)));
}

// In a line 100 wide, and in one 20 wide, narrower than the icon takes, which then has no room left.
#[rstest]
#[case::the_first_line(0.0, 70.0, 0.0)]
#[case::the_second_line_still_beside_it(39.9, 70.0, 0.0)]
#[case::a_line_starting_at_its_bottom(40.0, 100.0, 20.0)]
#[case::a_line_below_it(55.0, 100.0, 20.0)]
fn a_line_beside_the_icon_leaves_it_room(#[case] top: f32, #[case] wide: f32, #[case] narrow: f32) {
    let icon = Beside {
        bottom: 40.0,
        room: 30.0,
    };
    assert_eq!(line_room(100.0, top, Some(icon)), wide);
    assert_eq!(line_room(20.0, top, Some(icon)), narrow);
    assert_eq!(line_room(100.0, top, None), 100.0);
}
