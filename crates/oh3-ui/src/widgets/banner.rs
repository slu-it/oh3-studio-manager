//! The error banner above a page: tells that a change could not be saved or the studios not loaded, shows
//! why, and can be dismissed.

use egui::accesskit::Role;
use egui::{Button, Color32, Frame, RichText, Ui, WidgetInfo};
use egui_phosphor::regular::{WARNING, X};
use rust_i18n::t;

use crate::directory::Directory;
use crate::store::{Failure, FailureKind};
use crate::style::MIN_TOUCH;

/// Fraction of the error colour in the banner's fill; the rest is transparent, so the page shows through.
const FILL_STRENGTH: f32 = 0.15;
/// Space between the banner's edge and its content.
const PADDING: i8 = 12;

/// The banner's fill: the destructive colour, faint, so it reads on a dark and on a light panel.
pub(crate) fn fill(visuals: &egui::Visuals) -> Color32 {
    crate::style::destructive(visuals).gamma_multiply(FILL_STRENGTH)
}

/// The line below the banner's title: the technical text, but a refusal for a deleted customer whom `directory` knows is said
/// by their name in the user's language.
fn detail(failure: &Failure, directory: &Directory) -> String {
    let customer = failure.deleted_customer.and_then(|id| directory.customer(id));
    customer.map_or_else(
        || failure.detail.clone(),
        |customer| t!("banner.deleted_customer", name = customer.details.name()).into_owned(),
    )
}

