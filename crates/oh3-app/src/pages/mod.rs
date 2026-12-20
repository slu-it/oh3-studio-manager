//! The pages of the content area, one module each, and the header every page starts with.

pub(crate) mod backup;
mod booking_detail;
pub(crate) mod bookings;
pub(crate) mod configuration;
pub(crate) mod customer_detail;
pub(crate) mod customers;
pub(crate) mod entry_types;
mod note;
pub(crate) mod overview;
mod planning;
pub(crate) mod studio_detail;
pub(crate) mod studios;
mod table_page;
pub(crate) mod website;

use egui::accesskit::Role;
use egui_phosphor::regular::CARET_LEFT;
use jiff::Timestamp;
use oh3_core::{
    BookingId, BookingStatus, BreakLength, CalendarEntry, ConfigTab, CustomerId, EntryId, EntryType, EntryTypeId,
    Navigation, Page, PeopleWorking, Planning, Studio, StudioId,
};
use rust_i18n::t;

use crate::app::backup_status::BackupStatus;
use crate::app::calendar_wiring::Calendars;
use crate::app::website_status::WebsiteStatus;
use oh3_calendar::{self, CalendarData, CalendarOutput};
use oh3_sheets::Dialogs;
use oh3_ui::directory::Directory;
use oh3_ui::settings::{BackupSettings, Settings};
use oh3_ui::style::{MIN_TOUCH, button_width, keep_focus_in_view};

/// What the user changed on a booking's page without a sheet; the app sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BookingChange {
    /// This standalone entry becomes part of the booking, for whose customer it is then.
    Link(EntryId, BookingId),
    /// The booking gets this status, and nothing else of it changes.
    Status(BookingId, BookingStatus),
    /// The booking is paid or not, and nothing else of it changes.
    Paid(BookingId, bool),
}

/// What the pages read and change; the app builds it every frame. Pages that need more get a field here.
#[derive(Debug)]
pub(crate) struct PageContext<'a> {
    /// All studios in the user's order.
    pub(crate) studios: &'a [Studio],
    /// All entry types in the user's order.
    pub(crate) entry_types: &'a [EntryType],
    /// The entries of the current watch.
    pub(crate) entries: &'a [CalendarEntry],
    /// Whether `entries` are the worker's answer for the ranges shown: until then none does not mean that there are none.
    pub(crate) entries_known: bool,
    /// The entries of the watched booking, whatever its status.
    pub(crate) booking_entries: &'a [CalendarEntry],
    /// The entries of the watched customer (their own and their live bookings'), with whose they are: `None` until the
    /// worker has answered, and while another customer is watched they are not this page's.
    pub(crate) customer_entries: Option<(CustomerId, &'a [CalendarEntry])>,
    /// All customers and bookings, found by id.
    pub(crate) directory: &'a Directory,
    /// Where the user is; a page changes it to open another.
    pub(crate) navigation: &'a mut Navigation,
    /// The display settings the Configuration page edits.
    pub(crate) settings: &'a mut Settings,
    /// The sheet and confirmation dialog a page opens.
    pub(crate) dialogs: &'a mut Dialogs,
    // Pages request side effects two ways: `&mut Dialogs` is handed over directly, but a reorder is an output field
    // here because `studios` is borrowed immutably by the page while it draws.
    /// Set by the Studios page when the user dropped a studio in a new place: the new order of all studio ids.
    pub(crate) reordered: Option<Vec<StudioId>>,
    /// Set by the Configuration page's entry types tab when the user dropped a type in a new place: the new order of
    /// all entry type ids.
    pub(crate) reordered_types: Option<Vec<EntryTypeId>>,
    /// The planning settings (people working, break) as the worker last said, or as the last step set them at once,
    /// before the worker answered; none until it has said.
    pub(crate) planning: Option<Planning>,
    /// Set by the Configuration page's Planning tab when the user stepped the number of people working: the new number.
    pub(crate) set_people_working: Option<PeopleWorking>,
    /// Set by the Planning tab when the user stepped the break after each entry: the new break.
    pub(crate) set_break_length: Option<BreakLength>,
    /// What the backup thread last reported, for the Backup tab.
    pub(crate) backup_status: &'a BackupStatus,
    /// The backup folder and interval as the user last picked them.
    pub(crate) backup_settings: &'a BackupSettings,
    /// What the Backup tab keeps: the folder dialog, the file manager and what it said last.
    pub(crate) backup_tab: &'a mut backup::BackupTabState,
    /// Set by the Backup tab when the user picked another folder or interval: the new settings.
    pub(crate) set_backup_settings: Option<BackupSettings>,
    /// Set by the Backup tab when the user asked for a backup now.
    pub(crate) backup_now: bool,
    /// What the website thread last reported, for the Website tab.
    pub(crate) website_status: &'a WebsiteStatus,
    /// What the Website tab keeps: the folder and the file manager's answer.
    pub(crate) website_tab: &'a mut website::WebsiteTabState,
    /// What the Website tab's upload section reads.
    pub(crate) upload: website::UploadView<'a>,
    /// Set by the Website tab when the user asked something of the upload: save, test or trust.
    pub(crate) upload_request: Option<website::UploadRequest>,
    /// Set by a booking's page when the user changed something without a sheet.
    pub(crate) booking_change: Option<BookingChange>,
    /// What the Bookings page keeps while another page is shown.
    pub(crate) bookings: &'a mut bookings::BookingsState,
    /// What the Customers page keeps while another page is shown.
    pub(crate) customers: &'a mut customers::CustomersState,
    /// What a customer's page keeps during a visit.
    pub(crate) customer_page: &'a mut customer_detail::CustomerPageState,
    /// The calendars of the Overview, of the studio pages and of the bookings' pages; each page draws its own.
    pub(crate) calendars: &'a mut Calendars,
    /// The time the calendar is drawn at.
    pub(crate) now: Timestamp,
    /// Set by a page that showed the calendar: its range and what the user asked of it.
    pub(crate) calendar_output: Option<CalendarOutput>,
}

