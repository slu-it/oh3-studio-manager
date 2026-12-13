//! View tests of reordering studios by dragging a row's grip, on the whole app.

use super::tests::{content_text, content_texts, filled, heading, page_with, shapes, studio, theme};
use crate::app::{OH3App, content_button, sidebar_button};
use crate::store::{FakeWorker, StoreCommand, StoreEvent};
use crate::style::{HIGHLIGHT_INSET, MIN_TOUCH, SIDEBAR_WIDTH};
use egui::{Pos2, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use egui_phosphor::regular::DOTS_SIX_VERTICAL;
use oh3_core::StudioId;
use rstest::rstest;

/// The German page with studios A (1), B (2) and C (3) in that order.
fn three() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with("de", vec![studio(1, "A"), studio(2, "B"), studio(3, "C")])
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn every_row_ends_in_a_grip_drawn_like_the_pencil(#[case] which: egui::Theme) {
    let (mut harness, _worker) = three();
    theme(&mut harness, which);

    let icons = |icon: &str| {
        let texts = content_texts(&harness).into_iter();
        texts.filter(|t| t.text == icon).collect::<Vec<_>>()
    };
    let (grips, pencils) = (icons(DOTS_SIX_VERTICAL), icons(egui_phosphor::regular::PENCIL_SIMPLE));

    assert_eq!(grips.len(), 3, "one per studio, none in the add row: {grips:?}");
    for ((grip, pencil), name) in grips.iter().zip(&pencils).zip(["A", "B", "C"]) {
        let button = content_button(&harness, &format!("{name} verschieben")).rect();
        let row = content_button(&harness, name).rect();
        // The same font size gives the same line height.
        assert_eq!(
            (grip.color, grip.rect.height()),
            (pencil.color, pencil.rect.height()),
            "{name}: colour and size"
        );
        assert!(
            (grip.rect.center() - button.center()).length() < 1.0,
            "{name}: icon {:?} not centred in {button:?}",
            grip.rect
        );
        assert_eq!(
            (button.top(), button.bottom()),
            (row.top(), row.bottom()),
            "{name}: as tall as the row"
        );
    }
}

#[test]
fn the_grip_is_at_least_44_square_at_the_rows_right_end() {
    let (harness, _worker) = three();

    let grip = content_button(&harness, "A verschieben").rect();
    let add = content_button(&harness, "Studio hinzufügen").rect();

    assert!(grip.width() >= MIN_TOUCH && grip.height() >= MIN_TOUCH, "{grip:?}");
    assert_eq!(grip.right(), add.right(), "at the card's right edge");
}

// The grip senses drags without being focusable: there is no keyboard reorder, so Tab skips it.
#[test]
fn tab_skips_the_grip() {
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let (mut harness, _worker) = three();
    content_button(&harness, "A löschen").focus();
    harness.run();

    harness.key_press(egui::Key::Tab);
    harness.run();

    let focused = harness
        .query_all_by_role(egui::accesskit::Role::Button)
        .find(|node| node.accesskit_node().is_focused())
        .expect("a focused button");
    assert_eq!(focused.accesskit_node().label().as_deref(), Some("B"));
}

#[test]
fn the_grip_is_named_in_english() {
    let (harness, _worker) = page_with("en", vec![studio(1, "A")]);

    content_button(&harness, "Move A");
}

// Dragging. A grip senses only drags, so egui starts the drag on the press itself (measured with kittest: `dragged` is
// set in the press frame, `drag_stopped` in the release frame, also without any movement).

fn press(harness: &mut Harness<'static, OH3App>, pos: Pos2, pressed: bool) {
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
}

/// Moves the pointer to `pos` in a few steps, as a real pointer would.
fn move_to(harness: &mut Harness<'static, OH3App>, pos: Pos2) {
    let start = harness.ctx.input(|i| i.pointer.latest_pos()).unwrap_or(pos);
    for step in 1..=4u8 {
        harness.hover_at(start.lerp(pos, f32::from(step) / 4.0));
        harness.run();
    }
}

/// Presses the primary button at `from` and moves to `to` without releasing.
fn press_and_move(harness: &mut Harness<'static, OH3App>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.run();
    press(harness, from, true);
    move_to(harness, to);
}

/// Drags from `from` to `to` and releases there.
fn drag(harness: &mut Harness<'static, OH3App>, from: Pos2, to: Pos2) {
    press_and_move(harness, from, to);
    press(harness, to, false);
}

/// The centre of the content button labelled `label`.
fn centre(harness: &Harness<'static, OH3App>, label: &str) -> Pos2 {
    content_button(harness, label).rect().center()
}

/// The studio names in the order of their rows, in the content area and in the sidebar.
fn shown_orders(harness: &Harness<'static, OH3App>) -> (Vec<String>, Vec<String>) {
    let order = |buttons: Vec<(String, f32)>| {
        let mut buttons = buttons;
        buttons.sort_by(|a, b| a.1.total_cmp(&b.1));
        buttons.into_iter().map(|(name, _)| name).collect::<Vec<_>>()
    };
    let names = ["A", "B", "C"];
    let content = names.map(|name| (name.to_owned(), content_button(harness, name).rect().top()));
    let sidebar = names.map(|name| (name.to_owned(), sidebar_button(harness, name).rect().top()));
    (order(content.to_vec()), order(sidebar.to_vec()))
}

fn ids(ids: &[i64]) -> Vec<StudioId> {
    ids.iter().copied().map(StudioId).collect()
}

/// Where a case drops: a point given by the rows' rects.
#[derive(Debug, Clone, Copy)]
enum Target {
    /// The upper half of the row labelled so.
    UpperHalf(&'static str),
    /// The lower half of the row labelled so.
    LowerHalf(&'static str),
    /// Above the card, over the page title.
    AboveTheCard,
    /// Below the card, near the window's bottom.
    BelowTheCard,
}

impl Target {
    fn pos(self, harness: &Harness<'static, OH3App>, x: f32) -> Pos2 {
        let y = match self {
            Self::UpperHalf(label) => content_button(harness, label).rect().top() + 5.0,
            Self::LowerHalf(label) => content_button(harness, label).rect().bottom() - 5.0,
            Self::AboveTheCard => 30.0,
            Self::BelowTheCard => harness.ctx.content_rect().bottom() - 10.0,
        };
        egui::pos2(x, y)
    }
}

#[rstest]
#[case::up(Target::UpperHalf("A"), "C", &[3, 1, 2], ["C", "A", "B"])]
#[case::above_the_card_is_the_first_place(Target::AboveTheCard, "C", &[3, 1, 2], ["C", "A", "B"])]
#[case::down(Target::LowerHalf("C"), "A", &[2, 3, 1], ["B", "C", "A"])]
#[case::one_down(Target::LowerHalf("B"), "A", &[2, 1, 3], ["B", "A", "C"])]
#[case::over_the_add_row_is_the_last_place(Target::UpperHalf("Studio hinzufügen"), "A", &[2, 3, 1], ["B", "C", "A"])]
#[case::below_the_card_is_the_last_place(Target::BelowTheCard, "A", &[2, 3, 1], ["B", "C", "A"])]
fn dropping_a_grip_sends_the_new_order_once_and_shows_it_at_once(
    #[case] target: Target,
    #[case] dragged: &str,
    #[case] order: &[i64],
    #[case] shown: [&str; 3],
) {
    let (mut harness, worker) = three();
    let grip = centre(&harness, &format!("{dragged} verschieben"));

    let to = target.pos(&harness, grip.x);
    drag(&mut harness, grip, to);

    assert_eq!(worker.commands(), [StoreCommand::Reorder(ids(order))]);
    let shown = shown.map(str::to_owned).to_vec();
    assert_eq!(shown_orders(&harness), (shown.clone(), shown), "content, sidebar");
}

/// The names in their shown order, the same in the content area and the sidebar.
fn unchanged() -> (Vec<String>, Vec<String>) {
    let abc = ["A", "B", "C"].map(str::to_owned).to_vec();
    (abc.clone(), abc)
}

// egui itself ends the drag on Escape and reports `drag_stopped` in that frame, without a release.
#[test]
fn escape_during_a_drag_cancels_it() {
    let (mut harness, worker) = three();
    let grip = centre(&harness, "C verschieben");
    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);

    assert_eq!(insertion_lines(&harness).len(), 1, "while dragging");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(insertion_lines(&harness), [], "after Escape");
    press(&mut harness, to, false);

    assert_eq!(worker.commands(), []);
    assert_eq!(shown_orders(&harness), unchanged());
}

#[rstest]
#[case::lower_half_of_the_row_above(Target::LowerHalf("A"))]
#[case::own_upper_half(Target::UpperHalf("B"))]
#[case::own_lower_half(Target::LowerHalf("B"))]
#[case::upper_half_of_the_row_below(Target::UpperHalf("C"))]
fn dropping_a_grip_on_its_own_place_sends_nothing(#[case] target: Target) {
    let (mut harness, worker) = three();
    let grip = centre(&harness, "B verschieben");
    let to = target.pos(&harness, grip.x);

    drag(&mut harness, grip, to);

    assert_eq!(worker.commands(), []);
    assert_eq!(shown_orders(&harness), unchanged());
}

#[test]
fn pressing_and_releasing_a_grip_without_moving_does_nothing() {
    let (mut harness, worker) = three();
    let grip = centre(&harness, "B verschieben");

    harness.hover_at(grip);
    press(&mut harness, grip, true);
    press(&mut harness, grip, false);

    assert_eq!(worker.commands(), []);
    assert_eq!(shown_orders(&harness), unchanged());
    assert_eq!(heading(&harness), "Studios");
}

/// The studio ids in the app's order.
fn app_order(harness: &Harness<'static, OH3App>) -> Vec<StudioId> {
    harness.state().studios().iter().map(|studio| studio.id).collect()
}

// A release can get lost: egui keeps a drag when the window loses focus mid-drag (Alt/Cmd-Tab), or when the button is
// released outside the window after the pointer left it. Only the release of the press that started the drag drops.
#[rstest]
#[case::after_a_focus_loss(true)]
#[case::after_the_pointer_left(false)]
fn a_drag_whose_release_was_lost_never_drops_on_a_later_click(#[case] focus_lost: bool) {
    let (mut harness, worker) = three();
    let grip = centre(&harness, "C verschieben");
    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);
    if focus_lost {
        harness.event(egui::Event::WindowFocused(false));
    }
    harness.event(egui::Event::PointerGone);
    harness.run();

    let b = centre(&harness, "B");
    harness.hover_at(b);
    harness.run();
    press(&mut harness, b, true);
    assert_eq!(insertion_lines(&harness), [], "line after the new press");
    assert!(!is_dimmed(&harness, "C"), "dimmed after the new press");
    press(&mut harness, b, false);

    assert_eq!(worker.commands(), []);
    assert_eq!(app_order(&harness), ids(&[1, 2, 3]));
}

#[test]
fn losing_the_window_focus_cancels_the_drag() {
    let (mut harness, worker) = three();
    let grip = centre(&harness, "C verschieben");
    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);
    assert!(is_dimmed(&harness, "C"), "while dragging");

    harness.event(egui::Event::WindowFocused(false));
    harness.run();
    assert_eq!(insertion_lines(&harness), [], "line after the focus loss");
    assert!(!is_dimmed(&harness, "C"), "dimmed after the focus loss");
    press(&mut harness, to, false);

    assert_eq!(worker.commands(), []);
    assert_eq!(shown_orders(&harness), unchanged());
}

