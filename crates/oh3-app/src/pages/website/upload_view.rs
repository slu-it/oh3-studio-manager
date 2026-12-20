//! The upload section of the Website tab: the checkbox, the fields, "Speichern" and "Verbindung testen", and the lines
//! about the save, the test and the last upload (ADR 0027). It reads an [`UploadView`] and returns what the user asked.

use egui::{Checkbox, Id, Label, Response, RichText, TextEdit, Ui, UiBuilder, vec2};
use egui_phosphor::regular::{FLOPPY_DISK, PLUGS_CONNECTED, SEAL_CHECK};
use oh3_ui::style::{MIN_TOUCH, keep_focus_in_view};
use oh3_upload::secret::Where;
use oh3_upload::{HostKey, Password, TestOutcome, UploadError};
use rust_i18n::t;

use super::upload_form::UploadForm;
use super::upload_text::error_text;
use super::{
    PasswordState, SaveState, TestResult, TestState, UploadRequest, UploadView, WebsiteTabState, clicked,
    placed_action, when,
};
use crate::app::website_status::LastUpload;
use crate::pages::placed_action_reserving;

/// Draws the section and returns what the user asked of it. The form is made from the saved settings when the
/// section is first drawn and again when a save changed them. Every widget that takes the focus has an id of its
/// own, so that lines coming and going around it do not move the focus.
pub(super) fn show(ui: &mut Ui, tab: &mut WebsiteTabState, view: UploadView<'_>) -> Option<UploadRequest> {
    let form = match &mut tab.form {
        Some(form) if form.follows(view.settings) => form,
        slot => slot.insert(UploadForm::from_settings(view.settings)),
    };

    ui.add_space(ui.spacing().item_spacing.y);
    ui.add(Label::new(RichText::new(t!("upload.heading")).strong()).wrap());
    let scope = UiBuilder::new().scope_id(Id::unique("website-upload-enabled"));
    let enabled = ui
        .scope_builder(scope, |ui| {
            ui.add(Checkbox::new(&mut form.enabled, t!("upload.enable")))
        })
        .inner;
    keep_focus_in_view(&enabled);
    if form.enabled {
        fields(ui, form, view.password);
    }

    let mut request = buttons(ui, form, view);
    ui.add_space(ui.spacing().item_spacing.y);
    if let Some(trust) = lines(ui, form, view) {
        request = Some(trust);
    }
    // The user is looking at the form with the box ticked: only now may a keychain prompt come.
    if request.is_none() && form.enabled && view.password == PasswordState::Unknown && !form.load_asked {
        form.load_asked = true;
        request = Some(UploadRequest::LoadPassword);
    }
    request
}

/// The fields with their labels and, once edited, their problems.
fn fields(ui: &mut Ui, form: &mut UploadForm, state: PasswordState) {
    let hint = t!("upload.host_hint");
    let host = field(
        ui,
        Id::unique("website-upload-host"),
        &t!("upload.host"),
        &mut form.host,
        Some(&hint),
    );
    touch(&host, &mut form.touched.host);
    problem(ui, form.problems(state).host && form.touched.host, "upload.error_host");

    let port = field(
        ui,
        Id::unique("website-upload-port"),
        &t!("upload.port"),
        &mut form.port,
        None,
    );
    if port.changed() {
        form.port.retain(|c| c.is_ascii_digit());
    }
    touch(&port, &mut form.touched.port);
    problem(ui, form.problems(state).port && form.touched.port, "upload.error_port");

    let user = field(
        ui,
        Id::unique("website-upload-user"),
        &t!("upload.user"),
        &mut form.user,
        None,
    );
    touch(&user, &mut form.touched.user);
    problem(ui, form.problems(state).user && form.touched.user, "upload.error_user");

    let saved = t!("upload.password_saved");
    let loading = t!("upload.password_loading");
    let hint = match state {
        PasswordState::Known(Some(_)) => Some(&*saved),
        PasswordState::Unknown | PasswordState::Loading => Some(&*loading),
        PasswordState::Known(None) => None,
    };
    let password = password_field(
        ui,
        Id::unique("website-upload-password"),
        &t!("upload.password"),
        &mut form.password,
        hint,
    );
    touch(&password, &mut form.touched.password);
    problem(
        ui,
        form.problems(state).password && form.touched.password,
        "upload.error_password",
    );

    let hint = t!("upload.folder_hint");
    field(
        ui,
        Id::unique("website-upload-folder"),
        &t!("upload.folder"),
        &mut form.folder,
        Some(&hint),
    );
    ui.add(Label::new(RichText::new(t!("upload.folder_note")).weak()).wrap());
}

