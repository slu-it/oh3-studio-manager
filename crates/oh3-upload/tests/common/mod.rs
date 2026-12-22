//! An in-process SFTP server for the transport's tests: a russh server with password login only and a russh-sftp
//! handler over an in-memory tree, on `127.0.0.1:<free port>`, on a thread of its own with its own runtime (the client's
//! runtime stays separate, as in the app).
//!
// It answers like OpenSSH 10's `internal-sftp` as the spike measured it (spike-sftp/out/sftp-ops.txt, fake.txt: the
// spike's server, from which this one is made, gave the same answers as OpenSSH for every operation there):
// - a create or mkdir whose parent is missing is `NoSuchFile`, in a read-only folder `PermissionDenied`
// - mkdir on an existing entry, a plain rename onto an existing entry and removing a folder are `Failure`
// - removing or renaming a missing file is `NoSuchFile`
// - `posix-rename@openssh.com` is advertised ("1") and replaces the target
// - the session root is `/` (like a chrooted login), `.` and `` are `/`
// - `readdir` reports each entry's own attributes (lstat): a symlink has mode `0o120777` (41471), and `.` and `..`
//   come first, as OpenSSH sends them
// - a refused password leaves password as the method to go on with (auth.txt), so the session stays open
// Read, not measured (sftp-server passes the path to the system call; `errno_to_portable` maps the errno):
// - symlinks are followed on the way to every path; at its end `stat`, `opendir` and `open` follow them (a create
//   through a dangling link makes its target), `lstat`, `mkdir`, `remove` and the renames act on the link itself;
//   more than 8 links in a row is `ELOOP`, so `NoSuchFile`
// - a `stat` below a folder without search permission is `PermissionDenied` (`EACCES`)
// - the checks run in the kernel's order: a missing entry first (`ENOENT`), then the folder's permission (`EACCES`),
//   then the entry's type or an existing target (`EISDIR`, `EEXIST`: `Failure`)
// Simpler than OpenSSH: files have no mode of their own, so an existing file can always be written; renaming a
// folder is `NoSuchFile` (the upload renames files only); no extension but `posix-rename@openssh.com`.
// Login as sshd with `PasswordAuthentication yes` only: `methods` is password alone; `auth_rejection_time` is 0 for
// speed (sshd delays a refusal, which changes nothing here but the time).

// A test helper: a failed unwrap is the test's failure.
// The russh traits are async; most of these handlers answer at once.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::unused_async_trait_impl,
    dead_code,
    unreachable_pub
)]

mod sftp;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use russh::keys::{Algorithm, HashAlg, PrivateKey, PublicKey};
use russh::server::{Auth, Msg, Session};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use sftp::Sftp;
use tokio::io::{AsyncWriteExt, DuplexStream};
use tokio::net::TcpStream;

/// What the server saw, for the tests to check.
#[derive(Debug, Default)]
pub struct Log {
    /// Every password login attempt, right or wrong.
    pub password_attempts: usize,
    /// Every channel the client sent EOF on.
    pub eofs: usize,
    /// Every channel the server closed after the client's EOF.
    pub closes: usize,
    /// The renames by `posix-rename@openssh.com`.
    pub posix_renames: usize,
    /// The plain SFTP renames.
    pub plain_renames: usize,
    /// How each session ended: `Ok` after the client's disconnect, `Err` with the error otherwise.
    pub sessions: Vec<Result<(), String>>,
}

#[derive(Debug, Default)]
pub(crate) struct Tree {
    files: BTreeMap<String, Vec<u8>>,
    dirs: BTreeSet<String>,
    read_only: BTreeSet<String>,
    /// Folders without search permission: nothing below them can be looked up.
    locked: BTreeSet<String>,
    /// Symlinks by path, with their target as given: absolute, or relative to the link's folder.
    links: BTreeMap<String, String>,
}

#[derive(Debug, Default)]
pub(crate) struct State {
    tree: Tree,
    log: Log,
    /// How long the SFTP handler sleeps before answering a `stat` or `opendir`; none: it answers at once.
    stall: Option<Duration>,
    /// Whether `posix-rename@openssh.com` is missing from the extensions the server offers.
    no_posix_rename: bool,
    /// How long the server sleeps before answering a password; none: it answers at once.
    stall_login: Option<Duration>,
    /// How long the server sleeps between a channel's EOF and closing it; none: it closes at once.
    stall_close: Option<Duration>,
    /// Whether the server refuses the `sftp` subsystem.
    no_sftp: bool,
    /// Whether the server ends its side of the `sftp` channel at once and leaves the channel open.
    sftp_eof: bool,
}