// Only the grip senses drags: a press that moves from the name area or the pencil to another row is no reorder, and no
// click either (egui's click rules, below).
#[rstest]
#[case::name("C")]
#[case::pencil("C bearbeiten")]
fn pressing_and_moving_elsewhere_in_the_row_neither_reorders_nor_clicks(#[case] label: &str) {
    let (mut harness, worker) = three();
    let from = centre(&harness, label);
    let to = Target::UpperHalf("A").pos(&harness, from.x);

    drag(&mut harness, from, to);

    assert_eq!(worker.commands(), []);
    assert_eq!(shown_orders(&harness), unchanged());
    assert_eq!(heading(&harness), "Studios");
    assert!(
        harness.query_by_label("Studio bearbeiten").is_none(),
        "the edit sheet opened"
    );
}

// egui's click rules (measured with kittest): a press released within 0.8 s that moved at most 6 points is a click.
// Each queued event is one kittest step of 0.25 s, so press, move and release take 0.5 s.
#[rstest]
#[case::a_little(5.0, "C")]
#[case::too_far(7.0, "Studios")]
fn a_tap_on_the_name_opens_the_studio_unless_it_moved_too_far(#[case] distance: f32, #[case] shown: &str) {
    let (mut harness, worker) = three();
    let from = centre(&harness, "C");
    let to = from + egui::vec2(0.0, distance);

    harness.hover_at(from);
    harness.run();
    for (pos, pressed) in [(from, true), (to, false)] {
        harness.hover_at(pos);
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();

    assert_eq!(worker.commands(), []);
    assert_eq!(heading(&harness), shown);
}

// The confirmation: the worker answers every command with its list (ADR 0008), which replaces the optimistic order.

/// Drags C above A, so the page shows C, A, B before the worker answered.
fn c_dropped_above_a() -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = three();
    let grip = centre(&harness, "C verschieben");
    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    drag(&mut harness, grip, to);
    assert_eq!(worker.commands(), [StoreCommand::Reorder(ids(&[3, 1, 2]))]);
    (harness, worker)
}

