//! The calendar's view-test helpers: the fixed clock, the [`Fixture`] that draws the calendar in a harness, entries,
//! painted-shape queries and the common interactions. Built for this crate's tests and, through the `test-support`
//! feature, for the whole-app tests in `oh3-app` (ADR 0022).

// Test helpers: a panic fails the test. clippy allows `unwrap`/`expect` in `#[cfg(test)]` code only (clippy.toml), and
// this module is also built under the `test-support` feature.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::missing_panics_doc)]

use crate::{CalendarAction, CalendarData, CalendarOutput, Scope, State, show};
use egui::accesskit::Role;
use egui::{Color32, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::Timestamp;
use jiff::civil::{Date, date};
use oh3_core::{
    CalendarEntry, CalendarMode, EntryDetails, EntryId, EntryLink, EntryType, EntryTypeId, HourSpan, MonthWeeks,
    NewEntry, Quarter, RawDetails, Studio, StudioColor, TimeRange, TypePattern, at,
};
use oh3_ui::directory::Directory;
use oh3_ui::store::StoreCommand;
use oh3_ui::test_support::{coloured, id, kind, quarter};

/// 2026-12-14 11:30 in Berlin (CET, UTC+1), a Monday.
pub fn now() -> Timestamp {
    "2026-12-14T10:30:00Z".parse().unwrap()
}

/// The Monday of [`now`].
pub const TODAY: Date = date(2026, 12, 14);

/// Size of the calendar's harness: room for the toolbar in one row.
pub const SIZE: egui::Vec2 = vec2(1000.0, 700.0);

/// What the calendar's harness draws from and what it reported.
#[derive(Debug)]
pub struct Fixture {
    pub state: State,
    pub scope: Scope,
    pub studios: Vec<Studio>,
    pub types: Vec<EntryType>,
    pub entries: Vec<CalendarEntry>,
    pub directory: Directory,
    /// The booking whose page the calendar is on.
    pub booking: Option<oh3_core::BookingId>,
    /// The number of people working: `None` as long as the worker has not said.
    pub people: Option<oh3_core::PeopleWorking>,
    pub now: Timestamp,
    /// Whether the shortcuts are enabled: no dialog is open.
    pub shortcuts: bool,
    /// A text field above the calendar, when set.
    pub field: Option<String>,
    pub output: Option<CalendarOutput>,
    pub actions: Vec<CalendarAction>,
}

impl Default for Fixture {
    fn default() -> Fixture {
        Fixture::new()
    }
}

impl Fixture {
    /// The Week view of all studios, A (blue) and B (orange), with the type "Event" and no entries.
    pub fn new() -> Fixture {
        Fixture {
            state: State::new(CalendarMode::Week, HourSpan::default(), MonthWeeks::default(), TODAY),
            scope: Scope::Combined,
            studios: vec![
                coloured(1, "A", StudioColor::Blue),
                coloured(2, "B", StudioColor::Orange),
            ],
            types: vec![
                kind(1, "Event", TypePattern::Plain),
                kind(2, "Blockiert", TypePattern::Stripes),
            ],
            entries: Vec::new(),
            directory: Directory::default(),
            booking: None,
            people: None,
            now: now(),
            shortcuts: true,
            field: None,
            output: None,
            actions: Vec::new(),
        }
    }

    #[must_use]
    pub fn mode(mut self, mode: CalendarMode) -> Fixture {
        self.state = State::new(mode, HourSpan::default(), self.state.weeks(), TODAY);
        self
    }

    /// The zoom: `hours` fill the body.
    #[must_use]
    pub fn span(mut self, hours: f32) -> Fixture {
        self.state = State::new(
            self.state.mode(),
            HourSpan::from_stored(hours),
            self.state.weeks(),
            TODAY,
        );
        self
    }

    /// The month view's zoom: `weeks` fill the body.
    #[must_use]
    pub fn weeks(mut self, weeks: u8) -> Fixture {
        self.state = State::new(
            self.state.mode(),
            self.state.span(),
            MonthWeeks::from_stored(weeks),
            TODAY,
        );
        self
    }

    /// The shortcuts disabled, as while a sheet is open.
    #[must_use]
    pub fn without_shortcuts(mut self) -> Fixture {
        self.shortcuts = false;
        self
    }

    /// A text field above the calendar.
    #[must_use]
    pub fn with_field(mut self) -> Fixture {
        self.field = Some(String::new());
        self
    }

    #[must_use]
    pub fn scope(mut self, scope: Scope) -> Fixture {
        self.scope = scope;
        self
    }

    /// The Day view on the page of the booking `n`.
    #[must_use]
    pub fn of_booking(mut self, n: u128) -> Fixture {
        let booking = oh3_ui::test_support::booking_id(n);
        self.booking = Some(booking);
        self.mode(CalendarMode::Day).scope(Scope::Booking(booking))
    }

    #[must_use]
    pub fn studios(mut self, studios: Vec<Studio>) -> Fixture {
        self.studios = studios;
        self
    }

    #[must_use]
    pub fn entries(mut self, entries: Vec<CalendarEntry>) -> Fixture {
        self.entries = entries;
        self
    }

    /// The calendar on this fixture in `locale`, after its first frames.
    pub fn harness(self, locale: &str) -> Harness<'static, Fixture> {
        self.harness_sized(locale, SIZE)
    }

    /// [`Fixture::harness`] in a window of `size`.
    pub fn harness_sized(self, locale: &str, size: egui::Vec2) -> Harness<'static, Fixture> {
        let mut harness = self.harness_after_first_frame(locale, size);
        harness.run();
        harness
    }

    /// The calendar on this fixture in `locale` after the one frame the builder runs (`run` runs more).
    pub fn harness_after_first_frame(self, locale: &str, size: egui::Vec2) -> Harness<'static, Fixture> {
        // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
        rust_i18n::set_locale(locale);
        Harness::builder()
            .with_size(size)
            .with_context_setup(oh3_ui::style::apply)
            .build_ui_state(
                |ui, fixture: &mut Fixture| {
                    let data = CalendarData {
                        studios: &fixture.studios,
                        entry_types: &fixture.types,
                        entries: &fixture.entries,
                        directory: &fixture.directory,
                        hidden: None,
                        booking: fixture.booking,
                        people_working: fixture.people,
                    };
                    if let Some(text) = &mut fixture.field {
                        ui.add(egui::TextEdit::singleline(text).hint_text("Notiz"));
                    }
                    let output = show(
                        ui,
                        &mut fixture.state,
                        fixture.scope,
                        &data,
                        fixture.now,
                        fixture.shortcuts,
                    );
                    fixture.actions.extend(output.action);
                    fixture.output = Some(output);
                },
                self,
            )
    }
}

