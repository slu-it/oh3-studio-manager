//! The to-do panel at the right of the Overview: two lists of cards, the unpaid bookings and the bookings in editing,
//! earliest first, each card opening its booking; it collapses to a strip with the total of the lists and the headline
//! turned to read upwards (ADR 0025, ADR 0017, `docs/features/todo-panel.md`).

use egui::accesskit::Role;
use egui::epaint::TextShape;
use egui::{
    Align2, FontId, Frame, Id, Key, Label, Rect, RichText, Sense, TextStyle, TextWrapMode, Ui, UiBuilder, WidgetInfo,
    WidgetText, pos2, vec2,
};
use egui_phosphor::regular::{CARET_LEFT, CARET_RIGHT};
use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::BookingId;
use rust_i18n::t;
use std::f32::consts::FRAC_PI_2;

use crate::app::todo_lists::TodoLists;
use crate::style::{TODO_CARD_GAP, TODO_MARGIN, TODO_SECTION_GAP, TODO_STRIP_WIDTH};
use oh3_calendar::until_next_minute;
use oh3_ui::directory::Directory;
use oh3_ui::style::{BODY, HIGHLIGHT_CORNER, ICON_HIGHLIGHT_GAP, MIN_TOUCH, SIDEBAR_WIDTH, sidebar_fill};
use oh3_ui::widgets::keys;

mod card;
#[cfg(test)]
use card::{ICON_GAP, LINE_GAP, card_name};
use card::{Section, card, row_height};

/// Gap between the total (or the button, when no total shows) and the top end of the turned headline in the strip.
const TITLE_GAP: f32 = 8.0;

/// The id of the button that collapses the panel and opens it again: one for both, so that the keyboard focus stays on
/// it. It and the panel's id keep the names of the unpaid panel (ADR 0017): only their staying fixed matters.
fn toggle_id() -> Id {
    Id::unique("unpaid_toggle")
}

/// Draws the panel at the right of `ui`, open or as the strip as `open` says; the toggle flips `open`. Open, it has two
/// halves of the same height: a card for each booking of `lists.unpaid()` that `directory` has (overdue by the day of
/// `now`), and one for each of `lists.editing()` (never overdue). As the strip it shows `lists.total()` under the
/// button and puts it in the button's name. Returns the booking whose card was clicked, in either list.
pub(crate) fn show(
    ui: &mut Ui,
    lists: &TodoLists,
    directory: &Directory,
    now: Timestamp,
    open: &mut bool,
) -> Option<BookingId> {
    // Overdue follows the clock: a frame a minute at the latest, so that a card turns overdue at midnight.
    ui.ctx().request_repaint_after(until_next_minute(now));
    let today = oh3_core::local(now).0;
    let width = if *open { SIDEBAR_WIDTH } else { TODO_STRIP_WIDTH };
    let frame = Frame::side_top_panel(ui.style())
        .inner_margin(TODO_MARGIN)
        .fill(sidebar_fill(ui.visuals()));
    egui::Panel::right("unpaid")
        .resizable(false)
        .exact_size(width)
        .frame(frame)
        .show(ui, |ui| {
            if *open {
                list(ui, lists, directory, today, open)
            } else {
                strip(ui, lists.total(), open);
                None
            }
        })
        .inner
}

/// The open panel: the title row, then two halves of the same height a gap apart, the unpaid bookings above and the
/// bookings in editing below. Returns the booking clicked, in either list.
fn list(ui: &mut Ui, lists: &TodoLists, directory: &Directory, today: Date, open: &mut bool) -> Option<BookingId> {
    ui.horizontal(|ui| {
        if toggle(ui, CARET_RIGHT, &t!("todo.collapse")) {
            *open = false;
        }
        ui.add(Label::new(RichText::new(t!("todo.title")).strong()).truncate());
    });
    let top = ui.cursor().top();
    let below = ui.max_rect().bottom() - top;
    let half = ((below - TODO_SECTION_GAP) / 2.0).max(0.0);
    let (left, width) = (ui.max_rect().left(), ui.max_rect().width());
    let mut opened = None;
    for (section, ids, offset) in [
        (Section::Unpaid, lists.unpaid(), 0.0),
        (Section::Editing, lists.editing(), half + TODO_SECTION_GAP),
    ] {
        // Each half has its rect whatever its list holds: the scroll area fills what is left of it.
        let area = Rect::from_min_size(pos2(left, top + offset), vec2(width, half));
        let builder = UiBuilder::new().max_rect(area).id_salt(section.scroll_salt());
        let clicked = ui
            .scope_builder(builder, |ui| half_list(ui, section, ids, directory, today))
            .inner;
        opened = opened.or(clicked);
    }
    opened
}

