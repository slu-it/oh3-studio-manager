//! A booking's page: its data, its entries, and the day view of all studios around them. The whole page scrolls where the
//! window is too low for it.

mod entries;
mod facts;
mod link;

use egui::{Checkbox, FontId, Id, Popup, Rect, ScrollArea, Sides, TextStyle, Ui, UiBuilder, vec2};
use egui_phosphor::regular::{PENCIL_SIMPLE, TRASH};
use oh3_core::{Booking, BookingId, BookingStatus, BookingSummary, Page};
use rust_i18n::t;

use self::entries::Asked;
use super::{BookingChange, PageContext, action};
use crate::app::booking_entries::around_booking;
use crate::style::MIN_DAY_VIEW;
use oh3_calendar::{self, CalendarAction, CalendarData, CalendarOutput, Scope};
use oh3_ui::directory::Directory;
use oh3_ui::names::name_of;
use oh3_ui::style::{MIN_TOUCH, button_width, destructive, keep_focus_in_view};
use oh3_ui::widgets::list_row::RowAction;
use oh3_ui::widgets::status_dropdown;

/// The narrowest page, in points, with the title, at least 200 wide, the status, the paid checkbox, Edit and Delete in
/// one row, in German.
const ONE_ROW: f32 = 823.0;

/// Draws the page of the booking `id`; nothing if it is not in the app's list. That cannot happen, because the app calls
/// [`oh3_core::Navigation::bookings_changed`] with every new list and opens no other.
pub(crate) fn show(ui: &mut Ui, cx: &mut PageContext<'_>, id: BookingId) {
    let directory = cx.directory;
    let Some(summary) = directory.booking(id) else {
        return;
    };
    let booking = &summary.booking;
    // A click beside an open list closes it and is none on what lies under it: the facts, the entries and the day view. Read
    // before that closes the list.
    let list_open = Popup::is_any_open(ui.ctx());
    let room = ui.available_height();
    // A solid scroll bar takes its own room right of the page; egui's default floating one lies over the day view's.
    let floating = std::mem::replace(&mut ui.spacing_mut().scroll, egui::style::ScrollStyle::solid());
    let area = ScrollArea::vertical().id_salt(("booking page", id)).auto_shrink(false);
    area.show(ui, |ui| {
        ui.spacing_mut().scroll = floating;
        let top = ui.cursor().top();
        header(ui, cx, summary);
        let customer = facts::show(ui, booking, directory);
        let asked = entries::show(ui, cx, summary);
        let left = room - (ui.cursor().top() - top);
        let mut shown = day_view(ui, cx, booking, left);
        if list_open {
            shown.action = None;
        } else {
            if let Some(customer) = customer {
                cx.navigation.go(Page::Customer(customer));
            }
            match asked {
                Some(Asked::NewEntry) => shown.action = Some(CalendarAction::NewEntry),
                Some(Asked::Calendar) => {
                    let overview = &mut cx.calendars.overview;
                    overview.show_day(booking.day);
                    overview.show_studios(summary.entries.iter().map(|entry| entry.studio));
                    cx.navigation.go(Page::Overview);
                }
                Some(Asked::Entry(entry)) => cx.dialogs.open_edit_entry(&entry),
                None => {}
            }
        }
        cx.calendar_output = Some(shown);
    });
}

