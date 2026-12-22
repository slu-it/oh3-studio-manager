//! The calendar of the Overview (all studios) and of a studio's page: toolbar, the day, week and month views, entry
//! blocks. Reports what the user asked for (`CalendarAction`: New entry, a click on an empty slot, a block or a chip,
//! a range dragged, an entry moved or resized); the app opens the entry sheet, or stores the entry's new time
//! (ADR 0022).

pub mod block;
mod booking_day;
mod day_blocks;
mod drag;
mod filter;
mod grid;
mod keys;
mod month;
mod staffing_marks;
mod state;
mod style;
mod toolbar;
mod zoom;

rust_i18n::i18n!("../../locales", fallback = "de");

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use egui::{Galley, TextStyle, TextWrapMode, WidgetText};

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    BookingId, CalendarEntry, CalendarMode, EntryId, EntryLink, EntryType, Planning, Quarter, Studio, StudioId,
    TimeRange,
};

use grid::{Geometry, Grid};
use rust_i18n::t;
pub use staffing_marks::staffed_of;
pub use state::State;

use crate::style::{CALENDAR_HEADER_HEIGHT, MIN_STUDIO_COLUMN};
use oh3_ui::directory::Directory;

/// Whose entries the calendar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// All studios (the Overview): in the Day view one column per studio, in the Week view all in each day.
    Combined,
    /// One studio (its page).
    Studio(StudioId),
    /// All studios on the day of one booking (its page): a column per studio, the booking's entries in front of
    /// all others.
    Booking(BookingId),
}

impl Scope {
    /// The booking whose page the calendar is on.
    pub fn booking(self) -> Option<BookingId> {
        match self {
            Scope::Booking(id) => Some(id),
            Scope::Combined | Scope::Studio(_) => None,
        }
    }
}

/// What the calendar draws from: the app's lists, borrowed for the frame.
#[derive(Debug, Clone, Copy)]
pub struct CalendarData<'a> {
    /// All studios in the user's order.
    pub studios: &'a [Studio],
    /// All entry types.
    pub entry_types: &'a [EntryType],
    /// The entries of the current watch.
    pub entries: &'a [CalendarEntry],
    /// All customers and bookings, found by id: an entry names its own by id.
    pub directory: &'a Directory,
    /// The studios the Overview's filter hides: no column and no entry of theirs is drawn. `None`: none.
    pub hidden: Option<&'a HashSet<StudioId>>,
    /// The booking whose page shows this calendar, as [`Scope::Booking`] says too: its entries are drawn also while it is
    /// cancelled, and only they can be dragged. `None`: no such page.
    pub booking: Option<BookingId>,
    /// The studio's planning: people working and break for the staffing marks (ADR 0018), and the rest days (ADR 0028).
    /// `None` until the worker has said: no marks, no grey and no rest day label.
    pub planning: Option<Planning>,
}

impl CalendarData<'_> {
    /// Whether `date` is a rest day as of `today` ([`RestDays::applies()`](oh3_core::RestDays::applies), ADR 0028);
    /// never while the planning is unknown.
    pub(crate) fn is_rest_day(&self, date: Date, today: Date) -> bool {
        self.planning
            .is_some_and(|planning| planning.rest_days.applies(date, today))
    }

    /// Whether this calendar draws `entry`, as far as its booking decides ([`Directory::shows`]).
    pub(crate) fn shows(&self, entry: &CalendarEntry) -> bool {
        self.directory.shows(entry.link, self.booking)
    }

    /// Whether `entry` can be moved and resized here: on a booking's page only the booking's own, which the link says, can;
    /// the others are drawn behind them ([`block::Look::behind`]).
    pub(crate) fn is_own(&self, entry: &CalendarEntry) -> bool {
        self.booking
            .is_none_or(|booking| entry.link == EntryLink::Booking(booking))
    }

    /// Whether the filter hides `studio`.
    pub(crate) fn is_hidden(&self, studio: StudioId) -> bool {
        self.hidden.is_some_and(|hidden| hidden.contains(&studio))
    }
}

/// What the user asked the calendar for; the app handles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarAction {
    /// The toolbar's New entry.
    NewEntry,
    /// A click on an empty quarter hour of the Day or Week grid: `studio` is the column's (`None` in the combined
    /// Week).
    NewAt {
        studio: Option<StudioId>,
        date: Date,
        start: Quarter,
    },
    /// A range dragged on the empty space of a column of the Day or Week grid; `studio` as in `NewAt`.
    NewRange {
        studio: Option<StudioId>,
        date: Date,
        start: Quarter,
        end: Quarter,
    },
    /// An entry dropped at another time.
    Reschedule { id: EntryId, time: TimeRange },
    /// A click on an entry's block or chip.
    OpenEntry(EntryId),
}