#[test]
fn after_a_failed_reorder_the_old_order_comes_back_with_the_banner() {
    let (mut harness, worker) = c_dropped_above_a();

    worker.emit(StoreEvent::Failed("ids differ".to_owned()));
    worker.emit(StoreEvent::Studios(vec![
        studio(1, "A"),
        studio(2, "B"),
        studio(3, "C"),
    ]));
    harness.run();

    assert_eq!(shown_orders(&harness), unchanged());
    harness.get_by_label("Die Änderung konnte nicht gespeichert werden.");
}

#[test]
fn the_confirmed_new_order_stays() {
    let (mut harness, worker) = c_dropped_above_a();

    worker.emit(StoreEvent::Studios(vec![
        studio(3, "C"),
        studio(1, "A"),
        studio(2, "B"),
    ]));
    harness.run();

    let cab = ["C", "A", "B"].map(str::to_owned).to_vec();
    assert_eq!(shown_orders(&harness), (cab.clone(), cab));
    assert!(
        harness
            .query_by_label("Die Änderung konnte nicht gespeichert werden.")
            .is_none()
    );
}

// The insertion line.

/// Every horizontal line painted in `colour` in the content area: its y, left and right end and width.
fn lines_in(harness: &Harness<'static, OH3App>, colour: egui::Color32) -> Vec<(f32, f32, f32, f32)> {
    let lines = shapes(harness).into_iter().filter_map(|shape| match shape {
        egui::Shape::LineSegment { points, stroke }
            if stroke.color == colour && (points[0].y - points[1].y).abs() < 0.01 =>
        {
            let (left, right) = (points[0].x.min(points[1].x), points[0].x.max(points[1].x));
            Some((points[0].y, left, right, stroke.width))
        }
        _ => None,
    });
    lines.filter(|line| line.1 >= SIDEBAR_WIDTH).collect()
}

