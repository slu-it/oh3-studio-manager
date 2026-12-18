//! Helpers the view tests share: the app harness, studio fixtures, queries that tell the sidebar from the content
//! area, painted-shape queries and the common interactions.

use crate::app::OH3App;
use crate::store::{FakeWorker, SavedId, Store, StoreEvent};
use crate::style::SIDEBAR_WIDTH;
use egui::Pos2;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable};
use egui_kittest::{Harness, Node};
use oh3_core::{EntryType, EntryTypeId, Studio, StudioId, StudioName, TypeFields, TypeName};

/// A valid studio name.
pub(crate) fn name(text: &str) -> StudioName {
    StudioName::parse(text).unwrap()
}

/// A fixed studio id made from a small number, so tests stay readable.
pub(crate) fn id(n: u128) -> StudioId {
    StudioId(uuid::Uuid::from_u128(n))
}

/// A studio with the fixed id `n` and a valid `name`.
pub(crate) fn studio(n: u128, text: &str) -> Studio {
    Studio {
        id: id(n),
        name: name(text),
        color: oh3_core::StudioColor::default(),
    }
}

/// A fixed customer id made from a small number.
pub(crate) const fn customer_id(n: u128) -> oh3_core::CustomerId {
    oh3_core::CustomerId(uuid::Uuid::from_u128(n))
}

/// A fixed booking id made from a small number.
pub(crate) const fn booking_id(n: u128) -> oh3_core::BookingId {
    oh3_core::BookingId(uuid::Uuid::from_u128(n))
}

/// A fixed entry id made from a small number.
pub(crate) const fn entry_id(n: u128) -> oh3_core::EntryId {
    oh3_core::EntryId(uuid::Uuid::from_u128(n))
}

/// The customer with the fixed id `n`, not archived; `email` and `phone` may be empty. Panics on invalid data.
pub(crate) fn customer(n: u128, name: &str, email: &str, phone: &str) -> oh3_core::Customer {
    let raw = oh3_core::RawCustomer {
        name: name.to_owned(),
        email: email.to_owned(),
        phone: phone.to_owned(),
        notes: String::new(),
    };
    oh3_core::Customer {
        id: customer_id(n),
        details: oh3_core::CustomerDetails::parse(&raw).unwrap(),
        archived: false,
    }
}

/// The confirmed, unpaid booking with the fixed id `n` of the customer with the fixed id `customer` on `day`, without
/// entries.
pub(crate) fn booking(n: u128, customer: u128, day: jiff::civil::Date) -> oh3_core::BookingSummary {
    oh3_core::BookingSummary {
        booking: oh3_core::Booking {
            id: oh3_core::BookingId(uuid::Uuid::from_u128(n)),
            customer: customer_id(customer),
            day,
            status: oh3_core::BookingStatus::Confirmed,
            paid: false,
            details: oh3_core::BookingInfo::default(),
        },
        entries: Vec::new(),
    }
}

/// The booking `n` of customer `customer` on `day` with `status`, `title` and `people` (empty: unknown), without
/// entries. Panics on invalid data.
pub(crate) fn booked(
    n: u128,
    customer: u128,
    day: jiff::civil::Date,
    status: oh3_core::BookingStatus,
    title: &str,
    people: &str,
) -> oh3_core::BookingSummary {
    let mut summary = booking(n, customer, day);
    summary.booking.status = status;
    summary.booking.details = oh3_core::BookingInfo::parse(&oh3_core::RawBooking {
        title: title.to_owned(),
        note: String::new(),
        people: people.to_owned(),
    })
    .unwrap();
    summary
}

/// `summary` with one more entry in the studio `studio` from `from` to `to` o'clock on its day.
pub(crate) fn with_entry(
    mut summary: oh3_core::BookingSummary,
    studio: u128,
    from: u8,
    to: u8,
) -> oh3_core::BookingSummary {
    let day = summary.booking.day;
    let time = |hour| oh3_core::at(day, oh3_core::Quarter::from_hm(hour, 0).unwrap());
    let n = u128::try_from(summary.entries.len()).unwrap() + 1;
    summary.entries.push(oh3_core::BookedEntry {
        id: oh3_core::EntryId(uuid::Uuid::from_u128(n)),
        studio: id(studio),
        time: oh3_core::TimeRange::new(time(from), time(to)).unwrap(),
    });
    summary
}

