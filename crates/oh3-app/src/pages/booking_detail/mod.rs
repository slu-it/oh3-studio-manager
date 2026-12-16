//! A booking's page: its data, its entries, and the day view of all studios around them. The whole page scrolls where the
//! window is too low for it.

mod entries;
mod facts;
mod link;

use egui::{Popup, Rect, ScrollArea, Ui, UiBuilder, vec2};
use oh3_core::{Booking, BookingId, Page};
use rust_i18n::t;

use self::entries::Asked;
use super::PageContext;
use crate::app::booking_entries::around_booking;
use crate::app::directory::Directory;
use crate::calendar::{self, CalendarAction, CalendarData, CalendarOutput, Scope};
use crate::style::{MIN_DAY_VIEW, MIN_TOUCH};
use crate::widgets::customer_picker::name_of;

/// Draws the page of the booking `id`; nothing if it is not in the app's list. That cannot happen, because the app calls
/// [`oh3_core::Navigation::bookings_changed`] with every new list and opens no other.
pub(crate) fn show(ui: &mut Ui, cx: &mut PageContext<'_>, id: BookingId) {
    let directory = cx.directory;
    let Some(summary) = directory.booking(id) else {
        return;
    };
    let booking = &summary.booking;
    // A click beside an open list closes it and is none on the day view under it. Read before that closes the list.
    let list_open = Popup::is_any_open(ui.ctx());
    let room = ui.available_height();
    // A solid scroll bar takes its own room right of the page; egui's default floating one lies over the day view's.
    let floating = std::mem::replace(&mut ui.spacing_mut().scroll, egui::style::ScrollStyle::solid());
    let area = ScrollArea::vertical().id_salt(("booking page", id)).auto_shrink(false);
    area.show(ui, |ui| {
        ui.spacing_mut().scroll = floating;
        let top = ui.cursor().top();
        if super::back_button(ui, &t!("nav.bookings")) {
            cx.navigation.go(Page::Bookings);
        }
        super::header(ui, &title(booking, directory), None, |_| {});
        facts::show(ui, booking, directory, cx.dialogs);
        let asked = entries::show(ui, cx, summary);
        let left = room - (ui.cursor().top() - top);
        let mut shown = day_view(ui, cx, booking, left);
        if list_open {
            shown.action = None;
        }
        match asked {
            Some(Asked::NewEntry) => shown.action = Some(CalendarAction::NewEntry),
            Some(Asked::Calendar) => {
                cx.calendars.overview.show_day(booking.day);
                cx.navigation.go(Page::Overview);
            }
            None => {}
        }
        cx.calendar_output = Some(shown);
    });
}

/// The day view of all studios on the day of `booking`, with the zoom above it, `height` tall but with a grid of at least
/// [`MIN_DAY_VIEW`]. Returns what it showed and what the user asked of it.
fn day_view(ui: &mut Ui, cx: &mut PageContext<'_>, booking: &Booking, height: f32) -> CalendarOutput {
    let least = MIN_TOUCH + ui.spacing().item_spacing.y + MIN_DAY_VIEW;
    let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height.max(least)));
    let entries = around_booking(booking.id, cx.entries, cx.booking_entries);
    let data = CalendarData {
        entries: &entries,
        booking: Some(booking.id),
        ..cx.calendar_data()
    };
    let state = &mut cx.calendars.booking;
    state.set_date(booking.day);
    let shortcuts = !cx.dialogs.is_open();
    let shown = ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        calendar::show(ui, state, Scope::Booking(booking.id), &data, cx.now, shortcuts)
    });
    shown.inner
}

/// What the page is called: the booking's title, else the name of its customer.
fn title(booking: &Booking, directory: &Directory) -> String {
    let title = booking.details.title();
    if title.is_empty() {
        name_of(directory, Some(booking.customer))
    } else {
        title.to_owned()
    }
}

#[cfg(test)]
mod tests;