/// A field counts as touched once its text changed or the focus left it.
fn touch(response: &Response, touched: &mut bool) {
    *touched |= response.changed() || response.lost_focus();
}

/// The inline problem under a field, in the error colour; nothing while `shown` is false.
fn problem(ui: &mut Ui, shown: bool, key: &str) {
    if shown {
        let color = ui.visuals().error_fg_color;
        ui.add(Label::new(RichText::new(t!(key)).small().color(color)).wrap());
    }
}

/// A label above a single-line field as wide as the row, as the sheets draw one (`oh3-sheets` keeps its own private).
fn field(ui: &mut Ui, id: Id, label: &str, text: &mut String, hint: Option<&str>) -> Response {
    edit(ui, id, label, TextEdit::singleline(text), hint)
}

/// [`field`] that shows dots for the text, and exposes none of it to a screen reader.
fn password_field(ui: &mut Ui, id: Id, label: &str, text: &mut String, hint: Option<&str>) -> Response {
    edit(ui, id, label, TextEdit::singleline(text).password(true), hint)
}

fn edit(ui: &mut Ui, id: Id, label: &str, edit: TextEdit<'_>, hint: Option<&str>) -> Response {
    let label = ui.label(label);
    let mut edit = edit
        .id(id)
        .desired_width(f32::INFINITY)
        .min_size(vec2(0.0, MIN_TOUCH))
        // The theme's style puts the text at the top of a field taller than its row.
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::symmetric(12, 8));
    if let Some(hint) = hint {
        edit = edit.hint_text(hint.to_owned());
    }
    let field = ui.add(edit).labelled_by(label.id);
    keep_focus_in_view(&field);
    field
}

/// "Speichern" and, while ticked, "Verbindung testen"; each returns its request when clicked.
fn buttons(ui: &mut Ui, form: &mut UploadForm, view: UploadView<'_>) -> Option<UploadRequest> {
    let invalid = form.problems(view.password).any();
    let saving = matches!(view.save, SaveState::Saving);
    let running = matches!(view.test, TestState::Running);
    let mut request = None;
    ui.add_space(ui.spacing().item_spacing.y);
    ui.horizontal_wrapped(|ui| {
        let plain_save = t!("upload.save");
        let text = if saving {
            t!("upload.saving")
        } else {
            plain_save.clone()
        };
        let enabled = !(saving || form.enabled && invalid);
        let button = placed_action_reserving(
            ui,
            Id::unique("website-upload-save"),
            enabled,
            FLOPPY_DISK,
            &text,
            &plain_save,
        );
        if clicked(ui, &button) {
            let settings = form.settings(view.settings);
            // A password typed while the box is unticked is not sent: the fields were hidden.
            let typed = std::mem::take(&mut form.password);
            // The empty field is not a missing password to name while the typed one is being stored.
            form.touched.password = false;
            let password = (form.enabled && !typed.is_empty()).then(|| Password::new(typed));
            request = Some(UploadRequest::Save { settings, password });
        }
        if form.enabled {
            let plain_test = t!("upload.test");
            let text = if running {
                t!("upload.testing")
            } else {
                plain_test.clone()
            };
            let enabled = !running && !invalid;
            let button = placed_action_reserving(
                ui,
                Id::unique("website-upload-test"),
                enabled,
                PLUGS_CONNECTED,
                &text,
                &plain_test,
            );
            if clicked(ui, &button) {
                let password = (!form.password.is_empty()).then(|| Password::new(form.password.clone()));
                request = Some(UploadRequest::Test {
                    settings: form.settings(view.settings),
                    password,
                });
            }
        }
    });
    request
}