/// What the worker answers a successful save of some entry with; the sheet closes whichever entry it was.
pub(crate) fn saved_entry() -> SavedId {
    SavedId::Entry(oh3_core::EntryId(uuid::Uuid::from_u128(1)))
}

/// A fixed entry type id made from a small number.
pub(crate) fn type_id(n: u128) -> EntryTypeId {
    EntryTypeId(uuid::Uuid::from_u128(n))
}

/// A valid entry type name.
pub(crate) fn type_name(text: &str) -> TypeName {
    TypeName::parse(text).unwrap()
}

/// What a new or edited entry type is saved with: a valid name, `pattern` and whether it needs a person.
pub(crate) fn type_fields(text: &str, pattern: oh3_core::TypePattern, needs_person: bool) -> TypeFields {
    TypeFields {
        name: type_name(text),
        pattern,
        needs_person,
    }
}

/// An entry type with the fixed id `n`, a valid `name` and `pattern`.
pub(crate) fn kind(n: u128, text: &str, pattern: oh3_core::TypePattern) -> EntryType {
    EntryType {
        id: type_id(n),
        name: type_name(text),
        pattern,
        needs_person: false,
    }
}

/// [`studio`] in `color`.
pub(crate) fn coloured(n: u128, text: &str, color: oh3_core::StudioColor) -> Studio {
    Studio {
        color,
        ..studio(n, text)
    }
}

/// The buttons labelled `label` in the sidebar, the left `SIDEBAR_WIDTH` points of the window. The content area can
/// hold buttons of the same names (the Studios page lists the studios and has an add row), so a query over the
/// whole window cannot tell them apart. The Overview's row is also found by its bare name while unpaid bookings add
/// their count to it ("Übersicht, 3 offen").
pub(crate) fn sidebar_buttons<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Vec<Node<'h>> {
    let counted = matches!(label, "Übersicht" | "Overview");
    harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.rect().center().x < SIDEBAR_WIDTH)
        .filter(|node| {
            let name = node.accesskit_node().label().unwrap_or_default();
            name == label || (counted && name.strip_prefix(label).is_some_and(|rest| rest.starts_with(", ")))
        })
        .collect()
}

/// The buttons labelled `label` in the content area, right of the sidebar.
pub(crate) fn content_buttons<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Vec<Node<'h>> {
    harness
        .query_all_by_role_and_label(Role::Button, label)
        .filter(|node| node.rect().center().x >= SIDEBAR_WIDTH)
        .collect()
}

/// The one button labelled `label` in the sidebar.
pub(crate) fn sidebar_button<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Node<'h> {
    let mut found = sidebar_buttons(harness, label);
    assert_eq!(found.len(), 1, "sidebar buttons labelled {label}");
    found.remove(0)
}

/// The `index`th button labelled `label` in the content area, for labels that occur more than once ("System" is on
/// the language and on the theme control); panics naming the missing button.
pub(crate) fn nth_content_button<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str, index: usize) -> Node<'h> {
    let mut found = content_buttons(harness, label);
    assert!(
        index < found.len(),
        "no button {label} #{index} in the content area ({} found)",
        found.len()
    );
    found.remove(index)
}

/// The one button labelled `label` in the content area.
pub(crate) fn content_button<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Node<'h> {
    let mut found = content_buttons(harness, label);
    assert_eq!(found.len(), 1, "content buttons labelled {label}");
    found.remove(0)
}

/// A view-test harness on `app` (800 × 600 points), styled the way `main` styles the window.
pub(crate) fn test_harness(app: OH3App) -> Harness<'static, OH3App> {
    Harness::builder()
        .with_context_setup(crate::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app)
}

/// The default settings with the Overview in the Week view, as most tests were written for it.
pub(crate) fn week_settings() -> crate::settings::Settings {
    let mut settings = crate::settings::Settings::default();
    settings.overview.mode = oh3_core::CalendarMode::Week;
    settings
}

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
/// The app with the touch style as `main` applies it, and `studios` confirmed.
pub(crate) fn harness_with(locale: &str, studios: Vec<Studio>) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store).with_settings(week_settings(), oh3_core::Language::German);
    let mut harness = test_harness(app);
    worker.emit(StoreEvent::Studios(studios));
    harness.run();
    // The Overview's calendar asked for its week's entries; tests count only the commands they cause.
    worker.commands();
    (harness, worker)
}

