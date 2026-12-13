//! The pages of the content area, one module each, and the header every page starts with.

pub(crate) mod configuration;
pub(crate) mod overview;
pub(crate) mod studio_detail;
pub(crate) mod studios;

use egui::accesskit::Role;
use oh3_core::{Page, Studio};

/// Draws `page`. A studio page whose studio is not in `studios` draws nothing; it cannot happen, because the app calls
/// [`oh3_core::Navigation::studios_changed`] with every new list.
pub(crate) fn show(ui: &mut egui::Ui, page: Page, studios: &[Studio]) {
    match page {
        Page::Overview => overview::show(ui),
        Page::Studios => self::studios::show(ui),
        Page::Studio(id) => {
            if let Some(studio) = studios.iter().find(|studio| studio.id == id) {
                studio_detail::show(ui, studio);
            }
        }
        Page::Configuration(tab) => configuration::show(ui, tab),
    }
}

/// A page's header: its title (large, wrapping) on the left and the page's `actions` (buttons) right-aligned.
pub(crate) fn header(ui: &mut egui::Ui, title: &str, actions: impl FnOnce(&mut egui::Ui)) {
    egui::Sides::new().shrink_left().wrap().show(
        ui,
        |ui| {
            let text = egui::RichText::new(title).text_style(egui::TextStyle::Heading).strong();
            let response = ui.add(egui::Label::new(text).wrap());
            // A screen reader lists headings; the label's own node would read as plain text.
            response.widget_info(|| egui::WidgetInfo::labeled(Role::Heading, ui.is_enabled(), title));
        },
        actions,
    );
    ui.add_space(ui.spacing().item_spacing.y);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn the_header_wraps_a_long_title_and_puts_the_actions_right() {
        let title = "Studio ".repeat(20);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(600.0, 400.0))
            .with_context_setup(crate::style::apply)
            .build_ui(|ui| header(ui, &title, |ui| drop(ui.button("Edit"))));
        harness.run();

        let heading = harness.get_by_role_and_label(Role::Heading, &title).rect();
        let action = harness.get_by_role_and_label(Role::Button, "Edit").rect();
        assert!(heading.height() > 2.0 * crate::style::TITLE, "one line: {heading:?}");
        assert!(heading.right() < action.left(), "{heading:?} overlaps {action:?}");
        assert!(
            (600.0 - action.right()) < 20.0,
            "action not at the right edge: {action:?}"
        );
    }
}
