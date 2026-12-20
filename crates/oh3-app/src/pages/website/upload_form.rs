//! What the upload section's fields hold, what is wrong with them and the settings they make (ADR 0027).

use std::fmt;

use oh3_ui::settings::UploadSettings;

use super::PasswordState;

/// The settings' fields the form shows, to tell whether the saved ones changed under it.
type Shown = (bool, String, u16, String, String);

/// What the fields hold while the section is open.
pub(super) struct UploadForm {
    pub(super) enabled: bool,
    pub(super) host: String,
    pub(super) port: String,
    pub(super) user: String,
    /// Typed, never shown or logged; empty keeps the stored password.
    pub(super) password: String,
    pub(super) folder: String,
    /// The fields the user edited or left: only these show their problem.
    pub(super) touched: Problems,
    /// The tab asked the app to load the stored password: once per form.
    pub(super) load_asked: bool,
    /// The saved settings the fields started from.
    from: Shown,
}

/// What is wrong with the fields.
// One flag per field, shown or not under it: a set of four, not a state.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Problems {
    pub(super) host: bool,
    pub(super) port: bool,
    pub(super) user: bool,
    pub(super) password: bool,
}

impl Problems {
    pub(super) fn any(self) -> bool {
        self.host || self.port || self.user || self.password
    }
}

impl fmt::Debug for UploadForm {
    // The typed password is left out, whatever else is shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadForm")
            .field("enabled", &self.enabled)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

fn shown(settings: &UploadSettings) -> Shown {
    (
        settings.enabled,
        settings.host.clone(),
        settings.port,
        settings.user.clone(),
        settings.folder.clone(),
    )
}

impl UploadForm {
    /// The fields as `settings` has them, with no password typed.
    pub(super) fn from_settings(settings: &UploadSettings) -> Self {
        Self {
            enabled: settings.enabled,
            host: settings.host.clone(),
            port: settings.port.to_string(),
            user: settings.user.clone(),
            password: String::new(),
            folder: settings.folder.clone(),
            touched: Problems::default(),
            load_asked: false,
            from: shown(settings),
        }
    }

    /// Whether the form started from `settings` as they stand: false once a save changed them.
    pub(super) fn follows(&self, settings: &UploadSettings) -> bool {
        self.from == shown(settings)
    }

    /// What is wrong with the fields. A missing password counts only once the app knows that none is stored: while it
    /// is unknown or loads, the empty field is no problem.
    pub(super) fn problems(&self, password: PasswordState) -> Problems {
        Problems {
            host: self.host.trim().is_empty(),
            port: self.port().is_none(),
            user: self.user.trim().is_empty(),
            password: password == PasswordState::Known(None) && self.password.is_empty(),
        }
    }

    /// The port the field holds, 1 to 65535.
    fn port(&self) -> Option<u16> {
        self.port.trim().parse::<u16>().ok().filter(|port| *port != 0)
    }

    /// The server the fields name: the host as trimmed and the port; none while either is invalid.
    pub(super) fn server(&self) -> Option<(String, u16)> {
        let host = self.host.trim();
        let port = self.port()?;
        (!host.is_empty()).then(|| (host.to_owned(), port))
    }

    /// The settings the form makes: a clone of `saved` (which keeps the trusted key), edited with the fields. An
    /// invalid port keeps the saved one.
    pub(super) fn settings(&self, saved: &UploadSettings) -> UploadSettings {
        let mut settings = saved.clone();
        settings.enabled = self.enabled;
        self.host.trim().clone_into(&mut settings.host);
        settings.port = self.port().unwrap_or(saved.port);
        self.user.trim().clone_into(&mut settings.user);
        self.folder.trim().clone_into(&mut settings.folder);
        settings
    }
}