/// Every shape painted in the last frame, nested shape lists flattened.
pub(crate) fn shapes<S>(harness: &Harness<'static, S>) -> Vec<egui::Shape> {
    fn flatten(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| flatten(shape, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        flatten(&clipped.shape, &mut out);
    }
    out
}

/// The rects painted filled with `fill` in the last frame, with their corner radii.
pub(crate) fn filled<S>(harness: &Harness<'static, S>, fill: egui::Color32) -> Vec<(egui::Rect, egui::CornerRadius)> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(rect) if rect.fill == fill => Some((rect.rect, rect.corner_radius)),
            _ => None,
        })
        .collect()
}

/// The circles painted filled with `fill` in the last frame: their centres and diameters.
pub(crate) fn filled_circles<S>(harness: &Harness<'static, S>, fill: egui::Color32) -> Vec<(egui::Pos2, f32)> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Circle(circle) if circle.fill == fill => Some((circle.center, 2.0 * circle.radius)),
            _ => None,
        })
        .collect()
}

/// [`filled`] without the corner radii.
pub(crate) fn filled_rects<S>(harness: &Harness<'static, S>, fill: egui::Color32) -> Vec<egui::Rect> {
    filled(harness, fill).into_iter().map(|(rect, _)| rect).collect()
}

/// The opacity the text `text` was painted with in the last frame: the largest alpha of its glyphs' vertices (egui
/// scales the colours of what a disabled `Ui` paints).
pub(crate) fn opacity_of<S>(harness: &Harness<'static, S>, text: &str) -> f32 {
    let shapes: Vec<_> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => shape
                .galley
                .rows
                .iter()
                .flat_map(|row| row.row.visuals.mesh.vertices.iter().map(|vertex| vertex.color.a()))
                .max()
                .map(|alpha| f32::from(alpha) / 255.0),
            _ => None,
        })
        .collect();
    assert_eq!(shapes.len(), 1, "{text:?} painted {shapes:?}");
    shapes[0]
}

/// How far the middle of the row `text` (the only one painted so in the last frame) is below the middle of `field`, and how
/// far the text cursor's is, in points.
pub(crate) fn below_the_middle<S>(harness: &Harness<'static, S>, field: egui::Rect, text: &str) -> (f32, f32) {
    let rows: Vec<egui::Rect> = shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.galley.rect.translate(shape.pos.to_vec2()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 1, "{text:?} painted at {rows:?}");
    let ime = harness.output().platform_output.ime;
    let cursor = ime.expect("no text field has the focus").cursor_rect;
    let middle = field.center().y;
    (rows[0].center().y - middle, cursor.center().y - middle)
}

/// Clicks the only button labelled `label` (anywhere in the window) and runs a frame.
pub(crate) fn click_button<S>(harness: &mut Harness<'static, S>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}

/// Clicks the sidebar's button labelled `label`, then runs a frame.
pub(crate) fn click_sidebar(harness: &mut Harness<'static, OH3App>, label: &str) {
    sidebar_button(harness, label).click();
    harness.run();
}

/// Clicks the content area's button labelled `label`, then runs a frame.
pub(crate) fn click_content(harness: &mut Harness<'static, OH3App>, label: &str) {
    content_button(harness, label).click();
    harness.run();
}

/// Clicks the button labelled `label`: the sidebar's when there is exactly one, else the only one in the window.
pub(crate) fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    let mut sidebar = sidebar_buttons(harness, label);
    if sidebar.len() == 1 {
        sidebar.remove(0).click();
    } else {
        harness.get_by_role_and_label(Role::Button, label).click();
    }
    harness.run();
}

