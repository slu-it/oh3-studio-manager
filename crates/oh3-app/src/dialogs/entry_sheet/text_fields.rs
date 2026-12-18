//! The sheet's text fields: the title and the note, each with its error line.

use egui::{Id, Ui};
use oh3_core::DetailErrors;
use rust_i18n::t;

use super::Form;
use super::ids::{Field, Ids};
use crate::dialogs::fields as common;

impl Form {
    /// The title with its error line; `focus` is (take the keyboard focus, scroll into view).
    pub(super) fn title_field(&mut self, ui: &mut Ui, ids: &Ids, errors: &DetailErrors, focus: (bool, bool)) {
        let label = t!("entry.title");
        let response = common::text_line(ui, ids.title, &label, &mut self.draft.details.title, focus);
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