/// What the calendar reports each frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarOutput {
    /// Whose entries it showed: which of the app's calendars was drawn.
    pub scope: Scope,
    /// The time the shown days cover: the app watches its entries.
    pub range: TimeRange,
    /// What the user asked for in this frame, if anything.
    pub action: Option<CalendarAction>,
}

/// The label "Ruhetag" as a header or a month cell draws it: small text on one line.
pub(crate) fn rest_day_label(ui: &egui::Ui) -> Arc<Galley> {
    WidgetText::from(t!("calendar.rest_day")).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Small,
    )
}

/// The name screen readers get for a day named `name`, which says when it is a rest day.
pub(crate) fn rest_day_name(name: &str, rest: bool) -> String {
    if rest {
        format!("{name}, {}", t!("calendar.rest_day"))
    } else {
        name.to_owned()
    }
}

/// Draws the toolbar and the grid of `scope` filling the rest of `ui`, as of `now`, and reports the shown range and
/// what the user asked for. The keyboard shortcuts act while `shortcuts` is set (no sheet or dialog is open) and no text
/// field has the focus.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut State,
    scope: Scope,
    data: &CalendarData<'_>,
    now: Timestamp,
    shortcuts: bool,
) -> CalendarOutput {
    let (today, now_minutes) = oh3_core::local(now);
    let can_add = !data.studios.is_empty();
    // A click outside the month picker closes it; it is no click on what lies under it. Read before the toolbar closes it.
    let picker_open = egui::Popup::is_any_open(ui.ctx());
    let covered = picker_open || !shortcuts;
    ui.input(|input| state.press.note(input, covered));
    let booking = scope.booking();
    let clicked = match booking {
        Some(id) => {
            let rest = data.is_rest_day(state.view.anchor, today);
            toolbar::show_zoom(ui, booking_day::note(id, data.directory, rest).as_deref())
        }
        None => {
            // The one view in which neither a header nor a cell names the day.
            let rest = scope == Scope::Combined
                && state.view.mode == CalendarMode::Day
                && data.is_rest_day(state.view.anchor, today);
            toolbar::show(ui, state.view, today, rest, can_add)
        }
    };
    let mut action = clicked.and_then(|clicked| state.apply(clicked, today));
    let dragging = state.press.drag().is_some();
    if !covered && !dragging && !ui.ctx().text_edit_focused() {
        let focused = ui.ctx().memory(|memory| memory.focused().is_some());
        let pressed = ui.input_mut(|input| keys::pressed(input, can_add, focused, booking.is_none()));
        action = action.or_else(|| pressed.and_then(|pressed| state.apply(pressed, today)));
    }
    let hidden = filtered_studios(ui, state, scope, data);
    let filtered = (!hidden.is_empty()).then(|| CalendarData {
        hidden: Some(&hidden),
        ..*data
    });
    let hint = if data.studios.is_empty() {
        Some(t!("calendar.no_studios"))
    } else if filtered.is_some_and(|filtered| data.studios.iter().all(|studio| filtered.is_hidden(studio.id))) {
        Some(t!("calendar.none_selected"))
    } else {
        None
    };
    let data = filtered.as_ref().unwrap_or(data);
    state.note_shown(scope, booking_day::top_hour(booking, data.directory));
    let screen = ui.available_rect_before_wrap();
    // `rect_contains_pointer`, not a position test: a sheet or dialog over the calendar takes the pointer.
    let pointer = (!dragging && ui.rect_contains_pointer(screen))
        .then(|| ui.input(|input| input.pointer.hover_pos()))
        .flatten();
    if let Some(pointer) = pointer {
        let delta = ui.input(egui::InputState::zoom_delta);
        if (delta - 1.0).abs() <= f32::EPSILON {
            state.month_zoom = 1.0;
        } else {
            state.pinch(delta, (pointer.y - screen.top() - CALENDAR_HEADER_HEIGHT).max(0.0));
        }
    } else {
        state.month_zoom = 1.0;
    }
    // In every mode: the now line moves, and at midnight "today" changes.
    ui.ctx().request_repaint_after(until_next_minute(now));
    // The Overview's grid, the studio pages' and the bookings' pages' keep their own scroll memory, as each has its own state: the scroll
    // area bounds an offset by the content it drew last, and this state's last heights are about its own page.
    let page = std::mem::discriminant(&scope);
    if state.view.mode == CalendarMode::Month {
        return show_month(ui, state, scope, data, (today, picker_open), hint.as_deref(), action);
    }
    let columns = grid::columns(scope, state.view, data);
    let studio_headers = !matches!(scope, Scope::Studio(_)) && state.view.mode == CalendarMode::Day;
    let min_column = if studio_headers { MIN_STUDIO_COLUMN } else { 0.0 };
    let viewport = screen.size();
    let geometry = Geometry::new(viewport, columns.len(), min_column, state.span);
    let body = grid::body_height(viewport.y);
    let scroll_to = state.scroll_offset(ui.ctx(), &geometry, body);
    let shown = ui
        .push_id(page, |ui| {
            grid::show(
                ui,
                &Grid {
                    geometry,
                    columns: &columns,
                    studio_headers,
                    data,
                    today,
                    now_minutes,
                    planning: data.planning,
                    screen,
                    hint: hint.as_deref(),
                },
                scroll_to,
                &mut state.press,
            )
        })
        .inner;
    if shown.focused {
        // The grid scrolls the block into its own view; a page that scrolls too shows the grid.
        ui.scroll_to_rect(screen, None);
    }
    state.last_offset = shown.offset;
    state.last_hour_height = geometry.hour_height;
    state.last_body_height = body;
    if !picker_open {
        action = shown.action.or(action);
    }
    CalendarOutput {
        scope,
        range: state.view.range(),
        action,
    }
}

