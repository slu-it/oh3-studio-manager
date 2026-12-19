//! A studio's detail page.

use egui_phosphor::regular::{PENCIL_SIMPLE, TRASH};
use oh3_core::Studio;
use rust_i18n::t;

use crate::dialogs::Dialogs;

pub(crate) fn show(ui: &mut egui::Ui, studio: &Studio, dialogs: &mut Dialogs) {
    let dot = oh3_ui::studio_colors::fill(studio.color, ui.visuals().dark_mode);
    super::header(ui, studio.name.as_str(), Some(dot), |ui| {
        // Right to left: the first button added is the rightmost.
        let error = oh3_ui::style::destructive(ui.visuals());
        if super::action(ui, TRASH, &t!("action.delete"), Some(error)).clicked() {
            dialogs.ask_delete(studio);
        }
        if super::action(ui, PENCIL_SIMPLE, &t!("action.edit"), None).clicked() {
            dialogs.open_edit(studio);
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::test_support::{click_sidebar, harness_with};
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    use oh3_core::StudioColor;
    use oh3_ui::store::{Failure, FailureKind, StoreEvent};
    use oh3_ui::style::SIDEBAR_WIDTH;
    use oh3_ui::test_support::{coloured, filled_circles, focused_name};

    #[test]
    fn the_title_follows_a_20_point_dot_of_the_studios_colour() {
        let (mut harness, _worker) = harness_with("de", vec![coloured(1, "A", StudioColor::Orange)]);
        click_sidebar(&mut harness, "Studios");
        click_sidebar(&mut harness, "A");

        let heading = harness.get_by_role(Role::Heading).rect();
        let dark = harness.ctx.global_style().visuals.dark_mode;
        let dots: Vec<_> = filled_circles(&harness, oh3_ui::studio_colors::fill(StudioColor::Orange, dark))
            .into_iter()
            .filter(|(centre, _)| centre.x >= SIDEBAR_WIDTH)
            .collect();

        assert_eq!(dots.len(), 1, "{dots:?}");
        let (centre, diameter) = dots[0];
        assert_eq!(diameter, 20.0);
        assert!(centre.x < heading.left(), "{centre:?} not left of {heading:?}");
    }

    #[test]
    fn the_focus_stays_on_edit_when_the_banner_comes() {
        let (mut harness, worker) = harness_with("de", vec![coloured(1, "A", StudioColor::Orange)]);
        click_sidebar(&mut harness, "Studios");
        click_sidebar(&mut harness, "A");
        harness.get_by_role_and_label(Role::Button, "Bearbeiten").focus();
        harness.run();

        worker.emit(StoreEvent::Failed(Failure::new(FailureKind::Load, "disk I/O error")));
        harness.run();

        assert_eq!(focused_name(&harness).as_deref(), Some("Bearbeiten"));
    }
}
