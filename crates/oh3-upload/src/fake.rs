//! An in-memory [`Remote`] for tests: a tree of folders, files and symlinks behind a login folder, with read-only
//! folders, a switch for `posix-rename@openssh.com`, injected failures and a log of every call.
//!
// It answers like OpenSSH 10's `internal-sftp` as the spike measured it (spike-sftp/out/sftp-ops.txt); the tests in
// fake/tests.rs pin each fact:
// - `posix_rename` replaces a file (`Ok(true)`); where the server lacks the extension it gives `Ok(false)` and
//   changes nothing; a missing source or target folder is `NoSuchFile`.
// - A plain `rename` onto an existing file is a `Failure`.
// - `mkdir` with a missing parent is `NoSuchFile`, on an existing entry a `Failure`.
// - `remove` of a missing file is `NoSuchFile`, of a folder a `Failure`.
// - A write or mkdir in a folder without permission is `PermissionDenied`.
// - `list` gives bare names with their kind; a missing folder is `NoSuchFile`.
// - A chrooted login lands in `/`, which is not writable.
// Read, not measured: sftp-server's `errno_to_portable` maps `ENOTDIR` and `ELOOP` to `NoSuchFile` (listing a file,
// mkdir under a file, too many links) and `EISDIR` to `Failure` (writing onto a folder). Like the server, the fake
// follows symlinks (8 at most): on the way to every path, and at its end for `exists_dir` and `list` (`STAT`) and
// `write` (`open` with `O_CREAT|O_TRUNC` writes the target, also of a dangling link), not for `mkdir`, `remove` and
// the renames, which act on the link itself; `list` reports a link as `Symlink`. The mirror never relies on the
// server refusing a symlink: it checks the listing before writing.
// Simpler than the server: a read-only folder also refuses overwriting its files (the server decides that by the
// file's mode; the upload writes only new temp files); renaming a folder is a `Failure` (the upload renames files
// only).

use std::collections::{BTreeMap, BTreeSet};

use crate::{EntryKind, Remote, RemoteEntry, RemoteError, RemoteErrorKind};

/// One call made on the fake, with its paths as given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    ExistsDir(String),
    Mkdir(String),
    List(String),
    Write(String),
    PosixRename(String, String),
    Rename(String, String),
    Remove(String),
}