pub(crate) type Shared = Arc<Mutex<State>>;

/// The running server. It lives until the test process ends.
#[derive(Debug, Clone)]
pub struct TestServer {
    pub port: u16,
    /// The server's host key.
    pub key: PublicKey,
    state: Shared,
}

impl TestServer {
    /// A server with the login `user`/`password` and an empty, writable root `/`.
    pub fn start(user: &str, password: &str) -> Self {
        let key = PrivateKey::random(&mut russh::keys::key::safe_rng(), Algorithm::Ed25519).unwrap();
        let state: Shared = Arc::default();
        state.lock().unwrap().tree.dirs.insert("/".to_string());
        let config = Arc::new(russh::server::Config {
            keys: vec![key.clone()],
            methods: MethodSet::from(&[MethodKind::Password][..]),
            auth_rejection_time: Duration::ZERO,
            auth_rejection_time_initial: Some(Duration::ZERO),
            ..Default::default()
        });
        let login = Login {
            user: user.to_string(),
            password: password.to_string(),
        };
        let (port_tx, port_rx) = std::sync::mpsc::channel();
        let thread_state = state.clone();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(serve(config, login, thread_state, port_tx));
        });
        let port = port_rx.recv().unwrap();
        Self {
            port,
            key: key.public_key().clone(),
            state,
        }
    }

    /// The host key as OpenSSH writes it: `<algorithm> <base64>`.
    pub fn key_line(&self) -> String {
        self.key.to_openssh().unwrap()
    }

    /// The host key's fingerprint as `ssh-keygen -lf` shows it.
    pub fn fingerprint(&self) -> String {
        self.key.fingerprint(HashAlg::Sha256).to_string()
    }

    /// Adds a folder (its parent must exist).
    pub fn dir(&self, path: &str) {
        self.state().tree.dirs.insert(path.to_string());
    }

    /// Adds a file (its folder must exist).
    pub fn file(&self, path: &str, bytes: &[u8]) {
        self.state().tree.files.insert(path.to_string(), bytes.to_vec());
    }

    /// Adds a symlink at `path` (its folder must exist) to `target`, absolute or relative to the link's folder.
    pub fn symlink(&self, path: &str, target: &str) {
        self.state().tree.links.insert(path.to_string(), target.to_string());
    }

    /// Takes a folder's search permission: a `stat` of anything below it is refused.
    pub fn locked(&self, path: &str) {
        self.state().tree.locked.insert(path.to_string());
    }

    /// Makes a folder read-only: nothing can be created, renamed or removed in it.
    pub fn read_only(&self, path: &str) {
        self.state().tree.read_only.insert(path.to_string());
    }

    /// From the next SFTP session on, `posix-rename@openssh.com` is not offered (as on servers other than OpenSSH).
    pub fn without_posix_rename(&self) {
        self.state().no_posix_rename = true;
    }

    /// From now on, the `sftp` subsystem is refused (the channel stays open).
    pub fn refuse_sftp(&self) {
        self.state().no_sftp = true;
    }

    /// From now on, the `sftp` subsystem starts and ends its output at once, with the channel left open.
    pub fn end_sftp_at_once(&self) {
        self.state().sftp_eof = true;
    }

    /// From now on, each password is answered after `delay`.
    pub fn stall_login(&self, delay: Duration) {
        self.state().stall_login = Some(delay);
    }

    /// From now on, each channel is closed `delay` after the client's EOF.
    pub fn stall_close(&self, delay: Duration) {
        self.state().stall_close = Some(delay);
    }

    /// From now on, each `stat` and `opendir` is answered after `delay`.
    pub fn stall(&self, delay: Duration) {
        self.state().stall = Some(delay);
    }

    /// The files under the root with their bytes, by absolute path.
    pub fn files(&self) -> BTreeMap<String, Vec<u8>> {
        self.state().tree.files.clone()
    }

    pub fn password_attempts(&self) -> usize {
        self.state().log.password_attempts
    }

    pub fn eofs(&self) -> usize {
        self.state().log.eofs
    }

    /// The channels the server closed after the client's EOF.
    pub fn closes(&self) -> usize {
        self.state().log.closes
    }

    /// The renames so far: by `posix-rename@openssh.com`, and plain.
    pub fn renames(&self) -> (usize, usize) {
        let log = &self.state().log;
        (log.posix_renames, log.plain_renames)
    }

    /// How the sessions ended, once `count` of them have, waiting at most 5 s.
    pub fn ended_sessions(&self, count: usize) -> Vec<Result<(), String>> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            {
                let sessions = &self.state().log.sessions;
                if sessions.len() >= count || Instant::now() >= deadline {
                    return sessions.clone();
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }
}

