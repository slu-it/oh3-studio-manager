//! Tests of what the table paints: texts, icons, the card, highlights and hover texts.

use super::*;

#[test]
fn a_title_is_painted_in_the_colour_of_labels_in_its_cell_16_points_from_the_edge_of_the_row() {
    let harness = table(
        WIDE,
        State {
            rows: 0,
            ..State::default()
        },
    );

    let area = harness.state().area;
    let normal = harness.ctx.global_style().visuals.text_color();
    for (title, left) in [("Name", 16.0), ("Phone", 514.0), ("State", 664.0)] {
        let text = the_painted(&harness, title);
        assert_eq!(text.color, normal, "{title}");
        assert_eq!(text.rect.left(), area.left() + left, "{title}");
        let center = area.top() + crate::style::MIN_TOUCH / 2.0;
        assert!((text.rect.center().y - center).abs() < 1.0, "{title}: {:?}", text.rect);
    }
}

// WCAG AA asks 4.5:1 for normal text; the titles are read in daylight in the studio.
#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn a_title_and_its_caret_reach_the_contrast_for_small_text_against_the_panel(#[case] theme: egui::Theme) {
    let mut harness = table(WIDE, State::default());
    harness.ctx.set_theme(theme);
    harness.run();

    let panel = harness.ctx.style_of(theme).visuals.panel_fill;
    for text in ["Name", CARET_UP] {
        // As seen: a translucent colour mixes with the panel.
        let color = panel.blend(painted(&harness, text).remove(0).color);
        let ratio = crate::studio_colors::contrast_ratio(color, panel);
        assert!(ratio >= 4.5, "{text}: {ratio:.2}:1, {color:?} on {panel:?}");
    }
}

#[rstest]
#[case::ascending(Ascending, CARET_UP, CARET_DOWN)]
#[case::descending(Descending, CARET_DOWN, CARET_UP)]
fn a_caret_after_the_current_title_shows_the_direction(
    #[case] direction: Direction,
    #[case] caret: &str,
    #[case] other: &str,
) {
    let harness = table(
        WIDE,
        State {
            rows: 0,
            sort: Sort { column: 'p', direction },
            ..State::default()
        },
    );

    let title = the_painted(&harness, "Phone");
    let caret = the_painted(&harness, caret);
    assert_eq!(title.shown, "Phone");
    assert_eq!(caret.rect.left(), title.rect.right() + 4.0);
    assert!(
        (caret.rect.center().y - title.rect.center().y).abs() < 1.0,
        "{caret:?} beside {title:?}"
    );
    assert_eq!(caret.color, title.color);
    assert_eq!(painted(&harness, other).len(), 0, "the other caret");
}

#[test]
fn the_texts_of_a_row_are_painted_under_their_titles_in_the_colour_of_a_resting_button() {
    let harness = table(
        WIDE,
        State {
            rows: 1,
            ..State::default()
        },
    );

    let area = harness.state().area;
    let color = harness.ctx.global_style().visuals.widgets.inactive.text_color();
    for (text, title) in [("Name 0", "Name"), ("mail0", "Email"), ("00", "Phone")] {
        let text = the_painted(&harness, text);
        let title = painted(&harness, title).remove(0);
        assert_eq!(text.color, color, "{text:?}");
        assert_eq!(text.rect.left(), title.rect.left(), "{text:?}");
        let center = area.top() + 44.0 + 24.0;
        assert!((text.rect.center().y - center).abs() < 1.0, "{text:?}");
    }
}

#[test]
fn the_icon_of_a_cell_stands_where_its_text_would_start_and_the_text_after_it() {
    let harness = table(
        WIDE,
        State {
            rows: 1,
            ..State::default()
        },
    );

    let icon = the_painted(&harness, CHECK);
    let text = the_painted(&harness, "since May");
    assert_eq!(icon.rect.left(), the_painted(&harness, "State").rect.left());
    assert_eq!(text.rect.left(), icon.rect.right() + 8.0);
    assert_eq!(icon.color, text.color);
    assert!((icon.rect.center().y - text.rect.center().y).abs() < 1.0);
}

