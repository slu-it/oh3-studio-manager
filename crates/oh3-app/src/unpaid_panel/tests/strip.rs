//! The collapse and expand button and the strip with its count.

use super::*;

const COLLAPSE: &str = "Offene Zahlungen zuklappen";
const EXPAND: &str = "Offene Zahlungen aufklappen";

/// The expand button's name while three bookings are unpaid.
const EXPAND_THREE: &str = "Offene Zahlungen aufklappen, 3 offen";

/// Whether `x` lies in the strip: the right `UNPAID_STRIP_WIDTH` points of the window, kittest's margin included.
fn in_strip(x: f32) -> bool {
    x > SIZE.x - UNPAID_STRIP_WIDTH - 8.0
}

/// The texts painted in the strip but the expand button's caret.
fn strip_texts(harness: &Harness<'static, OH3App>) -> Vec<String> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if in_strip(text.pos.x) && text.galley.text() != CARET_LEFT => {
                Some(text.galley.text().to_owned())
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

    assert!(!harness.state().settings().unpaid_open, "the settings say open");
    assert!(!has(&harness, "Offene Zahlungen"), "the title is still there");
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
fn the_strip_shows_no_count_while_nothing_is_unpaid() {
    let settings = Settings {
        unpaid_open: false,
        ..Settings::default()
    };
    let (harness, _worker) = app_with(settings, vec![paid()]);

    assert!(has(&harness, EXPAND), "no expand button named without a count");
    assert_eq!(strip_texts(&harness), Vec::<String>::new());
}

#[rstest]
#[case::space(Key::Space)]
#[case::enter(Key::Enter)]
fn a_key_on_the_focused_expand_button_opens_the_panel_once_and_the_focus_stays_on_the_highlighted_toggle(
    #[case] key: Key,
) {
    let settings = Settings {
        unpaid_open: false,
        ..Settings::default()
    };
    let (mut harness, _worker) = app_with(settings, three_unpaid());
    harness.get_by_role_and_label(Role::Button, EXPAND_THREE).focus();
    harness.run();

    key_down(&mut harness, key, false);
    assert!(harness.state().settings().unpaid_open, "the key did not open it");
    key_down(&mut harness, key, true);

    assert!(
        harness.state().settings().unpaid_open,
        "the held key collapsed it again"
    );
    assert!(has(&harness, "Offene Zahlungen"), "no title");
    assert_eq!(focused_name(&harness).as_deref(), Some(COLLAPSE));
    let toggle = harness.get_by_role_and_label(Role::Button, COLLAPSE).rect();
    let fill = harness.ctx.global_style().visuals.widgets.active.weak_bg_fill;
    let highlight = (
        toggle.shrink(ICON_HIGHLIGHT_GAP),
        egui::CornerRadius::from(HIGHLIGHT_CORNER),
    );
    assert_eq!(filled_in_panel(&harness, fill), [highlight]);
}
