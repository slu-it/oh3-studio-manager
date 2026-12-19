//! View tests of how the picker's open list looks: the highlighted row, the list with the focus, long texts.

use super::tests::{ANNA, Fixture, buttons, crowd, opened, popup, press, some, type_text};
use super::*;
use crate::test_support::customer;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use egui_phosphor::regular::{ENVELOPE_SIMPLE, PHONE};

#[test]
fn the_highlighted_row_is_filled_and_the_list_is_framed_while_it_has_the_focus() {
    let mut harness = opened("de", Fixture::of(some()));
    let visuals = harness.ctx.global_style().visuals.clone();
    // Around the list: a text field with the focus has a frame of the same colour.
    let frames = |harness: &Harness<'static, Fixture>| {
        let list = harness.get_by_role(Role::ListBox).rect();
        crate::test_support::shapes(harness)
            .into_iter()
            .filter(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.stroke == visuals.selection.stroke))
            .map(|shape| shape.visual_bounding_rect())
            .filter(|frame| frame.expand(0.1).contains_rect(list) && list.expand(2.0).contains_rect(*frame))
            .count()
    };
    assert_eq!(frames(&harness), 0, "the search field has the focus");

    press(
        &mut harness,
        &[egui::Key::Tab, egui::Key::ArrowDown, egui::Key::ArrowDown],
    );

    let row = harness.get_by_role_and_label(Role::Button, ANNA).rect();
    let filled = crate::test_support::filled_rects(&harness, visuals.selection.bg_fill);
    assert_eq!(filled.len(), 1, "{filled:?}");
    assert!(row.contains_rect(filled[0]), "{filled:?} {row:?}");
    assert_eq!(frames(&harness), 1);
}

#[test]
fn the_row_that_adds_a_customer_is_filled_only_while_it_is_the_highlighted_one() {
    let mut harness = opened("de", Fixture::of(some()));
    let selection = harness.ctx.global_style().visuals.selection;
    let filled = |harness: &Harness<'static, Fixture>| crate::test_support::filled_rects(harness, selection.bg_fill);
    assert_eq!(filled(&harness), [], "nothing typed");

    type_text(&mut harness, "zzz");

    let name = "„zzz“ als neuen Kunden anlegen …";
    let row = harness.get_by_role_and_label(Role::Button, name).rect();
    let filled = filled(&harness);
    assert!(filled.len() == 1 && row.contains_rect(filled[0]), "{filled:?} {row:?}");
    assert!(filled[0].contains_rect(painted(&harness, name)));
}