#[test]
fn a_weak_cell_is_painted_in_the_weak_text_colour_icon_included() {
    let harness = table(
        WIDE,
        State {
            rows: 1,
            weak: true,
            ..State::default()
        },
    );

    let weak = harness.ctx.global_style().visuals.weak_text_color();
    for text in ["Name 0", CHECK, "since May"] {
        assert_eq!(the_painted(&harness, text).color, weak, "{text}");
    }
}

/// A name far wider than its column.
const LONG: &str = "Wilhelmine Wandersleben-Wolkenstein and the whole company of the West Wing Theatre";

#[rstest]
#[case::wide(WIDE, 249.0)]
#[case::narrow(NARROW, 218.0)]
fn a_text_wider_than_its_column_is_cut_with_an_ellipsis_inside_it(#[case] width: f32, #[case] column: f32) {
    let harness = table(
        width,
        State {
            name: Some(LONG.to_owned()),
            ..State::default()
        },
    );

    let text = the_painted(&harness, LONG);
    let right = harness.state().area.left() + 8.0 + column - 8.0;
    assert!(text.shown.ends_with('…'), "{text:?}");
    assert!(text.rect.right() <= right, "{text:?} beyond {right}");
    assert!(text.rect.right() > right - 30.0, "{text:?} cut more than needed");
    harness.get_by_label_contains(LONG);
}

/// The narrow table with a name that is cut in row 0, the pointer resting on `pos` from its top left corner.
fn hovering(pos: egui::Vec2) -> Harness<'static, State> {
    let mut harness = table(
        NARROW,
        State {
            name: Some(LONG.to_owned()),
            ..State::default()
        },
    );
    harness.hover_at(harness.state().area.min + pos);
    harness.run_steps(8); // a tooltip waits until the pointer rests
    harness
}

#[test]
fn the_full_text_of_a_cut_cell_shows_below_it_on_hover() {
    let harness = hovering(vec2(100.0, 44.0 + 24.0));

    let texts = painted(&harness, LONG);
    assert_eq!(texts.len(), 2, "the cell and the hover text: {texts:?}");
    let tooltip = &texts[1];
    assert!(!tooltip.shown.contains('…'), "{tooltip:?}");
    let row = button(&harness, &format!("{LONG}, 00"));
    assert!(tooltip.rect.top() > row.bottom(), "{tooltip:?} over {row:?}");
}

#[test]
fn a_cell_whose_text_fits_shows_no_hover_text() {
    let harness = hovering(vec2(100.0, 44.0 + 48.0 + 24.0));

    assert_eq!(painted(&harness, "Name 1").len(), 1);
}

#[test]
fn a_click_on_a_cut_text_opens_its_row() {
    let mut harness = hovering(vec2(100.0, 44.0 + 24.0));
    let pos = harness.state().area.min + vec2(100.0, 44.0 + 24.0);

    pointer_button(&mut harness, pos, true);
    pointer_button(&mut harness, pos, false);

    assert_eq!(harness.state().outcomes, [opened(0)]);
}

#[test]
fn a_title_wider_than_its_column_is_cut_and_its_caret_stays_inside_the_cell() {
    let harness = table(
        WIDE,
        State {
            rows: 0,
            sort: Sort {
                column: 'p',
                direction: Ascending,
            },
            title: Some("Phone number at work"),
            ..State::default()
        },
    );

    let title = the_painted(&harness, "Phone number");
    let caret = the_painted(&harness, CARET_UP);
    let right = harness.state().area.left() + 656.0 - 8.0;
    assert!(title.shown.ends_with('…'), "{title:?}");
    assert_eq!(caret.rect.left(), title.rect.right() + 4.0);
    assert!(caret.rect.right() <= right, "{caret:?} beyond {right}");
    assert!(caret.rect.right() > right - 20.0, "{title:?} cut more than needed");
}