/// Entry `n` of studio `studio` on `day` from `start` to `end` ("HH:MM", on the quarter), titled `title`, of type
/// `kind`.
pub fn entry(
    n: u128,
    studio: u128,
    day: Date,
    start: &str,
    end: &str,
    title: &str,
    kind: Option<u128>,
) -> CalendarEntry {
    entry_between(n, studio, (day, start), (day, end), title, kind)
}

/// [`entry`] from `start` to `end`, each a day and "HH:MM".
pub fn entry_between(
    n: u128,
    studio: u128,
    start: (Date, &str),
    end: (Date, &str),
    title: &str,
    kind: Option<u128>,
) -> CalendarEntry {
    let at_text = |(day, text): (Date, &str)| {
        let (hour, minute) = text.split_once(':').unwrap();
        at(
            day,
            Quarter::from_hm(hour.parse().unwrap(), minute.parse().unwrap()).unwrap(),
        )
    };
    CalendarEntry {
        id: EntryId(uuid::Uuid::from_u128(n)),
        studio: id(studio),
        kind: kind.map(|n| EntryTypeId(uuid::Uuid::from_u128(n))),
        time: TimeRange::new(at_text(start), at_text(end)).unwrap(),
        link: oh3_core::EntryLink::Standalone(None),
        details: EntryDetails::parse(&RawDetails {
            title: title.to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    }
}

/// The text painted in the last frame that is exactly `text`: its screen rect, its colour and its clip rect.
pub fn painted<S>(harness: &Harness<'static, S>, text: &str) -> Vec<(Rect, Color32, Rect)> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                let section = shape.galley.job.sections.first().map(|section| section.format.color);
                let color = match section {
                    Some(color) if color != Color32::PLACEHOLDER => color,
                    _ => shape.fallback_color,
                };
                Some((
                    shape.galley.rect.translate(shape.pos.to_vec2()),
                    color,
                    clipped.clip_rect,
                ))
            }
            _ => None,
        })
        .collect()
}

