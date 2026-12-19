//! The sidebar: Overview, Bookings, Customers, Studios (one row per studio) and Configuration (one row per tab), as an
//! accordion with at most one submenu open (`docs/features/navigation.md`).

use egui::accesskit::Role;
use egui::{Id, Rect, Response, Sense, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, pos2, vec2};
use egui_phosphor::regular::{CARET_DOWN, CARET_RIGHT};
use oh3_core::{ConfigTab, Navigation, Page, Section, Studio, StudioId};
use rust_i18n::t;

use crate::pages::configuration;
use crate::style::SUB_ROW_HEIGHT;
use oh3_sheets::Dialogs;
use oh3_ui::studio_colors;
use oh3_ui::style::{
    BODY, HIGHLIGHT_CORNER, HIGHLIGHT_INSET, ICON_HIGHLIGHT_GAP, ROW_HEIGHT, SMALL, keep_focus_in_view, leading_slot,
};

/// Space between the highlight's left edge and the text, and between the text and the chevron.
const TEXT_PADDING: f32 = 12.0;
/// How much further in submenu rows start.
const SUB_INDENT: f32 = 16.0;
/// Width of a chevron's hit area at the row's right end; as tall as the row, so square and above `MIN_TOUCH`.
const CHEVRON_WIDTH: f32 = ROW_HEIGHT;
/// Diameter of the colour dot before a studio's name.
const DOT: f32 = 10.0;

/// Space between the pill's edges and its number.
const PILL_PADDING: egui::Vec2 = vec2(6.0, 1.0);
/// The most the pill counts; more shows as "999+".
const MAX_COUNT: usize = 999;

/// The row the sidebar highlights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Overview,
    Bookings,
    Customers,
    Studios,
    Studio(StudioId),
    Configuration,
    Tab(ConfigTab),
}

/// The row of the open page (a booking's: the one of its way back); the section's row while the submenu holding the
/// page's row is collapsed.
fn highlighted(nav: &Navigation) -> Row {
    let open = nav.expanded();
    match nav.page() {
        Page::Overview => Row::Overview,
        Page::Booking(_) if nav.back() == Page::Overview => Row::Overview,
        Page::Booking(_) if matches!(nav.back(), Page::Customer(_) | Page::Customers) => Row::Customers,
        Page::Bookings | Page::Booking(_) => Row::Bookings,
        Page::Customers | Page::Customer(_) => Row::Customers,
        Page::Studio(id) if open == Some(Section::Studios) => Row::Studio(id),
        Page::Studios | Page::Studio(_) => Row::Studios,
        Page::Configuration(tab) if open == Some(Section::Configuration) => Row::Tab(tab),
        Page::Configuration(_) => Row::Configuration,
    }
}

/// What a click in the sidebar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Go(Page),
    Toggle(Section),
    /// Open the sheet for a new studio; the page stays.
    AddStudio,
}

/// Draws the sidebar (scrolling when taller than the window) and navigates on clicks.
pub(crate) fn show(ui: &mut Ui, nav: &mut Navigation, studios: &[Studio], dialogs: &mut Dialogs, unpaid: usize) {
    // A solid scroll bar takes its own room right of the rows; egui's default floating one lies over the rows' right
    // end and takes the clicks meant for the chevrons.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    let action = egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| rows(ui, nav, studios, unpaid))
        .inner;
    if let Some(action) = action {
        match action {
            Action::Go(page) => nav.go(page),
            Action::Toggle(section) => nav.toggle(section),
            Action::AddStudio => dialogs.open_new(),
        }
        // Every row of this frame was drawn with the old state.
        ui.ctx().request_repaint();
    }
}