#[test]
fn the_rows_lie_on_one_rounded_card() {
    let harness = long_table(3);

    let top_left = body(&harness).min;
    assert_eq!(
        cards(&harness),
        [(
            Rect::from_min_size(top_left, vec2(NARROW, 3.0 * 48.0)),
            CARD_CORNER.into()
        )]
    );
}

#[test]
fn only_the_part_of_the_card_behind_the_drawn_rows_is_painted_and_its_corners_stay_out_of_view() {
    let mut harness = long_table(10_000);

    scroll(&mut harness, 240_000.0);

    let cards = cards(&harness);
    let body = body(&harness);
    assert_eq!(cards.len(), 1, "{cards:?}");
    let card = cards[0].0;
    assert!(card.height() < 1000.0, "{card:?}");
    assert!(
        card.top() < body.top() - CARD_CORNER && card.bottom() > body.bottom() + CARD_CORNER,
        "{card:?} ends in view of {body:?}"
    );
}

#[test]
fn a_line_from_the_text_on_divides_each_row_from_the_next() {
    let harness = long_table(3);

    let lines: Vec<_> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::LineSegment { points, .. } => Some(points),
            _ => None,
        })
        .collect();
    let body = body(&harness);
    // 1 point wide, at the lower edge of the rows 0 and 1; none under the last one.
    let line = |row: f32| {
        let y = body.top() + row * 48.0 - 0.5;
        [pos2(body.left() + 16.0, y), pos2(body.right(), y)]
    };
    assert_eq!(lines, [line(1.0), line(2.0)]);
}

/// The rectangles painted with the corners of a highlight, and their colours.
fn highlights(harness: &Harness<'static, State>) -> Vec<(Rect, Color32)> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(rect) if rect.corner_radius == HIGHLIGHT_CORNER.into() => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .collect()
}

#[rstest]
#[case::hovered(false)]
#[case::focused(true)]
fn a_hovered_or_focused_row_is_highlighted_up_to_its_icons(#[case] focus: bool) {
    let mut harness = long_table(3);
    let row = button(&harness, "Name 2, 02");

    if focus {
        harness.get_by_role_and_label(Role::Button, "Name 2, 02").focus();
    } else {
        harness.hover_at(row.center());
    }
    harness.run();

    let widgets = harness.ctx.global_style().visuals.widgets.clone();
    let look = if focus { widgets.active } else { widgets.hovered };
    assert_eq!(
        highlights(&harness),
        [(row.shrink2(HIGHLIGHT_INSET), look.weak_bg_fill)]
    );
}

#[test]
fn a_hovered_title_is_highlighted_over_its_cell_if_it_is_a_button() {
    let mut harness = table(WIDE, State::default());
    let phone = button(&harness, "Phone");
    let state = harness.get_by_role_and_label(Role::Label, "State").rect();

    harness.hover_at(phone.center());
    harness.run();
    let fill = harness.ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
    assert_eq!(
        highlights(&harness),
        [(phone.shrink2(vec2(0.0, HIGHLIGHT_INSET.y)), fill)]
    );

    harness.hover_at(state.center());
    harness.run();
    assert_eq!(highlights(&harness), [], "plain text");
}

// The scroll bar takes 10 points right of the card: 368 - 10 leave 208 to the name.
#[test]
fn a_scroll_bar_takes_its_room_right_of_the_card_and_the_titles_stay_over_their_cells() {
    let harness = long_table(30);

    let area = harness.state().area;
    let right = area.right() - 10.0;
    assert_eq!(cards(&harness)[0].0.right(), right);
    assert_eq!(button(&harness, "Delete 0").right(), right);
    assert_eq!(
        button(&harness, "Phone").x_range(),
        egui::Rangef::new(area.left() + 216.0, area.left() + 366.0)
    );
    assert_eq!(
        the_painted(&harness, "03").rect.left(),
        the_painted(&harness, "Phone").rect.left()
    );
}