/// The way back to the table; then the title, beside it the status, which is saved as soon as another one is picked, and Edit
/// and Delete. In a window too narrow for all of them these two are in the row of the way back.
fn header(ui: &mut Ui, cx: &mut PageContext<'_>, summary: &BookingSummary) {
    let booking = &summary.booking;
    let today = oh3_core::local(cx.now).0;
    let mut asked = None;
    let mut actions = |ui: &mut Ui| {
        // Right to left: the first button added is the rightmost.
        let red = destructive(ui.visuals());
        if action(ui, TRASH, &t!("action.delete"), Some(red)).clicked() {
            asked = Some(RowAction::Delete);
        }
        if action(ui, PENCIL_SIMPLE, &t!("action.edit"), None).clicked() {
            asked = Some(RowAction::Edit);
        }
    };
    // A customer who is not in the lists yet (they are loading) is the list of customers.
    let customer = match cx.navigation.back() {
        Page::Customer(id) => cx
            .directory
            .customer(id)
            .map(|customer| (id, customer.details.name().to_owned())),
        _ => None,
    };
    let to = match (cx.navigation.back(), &customer) {
        (Page::Customer(_), None) => Page::Customers,
        (back, _) => back,
    };
    let back = |ui: &mut Ui| match (to, &customer) {
        (Page::Overview, _) => super::back_button_named(ui, &t!("nav.overview"), &t!("nav.back_overview")),
        (Page::Customer(_), Some((_, name))) => super::back_button(ui, name),
        (Page::Customers, _) => super::back_button(ui, &t!("nav.customers")),
        _ => super::back_button(ui, &t!("nav.bookings")),
    };
    let mut picked = None;
    let mut paid = booking.paid;
    let gap = ui.spacing().item_spacing.x;
    let one_row = ui.available_width() >= ONE_ROW;
    // Beside the status where the page has room for one row, else under it, so that the title keeps its room.
    let width = status_dropdown::WIDTH + gap + if one_row { paid_width(ui) + gap } else { 0.0 };
    let status = |ui: &mut Ui| {
        if one_row {
            picked = status_dropdown_of(ui, booking);
            paid_checkbox(ui, booking.id, &mut paid);
        } else {
            ui.vertical(|ui| {
                picked = status_dropdown_of(ui, booking);
                paid_checkbox(ui, booking.id, &mut paid);
            });
        }
    };
    let title = title(booking, cx.directory);
    let leave = if one_row {
        let leave = back(ui);
        super::header_with(ui, &title, None, (width, status), &mut actions);
        leave
    } else {
        let (leave, ()) = Sides::new().show(
            ui,
            |ui| {
                // The way back gets what Edit and Delete leave, so that a long name is cut (they are added after it, which
                // keeps the order Tab reaches them in).
                let actions = [(TRASH, "action.delete"), (PENCIL_SIMPLE, "action.edit")]
                    .map(|(icon, key)| button_width(ui, &format!("{icon} {}", t!(key))) + gap);
                ui.set_max_width((ui.available_width() - actions.iter().sum::<f32>()).max(MIN_TOUCH));
                back(ui)
            },
            actions,
        );
        super::header_with(ui, &title, None, (width, status), |_| {});
        leave
    };
    if leave {
        cx.navigation.go(to);
    }
    match asked {
        Some(RowAction::Edit) => cx.dialogs.open_edit_booking(summary),
        Some(RowAction::Delete) => cx.dialogs.ask_delete_booking(summary, cx.directory),
        Some(RowAction::Open) | None => {}
    }
    if let Some(status) = picked
        && status != booking.status
        && !cx.dialogs.open_refused_status(summary, status, today, cx.directory)
    {
        cx.booking_change = Some(BookingChange::Status(booking.id, status));
    }
    // Never refused: the flag does not make a booking upcoming (ADR 0016). It overrides a status change of the same
    // frame, which one click cannot make.
    if paid != booking.paid {
        cx.booking_change = Some(BookingChange::Paid(booking.id, paid));
    }
}

/// The status dropdown of `booking`; the status the user picked this frame.
fn status_dropdown_of(ui: &mut Ui, booking: &Booking) -> Option<BookingStatus> {
    let id = Id::unique(("booking status", booking.id));
    status_dropdown::show(ui, (id, status_dropdown::WIDTH), None, booking.status)
}

/// The paid checkbox of the booking `booking`. Its id comes from the booking, in both layouts of the header.
fn paid_checkbox(ui: &mut Ui, booking: BookingId, paid: &mut bool) {
    // The checkbox is the first widget of the scope.
    let scope = UiBuilder::new().scope_id(Id::unique(("booking paid", booking)));
    let checkbox = ui.scope_builder(scope, |ui| ui.add(Checkbox::new(paid, t!("booking.paid"))));
    keep_focus_in_view(&checkbox.inner);
}

/// The width of the paid checkbox: the box, the space after it and the label, in the language where it is wider.
fn paid_width(ui: &Ui) -> f32 {
    let spacing = ui.spacing();
    let font: FontId = TextStyle::Button.resolve(ui.style());
    let label = ["de", "en"].map(|locale| t!("booking.paid", locale = locale).into_owned());
    let text = label
        .iter()
        .map(|text| {
            ui.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(text.clone(), font.clone(), egui::Color32::PLACEHOLDER)
                    .size()
                    .x
            })
        })
        .fold(0.0, f32::max);
    spacing.icon_width + spacing.icon_spacing + text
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
        oh3_calendar::show(ui, state, Scope::Booking(booking.id), &data, cx.now, shortcuts)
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
