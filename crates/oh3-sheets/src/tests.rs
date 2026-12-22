//! View tests of the sheet and the dialog, on a bare [`Dialogs`] with a recording `send`.

use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::TypePattern;
use oh3_core::{BreakLength, EntryDraft, PeopleWorking, Planning, StudioColor};
use oh3_ui::style;
use oh3_ui::test_support::studio;

pub(super) struct Fixture {
    pub(super) dialogs: Dialogs,
    /// The commands sent, except the count requests.
    pub(super) sent: Vec<StoreCommand>,
    /// What the dialogs asked the worker to count, in order.
    pub(super) counted: Vec<CountOf>,
    /// The entry count the app last reported.
    pub(super) count: Option<(CountOf, u64)>,
    /// The entry types the app confirmed.
    pub(super) types: Vec<EntryType>,
    /// The studios the app confirmed.
    pub(super) studios: Vec<Studio>,
    /// The entries of the app's watch.
    pub(super) entries: Vec<CalendarEntry>,
    /// The customers the app confirmed.
    pub(super) directory: Directory,
    /// What the app last heard a customer still has from today on.
    pub(super) upcoming: Option<(CustomerId, Upcoming)>,
    /// The customers the dialogs asked the worker to check, with the day.
    pub(super) checked: Vec<(CustomerId, Date)>,
    /// How many people work and the break, as the app last heard.
    pub(super) planning: Option<Planning>,
}

/// `people` working with the break of 15 minutes the staffing examples were written for.
pub(super) fn working(people: u8) -> Planning {
    Planning {
        people: PeopleWorking::new(people).unwrap(),
        break_length: BreakLength::new(15).unwrap(),
        ..Planning::default()
    }
}

/// The fixture's clock: Monday 14 December 2026, 13:00 in Berlin.
pub(super) const NOW: &str = "2026-12-14T12:00:00Z";

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
pub(super) fn harness(locale: &str, open: impl FnOnce(&mut Dialogs)) -> Harness<'static, Fixture> {
    harness_sized(locale, egui::vec2(800.0, 600.0), open)
}

pub(super) fn harness_sized(
    locale: &str,
    size: egui::Vec2,
    open: impl FnOnce(&mut Dialogs),
) -> Harness<'static, Fixture> {
    harness_with(locale, size, open, |_| {})
}

/// [`harness_sized`] after `setup` changed what the app confirmed (the fixture's lists), before the first frame.
pub(super) fn harness_with(
    locale: &str,
    size: egui::Vec2,
    open: impl FnOnce(&mut Dialogs),
    setup: impl FnOnce(&mut Fixture),
) -> Harness<'static, Fixture> {
    rust_i18n::set_locale(locale);
    let mut dialogs = Dialogs::default();
    open(&mut dialogs);
    let mut fixture = Fixture {
        dialogs,
        sent: Vec::new(),
        counted: Vec::new(),
        count: None,
        types: Vec::new(),
        studios: Vec::new(),
        entries: Vec::new(),
        directory: Directory::default(),
        upcoming: None,
        checked: Vec::new(),
        planning: None,
    };
    setup(&mut fixture);
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let Fixture {
                    dialogs,
                    sent,
                    counted,
                    count,
                    types,
                    studios,
                    entries,
                    directory,
                    upcoming,
                    checked,
                    planning,
                } = fixture;
                let known = Known {
                    studios,
                    entry_types: types,
                    entries,
                    directory,
                    customer_upcoming: *upcoming,
                    today: jiff::civil::date(2026, 12, 14),
                    planning: *planning,
                    now: NOW.parse().unwrap(),
                };
                dialogs.show(ui.ctx(), *count, &known, |command| match command {
                    StoreCommand::CountEntries(of) => counted.push(of),
                    StoreCommand::CheckCustomer(id, day) => checked.push((id, day)),
                    other => sent.push(other),
                });
            },
            fixture,
        );
    harness.run();
    harness
}

pub(super) fn new_sheet() -> Harness<'static, Fixture> {
    harness("de", Dialogs::open_new)
}

pub(super) fn is_open(harness: &Harness<'static, Fixture>, title: &str) -> bool {
    harness.query_by_label(title).is_some()
}

pub(super) fn field_text(harness: &Harness<'static, Fixture>) -> String {
    harness.get_by_role(Role::TextInput).value().unwrap_or_default()
}

/// Opens one sheet or dialog on the dialogs, given a studio and an entry type to open it for.
type Opener = fn(&mut Dialogs, &Studio, &EntryType);