/// Where the text `text` was painted in the last frame.
fn painted(harness: &Harness<'static, Fixture>, text: &str) -> egui::Rect {
    let found: Vec<_> = crate::test_support::shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.galley.rect.translate(shape.pos.to_vec2()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{text:?} painted {found:?}");
    found[0]
}

#[test]
fn a_row_shows_the_name_above_the_contact_inside_it_and_a_name_alone_in_its_middle() {
    let long = "W".repeat(100);
    let harness = opened(
        "de",
        Fixture::of(vec![customer(1, &long, "", "0170 111"), customer(2, "Xaver", "", "")]),
    );
    let row = harness
        .get_by_role_and_label(Role::Button, &format!("{long}, Telefon 0170 111"))
        .rect();

    let (name, contact) = (
        painted(&harness, &long),
        painted(&harness, &format!("{PHONE} 0170 111")),
    );

    assert!(
        row.contains_rect(name) && row.contains_rect(contact) && name.bottom() <= contact.top(),
        "{row:?} {name:?} {contact:?}"
    );
    let around = (name.top() - row.top()) - (row.bottom() - contact.bottom());
    assert!(around.abs() <= 1.0, "not centred: {around}");
    let alone = harness.get_by_role_and_label(Role::Button, "Xaver").rect();
    assert!((painted(&harness, "Xaver").center().y - alone.center().y).abs() <= 1.0);
}

#[test]
fn a_long_name_and_a_long_search_text_stay_inside_the_button_and_the_list() {
    let long = "W".repeat(100);
    let mut harness = opened("de", Fixture::of(vec![customer(1, &long, "", "")]).selected(1));
    type_text(&mut harness, &long);

    let popup = popup(&harness);
    let button = buttons(&harness)[0].1;
    assert!(button.right() <= 440.0 && button.height() <= MIN_TOUCH, "{button:?}");
    let add = painted(&harness, &format!("„{long}“ als neuen Kunden anlegen …"));
    assert!(popup.right() <= 440.0 && popup.contains_rect(add), "{popup:?} {add:?}");
}

#[rstest::rstest]
#[case::six_rows(5, false)]
#[case::seven_rows(6, true)]
fn a_scroll_bar_takes_room_beside_the_rows_once_they_do_not_all_fit(#[case] customers: u128, #[case] bar: bool) {
    let harness = opened("de", Fixture::of(crowd(customers)));

    let list = harness.get_by_role(Role::ListBox).rect();
    let row = harness.get_by_role_and_label(Role::Button, "Kunde 00001").rect();

    let room = if bar {
        egui::style::ScrollStyle::solid().allocated_width()
    } else {
        0.0
    };
    assert_eq!(list.width() - row.width(), room);
}

/// The filled triangles painted in the last frame, left to right: their rects and colours.
fn triangles<S>(harness: &Harness<'static, S>) -> Vec<(egui::Rect, egui::Color32)> {
    let mut found: Vec<_> = crate::test_support::shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Path(path) if path.closed && path.points.len() == 3 => {
                Some((egui::Rect::from_points(&path.points), path.fill))
            }
            _ => None,
        })
        .collect();
    found.sort_by(|(a, _), (b, _)| a.left().total_cmp(&b.left()));
    found
}

#[rstest::rstest]
#[case::at_rest(None)]
#[case::hovered(Some(false))]
#[case::open(Some(true))]
fn the_button_has_the_arrow_of_the_dropdowns(#[case] click: Option<bool>) {
    // A dropdown as wide and as tall, drawn and used alone in the same place.
    let dropdown = Harness::builder()
        .with_size(vec2(440.0, 700.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, (): &mut ()| {
                egui::ComboBox::from_id_salt("dropdown")
                    .width(ui.available_width())
                    .selected_text("Kein Kunde")
                    .show_ui(ui, |_| {})
                    .response
                    .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, "Dropdown"));
            },
            (),
        );
    let picker = Fixture::of(some()).harness("de");

    let arrow = |found: Vec<(egui::Rect, egui::Color32)>| {
        assert_eq!(found.len(), 1, "{found:?}");
        found[0]
    };
    assert_eq!(
        arrow(triangles(&used(picker, click))),
        arrow(triangles(&used(dropdown, click)))
    );
}

/// `harness` with the pointer over its first control and, if `click` says so, after a click on it.
fn used<S>(mut harness: Harness<'static, S>, click: Option<bool>) -> Harness<'static, S> {
    let place = egui::pos2(100.0, 30.0);
    if click.is_some() {
        harness.hover_at(place);
        harness.run();
    }
    if click == Some(true) {
        for pressed in [true, false] {
            crate::test_support::pointer_button(&mut harness, place, pressed);
        }
    }
    harness
}

#[test]
fn a_row_shows_the_email_before_the_phone_each_with_its_icon_and_says_their_names() {
    let harness = opened("de", Fixture::of(some()));

    harness.get_by_role_and_label(Role::Button, "Anna Weber, E-Mail anna@example.com, Telefon 0170 111");
    harness.get_by_role_and_label(Role::Button, "Berta Klein, E-Mail berta@example.com");
    harness.get_by_role_and_label(Role::Button, "Carla");
    painted(
        &harness,
        &format!("{ENVELOPE_SIMPLE} anna@example.com   {PHONE} 0170 111"),
    );
    painted(&harness, &format!("{ENVELOPE_SIMPLE} berta@example.com"));
}

#[test]
fn a_row_says_the_names_in_english_too() {
    let harness = opened("en", Fixture::of(some()));

    harness.get_by_role_and_label(Role::Button, "Anna Weber, Email anna@example.com, Phone 0170 111");
}
