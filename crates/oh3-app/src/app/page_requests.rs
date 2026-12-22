//! The app's side of what the window itself does for the pages: the sidebar, and the order, people, break and rest days
//! the pages ask the storage worker to change.

use jiff::Timestamp;
use jiff::civil::Weekday;
use oh3_core::{BreakLength, EntryTypeId, Page, PeopleWorking, Planning, StudioId};
use oh3_ui::store::StoreCommand;
use oh3_ui::style;

use super::OH3App;
use crate::pages::planning::PlanningStep;
use crate::{sidebar, todo_panel};

impl OH3App {
    /// Draws the sidebar and, on the Overview, the to-do panel.
    pub(super) fn show_sides(&mut self, ui: &mut egui::Ui, now: Timestamp) {
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(style::SIDEBAR_WIDTH)
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(0, 8))
                    .fill(style::sidebar_fill(ui.visuals())),
            )
            .show(ui, |ui| {
                sidebar::show(ui, &mut self.navigation, &self.studios, &mut self.dialogs);
            });
        if self.navigation.page() == Page::Overview {
            let open = &mut self.settings.todo_open;
            if let Some(id) = todo_panel::show(ui, &self.todo, &self.directory, now, open) {
                self.navigation.go(Page::Booking(id));
                // The page would be drawn in the panel's width this once: show the frame drawn again without it.
                ui.ctx().request_discard("a card opened a booking");
            }
        } else {
            // The panel counts for one id either way: the page's widgets keep theirs when it comes or goes.
            ui.skip_ahead_auto_ids(1);
        }
    }

    /// Applies the new order of the studios and of the entry types a page asked for.
    pub(super) fn apply_orders(&mut self, studios: Option<Vec<StudioId>>, types: Option<Vec<EntryTypeId>>) {
        if let Some(order) = studios {
            self.reorder(order);
        }
        if let Some(order) = types {
            self.reorder_types(order);
        }
    }

    /// Shows the studios in `order` at once and asks the worker to store it; `order` is a permutation of the current
    /// studio ids (the Studios page builds it from this list). The worker's next list replaces this optimistic one (the
    /// old order, after a failure); without a worker the old order comes back at once. The sidebar, drawn before the page, follows in the next frame: the release event of
    /// the drop makes egui request one (`PointerState::wants_repaint`; the drop tests wait only for requested frames).
    pub(super) fn reorder(&mut self, order: Vec<StudioId>) {
        let before = self.studios.clone();
        self.studios
            .sort_by_key(|studio| order.iter().position(|id| *id == studio.id));
        if !self.send(StoreCommand::Reorder(order)) {
            self.studios = before;
        }
    }

    /// Shows the entry types in `order` at once and asks the worker to store it; `order` is a permutation of the
    /// current entry type ids (the types tab builds it from this list). The worker's next list replaces this
    /// optimistic one (the old order, after a failure); without a worker the old order comes back at once.
    pub(super) fn reorder_types(&mut self, order: Vec<EntryTypeId>) {
        let before = self.entry_types.clone();
        self.entry_types
            .sort_by_key(|kind| order.iter().position(|id| *id == kind.id));
        if !self.send(StoreCommand::ReorderTypes(order)) {
            self.entry_types = before;
        }
    }

    /// Shows `people` working at once and asks the worker to store it. The worker answers with the stored number whether it
    /// stored this one or not, so a failure (shown in the banner) brings the old number back; without a worker it comes
    /// back at once.
    pub(super) fn set_people_working(&mut self, people: PeopleWorking) {
        // The stepper steps only from a known planning; without one there is no break to keep, so nothing is sent.
        let Some(before) = self.planning else {
            return;
        };
        self.planning = Some(Planning { people, ..before });
        if !self.send(StoreCommand::SetPeopleWorking(people)) {
            self.planning = Some(before);
        }
    }

    /// Applies what the Planning tab stepped to or ticked this frame, if anything.
    pub(super) fn set_planning(&mut self, step: Option<PlanningStep>) {
        match step {
            Some(PlanningStep::People(people)) => self.set_people_working(people),
            Some(PlanningStep::Break(length)) => self.set_break_length(length),
            Some(PlanningStep::RestDay { day, rest }) => self.set_rest_day(day, rest),
            None => {}
        }
    }

    /// Makes `day` a rest day (`rest`) or not at once and asks the worker to store it; like [`Self::set_people_working`],
    /// the worker's answer replaces it.
    pub(super) fn set_rest_day(&mut self, day: Weekday, rest: bool) {
        let Some(before) = self.planning else {
            return;
        };
        self.planning = Some(Planning {
            rest_days: before.rest_days.with(day, rest),
            ..before
        });
        if !self.send(StoreCommand::SetRestDay { day, rest }) {
            self.planning = Some(before);
        }
    }

    /// Shows the break `length` at once and asks the worker to store it; like [`Self::set_people_working`], the worker's
    /// answer replaces it.
    pub(super) fn set_break_length(&mut self, length: BreakLength) {
        let Some(before) = self.planning else {
            return;
        };
        self.planning = Some(Planning {
            break_length: length,
            ..before
        });
        if !self.send(StoreCommand::SetBreakLength(length)) {
            self.planning = Some(before);
        }
    }
}
