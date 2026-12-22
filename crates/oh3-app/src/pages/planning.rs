//! The Planning tab of the Configuration page: the number of people working and the break after each entry (ADR 0018),
//! each a label over a stepper, and an explanation under both; below, the rest days (ADR 0028). The page only reports the
//! value the user picked: the app shows it at once and sends it.

use egui::accesskit::Role;
use egui::{Button, Id, IntoAtoms as _, Label, Response, RichText, UiBuilder, WidgetInfo, vec2};
use egui_phosphor::regular::{MINUS, PLUS};
use jiff::civil::Weekday;
use oh3_core::{BreakLength, PeopleWorking, Planning, RestDays};
use rust_i18n::t;

use oh3_ui::format::{WEEKDAYS, weekday_long, weekday_short};
use oh3_ui::style::{MIN_TOUCH, button_width, keep_focus_in_view};
use oh3_ui::widgets::tick_list::{self, Item, Shown};

/// The tallest the list of the rest days gets: room for all seven rows, so it never scrolls.
const LIST_HEIGHT: f32 = 400.0;

/// What the user picked in one frame: one button or checkbox is clicked at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlanningStep {
    People(PeopleWorking),
    Break(BreakLength),
    RestDay { day: Weekday, rest: bool },
}

/// Draws the tab with the `known` planning (none until the worker has said): the people row, the break row and the
/// explanation under both, then the rest days and their explanation; returns what the user picked.
pub(crate) fn show(ui: &mut egui::Ui, known: Option<Planning>) -> Option<PlanningStep> {
    // In a small window the rows below the fold scroll into view; everything that takes the focus keeps it in view.
    egui::ScrollArea::vertical()
        .id_salt("planning-scroll")
        .auto_shrink(false)
        .show(ui, |ui| rows(ui, known))
        .inner
}

/// The rows of the tab.
fn rows(ui: &mut egui::Ui, known: Option<Planning>) -> Option<PlanningStep> {
    let people = known.map(|planning| planning.people);
    let people_text = people.map_or_else(|| "–".to_owned(), |people| people.get().to_string());
    let people_look = Look {
        ids: ["people-fewer", "people-more"],
        names: [t!("planning.fewer").into_owned(), t!("planning.more").into_owned()],
        shown: people_text.clone(),
        name: t!("planning.people_value", count = people_text.as_str()).into_owned(),
        widest: PeopleWorking::MAX.get().to_string(),
    };
    let stepped_people = super::configuration::row(ui, &t!("planning.people"), |ui| {
        stepper(ui, &people_look, people, PeopleWorking::fewer, PeopleWorking::more)
    });

    let length = known.map(|planning| planning.break_length);
    let break_look = Look {
        ids: ["break-shorter", "break-longer"],
        names: [t!("planning.shorter").into_owned(), t!("planning.longer").into_owned()],
        shown: length.map_or_else(|| "–".to_owned(), break_text),
        // Before the worker has said there are no minutes to name: the label and the dash.
        name: length.map_or_else(
            || format!("{}: –", t!("planning.break")),
            |length| t!("planning.break_value", minutes = length.minutes()).into_owned(),
        ),
        widest: break_text(BreakLength::MAX),
    };
    let stepped_break = super::configuration::row(ui, &t!("planning.break"), |ui| {
        stepper(ui, &break_look, length, BreakLength::shorter, BreakLength::longer)
    });

    ui.label(RichText::new(t!("planning.explanation")).weak());
    let ticked = super::configuration::row(ui, &t!("planning.rest_days"), |ui| {
        rest_days(ui, known.map(|planning| planning.rest_days))
    });
    ui.label(RichText::new(t!("planning.rest_explanation")).weak());
    stepped_people
        .map(PlanningStep::People)
        .or(stepped_break.map(PlanningStep::Break))
        .or(ticked.map(|(day, rest)| PlanningStep::RestDay { day, rest }))
}

