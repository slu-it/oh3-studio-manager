//! The SFTP transport (ADR 0027): the connection with the host-key check before the password, the login, the
//! [`Remote`](crate::Remote) over an SFTP session, and the two entry points the website thread calls. Each call runs
//! its own current-thread tokio runtime and blocks the calling thread until it is done; no async leaves this module.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::{HostKey, Password, Remote, Report, Target, TestOutcome, UploadError, UploadMap, run, test_folder};
use remote::SftpRemote;

mod connect;
mod errors;
mod remote;

/// The time limit of each step: the TCP connect (per address), the SSH handshake, the login, opening the SFTP session
/// and each SFTP call.
const TIMEOUT: Duration = Duration::from_secs(15);

/// How long the end of a session waits for the server to close the SFTP channel.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// One server, login and trusted key to upload to or test, with the time limit of each step.
#[derive(Debug, Clone, Copy)]
pub struct Transport<'a> {
    target: &'a Target,
    password: &'a Password,
    trusted: Option<&'a HostKey>,
    timeout: Duration,
    close_wait: Duration,
}

impl<'a> Transport<'a> {
    /// The transport for `target` with the trusted key (none yet: the server's key is unknown), each step limited to
    /// 15 s: the TCP connect (per address), the SSH handshake, the login, opening the SFTP session and each SFTP call.
    pub fn new(target: &'a Target, password: &'a Password, trusted: Option<&'a HostKey>) -> Self {
        Self {
            target,
            password,
            trusted,
            timeout: TIMEOUT,
            close_wait: CLOSE_WAIT,
        }
    }

    /// Each step's time limit instead of 15 s (an SFTP call's in whole seconds, at least one): shorter for the tests.
    #[must_use]
    pub fn with_timeout(self, timeout: Duration) -> Self {
        Self { timeout, ..self }
    }

    /// How long the end of the session waits for the server to close the SFTP channel, instead of 2 s: for the tests.
    #[must_use]
    pub fn with_close_wait(self, close_wait: Duration) -> Self {
        Self { close_wait, ..self }
    }

    /// See [`upload()`].
    ///
    /// # Errors
    /// See [`upload()`].
    pub fn upload(
        &self,
        local_dir: &Path,
        map: &mut UploadMap,
        deadline: Instant,
        now: &dyn Fn() -> Instant,
    ) -> Result<Report, UploadError> {
        self.session(|remote| run(remote, &self.target.folder, local_dir, map, deadline, now))
    }

    /// See [`test_connection()`].
    ///
    /// # Errors
    /// See [`test_connection()`].
    pub fn test_connection(&self) -> Result<TestOutcome, UploadError> {
        self.session(|remote| test_folder(remote, &self.target.folder))
    }

    /// Connects and logs in on a runtime of its own, does `work` on the SFTP session and closes the connection, also
    /// after `work` failed.
    fn session<T>(&self, work: impl FnOnce(&mut dyn Remote) -> Result<T, UploadError>) -> Result<T, UploadError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| UploadError::Other {
                detail: error.to_string(),
            })?;
        let connection = runtime.block_on(connect::open(self.target, self.password, self.trusted, self.timeout))?;
        let result = work(&mut SftpRemote::new(&runtime, &connection));
        runtime.block_on(connection.close(self.close_wait));
        result
    }
}

/// Connects to `target`, checks the server's key against `trusted` before sending the password, logs in, mirrors the
/// generated files of `local_dir` into the target's folder ([`run()`](crate::run)) and closes the connection. Blocks
/// the calling thread; each step has its own time limit (15 s), and the mirror stops at `deadline`.
///
/// # Errors
/// The server is unreachable, a step timed out, the key is unknown or changed (then no password was sent), the login
/// was refused, or the mirror run failed.
pub fn upload(
    target: &Target,
    password: &Password,
    trusted: Option<&HostKey>,
    local_dir: &Path,
    map: &mut UploadMap,
    deadline: Instant,
    now: &dyn Fn() -> Instant,
) -> Result<Report, UploadError> {
    Transport::new(target, password, trusted).upload(local_dir, map, deadline, now)
}

/// Connects and logs in as [`upload()`] does, then checks the target's folder ([`test_folder()`](crate::test_folder)).
///
/// # Errors
/// As [`upload()`], or the folder cannot be written.
pub fn test_connection(
    target: &Target,
    password: &Password,
    trusted: Option<&HostKey>,
) -> Result<TestOutcome, UploadError> {
    Transport::new(target, password, trusted).test_connection()
}
