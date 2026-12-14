//! View tests of the calendar on a fixed clock: Monday 14 December 2026, 11:30 in Berlin. This file holds the shared
//! fixture and the toolbar's tests; the grid, the blocks and the app's wiring have their own files.

mod app;
mod blocks;
mod filter;
mod grid;
mod keys;
mod mode;
mod month;
mod month_use;
mod zoom;

use super::*;
use crate::test_support::{coloured, id, kind};
use egui::accesskit::Role;
use egui::{Color32, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_core::{BookingDetails, BookingTypeId, Quarter, RawDetails, StudioColor, at};

/// 2026-12-14 11:30 in Berlin (CET, UTC+1), a Monday.
pub(super) fn now() -> Timestamp {
    "2026-12-14T10:30:00Z".parse().unwrap()
}

/// The Monday of [`now`].
pub(super) const TODAY: Date = date(2026, 12, 14);

/// Size of the calendar's harness: room for the toolbar in one row.
const SIZE: egui::Vec2 = vec2(1000.0, 700.0);

/// What the calendar's harness draws from and what it reported.
pub(super) struct Fixture {
    pub(super) state: State,
    pub(super) scope: Scope,
    pub(super) studios: Vec<Studio>,
    pub(super) types: Vec<BookingType>,
    pub(super) bookings: Vec<Booking>,
    pub(super) now: Timestamp,
    /// Whether the shortcuts are enabled: no dialog is open.
    pub(super) shortcuts: bool,
    /// A text field above the calendar, when set.
    pub(super) field: Option<String>,
    pub(super) output: Option<CalendarOutput>,
    pub(super) actions: Vec<CalendarAction>,
}

impl Fixture {
    /// The Week view of all studios, A (blue) and B (orange), with the type "Event" and no bookings.
    pub(super) fn new() -> Fixture {
        Fixture {
            state: State::new(CalendarMode::Week, HourSpan::default(), MonthWeeks::default(), TODAY),
            scope: Scope::Combined,
            studios: vec![
                coloured(1, "A", StudioColor::Blue),
                coloured(2, "B", StudioColor::Orange),
            ],
            types: vec![kind(1, "Event", false), kind(2, "Blockiert", true)],
            bookings: Vec::new(),
            now: now(),
            shortcuts: true,
            field: None,
            output: None,
            actions: Vec::new(),
        }
    }

    pub(super) fn mode(mut self, mode: CalendarMode) -> Fixture {
        self.state = State::new(mode, HourSpan::default(), self.state.weeks(), TODAY);
        self
    }

    /// The zoom: `hours` fill the body.
    pub(super) fn span(mut self, hours: f32) -> Fixture {
        self.state = State::new(
            self.state.mode(),
            HourSpan::from_stored(hours),
            self.state.weeks(),
            TODAY,
        );
        self
    }

    /// The month view's zoom: `weeks` fill the body.
    pub(super) fn weeks(mut self, weeks: u8) -> Fixture {
        self.state = State::new(
            self.state.mode(),
            self.state.span(),
            MonthWeeks::from_stored(weeks),
            TODAY,
        );
        self
    }

    /// The shortcuts disabled, as while a sheet is open.
    pub(super) fn without_shortcuts(mut self) -> Fixture {
        self.shortcuts = false;
        self
    }

    /// A text field above the calendar.
    pub(super) fn with_field(mut self) -> Fixture {
        self.field = Some(String::new());
        self
    }

    pub(super) fn scope(mut self, scope: Scope) -> Fixture {
        self.scope = scope;
        self
    }

    pub(super) fn studios(mut self, studios: Vec<Studio>) -> Fixture {
        self.studios = studios;
        self
    }

    pub(super) fn bookings(mut self, bookings: Vec<Booking>) -> Fixture {
        self.bookings = bookings;
        self
    }

    /// The calendar on this fixture in `locale`, after its first frames.
    pub(super) fn harness(self, locale: &str) -> Harness<'static, Fixture> {
        self.harness_sized(locale, SIZE)
    }

    /// [`Fixture::harness`] in a window of `size`.
    pub(super) fn harness_sized(self, locale: &str, size: egui::Vec2) -> Harness<'static, Fixture> {
        let mut harness = self.harness_after_first_frame(locale, size);
        harness.run();
        harness
    }

    /// The calendar on this fixture in `locale` after the one frame the builder runs (`run` runs more).
    pub(super) fn harness_after_first_frame(self, locale: &str, size: egui::Vec2) -> Harness<'static, Fixture> {
        // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
        rust_i18n::set_locale(locale);
        Harness::builder()
            .with_size(size)
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, fixture: &mut Fixture| {
                    let data = CalendarData {
                        studios: &fixture.studios,
                        booking_types: &fixture.types,
                        bookings: &fixture.bookings,
                        hidden: None,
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

/// Booking `n` of studio `studio` on `day` from `start` to `end` ("HH:MM", on the quarter), titled `title`, of type
/// `kind`.
pub(super) fn booking(
    n: u128,
    studio: u128,
    day: Date,
    start: &str,
    end: &str,
    title: &str,
    kind: Option<u128>,
) -> Booking {
    booking_between(n, studio, (day, start), (day, end), title, kind)
}

/// [`booking`] from `start` to `end`, each a day and "HH:MM".
pub(super) fn booking_between(
    n: u128,
    studio: u128,
    start: (Date, &str),
    end: (Date, &str),
    title: &str,
    kind: Option<u128>,
) -> Booking {
    let at_text = |(day, text): (Date, &str)| {
        let (hour, minute) = text.split_once(':').unwrap();
        at(
            day,
            Quarter::from_hm(hour.parse().unwrap(), minute.parse().unwrap()).unwrap(),
        )
    };
    Booking {
        id: BookingId(uuid::Uuid::from_u128(n)),
        studio: id(studio),
        kind: kind.map(|n| BookingTypeId(uuid::Uuid::from_u128(n))),
        time: TimeRange::new(at_text(start), at_text(end)).unwrap(),
        details: BookingDetails::parse(&RawDetails {
            title: title.to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    }
}

/// The text painted in the last frame that is exactly `text`: its screen rect, its colour and its clip rect.
pub(super) fn painted<S>(harness: &Harness<'static, S>, text: &str) -> Vec<(Rect, Color32, Rect)> {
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
pub(super) fn painted_one<S>(harness: &Harness<'static, S>, text: &str) -> (Rect, Color32, Rect) {
    let found = painted(harness, text);
    assert_eq!(found.len(), 1, "{text} painted {} times", found.len());
    found[0]
}

/// The bottom of the filter chips (0 without chips): what lies below it is the grid.
pub(super) fn chips_bottom<S>(harness: &Harness<'static, S>) -> f32 {
    harness
        .query_all_by_role(Role::CheckBox)
        .map(|node| node.rect().bottom())
        .fold(0.0, f32::max)
}

/// [`painted`] below the filter chips: the grid's texts, not the chips' names.
pub(super) fn painted_in_grid<S>(harness: &Harness<'static, S>, text: &str) -> Vec<(Rect, Color32, Rect)> {
    let top = chips_bottom(harness);
    painted(harness, text)
        .into_iter()
        .filter(|(rect, ..)| rect.top() >= top)
        .collect()
}

/// The rect of the node labelled `label` with `role`.
pub(super) fn rect_of<S>(harness: &Harness<'static, S>, role: Role, label: &str) -> Rect {
    harness.get_by_role_and_label(role, label).rect()
}

/// Clicks the button labelled `label` and runs the frames that follow.
pub(super) fn click<S>(harness: &mut Harness<'static, S>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}

/// Scrolls the grid by `points` (down when positive) with the mouse wheel over `at`.
pub(super) fn wheel<S>(harness: &mut Harness<'static, S>, at: Pos2, points: f32) {
    wheel_with(harness, at, points, egui::Modifiers::NONE);
}

/// [`wheel`] with `modifiers` held (Shift: sideways).
pub(super) fn wheel_with<S>(harness: &mut Harness<'static, S>, at: Pos2, points: f32, modifiers: egui::Modifiers) {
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

/// The toolbar's buttons in German, in their order.
const TOOLBAR: [&str; 9] = [
    "Heute",
    "Zurück",
    "Weiter",
    "Tag",
    "Woche",
    "Monat",
    "Verkleinern",
    "Vergrößern",
    "Neuer Termin",
];

/// The toolbar's buttons in English, in their order.
const TOOLBAR_EN: [&str; 9] = [
    "Today",
    "Previous",
    "Next",
    "Day",
    "Week",
    "Month",
    "Zoom out",
    "Zoom in",
    "New booking",
];

#[test]
fn the_toolbar_shows_its_buttons_as_touch_targets_in_one_row_and_the_range() {
    let harness = Fixture::new().harness("de");

    let rects: Vec<Rect> = TOOLBAR.map(|label| rect_of(&harness, Role::Button, label)).into();
    let range = harness.get_by_label("KW 51 · 14.–20. Dez. 2026").rect();

    for (label, rect) in TOOLBAR.iter().zip(&rects) {
        assert!(rect.width() >= 44.0 && rect.height() >= 44.0, "{label}: {rect:?}");
        assert!(
            (rect.center().y - rects[0].center().y).abs() < 1.0,
            "{label} not in the row: {rect:?}"
        );
    }
    for pair in rects.windows(2) {
        assert!(pair[0].right() <= pair[1].left(), "{rects:?}");
    }
    assert!(
        rects[2].right() < range.left() && range.right() < rects[3].left(),
        "{range:?}"
    );
    // Back and forward sit closer together than the other controls, as a pair.
    assert!(
        (rects[2].left() - rects[1].right() - toolbar::ARROW_GAP).abs() < 0.5,
        "{rects:?}"
    );
    // New booking sits at the right end.
    assert!(SIZE.x - rects[8].right() < 20.0, "{:?}", rects[8]);
}

/// Width of the content area in the window's default size: 1200 less the sidebar and the page's margins, plus the 8-pt
/// margin of the test harness on each side.
const DEFAULT_CONTENT: f32 = 1200.0 - crate::style::SIDEBAR_WIDTH - 48.0 + 16.0;

// The longest day labels: the longest weekday in the longest month on a two-digit day.
#[rstest::rstest]
#[case::german("de", date(2027, 9, 30), "Donnerstag, 30. September 2027")]
#[case::english("en", date(2027, 9, 29), "Wednesday 29 September 2027")]
fn the_toolbar_fits_one_row_in_the_default_window_with_the_longest_day(
    #[case] locale: &str,
    #[case] day: Date,
    #[case] label: &str,
) {
    rust_i18n::set_locale(locale);
    let mut fixture = Fixture::new();
    fixture.state = State::new(CalendarMode::Day, HourSpan::default(), MonthWeeks::default(), day);
    let mut harness = Harness::builder()
        .with_size(vec2(DEFAULT_CONTENT, 700.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let data = CalendarData {
                    studios: &fixture.studios,
                    booking_types: &fixture.types,
                    bookings: &fixture.bookings,
                    hidden: None,
                };
                show(ui, &mut fixture.state, fixture.scope, &data, fixture.now, true);
            },
            fixture,
        );
    harness.run();
    harness.get_by_label(label);

    let buttons = if locale == "de" { TOOLBAR } else { TOOLBAR_EN };
    eprintln!(
        "MEASURE {locale} {:?} {:?}",
        buttons.map(|b| rect_of(&harness, Role::Button, b)),
        harness.get_by_label(label).rect()
    );
    let rows: Vec<f32> = buttons
        .map(|button| rect_of(&harness, Role::Button, button).center().y)
        .into();

    assert!(rows.iter().all(|y| (y - rows[0]).abs() < 1.0), "{rows:?}");
    for label in if locale == "de" {
        ["Tag", "Woche", "Monat"]
    } else {
        ["Day", "Week", "Month"]
    } {
        assert_eq!(painted(&harness, label).len(), 1, "the mode's label {label} is cut");
    }
}

#[test]
fn the_toolbar_wraps_when_narrow_and_keeps_every_button() {
    rust_i18n::set_locale("de");
    let mut harness = Harness::builder()
        .with_size(vec2(500.0, 700.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let data = CalendarData {
                    studios: &fixture.studios,
                    booking_types: &fixture.types,
                    bookings: &fixture.bookings,
                    hidden: None,
                };
                show(ui, &mut fixture.state, fixture.scope, &data, fixture.now, true);
            },
            Fixture::new(),
        );
    harness.run();

    let rects: Vec<Rect> = TOOLBAR.map(|label| rect_of(&harness, Role::Button, label)).into();

    for rect in &rects {
        assert!(rect.right() <= 500.0, "{rect:?}");
    }
    assert!(rects[6].top() > rects[0].bottom(), "no second row: {rects:?}");
}

#[rstest::rstest]
#[case::previous(&["Zurück"], "KW 50 · 7.–13. Dez. 2026", date(2026, 12, 7))]
#[case::next_twice(&["Weiter", "Weiter"], "KW 53 · 28. Dez. 2026 – 3. Jan. 2027", date(2026, 12, 28))]
#[case::back_to_today(&["Weiter", "Heute"], "KW 51 · 14.–20. Dez. 2026", TODAY)]
fn the_arrows_and_today_move_the_week_and_its_range(
    #[case] clicks: &[&str],
    #[case] label: &str,
    #[case] monday: Date,
) {
    let mut harness = Fixture::new().harness("de");

    for button in clicks {
        click(&mut harness, button);
    }

    harness.get_by_label(label);
    let expected = CalendarView::new(CalendarMode::Week, monday).range();
    assert_eq!(harness.state().output.unwrap().range, expected);
}

#[test]
fn the_mode_control_switches_between_day_and_week() {
    let mut harness = Fixture::new().scope(Scope::Studio(id(1))).harness("en");

    click(&mut harness, "Day");

    harness.get_by_label("Monday 14 December 2026");
    assert_eq!(harness.state().state.mode(), CalendarMode::Day);
    assert_eq!(harness.state().output.unwrap().range, oh3_core::day_range(TODAY));
    assert!(harness.query_by_label("Tue 15 Dec").is_none(), "one day only");
    harness.get_by_role_and_label(Role::Label, "Mon 14 Dec");

    click(&mut harness, "Week");

    harness.get_by_label("Week 51 · 14–20 Dec 2026");
    assert_eq!(harness.state().state.mode(), CalendarMode::Week);
}

#[test]
fn new_booking_reports_its_action() {
    let mut harness = Fixture::new().harness("de");

    click(&mut harness, "Neuer Termin");

    assert_eq!(harness.state().actions, [CalendarAction::NewBooking]);
}

#[test]
fn without_studios_the_body_says_to_add_one_and_new_booking_is_disabled() {
    let harness = Fixture::new().studios(Vec::new()).harness("de");

    let hint = harness.get_by_label("Lege zuerst ein Studio an").rect();
    let new = harness.get_by_role_and_label(Role::Button, "Neuer Termin");

    assert!(new.accesskit_node().is_disabled());
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    assert!(hint.top() >= monday.bottom(), "{hint:?} not in the body");
    assert!(
        (hint.center().x - f32::midpoint(crate::style::TIME_AXIS_WIDTH, SIZE.x)).abs() < 10.0,
        "{hint:?}"
    );
}

#[test]
fn without_studios_new_booking_reports_nothing() {
    let mut harness = Fixture::new().studios(Vec::new()).harness("de");

    click(&mut harness, "Neuer Termin");

    assert_eq!(harness.state().actions, []);
}

#[test]
fn with_studios_there_is_no_hint() {
    let harness = Fixture::new().harness("de");

    assert!(harness.query_by_label("Lege zuerst ein Studio an").is_none());
    assert!(
        !harness
            .get_by_role_and_label(Role::Button, "Neuer Termin")
            .accesskit_node()
            .is_disabled()
    );
}

#[rstest::rstest]
#[case::exact_minute("2026-12-14T10:30:00Z", 60_000)]
#[case::past_seconds("2026-12-14T10:30:15.5Z", 44_500)]
#[case::last_second("2026-12-14T10:30:59Z", 1_000)]
fn the_next_repaint_is_at_the_next_full_minute(#[case] now: &str, #[case] millis: u64) {
    assert_eq!(until_next_minute(now.parse().unwrap()), Duration::from_millis(millis));
}

#[test]
fn the_calendar_asks_for_a_repaint_at_the_next_full_minute() {
    let mut fixture = Fixture::new();
    fixture.now = "2026-12-14T10:30:15Z".parse().unwrap();

    let harness = fixture.harness("de");

    let delay = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert_eq!(delay, Duration::from_secs(45));
}