#[derive(Debug, Clone)]
struct Login {
    user: String,
    password: String,
}

/// Accepts connections on a free port and runs each session, noting how it ended.
async fn serve(config: Arc<russh::server::Config>, login: Login, state: Shared, port: std::sync::mpsc::Sender<u16>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    port.send(listener.local_addr().unwrap().port()).unwrap();
    loop {
        let (socket, _) = listener.accept().await.unwrap();
        let handler = Ssh {
            login: login.clone(),
            state: state.clone(),
            channels: HashMap::new(),
        };
        let config = config.clone();
        let state = state.clone();
        tokio::spawn(async move {
            let ended = match russh::server::run_stream(config, read_ahead(socket), handler).await {
                Ok(session) => session.await.map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            state.lock().unwrap().log.sessions.push(ended);
        });
    }
}

/// `socket` with everything the client sends taken off it at once, also while a handler sleeps. A server that answers a
/// client which has left gets a reset, which on macOS seems to take what the server has not read yet, such as the
/// client's disconnect; Linux still hands it out. This also hides a client that leaves too early: the test
/// `the_client_leaves_only_after_the_server_closed_the_sftp_channel` checks that.
fn read_ahead(socket: TcpStream) -> DuplexStream {
    let (session, pump) = tokio::io::duplex(1 << 20);
    let (mut from_client, mut to_client) = socket.into_split();
    let (mut from_session, mut to_session) = tokio::io::split(pump);
    // An error of either direction is that direction's end.
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut from_client, &mut to_session).await;
        let _ = to_session.shutdown().await;
    });
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut from_session, &mut to_client).await;
        let _ = to_client.shutdown().await;
    });
    session
}

struct Ssh {
    login: Login,
    state: Shared,
    channels: HashMap<ChannelId, Channel<Msg>>,
}

impl russh::server::Handler for Ssh {
    type Error = russh::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        let stall = {
            let mut state = self.state.lock().unwrap();
            state.log.password_attempts += 1;
            state.stall_login
        };
        if let Some(delay) = stall {
            tokio::time::sleep(delay).await;
        }
        Ok(if user == self.login.user && password == self.login.password {
            Auth::Accept
        } else {
            // As OpenSSH: a refused password leaves password as the method to go on with (spike-sftp/out/auth.txt:
            // `remaining_methods: MethodSet([Password])`), so the session stays open until the client leaves.
            Auth::Reject {
                proceed_with_methods: Some(MethodSet::from(&[MethodKind::Password][..])),
                partial_success: false,
            }
        })
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: russh::server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    /// Like sshd: the client's EOF ends the sftp-server, and the channel is closed.
    async fn channel_eof(&mut self, channel: ChannelId, session: &mut Session) -> Result<(), Self::Error> {
        let stall = {
            let mut state = self.state.lock().unwrap();
            state.log.eofs += 1;
            state.stall_close
        };
        if let Some(delay) = stall {
            tokio::time::sleep(delay).await;
        }
        self.state.lock().unwrap().log.closes += 1;
        session.close(channel)?;
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        channel: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let (refused, eof) = {
            let state = self.state.lock().unwrap();
            (state.no_sftp, state.sftp_eof)
        };
        match (name, self.channels.remove(&channel)) {
            ("sftp", Some(open)) if eof => {
                session.channel_success(channel)?;
                session.eof(channel)?;
                self.channels.insert(channel, open);
            }
            ("sftp", Some(open)) if !refused => {
                session.channel_success(channel)?;
                russh_sftp::server::run(open.into_stream(), Sftp::new(self.state.clone())).await;
            }
            _ => session.channel_failure(channel)?,
        }
        Ok(())
    }
}
