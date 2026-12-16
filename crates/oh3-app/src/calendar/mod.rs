//! The calendar of the Overview (all studios) and of a studio's page: toolbar, day and week grid, entry blocks.
//! Reports what the user asked for (`CalendarAction`: New entry, a click on an empty slot, a block or a chip, a range
//! dragged, an entry moved or resized); the app opens the entry sheet, or stores the entry's new time.

pub(crate) mod block;
mod day_blocks;
mod drag;
mod filter;
pub(crate) mod format;
pub(crate) mod grid;
mod keys;
pub(crate) mod month;
mod toolbar;
mod zoom;

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    BookingId, CalendarEntry, CalendarMode, CalendarView, DEFAULT_TOP_HOUR, EntryId, EntryType, HourSpan, MonthWeeks,
    Quarter, Studio, StudioId, TimeRange,
};

use drag::Press;
use grid::{Geometry, Grid};
use rust_i18n::t;
use toolbar::ToolbarAction;

use crate::app::directory::Directory;
use crate::settings::CalendarSettings;
use crate::style::{CALENDAR_HEADER_HEIGHT, DAY_EDGE, MIN_HOUR_HEIGHT, MIN_STUDIO_COLUMN};

/// Whose entries the calendar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// All studios (the Overview): in the Day view one column per studio, in the Week view all in each day.
    Combined,
    /// One studio (its page).
    Studio(StudioId),
}

/// What the calendar draws from: the app's lists, borrowed for the frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CalendarData<'a> {
    /// All studios in the user's order.
    pub(crate) studios: &'a [Studio],
    /// All entry types.
    pub(crate) entry_types: &'a [EntryType],
    /// The entries of the current watch.
    pub(crate) entries: &'a [CalendarEntry],
    /// All customers and bookings, found by id: an entry names its own by id.
    pub(crate) directory: &'a Directory,
    /// The studios the Overview's filter hides: no column and no entry of theirs is drawn. `None`: none.
    pub(crate) hidden: Option<&'a HashSet<StudioId>>,
    /// The booking whose page shows this calendar: its entries are drawn also while it is cancelled. `None`: no such page.
    pub(crate) booking: Option<BookingId>,
}

impl CalendarData<'_> {
    /// Whether this calendar draws `entry`, as far as its booking decides ([`Directory::shows`]).
    pub(crate) fn shows(&self, entry: &CalendarEntry) -> bool {
        self.directory.shows(entry.link, self.booking)
    }

    /// Whether the filter hides `studio`.
    pub(crate) fn is_hidden(&self, studio: StudioId) -> bool {
        self.hidden.is_some_and(|hidden| hidden.contains(&studio))
    }
}

/// What the user asked the calendar for; the app handles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CalendarAction {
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
pub(crate) struct CalendarOutput {
    /// The time the shown days cover: the app watches its entries.
    pub(crate) range: TimeRange,
    /// What the user asked for in this frame, if anything.
    pub(crate) action: Option<CalendarAction>,
}

/// Where the next frame scrolls the grid to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ScrollTo {
    /// This hour at the top of the body.
    Top(f32),
    /// This hour in the middle of the body.
    Centre(f32),
    /// A frame of a zoom around the pointer, or of a changing body height: this hour `from_top` points below the
    /// body's top at once, as far as the last frame's scroll range reaches, then `Anchor` in the next frame for what
    /// the range did not allow.
    Zoomed { hour: f32, from_top: f32 },
    /// This hour `from_top` points below the body's top.
    Anchor { hour: f32, from_top: f32 },
    /// This hour in the middle of the body, from the next frame on: the zoom changes the content's height, and the
    /// scroll area bounds an offset by the last frame's height (an offset past it would spring back).
    CentreAfterZoom(f32),
}