/// The insertion lines: horizontal, in the accent colour.
fn insertion_lines(harness: &Harness<'static, OH3App>) -> Vec<(f32, f32, f32, f32)> {
    lines_in(harness, harness.ctx.global_style().visuals.hyperlink_color)
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn while_dragging_a_2_point_accent_line_across_the_card_shows_the_drop_place(#[case] which: egui::Theme) {
    let (mut harness, _worker) = three();
    theme(&mut harness, which);
    let grip = centre(&harness, "C verschieben");
    let (a, b) = (
        content_button(&harness, "A").rect(),
        content_button(&harness, "B").rect(),
    );
    let (left, right) = (a.left(), content_button(&harness, "Studio hinzufügen").rect().right());
    assert_eq!(insertion_lines(&harness), [], "before the drag");

    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);
    assert_eq!(insertion_lines(&harness), [(a.top(), left, right, 2.0)], "above A");

    let to = Target::LowerHalf("A").pos(&harness, grip.x);
    move_to(&mut harness, to);
    assert_eq!(
        insertion_lines(&harness),
        [(b.top(), left, right, 2.0)],
        "between A and B"
    );
}

#[rstest]
#[case::own_upper_half(Target::UpperHalf("B"))]
#[case::own_lower_half(Target::LowerHalf("B"))]
fn there_is_no_line_over_the_dragged_rows_own_place(#[case] target: Target) {
    let (mut harness, _worker) = three();
    let grip = centre(&harness, "B verschieben");
    let to = target.pos(&harness, grip.x);

    press_and_move(&mut harness, grip, to);

    assert_eq!(insertion_lines(&harness), []);
}