impl Call {
    fn paths(&self) -> [Option<&str>; 2] {
        match self {
            Self::ExistsDir(path) | Self::Mkdir(path) | Self::List(path) | Self::Write(path) | Self::Remove(path) => {
                [Some(path), None]
            }
            Self::PosixRename(from, to) | Self::Rename(from, to) => [Some(from), Some(to)],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Dir,
    File(Vec<u8>),
    /// The target as given: absolute, or relative to the link's folder.
    Symlink(String),
}

#[derive(Debug, Clone)]
enum Trigger {
    /// The call at this index of the log (0 is the first call).
    Index(usize),
    /// Every call naming this path, as given.
    Path(String),
}

/// The in-memory remote. Paths are absolute (`/a/b`) or relative to the login folder (`a/b`, `.`).
#[derive(Debug, Clone)]
pub struct FakeRemote {
    home: String,
    nodes: BTreeMap<String, Node>,
    read_only: BTreeSet<String>,
    posix_rename: bool,
    failures: Vec<(Trigger, RemoteError)>,
    calls: Vec<Call>,
}

impl Default for FakeRemote {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeRemote {
    /// A server whose login folder is `/home/oh3`, empty and writable, with `posix-rename@openssh.com`.
    pub fn new() -> Self {
        Self::with_home("/home/oh3")
    }

    /// A chrooted login: it lands in `/`, which is not writable.
    pub fn chrooted() -> Self {
        Self::with_home("/").read_only("/")
    }

    fn with_home(home: &str) -> Self {
        let fake = Self {
            home: home.to_string(),
            nodes: BTreeMap::from([("/".to_string(), Node::Dir)]),
            read_only: BTreeSet::new(),
            posix_rename: true,
            failures: Vec::new(),
            calls: Vec::new(),
        };
        fake.dir(home)
    }

    /// Adds a folder and the missing ones above it.
    #[must_use]
    pub fn dir(mut self, path: &str) -> Self {
        let path = self.resolve(path, false);
        self.make_parents(&path);
        self.nodes.insert(path, Node::Dir);
        self
    }

    /// Adds a file with `bytes`, and the missing folders above it.
    #[must_use]
    pub fn file(mut self, path: &str, bytes: &[u8]) -> Self {
        let path = self.resolve(path, false);
        self.make_parents(&path);
        self.nodes.insert(path, Node::File(bytes.to_vec()));
        self
    }

    /// Adds a symlink to `target` (absolute, or relative to the link's folder; it need not exist), and the missing
    /// folders above it.
    #[must_use]
    pub fn symlink(mut self, path: &str, target: &str) -> Self {
        let path = self.resolve(path, false);
        self.make_parents(&path);
        self.nodes.insert(path, Node::Symlink(target.to_string()));
        self
    }

    /// Makes a folder not writable: no write, mkdir, rename or remove inside it.
    #[must_use]
    pub fn read_only(mut self, path: &str) -> Self {
        let path = self.resolve(path, true);
        self.read_only.insert(path);
        self
    }

    /// A server without `posix-rename@openssh.com`.
    #[must_use]
    pub fn without_posix_rename(mut self) -> Self {
        self.posix_rename = false;
        self
    }

    /// The call at `index` of the log (0 is the first) fails with `kind` and `detail`, changing nothing.
    #[must_use]
    pub fn fail_call(mut self, index: usize, kind: RemoteErrorKind, detail: &str) -> Self {
        self.failures
            .push((Trigger::Index(index), RemoteError::new(kind, detail)));
        self
    }

    /// Every call naming `path` (as given, also as a rename's source or target) fails with `kind` and `detail`.
    #[must_use]
    pub fn fail_path(mut self, path: &str, kind: RemoteErrorKind, detail: &str) -> Self {
        self.failures
            .push((Trigger::Path(path.to_string()), RemoteError::new(kind, detail)));
        self
    }

    /// Every call made so far, in order.
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    pub fn clear_calls(&mut self) {
        self.calls.clear();
    }

    /// The bytes of the file at `path`; `None` when it is missing or not a file.
    pub fn bytes(&self, path: &str) -> Option<&[u8]> {
        match self.nodes.get(&self.resolve(path, true)) {
            Some(Node::File(bytes)) => Some(bytes),
            _ => None,
        }
    }

    /// What is at `path`, if anything.
    pub fn kind(&self, path: &str) -> Option<EntryKind> {
        self.nodes.get(&self.resolve(path, false)).map(Node::kind)
    }

    /// The absolute path `path` names: relative to the login folder, `.` dropped, `..` going up, and every symlink on
    /// the way followed like the server's `realpath` (the last level too when `follow_last`), at most 8 of them.
    fn resolve(&self, path: &str, follow_last: bool) -> String {
        let joined = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("{}/{path}", self.home)
        };
        let mut pending = normalize(&joined);
        pending.reverse();
        let mut here: Vec<String> = Vec::new();
        let mut hops = 0;
        while let Some(part) = pending.pop() {
            here.push(part);
            let follow = !pending.is_empty() || follow_last;
            let Some(Node::Symlink(target)) = self.nodes.get(&absolute(&here)) else {
                continue;
            };
            if !follow || hops == 8 {
                continue;
            }
            hops += 1;
            here.pop();
            let target = if target.starts_with('/') {
                target.clone()
            } else {
                format!("{}/{target}", absolute(&here))
            };
            let mut followed = normalize(&target);
            followed.reverse();
            pending.extend(followed);
            here.clear();
        }
        absolute(&here)
    }

    fn make_parents(&mut self, path: &str) {
        let mut parent = parent_of(path);
        while let Some(path) = parent {
            self.nodes.entry(path.to_string()).or_insert(Node::Dir);
            parent = parent_of(path);
        }
    }

    /// Logs `call` and gives its injected failure, if any.
    fn enter(&mut self, call: Call) -> Result<(), RemoteError> {
        let index = self.calls.len();
        let failure = self.failures.iter().find(|(trigger, _)| match trigger {
            Trigger::Index(at) => *at == index,
            Trigger::Path(path) => call.paths().contains(&Some(path.as_str())),
        });
        let result = failure.map_or(Ok(()), |(_, error)| Err(error.clone()));
        self.calls.push(call);
        result
    }

    /// The folder `path` is in, which must exist and be writable.
    fn writable_parent(&self, path: &str) -> Result<(), RemoteError> {
        let Some(parent) = parent_of(path) else {
            return Err(failure());
        };
        match self.nodes.get(parent) {
            Some(Node::Dir) if self.read_only.contains(parent) => Err(denied()),
            Some(Node::Dir) => Ok(()),
            _ => Err(no_such_file()),
        }
    }
}

impl FakeRemote {
    /// Whether the file or symlink `from` may move to `to`: both folders exist and are writable.
    fn movable(&self, from: &str, to: &str) -> Result<(), RemoteError> {
        match self.nodes.get(from) {
            None => return Err(no_such_file()),
            Some(Node::Dir) => return Err(failure()),
            Some(_) => {}
        }
        self.writable_parent(from)?;
        self.writable_parent(to)
    }

    fn move_node(&mut self, from: &str, to: String) {
        if let Some(node) = self.nodes.remove(from) {
            self.nodes.insert(to, node);
        }
    }
}

impl Node {
    fn kind(&self) -> EntryKind {
        match self {
            Self::Dir => EntryKind::Dir,
            Self::File(_) => EntryKind::File,
            Self::Symlink(_) => EntryKind::Symlink,
        }
    }
}

/// The levels of the absolute `path`, `.` dropped and `..` going up.
fn normalize(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part.to_string()),
        }
    }
    parts
}

