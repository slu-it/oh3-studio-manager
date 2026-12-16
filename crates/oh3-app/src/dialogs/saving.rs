//! What a sheet that waits for its save knows about it: whether the worker still has to answer, why the last attempt
//! failed and where the keyboard focus was, so that the sheet can lock, show the failure and give the focus back
//! (ADR 0008).

use egui::{Id, RichText, Ui};
use egui_phosphor::regular::WARNING;
use rust_i18n::t;

use crate::store::{Failure, SaveId, SavedId};
use crate::style::destructive;

/// How long a save may take before the sheet says "Saving …" and dims, in seconds of the UI's clock.
const SAVING_DELAY: f64 = 0.5;

/// A save sent to the worker whose answer the sheet waits for.
#[derive(Debug, Clone, Copy)]
struct Pending {
    id: SaveId,
    /// The UI's clock (`InputState::time`) when it was sent.
    since: f64,
    /// The widget that had the keyboard focus when Save or Enter asked.
    focus: Option<Id>,
}

/// The save side of a sheet's state.
#[derive(Debug, Default)]
pub(super) struct SaveState {
    pending: Option<Pending>,
    /// Why the last save failed, shown until the next attempt.
    failure: Option<Failure>,
    /// The focus when Save or Enter last asked, which `start` keeps for after a failure.
    asked_with: Option<Id>,
    /// The widget to give the focus back to in the first frame after a failure.
    refocus: Option<Id>,
    /// Set by `failed`: the next change of the footer's height (the failure text) brings the focused field into view.
    reveal_armed: bool,
    /// The footer changed because of a failure: this frame scrolls the focused field into view (once).
    reveal: bool,
    /// Set by `failed`: the frame that shows the failure first ignores Escape and Enter.
    fresh: bool,
}

impl SaveState {
    /// The attempt the sheet waits for an answer to.
    pub(super) fn id(&self) -> Option<SaveId> {
        self.pending.map(|pending| pending.id)
    }

    /// Whether the sheet is locked: a save waits for its answer.
    pub(super) fn locked(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether the answer has taken long: the sheet then dims and says "Saving …". The first half second a save is
    /// invisible, so a fast one does not flash.
    pub(super) fn slow(&self, now: f64) -> bool {
        self.pending.is_some_and(|pending| now >= pending.since + SAVING_DELAY)
    }

    /// The seconds until the answer turns "slow", while a save waits and is not slow yet.
    pub(super) fn wait(&self, now: f64) -> Option<f64> {
        let pending = self.pending?;
        (!self.slow(now)).then_some(pending.since + SAVING_DELAY - now)
    }

    /// Save or Enter asked while `focus` had the keyboard focus (read before the frame's widgets ended it).
    pub(super) fn asked(&mut self, focus: Option<Id>) {
        self.asked_with = focus;
    }

    /// The save `id` was sent at `now`: the sheet locks until its answer and drops the last failure.
    pub(super) fn start(&mut self, id: SaveId, now: f64) {
        self.pending = Some(Pending {
            id,
            since: now,
            focus: self.asked_with.take(),
        });
        self.failure = None;
        self.reveal_armed = false;
    }

    /// The save failed: the sheet unlocks, shows why and gets its focus back.
    pub(super) fn failed(&mut self, failure: Failure) {
        self.refocus = self.pending.take().and_then(|pending| pending.focus);
        self.failure = Some(failure);
        self.fresh = true;
        self.reveal_armed = true;
    }

    /// The footer's height changed: if a failure caused it, the next frame reveals the focused field.
    pub(super) fn footer_changed(&mut self) {
        self.reveal = std::mem::take(&mut self.reveal_armed);
    }

    /// Whether this frame scrolls the focused field into view (once).
    pub(super) fn take_reveal(&mut self) -> bool {
        std::mem::take(&mut self.reveal)
    }

    /// Why the last save failed.
    pub(super) fn failure(&self) -> Option<&Failure> {
        self.failure.as_ref()
    }

    /// Whether this is the frame that first shows a failure (once).
    pub(super) fn take_fresh(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }

    /// The widget that gets the focus back in this frame (once).
    pub(super) fn take_refocus(&mut self) -> Option<Id> {
        self.refocus.take()
    }

    /// Above the buttons: why the last save failed, below `headline` ("The … could not be saved."), else, once the
    /// answer has taken long, that the sheet is saving.
    pub(super) fn status(&self, ui: &mut Ui, headline: &str) {
        if let Some(failure) = self.failure() {
            save_failure(ui, headline, &failure.detail);
        } else if self.locked() {
            let now = ui.input(|input| input.time);
            match self.wait(now) {
                Some(wait) => ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait)),
                None => saving_line(ui),
            }
        }
    }
}

/// The line shown while a save has waited long: "Saving …".
fn saving_line(ui: &mut Ui) {
    ui.label(RichText::new(t!("entry.saving")).weak());
}

/// The failure of a save, above the buttons: the warning icon and the headline in the destructive colour, below it the
/// technical text in small type on one row, cut with "…".
fn save_failure(ui: &mut Ui, headline: &str, detail: &str) {
    let color = destructive(ui.visuals());
    ui.horizontal(|ui| {
        ui.label(RichText::new(WARNING).color(color));
        ui.label(RichText::new(headline).color(color));
    });
    ui.add(egui::Label::new(RichText::new(detail).small().color(color)).truncate());
}

/// A sheet that stays open and locked until the worker has answered its save.
pub(super) trait WaitingSheet {
    fn saving(&self) -> &SaveState;
    fn saving_mut(&mut self) -> &mut SaveState;
}

/// The attempt `sheet` waits for an answer to, if it is open and waits.
pub(super) fn pending(sheet: Option<&impl WaitingSheet>) -> Option<SaveId> {
    sheet.and_then(|sheet| sheet.saving().id())
}

/// Hands the worker's answer to the save `sheet` waits for to it: success closes the sheet, a failure unlocks it and
/// shows why.
pub(super) fn answer(sheet: &mut Option<impl WaitingSheet>, result: Result<SavedId, Failure>) {
    match result {
        Ok(_) => *sheet = None,
        Err(failure) => {
            if let Some(sheet) = sheet {
                sheet.saving_mut().failed(failure);
            }
        }
    }
}

/// The stand-in for a second sheet in tests ([`super::Dialogs`]): nothing but its save.
#[cfg(test)]
impl WaitingSheet for SaveState {
    fn saving(&self) -> &SaveState {
        self
    }

    fn saving_mut(&mut self) -> &mut SaveState {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_waits_half_a_second_from_its_start_before_it_is_slow() {
        let mut state = SaveState::default();
        assert_eq!(state.wait(10.0), None, "no save");
        state.start(SaveId(1), 10.0);

        assert_eq!(state.wait(10.0), Some(0.5));
        assert_eq!(state.wait(10.25), Some(0.25));
        assert_eq!(state.wait(10.5), None);
        assert!(!state.slow(10.25) && state.slow(10.5));
    }
}