impl<'a> PageContext<'a> {
    /// The lists the calendar draws from.
    pub(crate) fn calendar_data(&self) -> CalendarData<'a> {
        CalendarData {
            studios: self.studios,
            entry_types: self.entry_types,
            entries: self.entries,
            directory: self.directory,
            hidden: None,
            booking: None,
            planning: self.planning,
        }
    }
}

/// Draws the open page. A studio page whose studio is not in `studios` draws nothing; it cannot happen, because the
/// app calls [`oh3_core::Navigation::studios_changed`] with every new list.
pub(crate) fn show(ui: &mut egui::Ui, cx: &mut PageContext<'_>) {
    let page = cx.navigation.page();
    if !matches!(page, Page::Customer(_)) {
        cx.customer_page.leave();
    }
    // Leaving the Website tab drops what was typed into its upload section; the app forgets a finished test with it.
    let left_upload = !matches!(page, Page::Configuration(ConfigTab::Website)) && cx.website_tab.leave();
    match page {
        Page::Overview => overview::show(ui, cx),
        Page::Bookings => bookings::show(ui, cx),
        Page::Booking(id) => booking_detail::show(ui, cx, id),
        Page::Customers => customers::show(ui, cx.customers, cx.directory, cx.dialogs, cx.navigation),
        Page::Customer(id) => customer_detail::show(ui, cx, id),
        Page::Studios => cx.reordered = self::studios::show(ui, cx.studios, cx.navigation, cx.dialogs),
        Page::Studio(id) => {
            if let Some(studio) = cx.studios.iter().find(|studio| studio.id == id) {
                studio_detail::show(ui, studio, cx.dialogs);
                let data = cx.calendar_data();
                cx.calendar_output = Some(oh3_calendar::show(
                    ui,
                    &mut cx.calendars.studio,
                    oh3_calendar::Scope::Studio(id),
                    &data,
                    cx.now,
                    !cx.dialogs.is_open(),
                ));
            }
        }
        Page::Configuration(tab) => {
            let changes = configuration::show(
                ui,
                tab,
                cx.navigation,
                cx.settings,
                cx.entry_types,
                cx.dialogs,
                configuration::TabData {
                    planning: cx.planning,
                    backup: backup::BackupView {
                        status: cx.backup_status,
                        settings: cx.backup_settings,
                        tab: &mut *cx.backup_tab,
                    },
                    website: website::WebsiteView {
                        status: cx.website_status,
                        studios: cx.studios,
                        tab: &mut *cx.website_tab,
                        upload: cx.upload,
                    },
                },
            );
            cx.reordered_types = changes.reordered_types;
            cx.set_people_working = changes.people_working;
            cx.set_break_length = changes.break_length;
            cx.set_backup_settings = changes.backup.settings;
            cx.backup_now = changes.backup.now;
            cx.upload_request = changes.upload;
        }
    }
    if left_upload {
        cx.upload_request = Some(website::UploadRequest::ClearTest);
    }
}

