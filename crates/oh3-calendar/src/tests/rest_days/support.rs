//! What the rest day tests read from the calendar: headers, cells, the shade and the labels.

use super::super::*;
use crate::style::off_hours_fill;
use jiff::civil::Weekday;
use oh3_core::{Planning, RestDays};
use oh3_ui::style::DAY_EDGE;
use oh3_ui::test_support::filled_rects;

/// `fixture` with a studio that is closed on `days`.
pub(super) fn resting(fixture: Fixture, days: &[Weekday]) -> Fixture {
    let rest_days = days.iter().fold(RestDays::NONE, |set, &day| set.with(day, true));
    Fixture {
        planning: Some(Planning {
            rest_days,
            ..Planning::default()
        }),
        ..fixture
    }
}

/// The rect of the header cell of the day or studio named `name`, whatever else its name says.
pub(super) fn header(harness: &Harness<'static, Fixture>, name: &str) -> Rect {
    let named = harness.query_all_by_role(Role::Label).find(|node| {
        let label = node.accesskit_node().label().or_else(|| node.value());
        label.is_some_and(|label| label == name || label.starts_with(&format!("{name},")))
    });
    named.unwrap_or_else(|| panic!("no header {name}")).rect()
}

/// The shade painted, left to right and top to bottom.
pub(super) fn shade(harness: &Harness<'static, Fixture>) -> Vec<Rect> {
    let fill = off_hours_fill(&harness.ctx.global_style().visuals);
    let mut rects = filled_rects(harness, fill);
    rects.sort_by(|a, b| a.left().total_cmp(&b.left()).then(a.top().total_cmp(&b.top())));
    rects
}

/// What should be shaded in the column headed `name`: all of it, or the hours outside the core hours.
pub(super) fn expected(harness: &Harness<'static, Fixture>, name: &str, rest: bool) -> Vec<Rect> {
    let header = header(harness, name);
    let y = |hour: f32| y_of(header, &harness.state().state, hour * 60.0);
    let band = |top: f32, bottom: f32| Rect::from_x_y_ranges(header.x_range(), top..=bottom);
    if rest {
        vec![band(y(0.0) - DAY_EDGE, y(24.0) + DAY_EDGE)]
    } else {
        vec![band(y(0.0) - DAY_EDGE, y(10.0)), band(y(22.0), y(24.0) + DAY_EDGE)]
    }
}

/// That exactly the columns `names` are shaded, those marked `true` over the whole day.
pub(super) fn assert_shade(harness: &Harness<'static, Fixture>, names: &[(&str, bool)]) {
    let wanted: Vec<Rect> = names
        .iter()
        .flat_map(|&(name, rest)| expected(harness, name, rest))
        .collect();
    let found = shade(harness);
    let near = |a: &Rect, b: &Rect| a.min.distance(b.min) < 0.5 && a.max.distance(b.max) < 0.5;
    assert!(
        found.len() == wanted.len() && found.iter().zip(&wanted).all(|(a, b)| near(a, b)),
        "{found:?}\nexpected {wanted:?}"
    );
}

/// The rect of the month cell of `day` (German), whatever else its name says.
pub(super) fn cell(harness: &Harness<'static, Fixture>, day: &str) -> Rect {
    let named = harness.query_all_by_role(Role::Button).find(|node| {
        let label = node.accesskit_node().label();
        label.is_some_and(|label| label.starts_with(&format!("{day},")))
    });
    named.unwrap_or_else(|| panic!("no cell {day}")).rect()
}

/// The name screen readers get for the header cell of the day `name`.
pub(super) fn header_name(harness: &Harness<'static, Fixture>, name: &str) -> String {
    let rect = header(harness, name);
    let found = harness.query_all_by_role(Role::Label).find(|node| node.rect() == rect);
    let node = found.unwrap_or_else(|| panic!("no header {name}"));
    node.accesskit_node()
        .label()
        .or_else(|| node.value())
        .unwrap_or_default()
}

/// The labels painted as `word`, top to bottom.
pub(super) fn labels(harness: &Harness<'static, Fixture>, word: &str) -> Vec<(Rect, Color32)> {
    let mut found: Vec<_> = painted(harness, word)
        .into_iter()
        .map(|(rect, color, _)| (rect, color))
        .collect();
    found.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
    found
}

/// Every button of the toolbar, in the given language.
pub(super) fn buttons(harness: &Harness<'static, Fixture>, locale: &str) -> Vec<Rect> {
    let names = if locale == "de" {
        TOOLBAR
    } else {
        [
            "Today",
            "Previous",
            "Next",
            "Day",
            "Week",
            "Month",
            "Zoom out",
            "Zoom in",
            "New entry",
        ]
    };
    names.map(|name| rect_of(harness, Role::Button, name)).into()
}
