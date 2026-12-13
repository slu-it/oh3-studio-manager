//! A studio's detail page.

use egui::accesskit::Role;
use egui::{Button, RichText, WidgetInfo};
use egui_phosphor::regular::{PENCIL_SIMPLE, TRASH};
use oh3_core::Studio;
use rust_i18n::t;

use crate::dialogs::Dialogs;
use crate::style::MIN_TOUCH;

pub(crate) fn show(ui: &mut egui::Ui, studio: &Studio, dialogs: &mut Dialogs) {
    let dot = crate::studio_colors::fill(studio.color, ui.visuals().dark_mode);
    super::header(ui, studio.name.as_str(), Some(dot), |ui| {
        // Right to left: the first button added is the rightmost.
        let error = crate::style::destructive(ui.visuals());
        if action(ui, TRASH, &t!("action.delete"), Some(error)) {
            dialogs.ask_delete(studio);
        }
        if action(ui, PENCIL_SIMPLE, &t!("action.edit"), None) {
            dialogs.open_edit(studio);
        }
    });
}

/// A header button with an icon before its text (in `color` when given); returns whether it was clicked. The accessible
/// name is the text alone.
fn action(ui: &mut egui::Ui, icon: &str, text: &str, color: Option<egui::Color32>) -> bool {
    let mut label = RichText::new(format!("{icon} {text}"));
    if let Some(color) = color {
        label = label.color(color);
    }
    let response = ui.add(Button::new(label).min_size(egui::vec2(0.0, MIN_TOUCH)));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    response.clicked()
}

#[cfg(test)]
mod tests {
    use crate::style::SIDEBAR_WIDTH;
    use crate::test_support::{click_sidebar, coloured, filled_circles, harness_with};
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    use oh3_core::StudioColor;

    #[test]
    fn the_title_follows_a_20_point_dot_of_the_studios_colour() {
        let (mut harness, _worker) = harness_with("de", vec![coloured(1, "A", StudioColor::Orange)]);
        click_sidebar(&mut harness, "Studios");
        click_sidebar(&mut harness, "A");

        let heading = harness.get_by_role(Role::Heading).rect();
        let dark = harness.ctx.global_style().visuals.dark_mode;
        let dots: Vec<_> = filled_circles(&harness, crate::studio_colors::fill(StudioColor::Orange, dark))
            .into_iter()
            .filter(|(centre, _)| centre.x >= SIDEBAR_WIDTH)
            .collect();

        assert_eq!(dots.len(), 1, "{dots:?}");
        let (centre, diameter) = dots[0];
        assert_eq!(diameter, 20.0);
        assert!(centre.x < heading.left(), "{centre:?} not left of {heading:?}");
    }
}
