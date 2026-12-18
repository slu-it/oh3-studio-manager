//! The sheet's text fields: the title and the note, each with its error line.

use egui::{Id, Ui};
use oh3_core::DetailErrors;
use rust_i18n::t;

use super::Form;
use super::booking::booking_in;
use super::ids::{Field, Ids};
use super::logic::title_hint;
use crate::app::directory::Directory;
use crate::dialogs::Known;
use crate::dialogs::fields as common;

impl Form {
    /// The placeholder of the empty title for the draft as it is in this frame.
    pub(super) fn placeholder(&self, directory: &Directory) -> Option<String> {
        let link = self.draft.link;
        let booking = booking_in(link).and_then(|id| self.known_booking(id, directory));
        title_hint(link, booking, |id| self.customer.known_name(id, directory))
    }

    /// The title with the info icon by its label, its placeholder and its error line; `focus` is (take the keyboard
    /// focus, scroll into view).
    pub(super) fn title_field(
        &mut self,
        ui: &mut Ui,
        known: &Known<'_>,
        ids: &Ids,
        errors: &DetailErrors,
        focus: (bool, bool),
    ) {
        let label = t!("entry.title");
        // The placeholder is the draft's of this frame: a booking or customer picked below asks for a second pass.
        let hint = self.placeholder(known.directory);
        let (name, info) = (t!("sheet.title_info_name"), t!("entry.title_info"));
        let extras = common::LineExtras {
            hint: hint.as_deref(),
            info: Some((ids.title_info, &name, &info)),
        };
        let response = common::text_line_with(ui, ids.title, &label, &mut self.draft.details.title, focus, extras);
        self.touch(Field::Title, response.changed());
        let shown = self.shows(Field::Title);
        common::error_line(ui, errors.title.filter(|_| shown).map(common::field_error));
    }

    /// The note: four rows, growing to eight, then scrolling.
    pub(super) fn note(&mut self, ui: &mut Ui, ids: &Ids, errors: &DetailErrors) {
        let scroll = Id::unique(("entry_note_scroll", ids.opening));
        let field = common::note_field(ui, ids.note, scroll, &t!("entry.note"), &mut self.draft.details.note);
        self.touch(Field::Note, field.changed());
        let shown = self.shows(Field::Note);
        common::error_line(ui, errors.note.filter(|_| shown).map(common::field_error));
    }
}