#[rstest]
#[case::over_the_add_rows_lower_half(Target::LowerHalf("Studio hinzufügen"))]
#[case::below_the_card(Target::BelowTheCard)]
fn below_the_last_studio_the_line_is_at_the_add_rows_top(#[case] target: Target) {
    let (mut harness, _worker) = three();
    let grip = centre(&harness, "A verschieben");
    let left = content_button(&harness, "A").rect().left();
    let add = content_button(&harness, "Studio hinzufügen").rect();
    let to = target.pos(&harness, grip.x);

    press_and_move(&mut harness, grip, to);

    assert_eq!(insertion_lines(&harness), [(add.top(), left, add.right(), 2.0)]);
}

#[test]
fn the_line_is_gone_from_the_drop_frame_on() {
    let (mut harness, _worker) = three();
    let grip = centre(&harness, "C verschieben");
    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);

    harness.event(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step(); // only the frame with the release

    assert_eq!(insertion_lines(&harness), []);
}

// The lifted look: the dragged row stays in place, dimmed.

/// Whether the row of the studio `name` is filled as the dragged row: with the hover highlight's colour, inset.
fn is_dimmed(harness: &Harness<'static, OH3App>, name: &str) -> bool {
    let fill = harness.ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
    let grip = content_button(harness, &format!("{name} verschieben")).rect();
    let name = content_button(harness, name).rect();
    let row = Rect::from_min_max(name.min, grip.max).shrink2(HIGHLIGHT_INSET);
    filled(harness, fill).iter().any(|(rect, _)| *rect == row)
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn the_dragged_row_is_filled_and_its_name_dimmed(#[case] which: egui::Theme) {
    let (mut harness, _worker) = three();
    let visuals = theme(&mut harness, which);
    let fill = visuals.widgets.hovered.weak_bg_fill;
    let grip = content_button(&harness, "C verschieben").rect();
    let name = content_button(&harness, "C").rect();
    let row = Rect::from_min_max(name.min, grip.max).shrink2(HIGHLIGHT_INSET);
    let to = Target::UpperHalf("A").pos(&harness, grip.center().x);
    let normal = content_text(&harness, "C").color;
    assert_ne!(normal, visuals.weak_text_color());

    press_and_move(&mut harness, grip.center(), to);

    let filled: Vec<_> = filled(&harness, fill).into_iter().map(|(rect, _)| rect).collect();
    assert_eq!(filled, [row]);
    assert_eq!(content_text(&harness, "C").color, visuals.weak_text_color());
    assert_eq!(content_text(&harness, "A").color, normal, "another row");
    press(&mut harness, to, false);
    assert_eq!(content_text(&harness, "C").color, normal, "after the drop");
}

fn cursor(harness: &Harness<'static, OH3App>) -> egui::CursorIcon {
    harness.output().platform_output.cursor_icon
}

#[test]
fn the_cursor_is_an_open_hand_over_the_grip_and_a_closed_one_while_dragging() {
    let (mut harness, _worker) = three();
    let grip = centre(&harness, "C verschieben");
    harness.hover_at(centre(&harness, "C"));
    harness.run();
    assert_eq!(cursor(&harness), egui::CursorIcon::Default, "over the name");

    harness.hover_at(grip);
    harness.run();
    assert_eq!(cursor(&harness), egui::CursorIcon::Grab, "over the grip");

    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);
    assert_eq!(cursor(&harness), egui::CursorIcon::Grabbing, "while dragging");

    press(&mut harness, to, false);
    assert_eq!(
        cursor(&harness),
        egui::CursorIcon::Grab,
        "after the drop, over the first row's grip, now C's"
    );
}

// Scrolling: with many studios the page scrolls.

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
