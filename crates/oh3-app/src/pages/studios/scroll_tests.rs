//! View tests of scrolling the Studios page, on the whole app.

use super::drag_support::{centre, drag};
use super::tests::page_with;
use crate::app::OH3App;
use crate::style::CONTENT_MARGIN;
use crate::test_support::{content_button, sidebar_button};
use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_phosphor::regular::DOTS_SIX_VERTICAL;
use oh3_ui::store::FakeWorker;
use oh3_ui::style::SIDEBAR_WIDTH;
use oh3_ui::test_support::{has, shapes, studio};
use rstest::rstest;

/// The German page with 40 studios, "Studio 1" to "Studio 40": taller than the 600-point window.
fn forty() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with("de", (1..=40).map(|i| studio(i, &format!("Studio {i}"))).collect())
}

/// The rects of the grips on screen.
fn visible_grips(harness: &Harness<'static, OH3App>) -> Vec<Rect> {
    let window = harness.ctx.content_rect();
    (1..=40)
        .map(|i| content_button(harness, &format!("Studio {i} verschieben")).rect())
        .filter(|grip| grip.intersects(window))
        .collect()
}

#[test]
fn the_scroll_bar_lies_beside_the_grips_not_over_them() {
    let (mut harness, _worker) = forty();
    let grips = visible_grips(&harness);
    assert!(grips.len() > 5, "{grips:?}");

    // The pointer over a grip, as when reaching for it: a floating bar shows then.
    harness.hover_at(grips[3].center());
    harness.run();

    // Shapes are in paint order: what comes after the last grip icon lies on top of the grips.
    let shapes = shapes(&harness);
    let is_grip = |shape: &egui::Shape| matches!(shape, egui::Shape::Text(t) if t.galley.text() == DOTS_SIX_VERTICAL);
    let last_grip = shapes.iter().rposition(is_grip).expect("grips painted");
    let over: Vec<_> = shapes[last_grip + 1..]
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(r) if grips.iter().any(|grip| grip.intersects(r.rect)) => Some(r.rect),
            _ => None,
        })
        .collect();
    assert_eq!(over, [], "painted over the grips {grips:?}");
}

/// Tells egui a touch screen is present, which turns on its drag-to-scroll (`DragScroll::OnTouch`; with a mouse a
/// drag never scrolls). winit reports a touch as pointer events too, so the drags below stay pointer events.
fn touch_screen(harness: &mut Harness<'static, OH3App>) {
    for phase in [egui::TouchPhase::Start, egui::TouchPhase::End] {
        harness.event(egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(1),
            phase,
            pos: egui::pos2(SIDEBAR_WIDTH + 100.0, 10.0),
            force: None,
        });
    }
    harness.run();
    assert!(harness.ctx.input(egui::InputState::has_touch_screen));
}

// Measured with kittest: egui gives a press to the topmost widget sensing drags, and the grip lies above the scroll
// area's background.
#[rstest]
#[case::name("Studio 5", true)]
#[case::grip("Studio 5 verschieben", false)]
fn on_a_touch_screen_a_drag_scrolls_the_page_unless_it_starts_on_a_grip(#[case] label: &str, #[case] scrolls: bool) {
    let (mut harness, _worker) = forty();
    touch_screen(&mut harness);
    let before = harness.get_by_role(egui::accesskit::Role::Heading).rect().top();
    let from = centre(&harness, label);

    drag(&mut harness, from, from - egui::vec2(0.0, 100.0));

    let after = harness.get_by_role(egui::accesskit::Role::Heading).rect().top();
    assert_eq!(after < before - 50.0, scrolls, "title from {before} to {after}");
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
