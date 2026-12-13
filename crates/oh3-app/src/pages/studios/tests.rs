//! View tests of the Studios page, on the whole app.

use super::Parts;
use crate::app::OH3App;
use crate::store::FakeWorker;
use crate::studio_colors;
use crate::style::{
    CONTENT_MARGIN, HIGHLIGHT_INSET, ICON_HIGHLIGHT_GAP, MIN_TOUCH, ROW_HEIGHT, SIDEBAR_WIDTH, destructive,
    sidebar_fill,
};
use crate::test_support::{
    click_content, coloured, content_button, filled, filled_circles, harness_with, has, heading, shapes,
    sidebar_button, studio,
};
use egui::accesskit::Role;
use egui::{Color32, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::{Studio, StudioColor};
use rstest::rstest;

/// The app with `studios` confirmed and the Studios page open.
pub(super) fn page_with(locale: &str, studios: Vec<Studio>) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = harness_with(locale, studios);
    sidebar_button(&harness, "Studios").click();
    harness.run();
    (harness, worker)
}

/// The German page with studios A (1) and B (2) in that order.
pub(super) fn page() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with("de", vec![studio(1, "A"), studio(2, "B")])
}

#[test]
fn the_rows_follow_the_confirmed_order() {
    let (harness, _worker) = page_with("de", vec![studio(2, "B"), studio(1, "A")]);

    let b = content_button(&harness, "B").rect();
    let a = content_button(&harness, "A").rect();
    assert!(b.bottom() <= a.top() + 0.5, "{b:?} not above {a:?}");
}

#[test]
fn clicking_a_rows_name_opens_the_studio() {
    let (mut harness, _worker) = page();

    click_content(&mut harness, "B");

    assert_eq!(heading(&harness), "B");
}

#[rstest]
#[case::enter(egui::Key::Enter)]
#[case::space(egui::Key::Space)]
fn a_key_on_the_focused_row_opens_the_studio(#[case] key: egui::Key) {
    let (mut harness, _worker) = page();
    content_button(&harness, "B").focus();
    harness.run();

    harness.key_press(key);
    harness.run();

    assert_eq!(heading(&harness), "B");
}

#[test]
fn the_pencil_opens_the_edit_sheet_of_its_studio_and_stays() {
    let (mut harness, _worker) = page();

    click_content(&mut harness, "B bearbeiten");

    harness.get_by_label("Studio bearbeiten");
    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("B"));
    assert_eq!(heading(&harness), "Studios");
}

#[test]
fn the_trash_asks_to_delete_its_studio_and_stays() {
    let (mut harness, _worker) = page();

    click_content(&mut harness, "B löschen");

    harness.get_by_label("Studio löschen?");
    harness.get_by_label_contains("„B“ wird endgültig gelöscht");
    assert_eq!(heading(&harness), "Studios");
}

#[test]
fn the_add_row_opens_the_new_sheet_and_stays() {
    let (mut harness, _worker) = page();

    click_content(&mut harness, "Studio hinzufügen");

    assert!(has(&harness, "Neues Studio"));
    assert_eq!(heading(&harness), "Studios");
}

// Painted shapes.

/// A text painted in the content area: what it says, its colour and where it is.
#[derive(Debug)]
pub(super) struct Painted {
    pub(super) text: String,
    /// The text as shown: truncated with an ellipsis when it does not fit.
    pub(super) shown: String,
    pub(super) color: Color32,
    pub(super) rect: Rect,
}

pub(super) fn content_texts(harness: &Harness<'static, OH3App>) -> Vec<Painted> {
    let texts = shapes(harness).into_iter().filter_map(|shape| match shape {
        egui::Shape::Text(text) if text.pos.x >= SIDEBAR_WIDTH => {
            // `painter.text` puts the colour into the layout job, `painter.galley` passes it as the fallback.
            let color = text
                .galley
                .job
                .sections
                .first()
                .map_or(text.fallback_color, |s| s.format.color);
            let color = if color == Color32::PLACEHOLDER {
                text.fallback_color
            } else {
                color
            };
            Some(Painted {
                text: text.galley.text().to_owned(),
                shown: text.galley.rows.iter().map(|row| row.text()).collect(),
                color,
                rect: text.galley.rect.translate(text.pos.to_vec2()),
            })
        }
        _ => None,
    });
    texts.collect()
}

