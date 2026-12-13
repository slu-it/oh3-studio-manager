//! The pages of the content area, one module each, and the header every page starts with.

pub(crate) mod configuration;
pub(crate) mod overview;
pub(crate) mod studio_detail;
pub(crate) mod studios;

use egui::accesskit::Role;
use oh3_core::{Navigation, Page, Studio, StudioId};

use crate::dialogs::Dialogs;
use crate::settings::Settings;

/// What the pages read and change; the app builds it every frame. Pages that need more get a field here.
#[derive(Debug)]
pub(crate) struct PageContext<'a> {
    /// All studios in the user's order.
    pub(crate) studios: &'a [Studio],
    /// Where the user is; a page changes it to open another.
    pub(crate) navigation: &'a mut Navigation,
    /// The display settings the Configuration page edits.
    pub(crate) settings: &'a mut Settings,
    /// The sheet and confirmation dialog a page opens.
    pub(crate) dialogs: &'a mut Dialogs,
    // Pages request side effects two ways: `&mut Dialogs` is handed over directly, but a reorder is an output field
    // here because `studios` is borrowed immutably by the page while it draws.
    /// Set by the Studios page when the user dropped a studio in a new place: the new order of all studio ids.
    pub(crate) reordered: Option<Vec<StudioId>>,
}

/// Draws the open page. A studio page whose studio is not in `studios` draws nothing; it cannot happen, because the
/// app calls [`oh3_core::Navigation::studios_changed`] with every new list.
pub(crate) fn show(ui: &mut egui::Ui, cx: &mut PageContext<'_>) {
    match cx.navigation.page() {
        Page::Overview => overview::show(ui),
        Page::Studios => cx.reordered = self::studios::show(ui, cx.studios, cx.navigation, cx.dialogs),
        Page::Studio(id) => {
            if let Some(studio) = cx.studios.iter().find(|studio| studio.id == id) {
                studio_detail::show(ui, studio, cx.dialogs);
            }
        }
        Page::Configuration(tab) => configuration::show(ui, tab, cx.navigation, cx.settings),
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