/// The calendar's state across frames. The Overview and the studio pages each have one (the app copies the date from
/// the one shown to the other, so switching pages keeps the day).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct State {
    /// The mode and the date shown.
    view: CalendarView,
    /// The zoom of the day and week views.
    span: HourSpan,
    /// The zoom of the month view.
    weeks: MonthWeeks,
    /// The studios the Overview's filter hides; not stored, so every studio shows at each start.
    hidden: Rc<HashSet<StudioId>>,
    /// The zoom factor of a pinch in the month view that has not yet made a step.
    month_zoom: f32,
    /// Set for one frame after a change of what is shown or of the zoom.
    scroll: Option<ScrollTo>,
    /// What was shown in the last frame; `None` after a frame without the calendar.
    last_shown: Option<(Scope, CalendarMode, Date)>,
    /// The grid's vertical scroll offset, hour height and body height in the last frame, to zoom around the middle.
    last_offset: f32,
    last_hour_height: f32,
    last_body_height: f32,
    /// The pointer's press on the day and week grid, and the drag or swipe it has become.
    press: Press,
}

impl State {
    /// `mode` around `today`, zoomed to `span` hours (Day and Week) or `weeks` weeks (Month).
    pub(crate) fn new(mode: CalendarMode, span: HourSpan, weeks: MonthWeeks, today: Date) -> State {
        State {
            view: CalendarView::new(mode, today),
            span,
            weeks,
            hidden: Rc::new(HashSet::new()),
            month_zoom: 1.0,
            scroll: None,
            last_shown: None,
            last_offset: 0.0,
            last_hour_height: 0.0,
            last_body_height: 0.0,
            press: Press::default(),
        }
    }

    /// The mode shown.
    #[cfg(test)]
    pub(crate) fn mode(&self) -> CalendarMode {
        self.view.mode
    }

    /// The zoom.
    #[cfg(test)]
    pub(crate) fn span(&self) -> HourSpan {
        self.span
    }

    /// The month view's zoom.
    #[cfg(test)]
    pub(crate) fn weeks(&self) -> MonthWeeks {
        self.weeks
    }

    /// The mode and zoom, for the settings file.
    pub(crate) fn settings(&self) -> CalendarSettings {
        CalendarSettings {
            mode: self.view.mode,
            span: self.span,
            weeks: self.weeks,
        }
    }

    /// The day shown (the anchor of the range).
    pub(crate) fn date(&self) -> Date {
        self.view.anchor
    }

    /// Shows the range of the mode that holds `date`.
    pub(crate) fn set_date(&mut self, date: Date) {
        self.view.go_to(date);
    }

    /// This calendar was not drawn in this frame: the next frame it is drawn in scrolls to the top hour again and a
    /// press on it is over.
    pub(crate) fn hidden(&mut self) {
        self.last_shown = None;
    }

    /// Whether the Overview's filter hides `studio`.
    pub(crate) fn hides(&self, studio: StudioId) -> bool {
        self.hidden.contains(&studio)
    }

    /// The zoom `change` makes of the hours that show, or `None` if they stay. In a low body fewer hours show than
    /// `span` says (an hour has its lowest height), and no more can: the zoom starts from them and stops there.
    fn zoomed(&self, change: impl Fn(HourSpan) -> HourSpan) -> Option<HourSpan> {
        let most = if self.last_body_height > 0.0 {
            (self.last_body_height - 2.0 * DAY_EDGE) / MIN_HOUR_HEIGHT
        } else {
            f32::INFINITY
        };
        let shown = |span: HourSpan| HourSpan::from_stored(span.hours().min(most));
        let (now, then) = (shown(self.span), shown(change(shown(self.span))));
        (then != now).then_some(then)
    }

    /// Zooms by `change`, keeping the hour in the middle of the body where it is.
    fn zoom(&mut self, change: impl Fn(HourSpan) -> HourSpan) {
        let Some(span) = self.zoomed(change) else {
            return;
        };
        let middle = grid::centre_hour(self.last_offset, self.last_hour_height, self.last_body_height);
        self.span = span;
        self.scroll = Some(ScrollTo::CentreAfterZoom(middle));
    }

