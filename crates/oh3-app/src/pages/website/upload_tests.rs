//! Tests of the Website tab's upload section: the texts, the form, the requests. Shared fixtures here; the cases are in
//! the modules below.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_ui::settings::UploadSettings;
use oh3_ui::test_support::{focused_name, press};
use oh3_upload::secret::{SecretError, Where};
use oh3_upload::{HostKey, RemoteError, RemoteErrorKind, TestOutcome, UploadError};

use super::tests::text_color;
use super::upload_form::{Problems, UploadForm};
use super::upload_text::error_text;
use super::*;
use crate::app::website_status::LastUpload;

mod behaviour;
mod fields;
mod keys;
mod lines;
mod logic;
mod requests;

const KEY_A: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAICNlD9Gg2s46waOmv2Eoni4q4mHkLtdoXZzWTmEAMQzi";

const KEY_B: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOrG/6vdi1KDiwKZ4fa7Fwq72YrV0CLHPlQIOitYaKtH";

/// Two different real keys (made with ssh-keygen); the fingerprint follows from the key.
fn key(which: char) -> HostKey {
    HostKey::parse(if which == 'a' { KEY_A } else { KEY_B }).unwrap()
}

fn saved() -> UploadSettings {
    let mut settings = UploadSettings::default();
    settings.enabled = true;
    settings.host = "ssh.example.de".into();
    settings.port = 2222;
    settings.user = "stefan".into();
    settings.folder = "kalender".into();
    settings
}

// ---- The section drawn ----

/// What the tab is drawn from and what it returned.
struct Fixture {
    tab: WebsiteTabState,
    studios: Vec<Studio>,
    settings: UploadSettings,
    place: Option<Where>,
    save: SaveState,
    test: TestState,
    last: Option<LastUpload>,
    pending: Option<PendingTrust>,
    requests: Vec<UploadRequest>,
}

type TabHarness = Harness<'static, Fixture>;

/// The saved settings of a complete, switched-on upload.
fn on() -> UploadSettings {
    saved()
}

/// The tab in an 800 x 1400 window (everything in view) with `settings` saved and a password stored in the keychain.
fn tab(locale: &str, settings: UploadSettings) -> TabHarness {
    rust_i18n::set_locale(locale);
    let fixture = Fixture {
        tab: WebsiteTabState::new(
            std::path::PathBuf::from("/data/website"),
            std::sync::Arc::new(|_: &std::path::Path| {}),
        ),
        studios: vec![oh3_ui::test_support::studio(1, "Studio Nord")],
        settings,
        place: Some(Where::Keychain),
        save: SaveState::Idle,
        test: TestState::Idle,
        last: None,
        pending: None,
        requests: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 1400.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let status = WebsiteStatus::default();
                let view = WebsiteView {
                    status: &status,
                    studios: &fixture.studios,
                    tab: &mut fixture.tab,
                    upload: UploadView {
                        settings: &fixture.settings,
                        password_place: fixture.place,
                        save: &fixture.save,
                        test: &fixture.test,
                        last_upload: fixture.last.as_ref(),
                        pending_trust: fixture.pending.as_ref(),
                    },
                };
                if let Some(request) = show(ui, view) {
                    fixture.requests.push(request);
                }
            },
            fixture,
        );
    harness.run();
    harness
}

/// Changes what the tab is drawn from and runs a frame.
fn change(harness: &mut TabHarness, f: impl FnOnce(&mut Fixture)) {
    f(harness.state_mut());
    harness.run();
}

fn asked(harness: &mut TabHarness) -> Vec<UploadRequest> {
    std::mem::take(&mut harness.state_mut().requests)
}

/// The role of the field named `label`: the password's differs.
fn role_of(label: &str) -> Role {
    if matches!(label, "Passwort" | "Password") {
        Role::PasswordInput
    } else {
        Role::TextInput
    }
}

fn input(harness: &TabHarness, label: &str) -> String {
    harness
        .get_by_role_and_label(role_of(label), label)
        .accesskit_node()
        .value()
        .unwrap_or_default()
}

fn type_into(harness: &mut TabHarness, label: &str, text: &str) {
    harness.get_by_role_and_label(role_of(label), label).focus();
    harness.run();
    type_text_in_focus(harness, text);
}

fn type_text_in_focus(harness: &mut TabHarness, text: &str) {
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
}

fn click(harness: &mut TabHarness, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}

fn has(harness: &TabHarness, role: Role, label: &str) -> bool {
    harness.query_by_role_and_label(role, label).is_some()
}

fn disabled(harness: &TabHarness, label: &str) -> bool {
    harness
        .get_by_role_and_label(Role::Button, label)
        .accesskit_node()
        .is_disabled()
}

fn label_exists(harness: &TabHarness, text: &str) -> bool {
    harness.query_by_role_and_label(Role::Label, text).is_some()
}

/// The placeholder the field named `label` names for a screen reader; none while it has none.
fn placeholder(harness: &TabHarness, label: &str) -> Option<String> {
    harness
        .get_by_role_and_label(role_of(label), label)
        .accesskit_node()
        .placeholder()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn server() -> TestedServer {
    TestedServer {
        host: "tested.example.de".into(),
        port: 2200,
    }
}

fn secret_failure() -> SecretError {
    SecretError::Keychain {
        detail: "locked".into(),
    }
}

fn done() -> LastUpload {
    LastUpload::Done {
        at: jiff::civil::date(2026, 12, 20)
            .at(14, 3, 0, 0)
            .in_tz("Europe/Berlin")
            .unwrap(),
        uploaded: 3,
        removed: 1,
    }
}

fn pending(host: &str, port: u16) -> PendingTrust {
    PendingTrust {
        key: key('a'),
        host: host.into(),
        port,
    }
}