/// The lines under the buttons: the save, the file warning, the test, the pending trust and the last upload. A key
/// prompt's button returns its request.
fn lines(ui: &mut Ui, form: &UploadForm, view: UploadView<'_>) -> Option<UploadRequest> {
    let error = ui.visuals().error_fg_color;
    let warn = ui.visuals().warn_fg_color;
    let mut request = None;
    match view.save {
        SaveState::Idle | SaveState::Saving => {}
        SaveState::Saved => line(ui, None, t!("upload.saved").into_owned()),
        SaveState::Failed(failure) => line(
            ui,
            Some(error),
            t!("upload.password_failed", detail = failure.to_string()).into_owned(),
        ),
        SaveState::NotDone(detail) => line(
            ui,
            Some(error),
            t!("upload.not_done", detail = detail.as_str()).into_owned(),
        ),
    }
    if view.password == PasswordState::Known(Some(Where::File)) {
        line(ui, Some(warn), t!("upload.file_warning").into_owned());
    }
    if let TestState::Done(server, result) = view.test {
        match result {
            TestResult::Reached(TestOutcome::Writable) => line(ui, None, t!("upload.test_ok").into_owned()),
            TestResult::Reached(TestOutcome::FolderMissing) => {
                line(ui, None, t!("upload.test_folder_missing").into_owned());
            }
            TestResult::NoPassword => line(ui, None, t!("upload.test_no_password").into_owned()),
            TestResult::Failed(failure) => {
                let id = Id::unique("website-upload-trust-test");
                request = failed(
                    ui,
                    failure,
                    id,
                    (&server.host, server.port),
                    // Another server's key is not the saved server's, whatever it equals.
                    view.settings.trusted().filter(|_| {
                        let saved = view.settings.target();
                        (server.host.as_str(), server.port) == (saved.host.as_str(), saved.port)
                    }),
                    |text| text,
                );
            }
        }
    }
    let pending = form.server().is_some_and(|(host, port)| {
        view.pending_trust
            .is_some_and(|pending| pending.host == host && pending.port == port)
    });
    if pending {
        ui.add(Label::new(RichText::new(t!("upload.key_pending")).weak()).wrap());
    }
    match view.last_upload {
        None | Some(LastUpload::Off) => {}
        Some(LastUpload::Done { at }) => {
            let text = t!("upload.uploaded", when = when(at.timestamp()));
            ui.add(Label::new(RichText::new(text).weak()).wrap());
        }
        Some(LastUpload::Failed(failure)) => {
            let id = Id::unique("website-upload-trust-last");
            let target = view.settings.target();
            let trusted = view.settings.trusted();
            let trust = failed(ui, failure, id, (&target.host, target.port), trusted, |text| {
                t!("upload.upload_failed", error = text).into_owned()
            });
            request = request.or(trust);
        }
        Some(LastUpload::NoPassword) => line(ui, Some(warn), t!("upload.no_password_saved").into_owned()),
        Some(LastUpload::PasswordUnreadable(failure)) => line(
            ui,
            Some(error),
            t!("upload.password_unreadable", detail = failure.to_string()).into_owned(),
        ),
        Some(LastUpload::PasswordLoadEnded) => {
            line(ui, Some(error), t!("upload.password_load_ended").into_owned());
        }
    }
    request
}

/// A wrapping line, in `color` when given.
fn line(ui: &mut Ui, color: Option<egui::Color32>, text: String) {
    let text = RichText::new(text);
    ui.add(Label::new(color.map_or(text.clone(), |color| text.color(color))).wrap());
}

/// A failure: the key prompt for a key error, else its text through `phrase`, in the error colour. A prompt's button
/// returns the request to trust the key for `server`. A prompt for the key that `trusted` already is gives way to a
/// note that it is used at the next upload.
fn failed(
    ui: &mut Ui,
    failure: &UploadError,
    trust: Id,
    server: (&str, u16),
    trusted: Option<&HostKey>,
    phrase: impl FnOnce(String) -> String,
) -> Option<UploadRequest> {
    let error = ui.visuals().error_fg_color;
    let (key, changed) = match failure {
        UploadError::KeyUnknown(key) => (key, false),
        UploadError::KeyChanged { offered, .. } => (offered, true),
        _ => {
            line(ui, Some(error), phrase(error_text(failure)));
            return None;
        }
    };
    if trusted == Some(key) {
        ui.add(Label::new(RichText::new(t!("upload.key_trusted")).weak()).wrap());
        return None;
    }
    let text = RichText::new(error_text(failure));
    let (text, note, button) = if changed {
        (text.color(error), t!("upload.key_check"), t!("upload.key_trust_new"))
    } else {
        (text, t!("upload.key_compare"), t!("upload.key_trust"))
    };
    ui.add(Label::new(text).wrap().selectable(true));
    ui.add(Label::new(note).wrap());
    ui.add_space(ui.spacing().item_spacing.y);
    let trust = placed_action(ui, trust, true, SEAL_CHECK, &button);
    clicked(ui, &trust).then(|| trust_request(key, server))
}

fn trust_request(key: &HostKey, (host, port): (&str, u16)) -> UploadRequest {
    UploadRequest::Trust {
        key: key.clone(),
        host: host.to_owned(),
        port,
    }
}
