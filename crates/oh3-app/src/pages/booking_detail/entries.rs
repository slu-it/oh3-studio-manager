//! The booking's entries, a chip each, and what can be done with them: a new one, and the day in the Overview.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Galley, Id, Rect, Response, Sense, StrokeKind, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, pos2, vec2,
};
use egui_phosphor::regular::{CALENDAR_BLANK, PLUS};
use jiff::civil::Date;
use oh3_core::{BookingSummary, CalendarEntry, Studio, clip_to_day, local};
use rust_i18n::t;

use super::link;
use crate::app::booking_entries::entries_linked_to;
use crate::calendar::format;
use crate::names::studio_name;
use crate::pages::{BookingChange, PageContext, placed_action};
use crate::studio_colors;
use crate::style::{CALENDAR_DOT, FILTER_CHIP_GAP, FILTER_CHIP_PADDING, MIN_TOUCH, keep_focus_in_view};

/// What the user asked for that the page does.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Asked {
    /// The sheet of this entry of the booking.
    Entry(Box<CalendarEntry>),
    /// A new entry of the booking.
    NewEntry,
    /// The booking's day in the Overview.
    Calendar,
}

/// Draws the entries of the booking in `summary`, by start, in a row that wraps, or that there are none, and the buttons
/// after them. Returns what the user asked for, if anything.
pub(super) fn show(ui: &mut Ui, cx: &mut PageContext<'_>, summary: &BookingSummary) -> Option<Asked> {
    let day = summary.booking.day;
    let mut own = entries_linked_to(summary.booking.id, cx.entries, cx.booking_entries);
    // An entry is always on its booking's day: one on another is from a list read before the booking moved.
    own.retain(|entry| local(entry.time.start()).0 == day);
    let row = ui.available_width();
    let id = |name: &str| Id::unique(("booking page", summary.booking.id, name));
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        for entry in &own {
            if chip(ui, row, &Chip::new(entry, day, cx)).clicked() {
                asked = Some(Asked::Entry(Box::new((*entry).clone())));
            }
        }
        // The list of bookings may know of entries that are still to come.
        if own.is_empty() && summary.entries.is_empty() {
            ui.label(t!("booking.no_entries"));
        }
        let can_add = !cx.studios.is_empty();
        if placed_action(ui, id("new"), can_add, PLUS, &t!("calendar.new_entry")).clicked() {
            asked = Some(Asked::NewEntry);
        }
        if let Some(entry) = link::button(ui, id("link"), cx, &summary.booking) {
            cx.booking_change = Some(BookingChange::Link(entry, summary.booking.id));
        }
        if placed_action(ui, id("show"), true, CALENDAR_BLANK, &t!("booking.show_in_calendar")).clicked() {
            asked = Some(Asked::Calendar);
        }
    });
    asked
}

/// What the chip of an entry says.
struct Chip<'a> {
    entry: &'a CalendarEntry,
    /// `None`: the app does not know it.
    studio: Option<&'a Studio>,
    /// "10:00–12:00 Studio 1".
    text: String,
    /// The name of its type, if it has a known one.
    kind: Option<&'a str>,
}

impl<'a> Chip<'a> {
    fn new(entry: &'a CalendarEntry, day: Date, cx: &PageContext<'a>) -> Self {
        let studio = cx.studios.iter().find(|studio| studio.id == entry.studio);
        let name = studio_name(cx.studios, entry.studio);
        let (start, end) = clip_to_day(&entry.time, day).unwrap_or_default();
        let kind = cx.entry_types.iter().find(|kind| Some(kind.id) == entry.kind);
        Self {
            entry,
            studio,
            text: format!("{} {name}", format::time_span(start, end)),
            kind: kind.map(|kind| kind.name.as_str()),
        }
    }

    /// The text and, weak, the type, in one line at most `width` wide.
    fn galley(&self, ui: &Ui, width: f32) -> Arc<Galley> {
        let font = TextStyle::Body.resolve(ui.style());
        let visuals = ui.visuals();
        let mut job = LayoutJob::default();
        job.append(&self.text, 0.0, TextFormat::simple(font.clone(), visuals.text_color()));
        if let Some(kind) = self.kind {
            job.append(
                kind,
                FILTER_CHIP_GAP,
                TextFormat::simple(font, visuals.weak_text_color()),
            );
        }
        WidgetText::from(job).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Body)
    }
}

/// Draws `chip`, at most as wide as a `row`: an outline with the studio's dot and the text.
fn chip(ui: &mut Ui, row: f32, chip: &Chip<'_>) -> Response {
    let around = 2.0 * FILTER_CHIP_PADDING + CALENDAR_DOT + FILTER_CHIP_GAP;
    let galley = chip.galley(ui, row - around);
    let (_, rect) = ui.allocate_space(vec2(around + galley.size().x, MIN_TOUCH));
    // Its own id, not its place in the row: a press and the focus stay with the entry when others come or go.
    let response = ui.interact(
        rect,
        ui.scope_id().with(("booking entry", chip.entry.id)),
        Sense::click(),
    );
    response.widget_info(|| {
        let name = match chip.kind {
            Some(kind) => format!("{}, {kind}", chip.text),
            None => chip.text.clone(),
        };
        WidgetInfo::labeled(Role::Button, ui.is_enabled(), name)
    });
    keep_focus_in_view(&response);
    if ui.is_rect_visible(rect) {
        paint(ui, &response, rect, chip.studio, galley);
    }
    response
}

/// Paints a chip in `rect`.
fn paint(ui: &Ui, response: &Response, rect: Rect, studio: Option<&Studio>, galley: Arc<Galley>) {
    let visuals = ui.visuals();
    let painter = ui.painter();
    let corner = rect.height() / 2.0;
    if response.hovered() {
        painter.rect_filled(rect, corner, visuals.widgets.hovered.weak_bg_fill);
    }
    painter.rect_stroke(
        rect,
        corner,
        visuals.widgets.noninteractive.bg_stroke,
        StrokeKind::Inside,
    );
    if response.has_focus() {
        painter.rect_stroke(rect, corner, visuals.selection.stroke, StrokeKind::Outside);
    }
    let dot = pos2(rect.left() + FILTER_CHIP_PADDING + CALENDAR_DOT / 2.0, rect.center().y);
    if let Some(studio) = studio {
        let fill = studio_colors::fill(studio.color, visuals.dark_mode);
        studio_colors::dot(painter, dot, CALENDAR_DOT, fill);
    }
    let left = dot.x + CALENDAR_DOT / 2.0 + FILTER_CHIP_GAP;
    let at = pos2(left, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, visuals.text_color());
}