/// Diameter of the colour dot before a studio's title.
const TITLE_DOT: f32 = 20.0;

/// A page's header: its title (large, wrapping) on the left, after a dot in `dot`'s colour when given (a studio's
/// colour), and the page's `actions` (buttons) right-aligned.
pub(crate) fn header(ui: &mut egui::Ui, title: &str, dot: Option<egui::Color32>, actions: impl FnOnce(&mut egui::Ui)) {
    header_with(ui, title, dot, (0.0, |_: &mut egui::Ui| {}), actions);
}

/// [`header`] with what `beside` draws next to the title, which leaves it the width it names, the gap between them included.
pub(crate) fn header_with(
    ui: &mut egui::Ui,
    title: &str,
    dot: Option<egui::Color32>,
    (width, beside): (f32, impl FnOnce(&mut egui::Ui)),
    actions: impl FnOnce(&mut egui::Ui),
) {
    egui::Sides::new().shrink_left().wrap().show(
        ui,
        |ui| {
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width() - width);
                title_label(ui, title, dot);
            });
            beside(ui);
        },
        actions,
    );
    ui.add_space(ui.spacing().item_spacing.y);
}

/// The title of a page's header, wrapping, after the `dot` if it has one.
fn title_label(ui: &mut egui::Ui, title: &str, dot: Option<egui::Color32>) {
    let dot_space = dot.map(|_| {
        ui.allocate_exact_size(egui::Vec2::splat(TITLE_DOT), egui::Sense::hover())
            .0
    });
    let text = egui::RichText::new(title).text_style(egui::TextStyle::Heading).strong();
    let response = ui.add(egui::Label::new(text).wrap());
    // A screen reader lists headings; the label's own node would read as plain text.
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Heading, ui.is_enabled(), title));
    if let (Some(fill), Some(space)) = (dot, dot_space) {
        // Centred on the title's first line, also when the title wraps.
        let first_line = ui.text_style_height(&egui::TextStyle::Heading);
        let centre = egui::pos2(space.center().x, response.rect.top() + first_line / 2.0);
        oh3_ui::studio_colors::dot(ui.painter(), centre, TITLE_DOT, fill);
    }
}

/// A button of a page with an icon before its text (in `color` when given); the accessible name is the text
/// alone.
pub(crate) fn action(ui: &mut egui::Ui, icon: &str, text: &str, color: Option<egui::Color32>) -> egui::Response {
    action_min_width(ui, icon, text, color, 0.0)
}

/// [`action`] at least `min_width` wide.
fn action_min_width(
    ui: &mut egui::Ui,
    icon: &str,
    text: &str,
    color: Option<egui::Color32>,
    min_width: f32,
) -> egui::Response {
    let mut label = egui::RichText::new(format!("{icon} {text}"));
    if let Some(color) = color {
        label = label.color(color);
    }
    let button = egui::Button::new(label).wrap_mode(egui::TextWrapMode::Extend);
    let response = ui.add(button.min_size(egui::vec2(min_width, MIN_TOUCH)));
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    keep_focus_in_view(&response);
    response
}

/// [`action`] in a row that wraps, under the id `id`, which can be clicked while `enabled`. egui counts up the ids of a
/// row's widgets: without its own, the focus would jump to the next button when one more widget comes before it.
pub(crate) fn placed_action(ui: &mut egui::Ui, id: egui::Id, enabled: bool, icon: &str, text: &str) -> egui::Response {
    placed_action_reserving(ui, id, enabled, icon, text, text)
}

