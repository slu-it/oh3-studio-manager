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
}

/// What a save came to.
#[derive(Debug, Default)]
pub(crate) enum SaveState {
    #[default]
    Idle,
    /// The password is being stored; a second save is ignored meanwhile.
    Saving,
    /// The password was stored here.
    Saved(
        #[expect(
            dead_code,
            reason = "the tab warns by where the password is stored, which the view has too"
        )]
        Where,
    ),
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
    /// A test of this server runs; a second one is ignored meanwhile.
    Running(
        #[cfg_attr(not(test), expect(dead_code, reason = "the tab only needs to know that a test runs"))] TestedServer,
    ),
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
    /// Where the stored password is kept; `None` when none is stored.
    pub(crate) password_place: Option<Where>,
    pub(crate) save: &'a SaveState,
    pub(crate) test: &'a TestState,
    /// The website thread's newest upload result.
    pub(crate) last_upload: Option<&'a LastUpload>,
    pub(crate) pending_trust: Option<&'a PendingTrust>,
}