/// The one text in the content area that contains `needle`.
pub(super) fn content_text(harness: &Harness<'static, OH3App>, needle: &str) -> Painted {
    let mut found: Vec<_> = content_texts(harness)
        .into_iter()
        .filter(|t| t.text.contains(needle))
        .collect();
    assert_eq!(found.len(), 1, "texts containing {needle}");
    found.remove(0)
}

/// The rects in the content area painted filled with `fill`.
pub(super) fn filled_in_content(harness: &Harness<'static, OH3App>, fill: Color32) -> Vec<(Rect, egui::CornerRadius)> {
    filled(harness, fill)
        .into_iter()
        .filter(|(rect, _)| rect.left() >= SIDEBAR_WIDTH)
        .collect()
}

pub(super) fn theme(harness: &mut Harness<'static, OH3App>, theme: egui::Theme) -> egui::Visuals {
    harness.ctx.set_theme(theme);
    harness.run();
    harness.ctx.style_of(theme).visuals.clone()
}

/// The studios A (1, red) and B (2, purple) on the Studios page.
fn red_and_purple() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with(
        "de",
        vec![
            coloured(1, "A", StudioColor::Red),
            coloured(2, "B", StudioColor::Purple),
        ],
    )
}

/// The centres and diameters of the circles of `color`'s fill painted in the content area.
fn dots_in_content(harness: &Harness<'static, OH3App>, color: StudioColor) -> Vec<(egui::Pos2, f32)> {
    let dark = harness.ctx.global_style().visuals.dark_mode;
    filled_circles(harness, studio_colors::fill(color, dark))
        .into_iter()
        .filter(|(centre, _)| centre.x >= SIDEBAR_WIDTH)
        .collect()
}

#[test]
fn every_row_shows_a_12_point_dot_of_its_colour_at_the_text_inset() {
    let (harness, _worker) = red_and_purple();

    for (label, color) in [("A", StudioColor::Red), ("B", StudioColor::Purple)] {
        let row = content_button(&harness, label).rect();
        let centre = egui::pos2(row.left() + 16.0 + slot(&harness) / 2.0, row.center().y);
        assert_eq!(dots_in_content(&harness, color), [(centre, 12.0)], "{label}");
    }
}

/// The width of the rows' leading slot: the add row's plus as painted.
fn slot(harness: &Harness<'static, OH3App>) -> f32 {
    let plus = content_texts_equal(harness, egui_phosphor::regular::PLUS);
    assert_eq!(plus.len(), 1, "{plus:?}");
    plus[0].rect.width()
}

/// The painted texts in the content area that equal `text`.
fn content_texts_equal(harness: &Harness<'static, OH3App>, text: &str) -> Vec<Painted> {
    content_texts(harness).into_iter().filter(|t| t.text == text).collect()
}

#[test]
fn the_add_rows_text_is_indented_like_a_name_and_its_plus_centred_on_the_dot() {
    let (harness, _worker) = red_and_purple();

    let add = content_button(&harness, "Studio hinzufügen").rect();
    let text = content_texts_equal(&harness, "Studio hinzufügen");
    let name = content_texts_equal(&harness, "A");
    let plus = content_texts_equal(&harness, egui_phosphor::regular::PLUS);
    let dots = dots_in_content(&harness, StudioColor::Red);

    assert_eq!(
        (text.len(), name.len(), plus.len(), dots.len()),
        (1, 1, 1, 1),
        "{text:?} {plus:?} {dots:?}"
    );
    assert_eq!(text[0].rect.left(), name[0].rect.left(), "indent");
    assert!(
        (plus[0].rect.center().x - dots[0].0.x).abs() < 0.01,
        "plus {:?}, dot {:?}",
        plus[0].rect,
        dots[0]
    );
    assert!(
        (plus[0].rect.center().y - add.center().y).abs() < 1.0,
        "{:?} in {add:?}",
        plus[0].rect
    );
}