#[test]
fn dialogs_are_open_from_the_moment_any_sheet_or_dialog_is_asked_for() {
    let kind = oh3_ui::test_support::kind(1, "Event", TypePattern::Plain);
    let openers: [(&str, Opener); 14] = [
        ("new studio sheet", |d, _, _| d.open_new()),
        ("edit studio sheet", |d, studio, _| d.open_edit(studio)),
        ("new type sheet", |d, _, _| d.open_new_type()),
        ("delete studio dialog", |d, studio, _| d.ask_delete(studio)),
        ("delete type dialog", |d, _, kind| d.ask_delete_type(kind)),
        ("new entry sheet", |d, _, _| {
            d.open_new_entry(EntryDraft::new_at(
                None,
                jiff::civil::date(2026, 12, 14),
                oh3_core::Quarter::END_OF_DAY,
            ));
        }),
        ("edit entry sheet", |d, _, _| {
            d.open_edit_entry(&entry_sheet::tests::entry(1, 1, "10:00", "11:00", "Shooting"));
        }),
        ("new customer sheet", |d, _, _| d.open_new_customer()),
        ("edit customer sheet", |d, _, _| {
            d.open_edit_customer(&oh3_ui::test_support::customer(1, "Anna", "", ""));
        }),
        ("delete customer dialog", |d, _, _| {
            d.ask_delete_customer(&oh3_ui::test_support::customer(1, "Anna", "", ""));
        }),
        ("new booking sheet", |d, _, _| {
            d.open_new_booking(jiff::civil::date(2026, 12, 14));
        }),
        ("edit booking sheet", |d, _, _| {
            let summary = oh3_ui::test_support::booked(
                1,
                1,
                jiff::civil::date(2026, 12, 14),
                oh3_core::BookingStatus::Confirmed,
                "",
                "",
            );
            d.open_edit_booking(&summary);
        }),
        ("delete booking dialog", |d, _, _| {
            let summary = oh3_ui::test_support::booked(
                1,
                1,
                jiff::civil::date(2026, 12, 14),
                oh3_core::BookingStatus::Confirmed,
                "",
                "",
            );
            d.ask_delete_booking(&summary, &Directory::default());
        }),
        ("delete entry dialog", |d, _, _| {
            d.ask_delete_entry(entry_sheet::DeleteRequest {
                id: entry_sheet::tests::entry(1, 1, "10:00", "11:00", "").id,
                label: "Shooting".to_owned(),
                date: jiff::civil::date(2026, 12, 14),
            });
        }),
    ];
    assert!(!Dialogs::default().is_open(), "nothing asked for");

    for (name, open) in openers {
        let mut dialogs = Dialogs::default();
        open(&mut dialogs, &studio(1, "A"), &kind);
        assert!(dialogs.is_open(), "{name}");
    }
}

/// Studio A (7) in `color`.
pub(super) fn studio_in(color: StudioColor) -> oh3_core::Studio {
    oh3_core::Studio {
        color,
        ..studio(7, "Studio A")
    }
}

/// The swatches' accessible names, in focus order.
pub(super) fn swatch_names(harness: &Harness<'static, Fixture>) -> Vec<String> {
    harness
        .query_all_by_role(Role::RadioButton)
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect()
}

/// The accessible name of the widget with the keyboard focus.
// The method path clippy suggests is not general enough over the node's lifetime and does not compile.
#[allow(clippy::redundant_closure_for_method_calls)]
pub(super) fn focused(harness: &Harness<'static, Fixture>) -> Option<String> {
    harness
        .query_by(|node| node.is_focused())
        .map(|node| node.accesskit_node().label().unwrap_or_default())
}

/// Asserts that no two of the named rects overlap.
pub(super) fn assert_disjoint(rects: &[(&str, egui::Rect)]) {
    for (i, (a_name, a)) in rects.iter().enumerate() {
        for (b_name, b) in &rects[i + 1..] {
            assert!(!a.intersects(*b), "{a_name} {a:?} overlaps {b_name} {b:?}");
        }
    }
}

/// Asserts that the buttons sit right-aligned in one row under `above`, inside `[left, right]`, Cancel left of the action.
pub(super) fn assert_button_row(cancel: egui::Rect, action: egui::Rect, above: egui::Rect, left: f32, right: f32) {
    assert!(
        above.bottom() <= cancel.top() && above.bottom() <= action.top(),
        "row not below {above:?}"
    );
    assert!(cancel.right() < action.left(), "Cancel {cancel:?}, action {action:?}");
    assert!((action.right() - right).abs() < 1.0, "action {action:?} not at {right}");
    assert!(cancel.left() >= left, "Cancel {cancel:?} left of {left}");
    assert!((cancel.center().y - action.center().y).abs() < 1.0, "not in one row");
}
