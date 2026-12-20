//! The collapse and expand button and the strip with its total and its turned headline.

use super::*;

const COLLAPSE: &str = "Zu erledigen zuklappen";
const EXPAND: &str = "Zu erledigen aufklappen";

/// The expand button's name while three bookings are unpaid.
const EXPAND_THREE: &str = "Zu erledigen aufklappen, 3 offen";

/// Whether `x` lies in the strip: the right `TODO_STRIP_WIDTH` points of the window, kittest's margin included.
fn in_strip(x: f32) -> bool {
    x > SIZE.x - TODO_STRIP_WIDTH - 8.0
}

/// The texts painted in the strip but the expand button's caret and the turned headline.
fn strip_texts(harness: &Harness<'static, OH3App>) -> Vec<String> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text)
                if in_strip(text.pos.x) && text.galley.text() != CARET_LEFT && text.angle == 0.0 =>
            {
                Some(text.galley.text().to_owned())
            }
            _ => None,
        })
        .collect()
}

/// The turned texts painted in the strip: their text, angle and the rect they cover turned.
fn turned_texts(harness: &Harness<'static, OH3App>) -> Vec<(String, f32, Rect)> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if in_strip(text.pos.x) && text.angle != 0.0 => {
                Some((text.galley.text().to_owned(), text.angle, text.visual_bounding_rect()))
            }
            _ => None,
        })
        .collect()
}

/// The labels a screen reader finds in the strip, by their values.
fn strip_labels(harness: &Harness<'static, OH3App>) -> Vec<String> {
    harness
        .query_all_by_role(Role::Label)
        .filter(|node| in_strip(node.rect().left()))
        .filter_map(|node| node.value())
        .collect()
}

#[test]
fn a_click_collapses_the_panel_to_its_strip_with_the_count_in_the_expand_buttons_name_and_the_settings_keep_it() {
    let (mut harness, _worker) = app(three_unpaid());

    harness.get_by_role_and_label(Role::Button, COLLAPSE).click();
    harness.run();

    assert!(!harness.state().settings().todo_open, "the settings say open");
    assert!(!has(&harness, "Zu erledigen"), "the title is still there");
    assert!(!has(&harness, OVERDUE), "a card is still there");
    assert!(has(&harness, EXPAND_THREE), "no expand button named with the count");
    assert_eq!(strip_texts(&harness), ["3"]);
    assert_eq!(strip_labels(&harness), Vec::<String>::new(), "a bare count is heard");
    let button = harness.get_by_role_and_label(Role::Button, EXPAND_THREE).rect();
    let (count, colour) = painted_in_panel(&harness, "3")[0];
    assert_eq!(count.center().x, button.center().x, "{count:?} under {button:?}");
    assert!(count.top() >= button.bottom(), "{count:?} under {button:?}");
    assert_eq!(colour, harness.ctx.global_style().visuals.text_color());
    let mut storage = MemoryStorage::default();
    harness.state_mut().save(&mut storage);
    assert_eq!(storage.get_string("overview_unpaid_open").as_deref(), Some("false"));
}

#[test]
fn the_strip_shows_no_total_while_nothing_is_to_do() {
    let settings = Settings {
        todo_open: false,
        ..Settings::default()
    };
    let (harness, _worker) = app_with(settings, vec![paid()]);

    assert!(has(&harness, EXPAND), "no expand button named without a count");
    assert_eq!(strip_texts(&harness), Vec::<String>::new());
}

/// Two unpaid bookings, one of them in editing, and a paid one in editing: three bookings in either list, one in both.
fn two_unpaid_and_two_editing() -> Vec<BookingSummary> {
    let mut paid_editing = booked(7, 1, TODAY, Editing, "Fertig", "");
    paid_editing.booking.paid = true;
    vec![
        booked(5, 1, TODAY, Editing, "Beides", ""),
        booked(6, 2, TODAY, Confirmed, "Offen", ""),
        paid_editing,
    ]
}

