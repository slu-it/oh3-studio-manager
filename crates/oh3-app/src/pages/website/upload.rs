//! What the Website tab's upload section asks the app to do and what it reads (ADR 0027). The section's drawing is
//! in `upload_view`. The app saves, tests and trusts; the tab only returns requests.

use oh3_ui::settings::UploadSettings;
use oh3_upload::secret::{SecretError, Where};
use oh3_upload::{HostKey, Password, TestOutcome, UploadError};

use crate::app::website_status::LastUpload;

/// What the user asked of the upload section this frame. No `Debug` of it shows a password: [`Password`]'s is `***`.
#[derive(Debug)]
pub(crate) enum UploadRequest {
    /// Keep these settings and, if typed, this password; `None` keeps the stored one.
    Save {
        settings: UploadSettings,
        password: Option<Password>,
    },
    /// Test the connection with the fields as they stand, saved or not; `None` uses the stored password.
    Test {
        settings: UploadSettings,
        password: Option<Password>,
    },
    /// Trust `key` for the server `host`:`port` (the key a test showed).
    Trust { key: HostKey, host: String, port: u16 },
    /// Forget a finished test's result: the tab or the page was left. A running test goes on.
    ClearTest,
    /// Load the stored password: the form is ticked and nothing is known of it yet. Sent once per visit.
    LoadPassword,
}

/// What the tab knows of the stored password (ADR 0027).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PasswordState {
    /// Not loaded yet, and no load runs.
    #[default]
    Unknown,
    /// A load runs.
    Loading,
    /// Loaded: where it is stored, `None` when none is.
    Known(Option<Where>),
}

/// What a save came to.
#[derive(Debug, Default)]
pub(crate) enum SaveState {
    #[default]
    Idle,
    /// The password is being stored; a second save is ignored meanwhile.
    Saving,
    /// The password was stored; the tab warns by where from the view's password state.
    Saved,
    /// The password could not be stored: the old one stays; the settings were saved.
    Failed(SecretError),
    /// The save could not run to its end (no thread, or it ended without an answer); the reason. The old password
    /// stays; the settings were saved.
    NotDone(String),
}

/// What a connection test came to.
#[derive(Debug)]
pub(crate) enum TestResult {
    /// The server answered: the folder is writable or will be made.
    Reached(TestOutcome),
    /// There is no password to test with: nothing was started.
    NoPassword,
    /// The test failed; an unknown or changed key keeps the keys for the prompt to trust one.
    Failed(UploadError),
}

/// The server a test ran or runs against: the host as tested (trimmed) and the port, which a `Trust` for its key names,
/// whatever the fields say by then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TestedServer {
    pub(crate) host: String,
    pub(crate) port: u16,
}

/// The connection test's state.
#[derive(Debug, Default)]
pub(crate) enum TestState {
    #[default]
    Idle,
    /// A test runs (its server is in the app's `Testing`); a second one is ignored meanwhile.
    Running,
    /// The newest result for this server, kept until the next test, a save or a [`UploadRequest::ClearTest`] (the
    /// tab or the page was left).
    Done(TestedServer, TestResult),
}

/// A key trusted for a server that is not the saved one yet: applied by the next save of that `host`:`port`, and used
/// by tests of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingTrust {
    pub(crate) key: HostKey,
    pub(crate) host: String,
    pub(crate) port: u16,
}

/// What the upload section reads, built by the app per frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UploadView<'a> {
    /// The saved settings, with the trusted key of the saved server.
    pub(crate) settings: &'a UploadSettings,
    /// What is known of the stored password.
    pub(crate) password: PasswordState,
    pub(crate) save: &'a SaveState,
    pub(crate) test: &'a TestState,
    /// The website thread's newest upload result.
    pub(crate) last_upload: Option<&'a LastUpload>,
    pub(crate) pending_trust: Option<&'a PendingTrust>,
}