/// Whether a node labelled `label` is in the window.
pub(crate) fn has<S>(harness: &Harness<'static, S>, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

/// The page's title (the only heading in the window).
pub(crate) fn heading<S>(harness: &Harness<'static, S>) -> String {
    harness
        .get_by_role(Role::Heading)
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

/// Presses `key` and runs a frame.
pub(crate) fn press<S>(harness: &mut Harness<'static, S>, key: egui::Key) {
    harness.key_press(key);
    harness.run();
}

/// Types `text` into the only text input and runs a frame.
pub(crate) fn type_text<S>(harness: &mut Harness<'static, S>, text: &str) {
    harness.get_by_role(Role::TextInput).type_text(text);
    harness.run();
}

pub(crate) fn pointer_button<S>(harness: &mut Harness<'static, S>, pos: Pos2, pressed: bool) {
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
}

/// Moves the pointer to `pos` in a few steps, as a real pointer would.
pub(crate) fn move_to<S>(harness: &mut Harness<'static, S>, pos: Pos2) {
    let start = harness.ctx.input(|i| i.pointer.latest_pos()).unwrap_or(pos);
    for step in 1..=4u8 {
        harness.hover_at(start.lerp(pos, f32::from(step) / 4.0));
        harness.run();
    }
}

/// Presses the primary button at `from` and moves to `to` without releasing.
pub(crate) fn press_and_move<S>(harness: &mut Harness<'static, S>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.run();
    pointer_button(harness, from, true);
    move_to(harness, to);
}

/// Drags from `from` to `to` and releases there.
pub(crate) fn drag<S>(harness: &mut Harness<'static, S>, from: Pos2, to: Pos2) {
    press_and_move(harness, from, to);
    pointer_button(harness, to, false);
}

/// Flips the Overview's filter chip of each of `studios`.
pub(crate) fn flip_chips(harness: &mut Harness<'static, OH3App>, studios: &[&str]) {
    for studio in studios {
        harness.get_by_role_and_label(Role::CheckBox, studio).click();
        harness.run();
    }
}

/// The studios the Overview's filter shows, left to right.
pub(crate) fn shown_studios(harness: &Harness<'static, OH3App>) -> Vec<String> {
    let mut chips: Vec<(f32, String)> = harness
        .query_all_by_role(Role::CheckBox)
        .filter(|chip| chip.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
        .map(|chip| (chip.rect().left(), chip.accesskit_node().label().unwrap_or_default()))
        .collect();
    chips.sort_by(|a, b| a.0.total_cmp(&b.0));
    chips.into_iter().map(|(_, name)| name).collect()
}

/// The centre of the content button labelled `label`.
pub(crate) fn centre(harness: &Harness<'static, OH3App>, label: &str) -> Pos2 {
    content_button(harness, label).rect().center()
}

/// The quarter "HH:MM" names.
pub(crate) fn quarter(text: &str) -> oh3_core::Quarter {
    let (hour, minute) = text.split_once(':').unwrap();
    oh3_core::Quarter::from_hm(hour.parse().unwrap(), minute.parse().unwrap()).unwrap()
}

/// Whether the "Speichern" button of an open sheet is disabled.
pub(crate) fn save_is_disabled<S>(harness: &Harness<'static, S>) -> bool {
    harness
        .get_by_role_and_label(Role::Button, "Speichern")
        .accesskit_node()
        .is_disabled()
}

/// The cursor icon the last frame asked for.
pub(crate) fn cursor<S>(harness: &Harness<'static, S>) -> egui::CursorIcon {
    harness.output().platform_output.cursor_icon
}

/// The accessible name of the widget with the keyboard focus, if any.
// The method path clippy suggests is not general enough over the node's lifetime and does not compile.
#[allow(clippy::redundant_closure_for_method_calls)]
pub(crate) fn focused_name<S>(harness: &Harness<'static, S>) -> Option<String> {
    harness
        .query_by(|node| node.is_focused())
        .map(|node| node.accesskit_node().label().unwrap_or_default())
}

/// The placeholder the text input labelled `label` names for a screen reader; none while it has none.
pub(crate) fn placeholder_of<S>(harness: &Harness<'static, S>, label: &str) -> Option<String> {
    harness
        .get_by_role_and_label(Role::TextInput, label)
        .accesskit_node()
        .placeholder()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// The texts painted inside the text input labelled `label` in the last frame.
pub(crate) fn painted_in_field<S>(harness: &Harness<'static, S>, label: &str) -> Vec<String> {
    let field = harness.get_by_role_and_label(Role::TextInput, label).rect();
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if field.contains(text.pos) => {
                Some(text.galley.text().to_owned()).filter(|text| !text.is_empty())
            }
            _ => None,
        })
        .collect()
}