/// Draws all rows as `nav` stands, the Overview's with the count `unpaid`, and returns what the user clicked.
fn rows(ui: &mut Ui, nav: &Navigation, studios: &[Studio], unpaid: usize) -> Option<Action> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let selected = highlighted(nav);
    let open = nav.expanded();
    let mut action = None;

    let badge = (unpaid > 0).then_some(unpaid);
    let overview = top_row(
        ui,
        "overview",
        &t!("nav.overview"),
        selected == Row::Overview,
        None,
        badge,
    );
    if overview.row {
        action = Some(Action::Go(Page::Overview));
    }

    if top_row(
        ui,
        "bookings",
        &t!("nav.bookings"),
        selected == Row::Bookings,
        None,
        None,
    )
    .row
    {
        action = Some(Action::Go(Page::Bookings));
    }

    if top_row(
        ui,
        "customers",
        &t!("nav.customers"),
        selected == Row::Customers,
        None,
        None,
    )
    .row
    {
        action = Some(Action::Go(Page::Customers));
    }

    let studios_open = open == Some(Section::Studios);
    let clicks = top_row(
        ui,
        "studios",
        &t!("nav.studios"),
        selected == Row::Studios,
        Some(studios_open),
        None,
    );
    action = clicks.action(Page::Studios, Section::Studios).or(action);
    if studios_open {
        for studio in studios {
            let id = ui.scope_id().with(("studio", studio.id));
            let dot = studio_colors::fill(studio.color, ui.visuals().dark_mode);
            let look = Look {
                dot: Some(dot),
                ..Look::plain(SUB_INDENT, selected == Row::Studio(studio.id))
            };
            if sub_row(ui, id, studio.name.as_str(), look) {
                action = Some(Action::Go(Page::Studio(studio.id)));
            }
        }
        let id = ui.scope_id().with("add-studio");
        if add_row(ui, id, &t!("studio.add")) {
            action = Some(Action::AddStudio);
        }
    }

    let configuration_open = open == Some(Section::Configuration);
    let first_tab = Page::Configuration(ConfigTab::Display);
    let label = t!("nav.configuration");
    let clicks = top_row(
        ui,
        "configuration",
        &label,
        selected == Row::Configuration,
        Some(configuration_open),
        None,
    );
    action = clicks.action(first_tab, Section::Configuration).or(action);
    if configuration_open {
        for tab in configuration::TABS {
            let id = ui.scope_id().with(("tab", tab));
            let look = Look::plain(SUB_INDENT, selected == Row::Tab(tab));
            if sub_row(ui, id, &configuration::tab_label(tab), look) {
                action = Some(Action::Go(Page::Configuration(tab)));
            }
        }
    }
    action
}

/// Which parts of a top-level row were clicked.
#[derive(Debug, Clone, Copy)]
struct Clicks {
    row: bool,
    chevron: bool,
}

impl Clicks {
    /// The row opens `page`, the chevron toggles `section`.
    fn action(self, page: Page, section: Section) -> Option<Action> {
        if self.chevron {
            Some(Action::Toggle(section))
        } else if self.row {
            Some(Action::Go(page))
        } else {
            None
        }
    }
}

/// A full-width top-level row; with `expanded` set, a chevron at its right end that has its own hit area; with `badge`
/// set, a pill holding that count at the right end.
fn top_row(ui: &mut Ui, key: &str, text: &str, selected: bool, expanded: Option<bool>, badge: Option<usize>) -> Clicks {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let id = ui.scope_id().with(key);
    let look = Look {
        badge,
        ..Look::plain(0.0, selected)
    };
    let Some(expanded) = expanded else {
        return Clicks {
            row: row_button(ui, id, rect, rect.right(), text, look),
            chevron: false,
        };
    };
    let chevron_rect = Rect::from_min_max(pos2(rect.right() - CHEVRON_WIDTH, rect.top()), rect.max);
    let label_rect = Rect::from_min_max(rect.min, pos2(chevron_rect.left(), rect.bottom()));
    let row = row_button(ui, id, label_rect, rect.right(), text, look);
    let (icon, name) = chevron(expanded, text);
    let chevron = ui.interact(chevron_rect, id.with("chevron"), Sense::click());
    chevron.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name));
    keep_focus_in_view(&chevron);
    if ui.is_rect_visible(chevron_rect) {
        let visuals = ui.style().interact_selectable(&chevron, selected);
        // Inside the row's highlight, which ends `HIGHLIGHT_INSET.x` before the sidebar's edge.
        let button = chevron_rect
            .with_max_x(rect.right() - HIGHLIGHT_INSET.x)
            .shrink(ICON_HIGHLIGHT_GAP);
        if chevron.hovered() || chevron.has_focus() {
            let hover = ui.style().interact(&chevron).weak_bg_fill;
            ui.painter().rect_filled(button, HIGHLIGHT_CORNER, hover);
        }
        let font = egui::FontId::proportional(BODY);
        ui.painter().text(
            button.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            font,
            visuals.text_color(),
        );
    }
    Clicks {
        row,
        chevron: chevron.clicked(),
    }
}

/// A submenu row as wide as the sidebar, looking like `look`; returns whether it was clicked.
fn sub_row(ui: &mut Ui, id: Id, text: &str, look: Look) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), SUB_ROW_HEIGHT), Sense::hover());
    row_button(ui, id, rect, rect.right(), text, look)
}