/// [`placed_action`] as wide as the wider of `text` and `other`, so that the button keeps its width when its text changes.
pub(crate) fn placed_action_reserving(
    ui: &mut egui::Ui,
    id: egui::Id,
    enabled: bool,
    icon: &str,
    text: &str,
    other: &str,
) -> egui::Response {
    let width = button_width(ui, &format!("{icon} {text}")).max(button_width(ui, &format!("{icon} {other}")));
    let (_, rect) = ui.allocate_space(egui::vec2(width, MIN_TOUCH));
    let mut place = ui.new_child(egui::UiBuilder::new().scope_id(id).max_rect(rect));
    if !enabled {
        place.disable();
    }
    action_min_width(&mut place, icon, text, None, width)
}

/// The button "‹ `page`" above the title of a record's page, which leads back to the page `page` lists the records on;
/// returns whether it was clicked.
pub(crate) fn back_button(ui: &mut egui::Ui, page: &str) -> bool {
    back_button_named(ui, page, &t!("nav.back", page = page))
}

/// [`back_button`] with the accessible name `name`, for a page whose name does not fit "Back to `page`". A long `page`
/// is cut with "…" to the width the row has left, never below [`MIN_TOUCH`].
pub(crate) fn back_button_named(ui: &mut egui::Ui, page: &str, name: &str) -> bool {
    let button = egui::Button::new(format!("{CARET_LEFT} {page}"))
        .min_size(egui::Vec2::splat(MIN_TOUCH))
        .truncate();
    let response = ui.add(button);
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    keep_focus_in_view(&response);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// A header with a long title, an Edit action and, when given, a dot of `dot`.
    fn long_header(dot: Option<egui::Color32>) -> (Harness<'static>, String) {
        let title = "Studio ".repeat(20);
        let shown = title.clone();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(600.0, 400.0))
            .with_context_setup(oh3_ui::style::apply)
            .build_ui(move |ui| header(ui, &shown, dot, |ui| drop(ui.button("Edit"))));
        harness.run();
        (harness, title)
    }

    #[rstest::rstest]
    #[case::without_a_dot(None)]
    #[case::with_a_dot(Some(egui::Color32::from_rgb(1, 2, 3)))]
    fn the_header_wraps_a_long_title_and_puts_the_actions_right(#[case] dot: Option<egui::Color32>) {
        let (harness, title) = long_header(dot);

        let heading = harness.get_by_role_and_label(Role::Heading, &title).rect();
        let action = harness.get_by_role_and_label(Role::Button, "Edit").rect();
        assert!(heading.height() > 2.0 * oh3_ui::style::TITLE, "one line: {heading:?}");
        assert!(heading.right() < action.left(), "{heading:?} overlaps {action:?}");
        assert!(
            (600.0 - action.right()) < 20.0,
            "action not at the right edge: {action:?}"
        );
    }

    #[test]
    fn a_20_point_dot_sits_left_of_the_title_centred_on_its_first_line() {
        let fill = egui::Color32::from_rgb(1, 2, 3);
        let (harness, title) = long_header(Some(fill));

        let heading = harness.get_by_role_and_label(Role::Heading, &title).rect();
        let first_line = harness
            .ctx
            .fonts_mut(|fonts| fonts.row_height(&egui::FontId::proportional(oh3_ui::style::TITLE)));
        let dots = oh3_ui::test_support::filled_circles(&harness, fill);
        assert_eq!(dots.len(), 1, "{dots:?}");
        let (centre, diameter) = dots[0];
        assert_eq!(diameter, 20.0);
        assert!(centre.x + 10.0 < heading.left(), "{centre:?} not left of {heading:?}");
        let line_centre = heading.top() + first_line / 2.0;
        assert!(
            (centre.y - line_centre).abs() < 0.5,
            "{centre:?}, first line's centre {line_centre}"
        );
    }

    #[test]
    fn without_a_dot_the_header_paints_no_circle() {
        let (harness, _) = long_header(None);

        let circles = oh3_ui::test_support::shapes(&harness)
            .into_iter()
            .filter(|shape| matches!(shape, egui::Shape::Circle(_)))
            .count();
        assert_eq!(circles, 0);
    }
}
