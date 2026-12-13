//! View tests of the Studios page, on the whole app.

use super::Parts;
use crate::app::{OH3App, content_button, sidebar_button, test_harness};
use crate::store::{FakeWorker, Store, StoreEvent};
use crate::style::{CONTENT_MARGIN, MIN_TOUCH, ROW_HEIGHT, SIDEBAR_WIDTH, destructive, sidebar_fill};
use egui::accesskit::Role;
use egui::{Color32, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{Studio, StudioId, StudioName};
use rstest::rstest;

pub(super) fn studio(id: i64, name: &str) -> Studio {
    Studio {
        id: StudioId(id),
        name: StudioName::parse(name).unwrap(),
    }
}

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
/// The app with `studios` confirmed and the Studios page open.
pub(super) fn page_with(locale: &str, studios: Vec<Studio>) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::Studios(studios));
    harness.run();
    sidebar_button(&harness, "Studios").click();
    harness.run();
    (harness, worker)
}

/// The German page with studios A (1) and B (2) in that order.
pub(super) fn page() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with("de", vec![studio(1, "A"), studio(2, "B")])
}

fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    content_button(harness, label).click();
    harness.run();
}

/// The page's title (the only heading in the window).
pub(super) fn heading(harness: &Harness<'static, OH3App>) -> String {
    harness
        .get_by_role(Role::Heading)
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

fn has(harness: &Harness<'static, OH3App>, label: &str) -> bool {
    harness.query_by_label(label).is_some()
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

    click(&mut harness, "B");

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

    click(&mut harness, "B bearbeiten");

    harness.get_by_label("Studio bearbeiten");
    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("B"));
    assert_eq!(heading(&harness), "Studios");
}

#[test]
fn the_trash_asks_to_delete_its_studio_and_stays() {
    let (mut harness, _worker) = page();

    click(&mut harness, "B löschen");

    harness.get_by_label("Studio löschen?");
    harness.get_by_label_contains("„B“ wird endgültig gelöscht");
    assert_eq!(heading(&harness), "Studios");
}

#[test]
fn the_add_row_opens_the_new_sheet_and_stays() {
    let (mut harness, _worker) = page();

    click(&mut harness, "Studio hinzufügen");

    assert!(has(&harness, "Neues Studio"));
    assert_eq!(heading(&harness), "Studios");
}

// Painted shapes.

