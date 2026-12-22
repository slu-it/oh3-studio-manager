//! The bookings page's status filter: a button like the status dropdown that opens a list with a checkbox per status. The
//! list stays open while statuses are ticked; a click beside it or Escape closes it.

use egui::{Id, IntoAtoms as _, RichText, Ui};
use oh3_core::BookingStatus;
use rust_i18n::t;

use crate::booking_status::{self, StatusSet};
use crate::widgets::status_dropdown::LIST_HEIGHT;
use crate::widgets::tick_list::{self, Item, Shown};

/// The filter with the id `id`, `width` wide, over `selected`. The button shows "all statuses", the one status with its
/// icon and name, the icons of several, or "no status". Returns whether a status was ticked or unticked this frame.
pub fn show(ui: &mut Ui, id: Id, width: f32, selected: &mut StatusSet) -> bool {
    let shown = names(*selected);
    let statuses: Vec<BookingStatus> = selected.iter().collect();
    // The text alone says it: all statuses or none.
    let said = *selected == StatusSet::ALL || *selected == StatusSet::NONE;
    let content = match statuses[..] {
        _ if said => shown.clone().into_atoms(),
        [status] => (RichText::new(booking_status::glyph(status)), shown.clone()).into_atoms(),
        _ => {
            let glyphs: Vec<&str> = statuses.iter().map(|status| booking_status::glyph(*status)).collect();
            RichText::new(glyphs.join(" ")).into_atoms()
        }
    };
    // The icons are texts of the icon font: a screen reader gets the names alone.
    let button = Shown {
        content,
        name: if said {
            shown.clone()
        } else {
            t!("booking.status_filter_name", names = shown).into_owned()
        },
        value: shown.clone(),
    };
    let items = BookingStatus::ALL
        .map(|status| {
            let name = booking_status::name(status);
            Item {
                // The id comes from the status, never from its place.
                key: ("status filter", status),
                content: (RichText::new(booking_status::glyph(status)), name.clone()).into_atoms(),
                name,
                ticked: selected.contains(status),
            }
        })
        .into();
    let (response, changed) = tick_list::show(ui, id, (width, LIST_HEIGHT), button, items);
    response.on_hover_text(shown);
    if let Some(((_, status), _)) = changed {
        selected.toggle(status);
    }
    changed.is_some()
}

/// What the filter says it shows: "all statuses", "no status", or the names of the ticked statuses.
fn names(selected: StatusSet) -> String {
    if selected == StatusSet::ALL {
        t!("booking.all_statuses").into_owned()
    } else if selected == StatusSet::NONE {
        t!("booking.no_status").into_owned()
    } else {
        let names: Vec<String> = selected.iter().map(booking_status::name).collect();
        names.join(", ")
    }
}

#[cfg(test)]
mod tests;