/// The one text painted as `text`.
pub fn painted_one<S>(harness: &Harness<'static, S>, text: &str) -> (Rect, Color32, Rect) {
    let found = painted(harness, text);
    assert_eq!(found.len(), 1, "{text} painted {} times", found.len());
    found[0]
}

/// Whether the text painted as exactly `text` in the last frame was cut short (elided) rather than laid out whole;
/// every text painted so, or none.
pub fn elided<S>(harness: &Harness<'static, S>, text: &str) -> Vec<bool> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some(shape.galley.elided),
            _ => None,
        })
        .collect()
}

/// The bottom of the filter chips (0 without chips): what lies below it is the grid.
pub fn chips_bottom<S>(harness: &Harness<'static, S>) -> f32 {
    harness
        .query_all_by_role(Role::CheckBox)
        .map(|node| node.rect().bottom())
        .fold(0.0, f32::max)
}

/// [`painted`] below the filter chips: the grid's texts, not the chips' names.
pub fn painted_in_grid<S>(harness: &Harness<'static, S>, text: &str) -> Vec<(Rect, Color32, Rect)> {
    let top = chips_bottom(harness);
    painted(harness, text)
        .into_iter()
        .filter(|(rect, ..)| rect.top() >= top)
        .collect()
}

/// The rect of the node labelled `label` with `role`.
pub fn rect_of<S>(harness: &Harness<'static, S>, role: Role, label: &str) -> Rect {
    harness.get_by_role_and_label(role, label).rect()
}

/// Clicks the button labelled `label` and runs the frames that follow.
pub fn click<S>(harness: &mut Harness<'static, S>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}

/// Presses and releases the primary button at `pos`.
pub fn click_at(harness: &mut Harness<'static, Fixture>, pos: Pos2) {
    harness.event(egui::Event::PointerMoved(pos));
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
}

/// Scrolls the grid by `points` (down when positive) with the mouse wheel over `at`.
pub fn wheel<S>(harness: &mut Harness<'static, S>, at: Pos2, points: f32) {
    wheel_with(harness, at, points, egui::Modifiers::NONE);
}

/// [`wheel`] with `modifiers` held (Shift: sideways).
pub fn wheel_with<S>(harness: &mut Harness<'static, S>, at: Pos2, points: f32, modifiers: egui::Modifiers) {
    harness.hover_at(at);
    harness.run();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -points),
        phase: egui::TouchPhase::Move,
        modifiers,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..10 {
        harness.step();
    }
    harness.run();
}

/// The screen y of `minutes` since midnight in the last frame: below the header row, less the scroll offset.
pub fn y_of(header: Rect, state: &State, minutes: f32) -> f32 {
    header.bottom() + oh3_ui::style::DAY_EDGE + minutes / 60.0 * state.hour_height() - state.offset()
}

/// What has a calendar: the fixture and the app.
pub trait HasCalendar {
    fn calendar_state(&self) -> &State;
}

impl HasCalendar for Fixture {
    fn calendar_state(&self) -> &State {
        &self.state
    }
}

/// The point of "HH:MM" (minutes may be off the quarter) in the middle of the column headed `header`.
pub fn point<S: HasCalendar>(harness: &Harness<'static, S>, header: &str, time: &str) -> Pos2 {
    let column = rect_of(harness, Role::Label, header);
    let (hour, minute) = time.split_once(':').unwrap();
    let minutes = hour.parse::<f32>().unwrap() * 60.0 + minute.parse::<f32>().unwrap();
    pos2(
        column.center().x,
        y_of(column, harness.state().calendar_state(), minutes),
    )
}

/// A point of the Week's vertical scroll bar, which lies over the right edge of the body: at 15:00.
pub fn scroll_bar<S: HasCalendar>(harness: &Harness<'static, S>) -> Pos2 {
    pos2(
        harness.ctx.content_rect().right() - 12.0,
        point(harness, "So 20.12.", "15:00").y,
    )
}