/// The submenu row after the studios: a plus and the text in the accent colour. It is an action, never the open page,
/// so it is never highlighted as selected; returns whether it was clicked.
fn add_row(ui: &mut Ui, id: Id, text: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), SUB_ROW_HEIGHT), Sense::hover());
    let look = Look {
        indent: SUB_INDENT,
        selected: false,
        accent: Some(ui.visuals().hyperlink_color),
        dot: None,
        badge: None,
    };
    row_button(ui, id, rect, rect.right(), text, look)
}

/// How a row looks besides its text.
#[derive(Debug, Clone, Copy)]
struct Look {
    /// How much further in the text starts.
    indent: f32,
    selected: bool,
    /// The add row: a plus before the text and both in this colour, instead of the usual text colour.
    accent: Option<egui::Color32>,
    /// A dot in this colour before the text (a studio's colour).
    dot: Option<egui::Color32>,
    /// The Overview's count of unpaid bookings, in a pill at the row's right end.
    badge: Option<usize>,
}

impl Look {
    fn plain(indent: f32, selected: bool) -> Self {
        Self {
            indent,
            selected,
            accent: None,
            dot: None,
            badge: None,
        }
    }
}

/// The clickable part of a row (`hit`): reports itself as a button that is selected or not, highlights the whole row up
/// to `right` when selected or hovered, and shows the look's dot or plus (if any) and `text` on one line, truncated
/// with "…" `TEXT_PADDING` before the highlight's right edge or (with a chevron) before `hit`'s right end, whichever
/// comes first.
fn row_button(ui: &Ui, id: Id, hit: Rect, right: f32, text: &str, look: Look) -> bool {
    let Look {
        indent,
        selected,
        accent,
        dot,
        badge,
    } = look;
    let response: Response = ui.interact(hit, id, Sense::click());
    let name = match badge {
        Some(count) => format!("{text}, {}", t!("unpaid.count", count = count)),
        None => text.to_owned(),
    };
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, &name));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(hit) {
        let visuals = ui.style().interact_selectable(&response, selected);
        let row = Rect::from_min_max(hit.min, pos2(right, hit.bottom()));
        if selected || response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(row.shrink2(HIGHLIGHT_INSET), HIGHLIGHT_CORNER, visuals.weak_bg_fill);
        }
        let mut left = hit.left() + HIGHLIGHT_INSET.x + TEXT_PADDING + indent;
        // A studio's dot and the add row's plus are centred in one leading slot, the text follows it.
        if dot.is_some() || accent.is_some() {
            let (center, text_left) = leading_slot(ui, left, hit.center().y);
            if let Some(fill) = dot {
                studio_colors::dot(ui.painter(), center, DOT, fill);
            }
            if let Some(color) = accent {
                oh3_ui::style::plus(ui, center, color);
            }
            left = text_left;
        }
        let mut end = hit.right().min(right - HIGHLIGHT_INSET.x) - TEXT_PADDING;
        if let Some(count) = badge {
            end = pill(ui, end, hit.center().y, count).left() - TEXT_PADDING;
        }
        let width = (end - left).max(0.0);
        let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
        let top = hit.center().y - galley.size().y / 2.0;
        let color = accent.unwrap_or_else(|| visuals.text_color());
        ui.painter().galley(pos2(left, top), galley, color);
    }
    response.clicked()
}

/// Paints the pill of the count `count` with its right edge at `right`, centred on `y`; returns its rect. At least as
/// wide as tall, fully rounded; "999+" from 1000. Filled with the selection's stroke colour and the number in its fill
/// colour: the selected row's own highlight is filled with the fill colour, in which a pill of that colour would
/// vanish.
fn pill(ui: &Ui, right: f32, y: f32, count: usize) -> Rect {
    let text = if count > MAX_COUNT {
        format!("{MAX_COUNT}+")
    } else {
        count.to_string()
    };
    let visuals = ui.visuals();
    let font = egui::FontId::proportional(SMALL);
    let galley = ui.painter().layout_no_wrap(text, font, visuals.selection.bg_fill);
    let height = galley.size().y + PILL_PADDING.y * 2.0;
    let width = (galley.size().x + PILL_PADDING.x * 2.0).max(height);
    let rect = Rect::from_center_size(pos2(right - width / 2.0, y), vec2(width, height));
    ui.painter()
        .rect_filled(rect, height / 2.0, visuals.selection.stroke.color);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, visuals.selection.bg_fill);
    rect
}

/// The chevron's glyph and accessible name for the section labelled `section`: down and "collapse" while expanded.
fn chevron(expanded: bool, section: &str) -> (&'static str, String) {
    if expanded {
        (CARET_DOWN, t!("nav.collapse", name = section).into_owned())
    } else {
        (CARET_RIGHT, t!("nav.expand", name = section).into_owned())
    }
}

#[cfg(test)]
mod badge_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod tests;