    /// Takes in a pinch or Ctrl/Cmd+scroll of `delta` (above 1 zooms in) with the pointer `from_top` points below the
    /// top of the body: the day and week views zoom around the hour under it, the month steps its weeks.
    fn pinch(&mut self, delta: f32, from_top: f32) {
        if self.view.mode == CalendarMode::Month {
            (self.month_zoom, self.weeks) = zoom::step_weeks(self.month_zoom, self.weeks, delta);
            return;
        }
        let Some(span) = self.zoomed(|span| span.scaled(delta)) else {
            return;
        };
        // An anchor not yet applied (the zoom goes on over several frames, or the window has just changed) says where
        // the hours belong, not the last frame: the hour under the pointer follows from it.
        let hour = match self.scroll {
            Some(ScrollTo::Zoomed { hour, from_top: kept } | ScrollTo::Anchor { hour, from_top: kept }) => {
                hour + (from_top - kept) / self.last_hour_height
            }
            _ => zoom::hour_at(self.last_offset, self.last_hour_height, from_top),
        };
        self.span = span;
        self.scroll = Some(ScrollTo::Zoomed { hour, from_top });
    }

    /// The body's height changed (the window, or the rows above the grid): keeps the hour at the body's top
    /// there, or the hour an earlier change is still keeping. Any other target decides by itself.
    fn keep_hour(&mut self) {
        // `DAY_EDGE` below the top, where the default scroll puts its hour's line.
        self.scroll = match self.scroll {
            None => Some(ScrollTo::Zoomed {
                hour: zoom::hour_at(self.last_offset, self.last_hour_height, DAY_EDGE),
                from_top: DAY_EDGE,
            }),
            Some(ScrollTo::Anchor { hour, from_top }) => Some(ScrollTo::Zoomed { hour, from_top }),
            other => other,
        };
    }

    /// The offset to scroll `geometry`'s grid with a body `body` tall to in this frame, if any, from the pending target.
    fn scroll_offset(&mut self, ctx: &egui::Context, geometry: &Geometry, body: f32) -> Option<f32> {
        // The scroll area bounds an offset by the last frame's content: after a change of the hour height (the rows above
        // the grid changed, or another page) a target waits a frame, or the area springs back from it.
        // A body of another height bounds it too, also when the hours stay at their lowest.
        let height_changed = grid::height_changed(self.last_hour_height, geometry.hour_height)
            || grid::height_changed(self.last_body_height, body);
        if height_changed {
            self.keep_hour();
        }
        match self.scroll.take() {
            Some(waiting @ (ScrollTo::Top(_) | ScrollTo::Centre(_))) if height_changed => {
                self.scroll = Some(waiting);
                ctx.request_repaint();
                None
            }
            Some(ScrollTo::Top(hour)) => Some(grid::offset_for_top(hour, geometry.hour_height, body)),
            Some(ScrollTo::Centre(hour)) => Some(grid::offset_for_centre(hour, geometry.hour_height, body)),
            Some(ScrollTo::Anchor { hour, from_top }) => {
                Some(grid::offset_for_anchor(hour, from_top, geometry.hour_height, body))
            }
            Some(ScrollTo::Zoomed { hour, from_top }) => {
                self.scroll = Some(ScrollTo::Anchor { hour, from_top });
                ctx.request_repaint();
                // The scroll area bounds the offset by the last frame's content.
                let reach = grid::max_offset(self.last_hour_height, self.last_body_height);
                Some(grid::offset_for_anchor(hour, from_top, geometry.hour_height, body).min(reach))
            }
            Some(ScrollTo::CentreAfterZoom(hour)) => {
                self.scroll = Some(ScrollTo::Centre(hour));
                ctx.request_repaint();
                None
            }
            None => None,
        }
    }

    /// Takes in a click of the toolbar on `today`; returns the action it reports to the app, if any.
    fn apply(&mut self, action: ToolbarAction, today: Date) -> Option<CalendarAction> {
        match action {
            ToolbarAction::Today => self.view.today(today),
            ToolbarAction::Previous => self.view.prev(),
            ToolbarAction::Next => self.view.next(),
            ToolbarAction::Mode(mode) => self.view.set_mode(mode),
            ToolbarAction::ZoomOut if self.view.mode == CalendarMode::Month => self.weeks = self.weeks.zoom_out(),
            ToolbarAction::ZoomIn if self.view.mode == CalendarMode::Month => self.weeks = self.weeks.zoom_in(),
            ToolbarAction::ZoomOut => self.zoom(HourSpan::zoom_out),
            ToolbarAction::ZoomIn => self.zoom(HourSpan::zoom_in),
            ToolbarAction::GoTo(date) => self.view.go_to(date),
            ToolbarAction::NewEntry => return Some(CalendarAction::NewEntry),
        }
        None
    }

