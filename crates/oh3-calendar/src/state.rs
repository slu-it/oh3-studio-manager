//! What a calendar keeps across frames: what it shows, how far it is zoomed and where it is scrolled to.

use std::collections::HashSet;
use std::rc::Rc;

use jiff::civil::Date;
use oh3_core::{CalendarMode, CalendarView, HourSpan, MonthWeeks, StudioId};

use super::drag::Press;
use super::grid::{self, Geometry};
use super::toolbar::ToolbarAction;
use super::{CalendarAction, Scope, zoom};
use crate::style::MIN_HOUR_HEIGHT;
use oh3_ui::settings::CalendarSettings;
use oh3_ui::style::DAY_EDGE;

/// Where the next frame scrolls the grid to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ScrollTo {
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

/// The calendar's state across frames. The Overview, the studio pages and the bookings' pages each have one (the app copies
/// the date from the one shown to the other of the first two, so switching between them keeps the day).
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// The mode and the date shown.
    pub(super) view: CalendarView,
    /// The zoom of the day and week views.
    pub(super) span: HourSpan,
    /// The zoom of the month view.
    pub(super) weeks: MonthWeeks,
    /// The studios the Overview's filter hides; not stored, so every studio shows at each start.
    pub(super) hidden: Rc<HashSet<StudioId>>,
    /// The zoom factor of a pinch in the month view that has not yet made a step.
    pub(super) month_zoom: f32,
    /// Set for one frame after a change of what is shown or of the zoom.
    pub(super) scroll: Option<ScrollTo>,
    /// What was shown in the last frame; `None` after a frame without the calendar.
    pub(super) last_shown: Option<(Scope, CalendarMode, Date)>,
    /// The grid's vertical scroll offset, hour height and body height in the last frame, to zoom around the middle.
    pub(super) last_offset: f32,
    pub(super) last_hour_height: f32,
    pub(super) last_body_height: f32,
    /// The pointer's press on the day and week grid, and the drag or swipe it has become.
    pub(super) press: Press,
}

impl State {
    /// `mode` around `today`, zoomed to `span` hours (Day and Week) or `weeks` weeks (Month).
    pub fn new(mode: CalendarMode, span: HourSpan, weeks: MonthWeeks, today: Date) -> State {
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
    #[cfg(any(test, feature = "test-support"))]
    pub fn mode(&self) -> CalendarMode {
        self.view.mode
    }

    /// The zoom.
    #[cfg(any(test, feature = "test-support"))]
    pub fn span(&self) -> HourSpan {
        self.span
    }

    /// The month view's zoom.
    #[cfg(any(test, feature = "test-support"))]
    pub fn weeks(&self) -> MonthWeeks {
        self.weeks
    }

    /// The mode and zoom, for the settings file.
    pub fn settings(&self) -> CalendarSettings {
        CalendarSettings {
            mode: self.view.mode,
            span: self.span,
            weeks: self.weeks,
        }
    }

    /// The day shown (the anchor of the range).
    pub fn date(&self) -> Date {
        self.view.anchor
    }

    /// Shows the range of the mode that holds `date`.
    pub fn set_date(&mut self, date: Date) {
        self.view.go_to(date);
    }

    /// Shows `date` in the Day mode, which stays as if the user had picked it.
    pub fn show_day(&mut self, date: Date) {
        self.view.go_to(date);
        self.view.set_mode(CalendarMode::Day);
    }

    /// Takes `studios` out of what the Overview's filter hides; the rest of it stays.
    pub fn show_studios(&mut self, studios: impl IntoIterator<Item = StudioId>) {
        let hidden = Rc::make_mut(&mut self.hidden);
        for studio in studios {
            hidden.remove(&studio);
        }
    }

    /// This calendar was not drawn in this frame: the next frame it is drawn in scrolls to the top hour again and a
    /// press on it is over.
    pub fn hidden(&mut self) {
        self.last_shown = None;
    }

    /// Whether the Overview's filter hides `studio`.
    pub fn hides(&self, studio: StudioId) -> bool {
        self.hidden.contains(&studio)
    }

    /// The zoom `change` makes of the hours that show, or `None` if they stay. In a low body fewer hours show than
    /// `span` says (an hour has its lowest height), and no more can: the zoom starts from them and stops there.
    pub(super) fn zoomed(&self, change: impl Fn(HourSpan) -> HourSpan) -> Option<HourSpan> {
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
    pub(super) fn zoom(&mut self, change: impl Fn(HourSpan) -> HourSpan) {
        let Some(span) = self.zoomed(change) else {
            return;
        };
        let middle = grid::centre_hour(self.last_offset, self.last_hour_height, self.last_body_height);
        self.span = span;
        self.scroll = Some(ScrollTo::CentreAfterZoom(middle));
    }

    /// Takes in a pinch or Ctrl/Cmd+scroll of `delta` (above 1 zooms in) with the pointer `from_top` points below the
    /// top of the body: the day and week views zoom around the hour under it, the month steps its weeks.
    pub(super) fn pinch(&mut self, delta: f32, from_top: f32) {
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
    pub(super) fn keep_hour(&mut self) {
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
    pub(super) fn scroll_offset(&mut self, ctx: &egui::Context, geometry: &Geometry, body: f32) -> Option<f32> {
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
    pub(super) fn apply(&mut self, action: ToolbarAction, today: Date) -> Option<CalendarAction> {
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

    /// Notes what `scope` shows now; a change since the last frame (or a first frame) scrolls the hour `top` to the top.
    /// A press on what was shown before does nothing any more, and its drag is over.
    pub(super) fn note_shown(&mut self, scope: Scope, top: f32) {
        let shown = (scope, self.view.mode, self.view.anchor);
        if self.last_shown != Some(shown) {
            self.last_shown = Some(shown);
            self.scroll = Some(ScrollTo::Top(top));
            self.press.let_go();
        }
    }

    /// The grid's vertical scroll offset in the last frame.
    #[cfg(any(test, feature = "test-support"))]
    pub fn offset(&self) -> f32 {
        self.last_offset
    }

    /// The height of an hour in the last frame.
    #[cfg(any(test, feature = "test-support"))]
    pub fn hour_height(&self) -> f32 {
        self.last_hour_height
    }
}
