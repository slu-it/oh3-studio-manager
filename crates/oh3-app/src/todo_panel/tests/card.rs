//! A card on its own, in a `Ui` of a given width: where its lines lie.

use super::*;
use crate::style::CARD_PADDING;

/// Where the text painted as exactly `text` lies, and whether it was cut; panics unless it was painted once.
fn text_at(harness: &Harness<'static>, text: &str) -> (Rect, bool) {
    let found: Vec<(Rect, bool)> = shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some((shape.galley.rect.translate(shape.pos.to_vec2()), shape.galley.elided))
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{text} painted at {found:?}");
    found[0]
}

/// Anna's "Später" today, alone in a `Ui` `width` points wide (kittest's margin included).
fn card_alone(width: f32) -> Harness<'static> {
    rust_i18n::set_locale("de");
    let summary = booked(1, 1, TODAY, Confirmed, "Später", "");
    let directory = Directory::of(people(), vec![summary.clone()]);
    let mut harness = Harness::builder()
        .with_size(vec2(width, 300.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui(move |ui| {
            card(ui, &summary, &directory, TODAY, row_height(ui), Section::Unpaid);
        });
    harness.run();
    harness
}

#[rstest]
#[case::as_in_the_panel(SIDEBAR_WIDTH, false)]
#[case::narrow(130.0, true)]
fn the_lines_of_a_card_lie_one_under_the_other_inside_its_padding(#[case] width: f32, #[case] cut: bool) {
    let harness = card_alone(width);

    let card = harness.get_by_role(Role::Button).rect();
    let (icon, _) = text_at(&harness, booking_status::glyph(Confirmed));
    let (day, day_cut) = text_at(&harness, "Mi., 16.12.2026");
    let (customer, _) = text_at(&harness, "Anna Weber");
    let (title, _) = text_at(&harness, "Später");
    assert_eq!(day_cut, cut, "{day:?} in {card:?}");
    let inner = card.shrink(CARD_PADDING);
    assert_eq!(
        (icon.left(), customer.left(), title.left()),
        (inner.left(), inner.left(), inner.left())
    );
    assert_eq!(day.left(), icon.right() + ICON_GAP);
    assert!(day.right() <= inner.right(), "{day:?} in {card:?}");
    assert_eq!(icon.top().min(day.top()), inner.top());
    assert_eq!(icon.center().y, day.center().y);
    assert_eq!(customer.top(), icon.bottom().max(day.bottom()) + LINE_GAP);
    assert_eq!(title.top(), customer.bottom() + LINE_GAP);
    assert_eq!(title.bottom(), inner.bottom());
}