fn absolute(parts: &[String]) -> String {
    format!("/{}", parts.join("/"))
}

/// The folder `path` (absolute, normalized) is in; `None` for `/`.
fn parent_of(path: &str) -> Option<&str> {
    let cut = path.rfind('/')?;
    match (cut, path.len()) {
        (_, 1) => None,
        (0, _) => Some("/"),
        (cut, _) => Some(&path[..cut]),
    }
}

fn no_such_file() -> RemoteError {
    RemoteError::new(RemoteErrorKind::NoSuchFile, "No such file")
}

fn failure() -> RemoteError {
    RemoteError::new(RemoteErrorKind::Failure, "Failure")
}

fn denied() -> RemoteError {
    RemoteError::new(RemoteErrorKind::PermissionDenied, "Permission denied")
}

impl Remote for FakeRemote {
    fn exists_dir(&mut self, path: &str) -> Result<bool, RemoteError> {
        self.enter(Call::ExistsDir(path.to_string()))?;
        Ok(self.nodes.get(&self.resolve(path, true)) == Some(&Node::Dir))
    }

    fn mkdir(&mut self, path: &str) -> Result<(), RemoteError> {
        self.enter(Call::Mkdir(path.to_string()))?;
        let path = self.resolve(path, false);
        if self.nodes.contains_key(&path) {
            return Err(failure());
        }
        self.writable_parent(&path)?;
        self.nodes.insert(path, Node::Dir);
        Ok(())
    }

    fn list(&mut self, path: &str) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.enter(Call::List(path.to_string()))?;
        let path = self.resolve(path, true);
        if self.nodes.get(&path) != Some(&Node::Dir) {
            return Err(no_such_file());
        }
        Ok(self
            .nodes
            .iter()
            .filter(|(child, _)| parent_of(child) == Some(path.as_str()))
            .map(|(child, node)| RemoteEntry {
                name: child.rsplit('/').next().unwrap_or_default().to_string(),
                kind: node.kind(),
            })
            .collect())
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), RemoteError> {
        self.enter(Call::Write(path.to_string()))?;
        let path = self.resolve(path, true);
        self.writable_parent(&path)?;
        match self.nodes.get(&path) {
            Some(Node::Dir) => return Err(failure()),
            Some(Node::Symlink(_)) => return Err(no_such_file()),
            _ => {}
        }
        self.nodes.insert(path, Node::File(bytes.to_vec()));
        Ok(())
    }

    fn posix_rename(&mut self, from: &str, to: &str) -> Result<bool, RemoteError> {
        self.enter(Call::PosixRename(from.to_string(), to.to_string()))?;
        if !self.posix_rename {
            return Ok(false);
        }
        let (from, to) = (self.resolve(from, false), self.resolve(to, false));
        self.movable(&from, &to)?;
        if self.nodes.get(&to) == Some(&Node::Dir) {
            return Err(failure());
        }
        self.move_node(&from, to);
        Ok(true)
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), RemoteError> {
        self.enter(Call::Rename(from.to_string(), to.to_string()))?;
        let (from, to) = (self.resolve(from, false), self.resolve(to, false));
        self.movable(&from, &to)?;
        if self.nodes.contains_key(&to) {
            return Err(failure());
        }
        self.move_node(&from, to);
        Ok(())
    }

    fn remove(&mut self, path: &str) -> Result<(), RemoteError> {
        self.enter(Call::Remove(path.to_string()))?;
        let path = self.resolve(path, false);
        match self.nodes.get(&path) {
            None => Err(no_such_file()),
            Some(Node::Dir) => Err(failure()),
            Some(_) => {
                self.writable_parent(&path)?;
                self.nodes.remove(&path);
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests;