#[test]
fn the_strips_total_counts_a_booking_of_both_lists_once_in_the_text_and_in_the_buttons_name() {
    let settings = Settings {
        todo_open: false,
        ..Settings::default()
    };
    let (harness, _worker) = app_with(settings, two_unpaid_and_two_editing());

    assert!(has(&harness, EXPAND_THREE), "no expand button named with the total");
    assert_eq!(strip_texts(&harness), ["3"]);
}

#[rstest]
#[case::nothing(vec![paid()], None)]
#[case::the_total(three_unpaid(), Some("3"))]
fn the_turned_headline_is_one_text_turned_to_read_upwards_centred_and_below_the_total_or_the_button(
    #[case] bookings: Vec<BookingSummary>,
    #[case] total: Option<&str>,
) {
    let settings = Settings {
        todo_open: false,
        ..Settings::default()
    };
    let (harness, _worker) = app_with(settings, bookings);

    let turned = turned_texts(&harness);
    assert_eq!(turned.len(), 1, "{turned:?}");
    let (text, angle, rect) = &turned[0];
    assert_eq!(text, "Zu erledigen");
    assert_eq!(*angle, -std::f32::consts::FRAC_PI_2);
    let button = harness.get_by_role_and_label(Role::Button, if total.is_some() { EXPAND_THREE } else { EXPAND });
    let button = button.rect();
    assert!(
        (rect.center().x - button.center().x).abs() <= 1.0,
        "{rect:?} under {button:?}"
    );
    let above = match total {
        Some(total) => painted_in_panel(&harness, total)[0].0.bottom(),
        None => button.bottom(),
    };
    assert!((rect.top() - above - TITLE_GAP).abs() <= 1.0, "{rect:?} below {above}");
    assert!(rect.height() > rect.width(), "{rect:?} is not upright");
    assert_eq!(
        strip_labels(&harness),
        Vec::<String>::new(),
        "the headline is heard as a label"
    );
}

#[test]
fn the_turned_headline_is_in_body_text_in_the_text_colour() {
    let settings = Settings {
        todo_open: false,
        ..Settings::default()
    };
    let (harness, _worker) = app_with(settings, three_unpaid());

    let found: Vec<_> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.angle != 0.0 => {
                Some((text.galley.job.sections[0].format.font_id.size, text.fallback_color))
            }
            _ => None,
        })
        .collect();
    let visuals = &harness.ctx.global_style().visuals;
    let body = egui::TextStyle::Body.resolve(&harness.ctx.global_style()).size;
    assert_eq!(found, [(body, visuals.text_color())]);
}

#[rstest]
#[case::space(Key::Space)]
#[case::enter(Key::Enter)]
fn a_key_on_the_focused_expand_button_opens_the_panel_once_and_the_focus_stays_on_the_highlighted_toggle(
    #[case] key: Key,
) {
    let settings = Settings {
        todo_open: false,
        ..Settings::default()
    };
    let (mut harness, _worker) = app_with(settings, three_unpaid());
    harness.get_by_role_and_label(Role::Button, EXPAND_THREE).focus();
    harness.run();

    key_down(&mut harness, key, false);
    assert!(harness.state().settings().todo_open, "the key did not open it");
    key_down(&mut harness, key, true);

    assert!(harness.state().settings().todo_open, "the held key collapsed it again");
    assert!(has(&harness, "Zu erledigen"), "no title");
    assert_eq!(focused_name(&harness).as_deref(), Some(COLLAPSE));
    let toggle = harness.get_by_role_and_label(Role::Button, COLLAPSE).rect();
    let fill = harness.ctx.global_style().visuals.widgets.active.weak_bg_fill;
    let highlight = (
        toggle.shrink(ICON_HIGHLIGHT_GAP),
        egui::CornerRadius::from(HIGHLIGHT_CORNER),
    );
    assert_eq!(filled_in_panel(&harness, fill), [highlight]);
}
