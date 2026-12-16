//! "Link entry": the button, and the list it opens of the day's entries that are in no booking yet.

use egui::accesskit::Role;
use egui::containers::scroll_area::State as ScrollState;
use egui::style::ScrollStyle;
use egui::{Id, IdSalt, Popup, PopupCloseBehavior, RichText, ScrollArea, Sense, Ui, WidgetInfo, vec2};
use egui_phosphor::regular::LINK_SIMPLE;
use jiff::civil::Date;
use oh3_core::{Booking, CalendarEntry, EntryId, EntryLink, clip_to_day, local};
use rust_i18n::t;

use crate::calendar::block::main_text;
use crate::calendar::format;
use crate::pages::{PageContext, placed_action};
use crate::style::{HIGHLIGHT_INSET, MIN_TOUCH, keep_focus_in_view};
use crate::widgets::customer_picker::name_of;
use crate::widgets::list_row::{highlight, two_lines};

/// Width of the list: it fits beside the sidebar in the narrowest window, 800 wide.
const WIDTH: f32 = 420.0;
/// The most rows in view; the others are scrolled to.
const MAX_ROWS: f32 = 6.0;

/// The entries of `entries` that can become part of a booking on `day`: those on their own that begin on it, by start.
fn candidates(entries: &[CalendarEntry], day: Date) -> Vec<&CalendarEntry> {
    let alone = |entry: &&CalendarEntry| matches!(entry.link, EntryLink::Standalone(_));
    let mut found: Vec<&CalendarEntry> = entries
        .iter()
        .filter(alone)
        .filter(|entry| local(entry.time.start()).0 == day)
        .collect();
    found.sort_by_key(|entry| (entry.time.start(), entry.id));
    found
}

/// What the row of `entry` says: "10:00–12:00 Studio 1: Shooting", its title or else its customer after the colon; and, if
/// it is for another customer than `booking`, which replaces them, "so far Meier", else nothing.
fn texts(entry: &CalendarEntry, booking: &Booking, cx: &PageContext<'_>) -> (String, String) {
    let studio = cx.studios.iter().find(|studio| studio.id == entry.studio);
    let studio = studio.map_or_else(|| t!("entry.studio_none"), |studio| studio.name.as_str().into());
    let (start, end) = clip_to_day(&entry.time, booking.day).unwrap_or_default();
    let mut text = format!("{} {studio}", format::time_span(start, end));
    if let Some(main) = main_text(entry.details.title(), entry.link, cx.directory) {
        text.push_str(": ");
        text.push_str(main);
    }
    let so_far = match entry.link {
        EntryLink::Standalone(Some(customer)) if customer != booking.customer => {
            t!("booking.link_so_far", name = name_of(cx.directory, Some(customer))).into_owned()
        }
        EntryLink::Standalone(_) | EntryLink::Booking(_) => String::new(),
    };
    (text, so_far)
}

/// Draws the button under the id `id`, which opens and closes the list below it. A click on an entry, Escape and a click
/// beside it close it.
/// Returns the entry the user picked this frame.
pub(super) fn button(ui: &mut Ui, id: Id, cx: &PageContext<'_>, booking: &Booking) -> Option<EntryId> {
    let button = placed_action(ui, id, true, LINK_SIMPLE, &t!("booking.link_entry"));
    let id = Popup::default_response_id(&button);
    let was_open = Popup::is_id_open(ui.ctx(), id);
    let found = candidates(cx.entries, booking.day);
    let mut picked = None;
    Popup::from_toggle_button_response(&button)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(WIDTH);
            if found.is_empty() {
                let text = if cx.entries_known {
                    t!("booking.link_none")
                } else {
                    t!("booking.link_unknown")
                };
                ui.label(RichText::new(text).weak());
                return;
            }
            picked = list(ui, id, !was_open, &found, |entry| texts(entry, booking, cx));
            if picked.is_some() {
                ui.close();
            }
        });
    // The keyboard goes on from the button, unless the user went on to something else.
    if was_open && !Popup::is_id_open(ui.ctx(), id) {
        let focused = ui.memory(egui::Memory::focused);
        if focused.is_none_or(|focused| found.iter().any(|entry| focused == row_id(id, entry.id))) {
            button.request_focus();
        }
    }
    picked
}