/// Every shape painted in the last frame, nested shape lists flattened.
pub(super) fn shapes(harness: &Harness<'static, OH3App>) -> Vec<egui::Shape> {
    fn flatten(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| flatten(shape, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        flatten(&clipped.shape, &mut out);
    }
    out
}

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
pub(super) fn filled(harness: &Harness<'static, OH3App>, fill: Color32) -> Vec<(Rect, egui::CornerRadius)> {
    let rects = shapes(harness).into_iter().filter_map(|shape| match shape {
        egui::Shape::Rect(r) if r.fill == fill && r.rect.left() >= SIDEBAR_WIDTH => Some((r.rect, r.corner_radius)),
        _ => None,
    });
    rects.collect()
}

pub(super) fn theme(harness: &mut Harness<'static, OH3App>, theme: egui::Theme) -> egui::Visuals {
    harness.ctx.set_theme(theme);
    harness.run();
    harness.ctx.style_of(theme).visuals.clone()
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

    assert!(add.text.starts_with(egui_phosphor::regular::PLUS), "{}", add.text);
    assert_eq!(add.color, visuals.hyperlink_color);
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn the_rows_sit_in_a_rounded_card_that_stands_out_from_the_page(#[case] which: egui::Theme) {
    let (mut harness, _worker) = page();
    let visuals = theme(&mut harness, which);

    let card = filled(&harness, sidebar_fill(&visuals));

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

#[rstest]
#[case::name("A")]
#[case::pencil("A bearbeiten")]
#[case::trash("A löschen")]
#[case::add("Studio hinzufügen")]
fn hovering_a_button_highlights_it_and_only_it(#[case] label: &str) {
    let (mut harness, _worker) = page();
    let fill = egui::Visuals::dark().widgets.hovered.weak_bg_fill;
    harness.remove_cursor();
    harness.run();
    assert_eq!(filled(&harness, fill), Vec::new(), "highlighted unhovered");

    content_button(&harness, label).hover();
    harness.run();

    let highlights = filled(&harness, fill);
    let button = content_button(&harness, label).rect();
    assert_eq!(highlights.len(), 1, "{highlights:?}");
    assert!(
        button.contains_rect(highlights[0].0),
        "{:?} not inside {button:?}",
        highlights[0].0
    );
}

#[test]
fn many_studios_scroll_and_the_add_row_can_be_reached() {
    let studios = (1..=40).map(|i| studio(i, &format!("Studio {i}"))).collect();
    let (mut harness, _worker) = page_with("de", studios);
    harness.set_size(egui::vec2(800.0, 600.0));
    harness.run();
    let window = harness.ctx.content_rect();
    let before = content_button(&harness, "Studio hinzufügen").rect();
    assert!(before.top() > window.bottom(), "{before:?} visible already");

    harness.hover_at(egui::pos2(500.0, 300.0));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: egui::vec2(0.0, -3000.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30); // the scroll animates

    let after = content_button(&harness, "Studio hinzufügen").rect();
    // Scrolled to the end, the last row ends one content margin above the window's bottom (kittest's own margin
    // of the window's edge included).
    let margin = sidebar_button(&harness, "Übersicht").rect().left();
    let end = window.bottom() - margin - CONTENT_MARGIN.bottomf();
    assert!((after.bottom() - end).abs() < 0.5, "{after:?} does not end at {end}");
    assert!(after.top() >= window.top());
    content_button(&harness, "Studio hinzufügen").click();
    harness.run();
    assert!(has(&harness, "Neues Studio"), "the add row did not react");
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

#[test]
fn the_name_starts_16_in_and_is_centred_in_its_row() {
    let (harness, _worker) = page();

    let row = content_button(&harness, "A").rect();
    let text = content_text(&harness, "A");

    assert_eq!(text.rect.left(), row.left() + 16.0);
    assert!(
        (text.rect.center().y - row.center().y).abs() < 0.5,
        "{:?} in {row:?}",
        text.rect
    );
}

#[test]
fn the_add_rows_text_starts_16_in_is_centred_and_truncated_16_before_the_end() {
    let (mut harness, _worker) = page();
    harness.set_size(egui::vec2(SIDEBAR_WIDTH + CONTENT_MARGIN.leftf() + 110.0, 600.0));
    harness.run();

    let row = content_button(&harness, "Studio hinzufügen").rect();
    let text = content_text(&harness, "Studio hinzufügen");

    assert_eq!(text.rect.left(), row.left() + 16.0);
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
    assert_eq!(filled(&harness, fill), Vec::new(), "highlighted unfocused");

    content_button(&harness, label).focus();
    harness.run();

    let highlights = filled(&harness, fill);
    let button = content_button(&harness, label).rect();
    assert_eq!(highlights.len(), 1, "{highlights:?}");
    assert!(
        button.contains_rect(highlights[0].0),
        "{:?} not inside {button:?}",
        highlights[0].0
    );
}

#[test]
fn tabbing_down_the_list_scrolls_the_focused_button_into_view() {
    let studios = (1..=40).map(|i| studio(i, &format!("Studio {i}"))).collect();
    let (mut harness, _worker) = page_with("de", studios);
    let window = harness.ctx.content_rect();
    content_button(&harness, "Studio 1").focus();
    harness.run();

    // Three stops per row: well below the 600-point window.
    for _ in 0..45 {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(10); // the scroll animates
    }

    let focused = harness
        .query_all_by_role(Role::Button)
        .find(|node| node.accesskit_node().is_focused())
        .expect("a focused button");
    let rect = focused.rect();
    assert!(
        rect.top() >= window.top() && rect.bottom() <= window.bottom(),
        "{rect:?} outside {window:?}"
    );
    assert!(rect.top() > 100.0, "{rect:?}: nothing scrolled?");
}