/// On the Overview, the filter's row of chips under the toolbar, after dropping studios that are gone from what it
/// hides; returns what it hides now (shared with the state, so a frame copies nothing), empty on a studio's page.
fn filtered_studios(
    ui: &mut egui::Ui,
    state: &mut State,
    scope: Scope,
    data: &CalendarData<'_>,
) -> Rc<HashSet<StudioId>> {
    if scope != Scope::Combined || data.studios.is_empty() {
        return Rc::default();
    }
    let hidden = Rc::make_mut(&mut state.hidden);
    hidden.retain(|hidden| data.studios.iter().any(|studio| studio.id == *hidden));
    filter::show(ui, data.studios, hidden);
    Rc::clone(&state.hidden)
}

/// The month view below the toolbar: a click on a day opens it in the Day view, a click on a chip reports its entry.
fn show_month(
    ui: &mut egui::Ui,
    state: &mut State,
    scope: Scope,
    data: &CalendarData<'_>,
    (today, picker_open): (Date, bool),
    hint: Option<&str>,
    action: Option<CalendarAction>,
) -> CalendarOutput {
    // The month scrolls by itself; the day and week views' scroll target is of no use to it, but that one is set by a
    // change of the month, the mode or the scope, which show the month from its top.
    let to_top = state.scroll.take().is_some();
    // From every entry, whichever studio the filter hides: other studios and the entries behind count too (one team).
    let conflicts = data
        .planning
        .map(|planning| staffing_marks::conflicts(ui.ctx(), data, planning));
    let staffing = conflicts
        .as_deref()
        .map(|conflicts| staffing_marks::Staffing { conflicts, today });
    let studio = match scope {
        Scope::Combined | Scope::Booking(_) => None,
        Scope::Studio(id) => Some(id),
    };
    let shown = month::show(
        ui,
        &month::MonthGrid {
            view: state.view,
            weeks: state.weeks,
            data,
            studio,
            today,
            staffing,
            hint,
            to_top,
        },
    );
    let shown = if picker_open {
        month::MonthOutput::default()
    } else {
        shown
    };
    if let Some(day) = shown.day {
        state.show_day(day);
    }
    CalendarOutput {
        scope,
        range: state.view.range(),
        action: shown.clicked.map(CalendarAction::OpenEntry).or(action),
    }
}

/// How long from `now` until the next full minute, when the now line moves.
pub fn until_next_minute(now: Timestamp) -> Duration {
    const MINUTE: i128 = 60_000_000_000;
    let left = MINUTE - now.as_nanosecond().rem_euclid(MINUTE);
    Duration::from_nanos(u64::try_from(left).unwrap_or(0))
}

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
#[cfg(test)]
mod tests;