    /// Notes what `scope` shows now; a change since the last frame (or a first frame) scrolls to the top hour.
    /// A press on what was shown before does nothing any more, and its drag is over.
    fn note_shown(&mut self, scope: Scope) {
        let shown = (scope, self.view.mode, self.view.anchor);
        if self.last_shown != Some(shown) {
            self.last_shown = Some(shown);
            self.scroll = Some(ScrollTo::Top(f32::from(DEFAULT_TOP_HOUR)));
            self.press.let_go();
        }
    }

    /// The grid's vertical scroll offset in the last frame.
    #[cfg(test)]
    pub(crate) fn offset(&self) -> f32 {
        self.last_offset
    }

    /// The height of an hour in the last frame.
    #[cfg(test)]
    pub(crate) fn hour_height(&self) -> f32 {
        self.last_hour_height
    }
}

/// Draws the toolbar and the grid of `scope` filling the rest of `ui`, as of `now`, and reports the shown range and
/// what the user asked for. The keyboard shortcuts act while `shortcuts` is set (no sheet or dialog is open) and no text
/// field has the focus.
pub(crate) fn show(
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
    let mut action = toolbar::show(ui, state.view, today, can_add).and_then(|clicked| state.apply(clicked, today));
    let dragging = state.press.drag().is_some();
    if !covered && !dragging && !ui.ctx().text_edit_focused() {
        let focused = ui.ctx().memory(|memory| memory.focused().is_some());
        let pressed = ui.input_mut(|input| keys::pressed(input, can_add, focused));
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
    state.note_shown(scope);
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
    // The Overview's grid and the studio pages' keep their own scroll memory, as each has its own state: the scroll
    // area bounds an offset by the content it drew last, and this state's last heights are about its own page.
    let on_studio_page = matches!(scope, Scope::Studio(_));
    if state.view.mode == CalendarMode::Month {
        return show_month(ui, state, scope, data, (today, picker_open), hint.as_deref(), action);
    }
    let columns = grid::columns(scope, state.view, data);
    let studio_headers = scope == Scope::Combined && state.view.mode == CalendarMode::Day;
    let min_column = if studio_headers { MIN_STUDIO_COLUMN } else { 0.0 };
    let viewport = screen.size();
    let geometry = Geometry::new(viewport, columns.len(), min_column, state.span);
    let body = grid::body_height(viewport.y);
    let scroll_to = state.scroll_offset(ui.ctx(), &geometry, body);
    let shown = ui
        .push_id(on_studio_page, |ui| {
            grid::show(
                ui,
                &Grid {
                    geometry,
                    columns: &columns,
                    studio_headers,
                    data,
                    today,
                    now_minutes,
                    screen,
                    hint: hint.as_deref(),
                },
                scroll_to,
                &mut state.press,
            )
        })
        .inner;
    state.last_offset = shown.offset;
    state.last_hour_height = geometry.hour_height;
    state.last_body_height = body;
    if !picker_open {
        action = shown.action.or(action);
    }
    CalendarOutput {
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
    let studio = match scope {
        Scope::Combined => None,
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
        state.view.go_to(day);
        state.view.set_mode(CalendarMode::Day);
    }
    CalendarOutput {
        range: state.view.range(),
        action: shown.clicked.map(CalendarAction::OpenEntry).or(action),
    }
}

/// How long from `now` until the next full minute, when the now line moves.
pub(crate) fn until_next_minute(now: Timestamp) -> Duration {
    const MINUTE: i128 = 60_000_000_000;
    let left = MINUTE - now.as_nanosecond().rem_euclid(MINUTE);
    Duration::from_nanos(u64::try_from(left).unwrap_or(0))
}

#[cfg(test)]
mod tests;
