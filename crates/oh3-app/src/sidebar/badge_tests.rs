//! View tests of the count of unpaid bookings on the Overview's row.

use super::*;
use crate::app::OH3App;
use crate::test_support::{harness_with, sidebar_button};
use egui::Color32;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_ui::store::{FakeWorker, StoreEvent};
use oh3_ui::style::{SIDEBAR_WIDTH, SMALL};
use oh3_ui::test_support::{booking, filled, shapes};
use rstest::rstest;

/// `n` unpaid bookings and `paid` paid ones, on other days.
fn bookings(n: u128, paid: u128) -> Vec<oh3_core::BookingSummary> {
    (1..=n + paid)
        .map(|id| {
            let mut summary = booking(id, 1, date(2026, 12, 20));
            summary.booking.paid = id > n;
            summary
        })
        .collect()
}

/// The app in `locale` with `n` unpaid bookings confirmed.
fn app_with(locale: &str, n: u128) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = harness_with(locale, vec![]);
    show(&mut harness, &worker, bookings(n, 0));
    (harness, worker)
}

fn show(harness: &mut Harness<'static, OH3App>, worker: &FakeWorker, list: Vec<oh3_core::BookingSummary>) {
    worker.emit(StoreEvent::Bookings(list));
    harness.run();
}

/// The texts painted in the sidebar's first row, with where they are, left to right.
fn row_texts(harness: &Harness<'static, OH3App>) -> Vec<(String, egui::Rect, Color32)> {
    let row = overview_row(harness);
    let mut found: Vec<_> = shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if row.contains(text.pos) && !text.galley.text().is_empty() => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
                text.fallback_color,
            )),
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
    found
}

/// The rect of the Overview's row, whatever its name.
fn overview_row(harness: &Harness<'static, OH3App>) -> egui::Rect {
    harness
        .query_all_by_role(Role::Button)
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("Übersicht") || l.starts_with("Overview"))
        })
        .expect("the Overview's row")
        .rect()
}

#[rstest]
#[case::german("de", "Übersicht, 3 offen")]
#[case::english("en", "Overview, 3 unpaid")]
fn the_overview_row_names_the_count(#[case] locale: &str, #[case] name: &str) {
    let (harness, _worker) = app_with(locale, 3);

    harness.get_by_role_and_label(Role::Button, name);
}

#[test]
fn without_unpaid_bookings_the_row_has_no_pill_and_its_plain_name() {
    let (harness, _worker) = app_with("de", 0);

    harness.get_by_role_and_label(Role::Button, "Übersicht");
    let texts: Vec<_> = row_texts(&harness).into_iter().map(|(text, ..)| text).collect();
    assert_eq!(texts, ["Übersicht"]);
}

#[test]
fn the_count_is_a_pill_inside_the_row_right_of_its_text() {
    let (harness, _worker) = app_with("de", 3);

    let row = overview_row(&harness);
    let texts = row_texts(&harness);
    assert_eq!(
        texts.iter().map(|(text, ..)| text.as_str()).collect::<Vec<_>>(),
        ["Übersicht", "3"]
    );
    let (label, number) = (&texts[0].1, &texts[1].1);
    assert!(number.left() > label.right(), "{number:?} not right of {label:?}");
    let visuals = harness.ctx.global_style().visuals.clone();
    let pills = filled(&harness, visuals.selection.stroke.color);
    assert_eq!(pills.len(), 1, "{pills:?}");
    let (pill, corner) = pills[0];
    assert!(pill.contains_rect(*number), "{pill:?} does not hold {number:?}");
    assert!(
        row.shrink2(HIGHLIGHT_INSET).contains_rect(pill),
        "{pill:?} outside the highlight of {row:?}"
    );
    assert!(pill.width() >= pill.height(), "{pill:?}");
    let close = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(
        close(pill.height(), number.height() + 2.0 * PILL_PADDING.y),
        "{pill:?} around {number:?}"
    );
    assert!(
        close(pill.width(), number.width() + 2.0 * PILL_PADDING.x),
        "{pill:?} around {number:?}"
    );
    assert!(
        close(pill.center().x, number.center().x) && close(pill.center().y, number.center().y),
        "{pill:?}"
    );
    assert!(
        close(pill.right(), row.right() - HIGHLIGHT_INSET.x - TEXT_PADDING),
        "{pill:?} in {row:?}"
    );
    assert!((f32::from(corner.nw) - pill.height() / 2.0).abs() <= 0.5, "{corner:?}");
    assert!(f32::from(corner.nw) >= (pill.height() / 2.0).floor(), "{corner:?}");
    assert!((pill.center().y - row.center().y).abs() < 0.5, "{pill:?}");
    assert_eq!(texts[1].2, visuals.selection.bg_fill);
}

#[rstest]
#[case::one(1, "1")]
#[case::as_many_as_fit(999, "999")]
#[case::more(1000, "999+")]
fn the_pill_shows_the_count_up_to_999(#[case] n: u128, #[case] shown: &str) {
    let (harness, _worker) = app_with("de", n);

    let texts: Vec<_> = row_texts(&harness).into_iter().map(|(text, ..)| text).collect();
    assert_eq!(texts, ["Übersicht", shown]);
    harness.get_by_role_and_label(Role::Button, &format!("Übersicht, {n} offen"));
}

#[test]
fn the_pills_number_is_small_text() {
    let (harness, _worker) = app_with("de", 1000);

    let texts = row_texts(&harness);
    let size = shapes(&harness).into_iter().find_map(|shape| match shape {
        egui::Shape::Text(text) if text.galley.text() == "999+" => {
            text.galley.job.sections[0].format.font_id.size.into()
        }
        _ => None,
    });
    assert_eq!(size, Some(SMALL), "{texts:?}");
}

#[test]
fn the_pill_follows_the_list_when_a_booking_is_paid() {
    let (mut harness, worker) = app_with("de", 3);
    let mut list = bookings(3, 0);
    list[0].booking.paid = true;

    show(&mut harness, &worker, list);

    harness.get_by_role_and_label(Role::Button, "Übersicht, 2 offen");
    let texts: Vec<_> = row_texts(&harness).into_iter().map(|(text, ..)| text).collect();
    assert_eq!(texts, ["Übersicht", "2"]);
}

#[test]
fn the_row_keeps_its_id_with_and_without_the_pill() {
    let (mut harness, worker) = app_with("de", 3);
    let with = sidebar_button(&harness, "Übersicht, 3 offen").accesskit_node().id();

    show(&mut harness, &worker, bookings(0, 3));

    assert_eq!(sidebar_button(&harness, "Übersicht").accesskit_node().id(), with);
}

#[test]
fn a_long_text_is_cut_before_the_pill_never_under_it() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(SIDEBAR_WIDTH, 100.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui(|ui| {
            top_row(ui, "row", &"W".repeat(60), false, None, Some(1000));
        });
    harness.run();

    let texts: Vec<_> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
                text.galley.elided,
                text.pos.x + text.galley.job.wrap.max_width,
            )),
            _ => None,
        })
        .collect();
    let name = texts.iter().find(|(text, ..)| text.starts_with('W')).expect("the text");
    let number = texts.iter().find(|(text, ..)| text == "999+").expect("the number");
    assert!(name.2, "not cut");
    // The text is given the room up to TEXT_PADDING before the pill.
    assert!(
        (name.3 - (number.1.left() - PILL_PADDING.x - TEXT_PADDING)).abs() < 0.5,
        "{name:?} {number:?}"
    );
    assert!(
        name.1.right() + TEXT_PADDING <= number.1.left() + 0.5,
        "{:?} reaches {:?}",
        name.1,
        number.1
    );
}