#[test]
fn a_click_on_the_dot_opens_the_studio() {
    let (mut harness, _worker) = red_and_purple();
    let (centre, _) = dots_in_content(&harness, StudioColor::Purple)[0];

    harness.hover_at(centre);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: centre,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();

    assert_eq!(heading(&harness), "B");
}

#[test]
fn rows_are_48_tall_and_their_buttons_at_least_44_square() {
    let (harness, _worker) = page();

    let name = content_button(&harness, "A").rect();
    assert_eq!(name.height(), ROW_HEIGHT, "name");
    for label in ["A bearbeiten", "A löschen"] {
        let rect = content_button(&harness, label).rect();
        assert!(
            rect.width() >= MIN_TOUCH && rect.height() >= MIN_TOUCH,
            "{label}: {rect:?}"
        );
    }
    let add = content_button(&harness, "Studio hinzufügen").rect();
    assert_eq!(add.height(), ROW_HEIGHT, "add row");
    assert!(add.width() >= MIN_TOUCH, "{add:?}");
    let b = content_button(&harness, "B").rect();
    assert_eq!(b.top() - name.top(), ROW_HEIGHT, "row pitch");
    assert_eq!(add.top() - b.top(), ROW_HEIGHT, "row pitch");
}

#[test]
fn a_long_name_is_truncated_on_one_line_up_to_16_before_the_icons() {
    let long = "W".repeat(oh3_core::MAX_NAME_CHARS);
    let (harness, _worker) = page_with("de", vec![studio(1, &long)]);

    let name = content_button(&harness, &long).rect();
    let pencil = content_button(&harness, &format!("{long} bearbeiten")).rect();
    let text = content_texts(&harness)
        .into_iter()
        .find(|t| t.text.starts_with('W'))
        .unwrap();
    assert_eq!(name.height(), ROW_HEIGHT);
    assert!(
        text.shown.ends_with('…') && text.shown.len() < long.len(),
        "{}",
        text.shown
    );
    assert!(text.rect.height() < ROW_HEIGHT, "wrapped: {:?}", text.rect);
    assert!(
        text.rect.right() <= pencil.left(),
        "{:?} overlaps {pencil:?}",
        text.rect
    );
    assert!(name.right() <= pencil.left(), "{name:?} overlaps {pencil:?}");
    let limit = name.right() - 16.0;
    assert!(text.rect.right() <= limit + 0.5, "{:?} past {limit}", text.rect);
    assert!(text.rect.right() > limit - 20.0, "{:?} far short of {limit}", text.rect);
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn the_trash_is_painted_destructive_and_the_pencil_is_not(#[case] which: egui::Theme) {
    let (mut harness, _worker) = page();
    let visuals = theme(&mut harness, which);

    let trashes: Vec<_> = content_texts(&harness)
        .into_iter()
        .filter(|t| t.text == egui_phosphor::regular::TRASH)
        .collect();
    let pencils: Vec<_> = content_texts(&harness)
        .into_iter()
        .filter(|t| t.text == egui_phosphor::regular::PENCIL_SIMPLE)
        .collect();
    assert_eq!(trashes.len(), 2);
    assert_eq!(pencils.len(), 2);
    assert!(trashes.iter().all(|t| t.color == destructive(&visuals)), "{trashes:?}");
    assert!(pencils.iter().all(|t| t.color != destructive(&visuals)), "{pencils:?}");
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn the_add_row_is_a_plus_and_text_in_the_accent_colour(#[case] which: egui::Theme) {
    let (mut harness, _worker) = page();
    let visuals = theme(&mut harness, which);

    let add = content_text(&harness, "Studio hinzufügen");
    let plus = content_texts_equal(&harness, egui_phosphor::regular::PLUS);

    assert_eq!(add.text, "Studio hinzufügen");
    assert_eq!(add.color, visuals.hyperlink_color);
    assert_eq!(plus.len(), 1, "{plus:?}");
    assert_eq!(plus[0].color, visuals.hyperlink_color);
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn the_rows_sit_in_a_rounded_card_that_stands_out_from_the_page(#[case] which: egui::Theme) {
    let (mut harness, _worker) = page();
    let visuals = theme(&mut harness, which);

    let card = filled_in_content(&harness, sidebar_fill(&visuals));

    assert_eq!(card.len(), 1, "{card:?}");
    let (rect, corner) = card[0];
    let (a, add) = (
        content_button(&harness, "A").rect(),
        content_button(&harness, "Studio hinzufügen").rect(),
    );
    assert_eq!(corner, egui::CornerRadius::from(crate::style::CARD_CORNER));
    assert_eq!((rect.top(), rect.bottom()), (a.top(), add.bottom()), "spans the rows");
    assert!(rect.left() <= a.left() && rect.right() >= add.right(), "{rect:?}");
    let window = harness.ctx.content_rect();
    // The sidebar's rows start `sidebar_left` inside the window (kittest's margin), the content area at the sidebar's
    // right edge; the right margin is the same.
    let sidebar_left = sidebar_button(&harness, "Übersicht").rect().left();
    assert_eq!(rect.left() - sidebar_left, SIDEBAR_WIDTH + CONTENT_MARGIN.leftf());
    assert_eq!(rect.right(), window.right() - sidebar_left - CONTENT_MARGIN.rightf());
}

/// The y of every horizontal separator line painted in the content area, and the x it starts at.
fn separators(harness: &Harness<'static, OH3App>, visuals: &egui::Visuals) -> Vec<(f32, f32)> {
    let colour = visuals.widgets.noninteractive.bg_stroke.color;
    let lines = shapes(harness).into_iter().filter_map(|shape| match shape {
        egui::Shape::LineSegment { points, stroke }
            if stroke.color == colour && (points[0].y - points[1].y).abs() < 0.01 =>
        {
            Some((points[0].y, points[0].x.min(points[1].x)))
        }
        _ => None,
    });
    lines.filter(|(_, x)| *x >= SIDEBAR_WIDTH).collect()
}

#[test]
fn a_separator_follows_every_studio_and_none_the_add_row() {
    let (harness, _worker) = page();
    let visuals = egui::Visuals::dark();

    let a = content_button(&harness, "A").rect();
    let b = content_button(&harness, "B").rect();
    let lines = separators(&harness, &visuals);

    assert_eq!(lines.len(), 2, "{lines:?}");
    for (line, row) in lines.iter().zip([a, b]) {
        assert!(
            (line.0 - (row.bottom() - 0.5)).abs() < 0.01,
            "{line:?} not under {row:?}"
        );
        assert_eq!(line.1, row.left() + 16.0, "inset from the left");
    }
}

#[test]
fn the_empty_list_has_a_weak_hint_above_the_add_row_and_no_separator() {
    let (harness, _worker) = page_with("de", Vec::new());
    let visuals = egui::Visuals::dark();

    let hint = content_text(&harness, "Noch keine Studios");
    let add = content_button(&harness, "Studio hinzufügen").rect();

    assert_eq!(hint.color, visuals.weak_text_color());
    assert!(hint.rect.bottom() <= add.top(), "{:?} not above {add:?}", hint.rect);
    assert_eq!(separators(&harness, &visuals), Vec::new());
}

#[test]
fn with_studios_there_is_no_hint() {
    let (harness, _worker) = page();

    assert!(
        content_texts(&harness)
            .iter()
            .all(|t| !t.text.contains("Noch keine Studios"))
    );
}

#[test]
fn the_page_is_in_english() {
    let (harness, _worker) = page_with("en", vec![studio(1, "A")]);

    for label in ["Edit A", "Delete A", "Add studio"] {
        content_button(&harness, label);
    }
    let (harness, _worker) = page_with("en", Vec::new());
    content_text(&harness, "No studios yet");
}

/// A highlight is inset from its button's hit area: by the rows' inset for the name and the add row, by the icon gap
/// for the pencil and the trash.
#[rstest]
#[case::name("A", HIGHLIGHT_INSET)]
#[case::pencil("A bearbeiten", egui::Vec2::splat(ICON_HIGHLIGHT_GAP))]
#[case::trash("A löschen", egui::Vec2::splat(ICON_HIGHLIGHT_GAP))]
#[case::add("Studio hinzufügen", HIGHLIGHT_INSET)]
fn hovering_a_button_highlights_it_and_only_it(#[case] label: &str, #[case] inset: egui::Vec2) {
    let (mut harness, _worker) = page();
    let fill = harness.ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
    harness.remove_cursor();
    harness.run();
    assert_eq!(filled_in_content(&harness, fill), Vec::new(), "highlighted unhovered");

    content_button(&harness, label).hover();
    harness.run();

    let highlights: Vec<Rect> = filled_in_content(&harness, fill)
        .into_iter()
        .map(|(rect, _)| rect)
        .collect();
    let button = content_button(&harness, label).rect();
    assert_eq!(highlights, [button.shrink2(inset)]);
}

#[test]
fn a_rows_parts_are_the_name_two_icon_buttons_and_the_grip() {
    let row = Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(400.0, 48.0));

    let parts = Parts::of(row);

    let button = |center_x: f32| Rect::from_center_size(egui::pos2(center_x, 44.0), egui::vec2(44.0, 44.0));
    // 400 wide: the 44-wide grip as tall as the row, the trash, the pencil, then the name.
    assert_eq!(
        parts.grip,
        Rect::from_min_max(egui::pos2(366.0, 20.0), egui::pos2(410.0, 68.0))
    );
    assert_eq!(parts.delete, button(344.0));
    assert_eq!(parts.edit, button(300.0));
    assert_eq!(
        parts.name,
        Rect::from_min_max(egui::pos2(10.0, 20.0), egui::pos2(278.0, 68.0))
    );
}

/// The colour dot sits in the leading slot at the 16-point text inset; the name follows 8 points after the slot.
#[test]
fn the_name_follows_the_colour_dot_and_is_centred_in_its_row() {
    let (harness, _worker) = page();

    let row = content_button(&harness, "A").rect();
    let text = content_text(&harness, "A");

    assert_eq!(text.rect.left(), row.left() + 16.0 + slot(&harness) + 8.0);
    assert!(
        (text.rect.center().y - row.center().y).abs() < 0.5,
        "{:?} in {row:?}",
        text.rect
    );
}

#[test]
fn the_add_rows_text_follows_its_plus_is_centred_and_truncated_16_before_the_end() {
    let (mut harness, _worker) = page();
    // Narrow enough that the text truncates, wide enough for the plus and part of the text.
    harness.set_size(egui::vec2(SIDEBAR_WIDTH + CONTENT_MARGIN.leftf() + 140.0, 600.0));
    harness.run();

    let row = content_button(&harness, "Studio hinzufügen").rect();
    let text = content_text(&harness, "Studio hinzufügen");

    assert_eq!(text.rect.left(), row.left() + 16.0 + slot(&harness) + 8.0);
    assert!(
        (text.rect.center().y - row.center().y).abs() < 0.5,
        "{:?} in {row:?}",
        text.rect
    );
    let limit = row.right() - 16.0;
    assert!(text.shown.ends_with('…'), "{}", text.shown);
    assert!(text.rect.right() <= limit + 0.5, "{:?} past {limit}", text.rect);
    assert!(text.rect.right() > limit - 20.0, "{:?} far short of {limit}", text.rect);
}

#[rstest]
#[case::name("A")]
#[case::pencil("A bearbeiten")]
#[case::trash("A löschen")]
#[case::add("Studio hinzufügen")]
fn a_focused_button_is_highlighted(#[case] label: &str) {
    let (mut harness, _worker) = page();
    let fill = egui::Visuals::dark().widgets.active.weak_bg_fill;
    harness.remove_cursor();
    harness.run();
    assert_eq!(filled_in_content(&harness, fill), Vec::new(), "highlighted unfocused");

    content_button(&harness, label).focus();
    harness.run();

    let highlights = filled_in_content(&harness, fill);
    let button = content_button(&harness, label).rect();
    assert_eq!(highlights.len(), 1, "{highlights:?}");
    assert!(
        button.contains_rect(highlights[0].0),
        "{:?} not inside {button:?}",
        highlights[0].0
    );
}