/// One half of the open panel: the subheading of `section` with the count of `ids`, then the cards of the bookings
/// `ids` names in a scroll area of their own, or the text that the list is empty. Returns the booking clicked.
fn half_list(
    ui: &mut Ui,
    section: Section,
    ids: &[BookingId],
    directory: &Directory,
    today: Date,
) -> Option<BookingId> {
    let title = section.heading();
    let heading = if ids.is_empty() {
        title.into_owned()
    } else {
        t!("todo.heading_count", title = title, count = ids.len()).into_owned()
    };
    ui.add(Label::new(RichText::new(heading).small().strong()).truncate());
    if ids.is_empty() {
        ui.add(Label::new(RichText::new(section.empty_text()).weak()).wrap());
        return None;
    }
    egui::ScrollArea::vertical()
        .id_salt(section.scroll_salt())
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = TODO_CARD_GAP;
            let row = row_height(ui);
            let mut opened = None;
            for id in ids {
                if let Some(summary) = directory.booking(*id)
                    && card(ui, summary, directory, today, row, section).is_some_and(|card| card.clicked())
                {
                    opened = Some(*id);
                }
            }
            opened
        })
        .inner
}

/// The collapsed panel: the button that opens it, under it the total of both lists, none at 0, and under that the
/// headline turned to read upwards. Both are painted, not labels: a screen reader hears the total in the button's name,
/// "Zu erledigen aufklappen, 3 offen".
fn strip(ui: &mut Ui, total: usize, open: &mut bool) {
    let mut name = t!("todo.expand").into_owned();
    if total > 0 {
        name = format!("{name}, {}", t!("todo.count", count = total));
    }
    if toggle(ui, CARET_LEFT, &name) {
        *open = true;
    }
    if total > 0 {
        let galley = WidgetText::from(RichText::new(total.to_string()).small()).into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Small,
        );
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
        let pos = pos2(rect.center().x - galley.size().x / 2.0, rect.top());
        ui.painter().galley(pos, galley, ui.visuals().text_color());
    }
    // The cursor stands one item spacing under the last thing allocated, the total or the button.
    let bottom = ui.cursor().top() - ui.spacing().item_spacing.y;
    let title = turned_title(ui, bottom + TITLE_GAP);
    ui.painter().add(title);
}

/// The headline in body text and the text colour turned by a quarter to read from bottom to top: its top end at `top`,
/// centred across `ui`'s width. epaint turns a text shape about its `pos`, the galley's top-left: the galley's box
/// (w wide, h tall) turned by -π/2 covers x from `pos.x` to `pos.x + h` and y from `pos.y - w` to `pos.y`.
fn turned_title(ui: &Ui, top: f32) -> TextShape {
    let galley = WidgetText::from(t!("todo.title").into_owned()).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    let size = galley.size();
    let pos = pos2(ui.max_rect().center().x - size.y / 2.0, top + size.x);
    TextShape::new(pos, galley, ui.visuals().text_color()).with_angle(-FRAC_PI_2)
}

/// The 44 × 44 button with `icon`, named `name` for screen readers; returns whether it was clicked, by the pointer or
/// by Space or Enter, but not in a frame with the repeat of a held Space or Enter while it has the focus: it keeps the
/// focus when it flips the panel, and the held key would flip it back.
fn toggle(ui: &mut Ui, icon: &str, name: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(MIN_TOUCH, MIN_TOUCH), Sense::hover());
    let response = ui.interact(rect, toggle_id(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() || response.has_focus() {
            let highlight = rect.shrink(ICON_HIGHLIGHT_GAP);
            ui.painter()
                .rect_filled(highlight, HIGHLIGHT_CORNER, visuals.weak_bg_fill);
        }
        let font = FontId::proportional(BODY);
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, icon, font, visuals.text_color());
    }
    let held = response.has_focus()
        && ui.input(|input| keys::repeated(input, Key::Space) || keys::repeated(input, Key::Enter));
    response.clicked() && !held
}

#[cfg(test)]
mod tests;
