//! The Planning tab of the Configuration page: the number of people working (ADR 0018), a label over a stepper and an
//! explanation under it. The page only reports the number the user stepped to: the app shows it at once and sends it.

use egui::accesskit::Role;
use egui::{Button, Id, Label, Response, RichText, UiBuilder, WidgetInfo, vec2};
use egui_phosphor::regular::{MINUS, PLUS};
use oh3_core::{PeopleWorking, Planning};
use rust_i18n::t;

use oh3_ui::style::MIN_TOUCH;

/// Draws the tab with the `known` planning (none until the worker has said); returns the number of people the user
/// stepped to.
pub(crate) fn show(ui: &mut egui::Ui, known: Option<Planning>) -> Option<PeopleWorking> {
    let people = known.map(|planning| planning.people);
    let stepped = super::configuration::row(ui, &t!("planning.people"), |ui| stepper(ui, people));
    ui.label(RichText::new(t!("planning.explanation")).weak());
    stepped
}

/// The `−` button, the number and the `+` button; returns the number the user stepped to.
fn stepper(ui: &mut egui::Ui, known: Option<PeopleWorking>) -> Option<PeopleWorking> {
    ui.horizontal(|ui| {
        let fewer_to = known.and_then(PeopleWorking::fewer);
        let more_to = known.and_then(PeopleWorking::more);
        let (fewer, down) = step_button(ui, "people-fewer", MINUS, &t!("planning.fewer"), fewer_to);
        let number = known.map_or_else(|| "–".to_owned(), |people| people.get().to_string());
        // As wide as a button, so the stepper does not change width with the number.
        let value = ui.add_sized(
            vec2(MIN_TOUCH, MIN_TOUCH),
            Label::new(RichText::new(&number)).selectable(false),
        );
        value.widget_info(|| {
            WidgetInfo::labeled(Role::Label, true, t!("planning.people_value", count = number.as_str()))
        });
        let (more, up) = step_button(ui, "people-more", PLUS, &t!("planning.more"), more_to);
        // A button that reaches its limit is disabled in the next frame and egui drops its focus: the other one takes it,
        // so that the next Tab does not jump to the sidebar.
        if let Some(people) = down
            && fewer.has_focus()
            && people.fewer().is_none()
        {
            more.request_focus();
        }
        if let Some(people) = up
            && more.has_focus()
            && people.more().is_none()
        {
            fewer.request_focus();
        }
        down.or(up)
    })
    .inner
}

/// An icon button named `name` that steps to `to`: disabled when there is none, else the step is `to` when clicked. Its id
/// comes from `id`, not from the count of widgets, so that the focus stays on it while the number changes.
fn step_button(
    ui: &mut egui::Ui,
    id: &str,
    icon: &str,
    name: &str,
    to: Option<PeopleWorking>,
) -> (Response, Option<PeopleWorking>) {
    // The button is the first widget of the scope.
    let scope = UiBuilder::new().scope_id(Id::unique(id));
    let response = ui
        .scope_builder(scope, |ui| {
            ui.add_enabled(to.is_some(), Button::new(icon).min_size(vec2(MIN_TOUCH, MIN_TOUCH)))
        })
        .inner;
    response.widget_info(|| WidgetInfo::labeled(Role::Button, to.is_some(), name));
    let stepped = to.filter(|_| response.clicked());
    (response, stepped)
}

#[cfg(test)]
mod tests;