/// Whether anything is shown being dragged: an entry (its old place faded) or a selected range.
pub fn dragging<S>(harness: &Harness<'static, S>) -> bool {
    let visuals = harness.ctx.global_style().visuals.clone();
    let blue = oh3_ui::studio_colors::fill(StudioColor::Blue, visuals.dark_mode);
    [
        blue.gamma_multiply(oh3_ui::style::FADED_OPACITY),
        oh3_ui::style::selection_fill(&visuals),
    ]
    .iter()
    .any(|&fill| !oh3_ui::test_support::filled_rects(harness, fill).is_empty())
}

/// Presses or releases the primary button at `pos` in one frame.
pub fn button<S>(harness: &mut Harness<'static, S>, pos: Pos2, pressed: bool) {
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
}

pub fn range(day: Date, start: &str, end: &str) -> TimeRange {
    TimeRange::new(at(day, quarter(start)), at(day, quarter(end))).unwrap()
}

/// "Shooting" of studio B on Monday from 10:00 to 12:00, for a customer and with every detail filled in.
pub fn shooting() -> CalendarEntry {
    let mut stored = entry(7, 2, TODAY, "10:00", "12:00", "Shooting", Some(1));
    stored.details = EntryDetails::parse(&RawDetails {
        title: "Shooting".to_owned(),
        note: "Nebelmaschine".to_owned(),
    })
    .unwrap();
    stored.link = EntryLink::Standalone(Some(oh3_ui::test_support::customer_id(5)));
    stored
}

/// The update that gives `stored` the time `time` and changes nothing else.
pub fn update_of(stored: CalendarEntry, time: TimeRange) -> StoreCommand {
    StoreCommand::UpdateEntry(
        stored.id,
        Box::new(NewEntry {
            studio: stored.studio,
            kind: stored.kind,
            time,
            link: stored.link,
            details: stored.details,
        }),
        TODAY,
    )
}

/// A finger on the grid: the touch events egui-winit emits, one frame of 1/60 s at a time.
pub mod touch {
    use super::{Fixture, Harness, Pos2};
    use egui::{Event, PointerButton, TouchPhase};

    /// Length of a frame, in seconds.
    pub const FRAME: f64 = 1.0 / 60.0;

    /// Runs one frame of 1/60 s with `events` (`Harness::step` gives each event a frame of its own, of 1/4 s).
    pub fn frame(harness: &mut Harness<'static, Fixture>, events: Vec<Event>) {
        let time = harness.ctx.input(|input| input.time) + FRAME;
        let input = harness.input_mut();
        input.time = Some(time);
        input.events.extend(events);
        harness.step();
    }

    pub fn touch(finger: u64, phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId::from(finger),
            phase,
            pos,
            force: None,
        }
    }

    pub fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    // The events of a finger here and below are the ones egui-winit 0.38 emits for it (`State::on_touch`): the touch and,
    // for the first finger, the pointer events of a mouse, with `PointerGone` right after the release.
    /// Puts a finger down at `pos` and keeps it there for `held` seconds.
    pub fn put_down(harness: &mut Harness<'static, Fixture>, pos: Pos2, held: f64) {
        let start = touch(1, TouchPhase::Start, pos);
        frame(harness, vec![start, Event::PointerMoved(pos), button(pos, true)]);
        let pressed = harness.ctx.input(|input| input.time);
        while harness.ctx.input(|input| input.time) < pressed + held {
            frame(harness, Vec::new());
        }
    }

    /// Moves the finger from `from` to `to` in ten frames.
    pub fn slide(harness: &mut Harness<'static, Fixture>, from: Pos2, to: Pos2) {
        for step in 1..=10u8 {
            let pos = from.lerp(to, f32::from(step) / 10.0);
            frame(harness, vec![touch(1, TouchPhase::Move, pos), Event::PointerMoved(pos)]);
        }
    }

    pub fn lift(harness: &mut Harness<'static, Fixture>, pos: Pos2) {
        let end = touch(1, TouchPhase::End, pos);
        frame(harness, vec![end, button(pos, false), Event::PointerGone]);
        for _ in 0..3 {
            frame(harness, Vec::new());
        }
    }
}

/// The toolbar's buttons in German, in their order.
pub const TOOLBAR: [&str; 9] = [
    "Heute",
    "Zurück",
    "Weiter",
    "Tag",
    "Woche",
    "Monat",
    "Verkleinern",
    "Vergrößern",
    "Neuer Eintrag",
];
