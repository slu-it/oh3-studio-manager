//! View tests of how a drag looks: the insertion line, the dimmed dragged row and the cursor.

use super::drag_support::{Target, centre, insertion_lines, move_to, pointer_button, press_and_move, three};
use super::tests::{content_text, filled_in_content, theme};
use crate::app::OH3App;
use crate::studio_colors;
use crate::style::HIGHLIGHT_INSET;
use crate::style::SIDEBAR_WIDTH;
use crate::test_support::{content_button, filled_circles};
use egui::Rect;
use egui_kittest::Harness;
use oh3_core::StudioColor;
use rstest::rstest;

// The insertion line.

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

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn the_dragged_row_is_filled_and_its_name_and_dot_dimmed(#[case] which: egui::Theme) {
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

    let filled: Vec<_> = filled_in_content(&harness, fill)
        .into_iter()
        .map(|(rect, _)| rect)
        .collect();
    assert_eq!(filled, [row]);
    assert_eq!(content_text(&harness, "C").color, visuals.weak_text_color());
    assert_eq!(content_text(&harness, "A").color, normal, "another row");
    // The studios are blue: C's dot at half opacity, A's and B's as they are.
    let blue = studio_colors::fill(StudioColor::Blue, visuals.dark_mode);
    let dot_y = |circles: Vec<(egui::Pos2, f32)>| -> Vec<f32> {
        circles
            .into_iter()
            .filter(|(centre, _)| centre.x >= SIDEBAR_WIDTH)
            .map(|(centre, _)| centre.y)
            .collect()
    };
    assert_eq!(
        dot_y(filled_circles(&harness, blue.gamma_multiply(0.5))),
        [name.center().y]
    );
    assert_eq!(dot_y(filled_circles(&harness, blue)).len(), 2, "A's and B's dots");
    pointer_button(&mut harness, to, false);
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

    pointer_button(&mut harness, to, false);
    assert_eq!(
        cursor(&harness),
        egui::CursorIcon::Grab,
        "after the drop, over the first row's grip, now C's"
    );
}