/// The button of the rest days and its list with a checkbox per weekday, Monday first; returns the day ticked or
/// unticked. Disabled, with a dash, while the days are not `known`.
fn rest_days(ui: &mut egui::Ui, known: Option<RestDays>) -> Option<(Weekday, bool)> {
    // As wide as the widest text it can show, so it neither changes width nor cuts a text.
    let all = WEEKDAYS
        .into_iter()
        .fold(RestDays::NONE, |days, day| days.with(day, true));
    let width = button_width(ui, &short_names(all)) + ui.spacing().icon_width + ui.spacing().icon_spacing;
    let text = known.map_or_else(|| "–".to_owned(), short_names);
    let names = known.map_or_else(|| "–".to_owned(), long_names);
    let shown = Shown {
        content: text.clone().into_atoms(),
        name: t!("planning.rest_days_value", days = names).into_owned(),
        value: text,
    };
    let items = WEEKDAYS
        .map(|day| {
            let name = weekday_long(day);
            Item {
                key: day,
                content: name.clone().into_atoms(),
                name,
                ticked: known.is_some_and(|days| days.contains(day)),
            }
        })
        .into();
    // A scope always, so that the button's id is the same whether it is disabled or not.
    ui.scope(|ui| {
        if known.is_none() {
            ui.disable();
        }
        tick_list::show(ui, Id::unique("rest days"), (width, LIST_HEIGHT), shown, items).1
    })
    .inner
}

/// "Mo, So": the short names of `days` in week order; "Keine" for none.
fn short_names(days: RestDays) -> String {
    listed(days, weekday_short)
}

/// "Montag, Sonntag": the full names of `days` in week order; "Keine" for none.
fn long_names(days: RestDays) -> String {
    listed(days, weekday_long)
}

/// The names of `days` as `name` gives them, in week order and joined with commas; "Keine" for none.
fn listed(days: RestDays, name: fn(Weekday) -> String) -> String {
    if days == RestDays::NONE {
        return t!("planning.rest_none").into_owned();
    }
    days.iter().map(name).collect::<Vec<_>>().join(", ")
}

/// "30 Min.": the break as the stepper shows it.
fn break_text(length: BreakLength) -> String {
    t!("planning.break_minutes", minutes = length.minutes()).into_owned()
}

/// What a stepper shows: the ids of its two buttons (the focus stays on a button while the value changes, so they are
/// not counted), their names, the value as shown and as named, and the widest value it can show.
struct Look {
    ids: [&'static str; 2],
    names: [String; 2],
    shown: String,
    name: String,
    widest: String,
}

/// The `−` button, the value and the `+` button; returns the value the user stepped to. `down` and `up` give the
/// neighbours of a value, none at the limit.
fn stepper<T: Copy>(
    ui: &mut egui::Ui,
    look: &Look,
    known: Option<T>,
    down: fn(T) -> Option<T>,
    up: fn(T) -> Option<T>,
) -> Option<T> {
    ui.horizontal(|ui| {
        let (shorter, stepped_down) = step_button(ui, look.ids[0], MINUS, &look.names[0], known.and_then(down));
        // As wide as the widest value, and as a button at least, so the stepper does not change width while stepping.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let widest = ui
            .painter()
            .layout_no_wrap(look.widest.clone(), font, egui::Color32::PLACEHOLDER)
            .size()
            .x;
        let value = ui.add_sized(
            vec2(widest.max(MIN_TOUCH), MIN_TOUCH),
            Label::new(RichText::new(&look.shown)).selectable(false),
        );
        value.widget_info(|| WidgetInfo::labeled(Role::Label, true, look.name.as_str()));
        let (longer, stepped_up) = step_button(ui, look.ids[1], PLUS, &look.names[1], known.and_then(up));
        // A button that reaches its limit is disabled in the next frame and egui drops its focus: the other one takes it,
        // so that the next Tab does not jump to the sidebar.
        if let Some(value) = stepped_down
            && shorter.has_focus()
            && down(value).is_none()
        {
            longer.request_focus();
        }
        if let Some(value) = stepped_up
            && longer.has_focus()
            && up(value).is_none()
        {
            shorter.request_focus();
        }
        stepped_down.or(stepped_up)
    })
    .inner
}

/// An icon button named `name` that steps to `to`: disabled when there is none, else the step is `to` when clicked. Its id
/// comes from `id`, not from the count of widgets, so that the focus stays on it while the value changes.
fn step_button<T: Copy>(
    ui: &mut egui::Ui,
    id: &'static str,
    icon: &str,
    name: &str,
    to: Option<T>,
) -> (Response, Option<T>) {
    // The button is the first widget of the scope.
    let scope = UiBuilder::new().scope_id(Id::unique(id));
    let response = ui
        .scope_builder(scope, |ui| {
            ui.add_enabled(to.is_some(), Button::new(icon).min_size(vec2(MIN_TOUCH, MIN_TOUCH)))
        })
        .inner;
    response.widget_info(|| WidgetInfo::labeled(Role::Button, to.is_some(), name));
    keep_focus_in_view(&response);
    let stepped = to.filter(|_| response.clicked());
    (response, stepped)
}

#[cfg(test)]
mod break_tests;
#[cfg(test)]
mod rest_day_tests;
#[cfg(test)]
mod tests;