#[rstest]
#[case::wide(WIDE)]
#[case::narrow(NARROW)]
fn without_rows_a_weak_text_stands_below_the_header(#[case] width: f32) {
    let harness = table(
        width,
        State {
            rows: 0,
            ..State::default()
        },
    );

    button(&harness, "Phone");
    let text = the_painted(&harness, "No people yet");
    let body = body(&harness);
    assert_eq!(text.color, harness.ctx.global_style().visuals.weak_text_color());
    assert_eq!(text.rect.left(), body.left() + 16.0, "under the first title");
    assert!(
        text.rect.top() >= body.top() && text.rect.bottom() < body.top() + 48.0,
        "{text:?} in {body:?}"
    );
    assert_eq!(cards(&harness), [], "a card without rows");
}

// egui rounds the height of the body up to whole points before it decides whether the rows need a scroll bar.
#[rstest]
#[case::exactly(384.0)]
#[case::but_for_half_a_point(383.5)]
fn eight_rows_that_fit_leave_no_room_for_a_scroll_bar(#[case] body_height: f32) {
    let mut harness = long_table(8);

    harness.set_size(vec2(NARROW + 16.0, 44.0 + body_height + 16.0));
    harness.run();

    let area = harness.state().area;
    assert_eq!(area.height(), 44.0 + body_height);
    assert_eq!(cards(&harness)[0].0.right(), area.right());
    assert_eq!(scroll_bars(&harness), []);
}

/// The wide table with one row whose state column is an icon alone, and where that column is.
fn icon_only() -> (Harness<'static, State>, Rangef) {
    let harness = table(
        WIDE,
        State {
            rows: 1,
            icon_only: true,
            ..State::default()
        },
    );
    let (_, x) = layout(WIDE, &columns(), true)
        .into_iter()
        .find(|(key, _)| *key == 's')
        .expect("the state column");
    (harness, x)
}

#[test]
fn an_icon_alone_stands_in_the_middle_of_its_cell_under_the_title_in_the_middle_of_the_column() {
    let (harness, x) = icon_only();

    let middle = harness.state().area.left() + x.center();
    let icon = the_painted(&harness, CHECK);
    let title = the_painted(&harness, "State");
    assert!((icon.rect.center().x - middle).abs() < 1.0, "{icon:?} in {x:?}");
    assert!((title.rect.center().x - middle).abs() < 1.0, "{title:?} in {x:?}");
}

#[test]
fn the_name_of_an_icon_alone_is_in_the_rows_accessible_name_and_shows_on_hover() {
    let (mut harness, x) = icon_only();

    harness.get_by_role_and_label(Role::Button, "Name 0, mail0@example.com, 00, active");
    let area = harness.state().area;
    harness.hover_at(pos2(area.left() + x.center(), area.top() + 44.0 + 24.0));
    harness.run_steps(8); // a tooltip waits until the pointer rests

    assert_eq!(painted(&harness, "active").len(), 1, "the hover text");
}

#[test]
fn the_caret_of_a_title_in_the_middle_stays_inside_its_column_with_the_title() {
    let mut harness = table(
        WIDE,
        State {
            rows: 1,
            icon_only: true,
            sort: Sort {
                column: 's',
                direction: Ascending,
            },
            ..State::default()
        },
    );
    harness.run();

    let (_, x) = layout(WIDE, &columns(), true)
        .into_iter()
        .find(|(key, _)| *key == 's')
        .unwrap();
    let area = harness.state().area;
    let title = the_painted(&harness, "State");
    let caret = the_painted(&harness, CARET_UP);
    let middle = area.left() + x.center();
    assert!(
        (f32::midpoint(title.rect.left(), caret.rect.right()) - middle).abs() < 1.0,
        "{title:?} {caret:?}"
    );
}
