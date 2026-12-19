//! "Show in Finder": the folder opened by the OS's file manager, from a thread of its own and with a timeout (ADR 0024,
//! `docs/safety.md`). The command is an argument list, never a shell string.
//!
//! The thread is never joined: at exit the process ends, and a child still running is killed by the timeout or left to
//! the OS.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// How long the file manager's command may run before it is killed.
pub(crate) const REVEAL_TIMEOUT: Duration = Duration::from_secs(10);

/// How often a running child is looked at.
const POLL: Duration = Duration::from_millis(5);

/// The program and arguments that show `folder` in the file manager of this OS.
pub(crate) fn reveal_command(folder: &Path) -> (&'static str, Vec<OsString>) {
    reveal_command_for(cfg!(target_os = "macos"), folder)
}

/// The command for `macos` or for the other systems (Linux): the folder is one argument, never part of a shell string.
fn reveal_command_for(macos: bool, folder: &Path) -> (&'static str, Vec<OsString>) {
    let program = if macos { "open" } else { "xdg-open" };
    (program, vec![folder.as_os_str().to_owned()])
}

/// How a command ended.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// It ended by itself, successfully or not.
    Exited { success: bool },
    /// It could not be started.
    SpawnFailed(io::Error),
    /// Waiting for it failed; it was killed.
    WaitFailed(io::Error),
    /// It was still running after the timeout and was killed.
    TimedOut,
}

/// Runs `program` with `args` and waits at most `timeout`; a child still running then is killed. Nothing is shown to the
/// user: a failure is logged.
pub(crate) fn run_command(program: &str, args: &[OsString], timeout: Duration) -> Outcome {
    let outcome = run(program, args, timeout);
    match &outcome {
        Outcome::Exited { success: true } => {}
        Outcome::Exited { success: false } => tracing::warn!(program, "the command exited with an error"),
        Outcome::SpawnFailed(err) => tracing::warn!(program, %err, "the command could not be started"),
        Outcome::WaitFailed(err) => tracing::warn!(program, %err, "waiting for the command failed; it was killed"),
        Outcome::TimedOut => tracing::warn!(program, "the command timed out and was killed"),
    }
    outcome
}

fn run(program: &str, args: &[OsString], timeout: Duration) -> Outcome {
    let mut child = match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(err) => return Outcome::SpawnFailed(err),
    };
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Outcome::Exited {
                    success: status.success(),
                };
            }
            Ok(None) => {}
            Err(err) => {
                drop(child.kill());
                drop(child.wait());
                return Outcome::WaitFailed(err);
            }
        }
        if Instant::now() >= deadline {
            // Killed and collected, so that no zombie is left; both can fail only when the child is gone already.
            drop(child.kill());
            drop(child.wait());
            return Outcome::TimedOut;
        }
        std::thread::sleep(POLL);
    }
}

/// Shows a folder: tests pass a fake that records it.
pub(crate) type Runner = Arc<dyn Fn(&Path) + Send + Sync>;

/// The real runner: the OS's command for the folder, with [`REVEAL_TIMEOUT`].
pub(crate) fn real_runner() -> Runner {
    Arc::new(|folder| {
        let (program, args) = reveal_command(folder);
        run_command(program, &args, REVEAL_TIMEOUT);
    })
}

/// What a reveal came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Revealed {
    /// The command was run (whether it worked is only logged).
    Shown,
    /// A picked folder that is not there; it is never made.
    NotFound(PathBuf),
}

/// Shows `folder` on a thread of its own and returns the channel its result comes on, after a repaint of `ctx`. With
/// `make` (the default folder) a missing folder is made first; else a missing one is a [`Revealed::NotFound`] and the
/// runner is not called.
pub(crate) fn reveal(folder: PathBuf, make: bool, runner: Runner, ctx: &egui::Context) -> Option<Receiver<Revealed>> {
    let (sender, receiver) = mpsc::channel();
    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new()
        .name("oh3-reveal".to_owned())
        .spawn(move || {
            let revealed = reveal_now(&folder, make, &runner);
            // The page may be gone by now; nobody is left to tell.
            drop(sender.send(revealed));
            ctx.request_repaint();
        });
    match spawned {
        Ok(_) => Some(receiver),
        Err(err) => {
            tracing::warn!(%err, "the reveal thread could not be started");
            None
        }
    }
}

fn reveal_now(folder: &Path, make: bool, runner: &Runner) -> Revealed {
    if make {
        if let Err(err) = std::fs::create_dir_all(folder) {
            tracing::warn!(%err, folder = %folder.display(), "the default backup folder could not be made");
        }
    } else if !folder.is_dir() {
        return Revealed::NotFound(folder.to_owned());
    }
    runner(folder);
    Revealed::Shown
}

#[cfg(test)]
mod tests;