/// The id of the row of `entry` in the list `list`: by the entry, so that a press means the one it began on.
fn row_id(list: Id, entry: EntryId) -> Id {
    list.with(("entry", entry))
}

/// The rows of `entries` with their `texts`, scrolling when there are many, from the top when the list opens `anew`.
/// Returns the one clicked.
fn list(
    ui: &mut Ui,
    id: Id,
    anew: bool,
    entries: &[&CalendarEntry],
    texts: impl Fn(&CalendarEntry) -> (String, String),
) -> Option<EntryId> {
    ui.spacing_mut().scroll = ScrollStyle::solid();
    ui.spacing_mut().item_spacing.y = 0.0;
    if anew {
        ScrollState::default().store(ui.ctx(), ui.make_persistent_id(IdSalt::new("entries")));
    }
    let height = MAX_ROWS * MIN_TOUCH;
    let area = ScrollArea::vertical().id_salt("entries").max_height(height);
    let mut picked = None;
    area.show(ui, |ui| {
        for entry in entries {
            let (_, rect) = ui.allocate_space(vec2(ui.available_width(), MIN_TOUCH));
            let response = ui.interact(rect, row_id(id, entry.id), Sense::click());
            let (text, so_far) = texts(entry);
            response.widget_info(|| {
                let name = if so_far.is_empty() {
                    text.clone()
                } else {
                    format!("{text}, {so_far}")
                };
                WidgetInfo::labeled(Role::Button, ui.is_enabled(), name)
            });
            keep_focus_in_view(&response);
            if ui.is_rect_visible(rect) {
                highlight(ui, &response, rect.shrink2(HIGHLIGHT_INSET));
                let color = ui.style().interact(&response).text_color();
                two_lines(ui, rect, (&text, color), (&so_far, ui.visuals().weak_text_color()));
            }
            if response.clicked() {
                picked = Some(entry.id);
            }
        }
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{booking_id, customer_id, entry_id, id, quarter};
    use jiff::civil::date;
    use oh3_core::{EntryDetails, TimeRange, at};

    const DAY: Date = date(2026, 12, 18);
    const EVE: Date = date(2026, 12, 17);
    const ALONE: EntryLink = EntryLink::Standalone(None);

    fn entry(n: u128, start: (Date, &str), end: (Date, &str), link: EntryLink) -> CalendarEntry {
        let time = TimeRange::new(at(start.0, quarter(start.1)), at(end.0, quarter(end.1)));
        CalendarEntry {
            id: entry_id(n),
            studio: id(1),
            kind: None,
            time: time.unwrap(),
            link,
            details: EntryDetails::default(),
        }
    }

    #[rstest::rstest]
    #[case::for_nobody(entry(1, (DAY, "10:00"), (DAY, "11:00"), ALONE), true)]
    #[case::for_a_customer(
        entry(1, (DAY, "10:00"), (DAY, "11:00"), EntryLink::Standalone(Some(customer_id(1)))),
        true,
    )]
    #[case::of_a_booking(entry(1, (DAY, "10:00"), (DAY, "11:00"), EntryLink::Booking(booking_id(1))), false)]
    #[case::from_midnight(entry(1, (DAY, "00:00"), (DAY, "01:00"), ALONE), true)]
    #[case::begun_the_day_before(entry(1, (EVE, "23:00"), (DAY, "01:00"), ALONE), false)]
    #[case::of_the_day_before(entry(1, (EVE, "10:00"), (EVE, "11:00"), ALONE), false)]
    fn an_entry_on_its_own_that_begins_on_the_day_can_be_linked(#[case] entry: CalendarEntry, #[case] can: bool) {
        assert_eq!(candidates(&[entry], DAY).len(), usize::from(can));
    }

    #[test]
    fn they_come_by_start_then_id() {
        let at = |n, start| entry(n, (DAY, start), (DAY, "20:00"), ALONE);
        let entries = [at(3, "12:00"), at(2, "09:00"), at(1, "12:00")];

        let found: Vec<EntryId> = candidates(&entries, DAY).iter().map(|entry| entry.id).collect();

        assert_eq!(found, [entry_id(2), entry_id(1), entry_id(3)]);
    }
}