/// Draws the banner for `failure`: the generic text for its kind and its `detail` below; returns whether it was
/// dismissed.
pub fn show(ui: &mut Ui, failure: &Failure, directory: &Directory) -> bool {
    let error = crate::style::destructive(ui.visuals());
    let mut dismissed = false;
    Frame::new()
        .fill(fill(ui.visuals()))
        .stroke(egui::Stroke::new(1.0, error.gamma_multiply(0.5)))
        .corner_radius(crate::style::CARD_CORNER)
        .inner_margin(PADDING)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.label(RichText::new(WARNING).color(error).size(24.0));
                    ui.vertical(|ui| {
                        ui.label(match failure.kind {
                            FailureKind::Load => t!("banner.load_failed"),
                            FailureKind::Save => t!("banner.save_failed"),
                            FailureKind::Backup => t!("banner.backup_failed"),
                            FailureKind::Restore => t!("banner.restore_failed"),
                            FailureKind::Website => t!("banner.website_failed"),
                            FailureKind::WebsiteUpload => t!("banner.website_upload_failed"),
                        });
                        ui.label(RichText::new(detail(failure, directory)).small().weak());
                    });
                },
                |ui| {
                    let label = t!("banner.dismiss");
                    let close = ui.add(
                        Button::new(RichText::new(X).size(20.0))
                            .frame(false)
                            .min_size(egui::vec2(MIN_TOUCH, MIN_TOUCH)),
                    );
                    close.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label));
                    dismissed = close.clicked();
                },
            );
        });
    dismissed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{customer, customer_id, shapes};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use oh3_storage::StorageError;

    fn harness(locale: &str) -> Harness<'static, bool> {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 300.0))
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, closed: &mut bool| {
                    *closed |= show(ui, &Failure::new(FailureKind::Save, "disk full"), &Directory::default());
                },
                false,
            );
        harness.run();
        harness
    }

    #[test]
    fn it_shows_the_generic_text_and_the_technical_detail() {
        let harness = harness("de");

        harness.get_by_label("Die Änderung konnte nicht gespeichert werden.");
        harness.get_by_label("disk full");
    }

    #[rstest::rstest]
    #[case::german(
        "de",
        1,
        "Anna Weber ist gelöscht. Neue oder künftige Kalendereinträge sind für diesen Kunden nicht möglich."
    )]
    #[case::english(
        "en",
        1,
        "Anna Weber has been deleted. New or upcoming calendar entries are not possible for this customer."
    )]
    // Their list could not be read: the technical text is all there is.
    #[case::a_customer_the_app_does_not_know(
        "de",
        9,
        "customer 00000000-0000-0000-0000-000000000009 is deleted and gets no upcoming booking or entry"
    )]
    fn a_refusal_for_a_deleted_customer_names_them_in_the_users_language(
        #[case] locale: &str,
        #[case] refused: u128,
        #[case] expected: &str,
    ) {
        rust_i18n::set_locale(locale);
        let anna = oh3_core::Customer {
            archived: true,
            ..customer(1, "Anna Weber", "", "")
        };
        let directory = Directory::of_customers(vec![anna]);
        let id = customer_id(refused);
        let failure = Failure::save(&StorageError::UpcomingForDeletedCustomer { id });

        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 300.0))
            .with_context_setup(crate::style::apply)
            .build_ui(move |ui| {
                show(ui, &failure, &directory);
            });
        harness.run();

        harness.get_by_label(expected);
        assert_eq!(
            harness.query_by_label_contains("00000000").is_some(),
            refused == 9,
            "the id"
        );
    }

    #[rstest::rstest]
    #[case::german("de", "Datensicherung fehlgeschlagen")]
    #[case::english("en", "Backup failed")]
    fn a_backup_failure_has_its_own_title_and_shows_the_technical_text(#[case] locale: &str, #[case] title: &str) {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 300.0))
            .with_context_setup(crate::style::apply)
            .build_ui(|ui| {
                show(
                    ui,
                    &Failure::new(FailureKind::Backup, "no space left"),
                    &Directory::default(),
                );
            });
        harness.run();

        harness.get_by_label(title);
        harness.get_by_label("no space left");
    }

    #[rstest::rstest]
    #[case::german("de", "Die Kalender für die Website konnten nicht erzeugt werden.")]
    #[case::english("en", "The website calendars could not be made.")]
    fn a_website_failure_has_its_own_title_and_shows_the_technical_text(#[case] locale: &str, #[case] title: &str) {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 300.0))
            .with_context_setup(crate::style::apply)
            .build_ui(|ui| {
                show(
                    ui,
                    &Failure::new(FailureKind::Website, "permission denied"),
                    &Directory::default(),
                );
            });
        harness.run();

        harness.get_by_label(title);
        harness.get_by_label("permission denied");
    }

    #[rstest::rstest]
    #[case::german("de", "Die Website-Dateien konnten nicht hochgeladen werden.")]
    #[case::english("en", "The website files could not be uploaded.")]
    fn a_website_upload_failure_has_its_own_title_and_shows_the_technical_text(
        #[case] locale: &str,
        #[case] title: &str,
    ) {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 300.0))
            .with_context_setup(crate::style::apply)
            .build_ui(|ui| {
                show(
                    ui,
                    &Failure::new(FailureKind::WebsiteUpload, "login refused"),
                    &Directory::default(),
                );
            });
        harness.run();

        harness.get_by_label(title);
        harness.get_by_label("login refused");
    }

    #[rstest::rstest]
    #[case::german("de", "Wiederherstellen fehlgeschlagen")]
    #[case::english("en", "Restore failed")]
    fn a_restore_failure_has_its_own_title_and_shows_the_text(#[case] locale: &str, #[case] title: &str) {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 300.0))
            .with_context_setup(crate::style::apply)
            .build_ui(|ui| {
                show(
                    ui,
                    &Failure::new(FailureKind::Restore, "not a backup"),
                    &Directory::default(),
                );
            });
        harness.run();

        harness.get_by_label(title);
        harness.get_by_label("not a backup");
    }

    #[test]
    fn it_speaks_english() {
        let harness = harness("en");

        harness.get_by_label("The change could not be saved.");
        harness.get_by_role_and_label(Role::Button, "Dismiss message");
    }

    #[test]
    fn the_close_button_is_a_touch_target_and_reports_the_dismissal() {
        let mut harness = harness("de");
        let close = harness.get_by_role_and_label(Role::Button, "Meldung schließen");
        let rect = close.rect();
        assert!(rect.width() >= MIN_TOUCH && rect.height() >= MIN_TOUCH, "{rect:?}");
        assert!(!*harness.state(), "setup");

        close.click();
        harness.run();

        assert!(*harness.state());
    }

    #[test]
    fn the_fill_is_a_faint_destructive_colour_in_both_themes() {
        for visuals in [egui::Visuals::dark(), egui::Visuals::light()] {
            let fill = fill(&visuals);
            let red = crate::style::destructive(&visuals);
            assert_eq!(
                fill,
                red.gamma_multiply(FILL_STRENGTH),
                "dark mode {}",
                visuals.dark_mode
            );
            assert!((10..=60).contains(&fill.a()), "alpha {}", fill.a());
        }
    }

    /// The first section of the painted text containing `needle`: its colour and font size.
    fn text_look(harness: &Harness<'static, bool>, needle: &str) -> (egui::Color32, f32) {
        let found = shapes(harness).into_iter().find_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text().contains(needle) => {
                let format = &text.galley.job.sections[0].format;
                Some((format.color, format.font_id.size))
            }
            _ => None,
        });
        found.unwrap_or_else(|| panic!("{needle} not painted"))
    }

    #[test]
    fn the_frame_is_filled_with_the_banner_fill_and_the_icon_is_destructive() {
        let harness = harness("de");
        let visuals = egui::Visuals::dark();

        let filled = shapes(&harness)
            .into_iter()
            .any(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.fill == fill(&visuals)));
        assert!(filled, "no rect with the banner fill");
        assert_eq!(text_look(&harness, WARNING).0, crate::style::destructive(&visuals));
    }

    #[test]
    fn the_technical_text_is_small_and_weak() {
        let harness = harness("de");

        let (color, size) = text_look(&harness, "disk full");

        assert_eq!(size, crate::style::SMALL);
        assert_eq!(color, egui::Visuals::dark().weak_text_color());
    }
}
