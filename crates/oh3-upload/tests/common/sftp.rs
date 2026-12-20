//! The SFTP side of the test server: a russh-sftp handler over the in-memory tree, answering as OpenSSH's
//! `internal-sftp` did in the spike (see the module above).

// The russh-sftp trait is async; most of these handlers answer at once.
#![allow(clippy::unwrap_used, clippy::unused_async_trait_impl)]

use std::collections::HashMap;
use std::sync::MutexGuard;

use russh_sftp::protocol::{
    Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, Packet, SftpHandle, Status, StatusCode, Version,
};

use super::{Shared, State, Tree};

/// An open handle: a file by path, or a folder by path and whether its listing was sent.
enum Opened {
    File(String),
    Dir(String, bool),
}

/// The SFTP server of one channel.
pub(super) struct Sftp {
    state: Shared,
    handles: HashMap<String, Opened>,
    next: u32,
}

fn parent(path: &str) -> String {
    match path.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(index) => path[..index].to_string(),
    }
}

/// The absolute, normalised path: the session root is `/`.
fn normalise(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

fn ok(id: u32) -> Status {
    Status {
        id,
        status_code: StatusCode::Ok,
        error_message: "Ok".to_string(),
        language_tag: "en-US".to_string(),
    }
}

/// The joined path of `name` in the absolute folder `folder`.
fn join(folder: &str, name: &str) -> String {
    if folder == "/" {
        format!("/{name}")
    } else {
        format!("{folder}/{name}")
    }
}

/// The attributes of a folder, a file of `size` bytes or a symlink, with the modes OpenSSH reported.
fn attributes(mode: u32, size: u64) -> FileAttributes {
    let mut attributes = FileAttributes::empty();
    attributes.size = Some(size);
    attributes.permissions = Some(mode);
    attributes
}

const DIR_MODE: u32 = 0o040_755;
const FILE_MODE: u32 = 0o100_644;
const LINK_MODE: u32 = 0o120_777;

/// What a symlink or file is moved as by a rename.
enum Entry {
    File(Vec<u8>),
    Link(String),
}

impl Tree {
    /// The path with every symlink on the way to it replaced by its target, and the one at its end too when
    /// `follow_last`; more than 8 links is `NoSuchFile` (`ELOOP`).
    fn resolve(&self, path: &str, follow_last: bool) -> Result<String, StatusCode> {
        let mut rest: Vec<String> = normalise(path)
            .split('/')
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect();
        rest.reverse();
        let mut current = "/".to_string();
        let mut links = 0;
        while let Some(part) = rest.pop() {
            let next = join(&current, &part);
            match self.links.get(&next) {
                Some(target) if follow_last || !rest.is_empty() => {
                    links += 1;
                    if links > 8 {
                        return Err(StatusCode::NoSuchFile);
                    }
                    let target = if target.starts_with('/') {
                        normalise(target)
                    } else {
                        normalise(&join(&current, target))
                    };
                    rest.extend(
                        target
                            .split('/')
                            .filter(|part| !part.is_empty())
                            .rev()
                            .map(str::to_string),
                    );
                    current = "/".to_string();
                }
                _ => current = next,
            }
        }
        Ok(current)
    }

    fn exists(&self, path: &str) -> bool {
        self.dirs.contains(path) || self.files.contains_key(path) || self.links.contains_key(path)
    }

    /// The checks OpenSSH makes before creating `path` (a file, a folder, a rename's target).
    fn may_create(&self, path: &str) -> Result<(), StatusCode> {
        let parent = parent(path);
        if !self.dirs.contains(&parent) {
            return Err(StatusCode::NoSuchFile);
        }
        if self.read_only.contains(&parent) {
            return Err(StatusCode::PermissionDenied);
        }
        Ok(())
    }

    /// Moves the file or symlink `from` to `to`, replacing a file or symlink there (`rename(2)`).
    fn move_entry(&mut self, from: &str, to: &str) -> Result<(), StatusCode> {
        let entry = if let Some(bytes) = self.files.get(from) {
            Entry::File(bytes.clone())
        } else if let Some(target) = self.links.get(from) {
            Entry::Link(target.clone())
        } else {
            return Err(StatusCode::NoSuchFile);
        };
        self.may_create(to)?;
        self.may_remove(from)?;
        if self.dirs.contains(to) {
            return Err(StatusCode::Failure);
        }
        self.files.remove(from);
        self.links.remove(from);
        self.files.remove(to);
        self.links.remove(to);
        match entry {
            Entry::File(bytes) => {
                self.files.insert(to.to_string(), bytes);
            }
            Entry::Link(target) => {
                self.links.insert(to.to_string(), target);
            }
        }
        Ok(())
    }

    /// The folder's permission for removing an entry from it.
    fn may_remove(&self, path: &str) -> Result<(), StatusCode> {
        if self.read_only.contains(&parent(path)) {
            return Err(StatusCode::PermissionDenied);
        }
        Ok(())
    }
}

impl Sftp {
    pub(super) fn new(state: Shared) -> Self {
        Self {
            state,
            handles: HashMap::new(),
            next: 0,
        }
    }

    fn open_handle(&mut self, opened: Opened) -> SftpHandle {
        self.next += 1;
        let key = self.next.to_string();
        self.handles.insert(key.clone(), opened);
        SftpHandle::from(key)
    }

    fn key(handle: &SftpHandle) -> String {
        String::from_utf8_lossy(handle.as_bytes()).into_owned()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    async fn maybe_stall(&self) {
        let stall = self.state().stall;
        if let Some(delay) = stall {
            tokio::time::sleep(delay).await;
        }
    }

    /// The attributes of `path`, following a symlink at its end when `follow`.
    fn stat_of(&self, id: u32, path: &str, follow: bool) -> Result<Attrs, StatusCode> {
        let state = self.state();
        let path = normalise(path);
        if state
            .tree
            .locked
            .iter()
            .any(|locked| path.starts_with(&format!("{locked}/")))
        {
            return Err(StatusCode::PermissionDenied);
        }
        let path = state.tree.resolve(&path, follow)?;
        let attrs = if state.tree.dirs.contains(&path) {
            attributes(DIR_MODE, 0)
        } else if let Some(bytes) = state.tree.files.get(&path) {
            attributes(FILE_MODE, bytes.len() as u64)
        } else if let Some(target) = state.tree.links.get(&path) {
            attributes(LINK_MODE, target.len() as u64)
        } else {
            return Err(StatusCode::NoSuchFile);
        };
        Ok(Attrs { id, attrs })
    }
}

impl russh_sftp::server::Handler for Sftp {
    type Error = StatusCode;

    fn unimplemented(&self) -> StatusCode {
        StatusCode::OpUnsupported
    }

    async fn init(&mut self, _: u32, _: HashMap<String, String>) -> Result<Version, StatusCode> {
        let mut version = Version::new();
        if !self.state().no_posix_rename {
            version
                .extensions
                .insert(russh_sftp::extensions::POSIX_RENAME.to_string(), "1".to_string());
        }
        Ok(version)
    }

    async fn realpath(&mut self, id: u32, path: String) -> Result<Name, StatusCode> {
        Ok(Name {
            id,
            files: vec![File::dummy(normalise(&path))],
        })
    }

    async fn open(&mut self, id: u32, path: String, flags: OpenFlags, _: FileAttributes) -> Result<Handle, StatusCode> {
        let path = self.state().tree.resolve(&path, true)?;
        {
            let tree = &mut self.state().tree;
            if tree.dirs.contains(&path) {
                return Err(StatusCode::Failure);
            }
            if !tree.files.contains_key(&path) {
                if !flags.contains(OpenFlags::CREATE) {
                    return Err(StatusCode::NoSuchFile);
                }
                tree.may_create(&path)?;
            }
            if flags.contains(OpenFlags::TRUNCATE) || !tree.files.contains_key(&path) {
                tree.files.insert(path.clone(), Vec::new());
            }
        }
        Ok(Handle {
            id,
            handle: self.open_handle(Opened::File(path)),
        })
    }

    async fn write(&mut self, id: u32, handle: SftpHandle, offset: u64, data: Vec<u8>) -> Result<Status, StatusCode> {
        let Some(Opened::File(path)) = self.handles.get(&Self::key(&handle)) else {
            return Err(StatusCode::Failure);
        };
        let path = path.clone();
        let tree = &mut self.state().tree;
        let file = tree.files.get_mut(&path).ok_or(StatusCode::NoSuchFile)?;
        let start = usize::try_from(offset).unwrap();
        let end = start + data.len();
        if file.len() < end {
            file.resize(end, 0);
        }
        file[start..end].copy_from_slice(&data);
        Ok(ok(id))
    }

    async fn read(&mut self, id: u32, handle: SftpHandle, offset: u64, len: u32) -> Result<Data, StatusCode> {
        let Some(Opened::File(path)) = self.handles.get(&Self::key(&handle)) else {
            return Err(StatusCode::Failure);
        };
        let path = path.clone();
        let state = self.state();
        let file = state.tree.files.get(&path).ok_or(StatusCode::NoSuchFile)?;
        let start = usize::try_from(offset).unwrap();
        if start >= file.len() {
            return Err(StatusCode::Eof);
        }
        let end = (start + len as usize).min(file.len());
        Ok(Data {
            id,
            data: file[start..end].to_vec(),
        })
    }

    async fn close(&mut self, id: u32, handle: SftpHandle) -> Result<Status, StatusCode> {
        self.handles.remove(&Self::key(&handle));
        Ok(ok(id))
    }

    async fn fstat(&mut self, id: u32, handle: SftpHandle) -> Result<Attrs, StatusCode> {
        let path = match self.handles.get(&Self::key(&handle)) {
            Some(Opened::File(path) | Opened::Dir(path, _)) => path.clone(),
            None => return Err(StatusCode::Failure),
        };
        self.stat_of(id, &path, true)
    }

    async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, StatusCode> {
        self.maybe_stall().await;
        self.stat_of(id, &path, true)
    }

    async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, StatusCode> {
        self.stat_of(id, &path, false)
    }

    async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, StatusCode> {
        self.maybe_stall().await;
        let path = self.state().tree.resolve(&path, true)?;
        if !self.state().tree.dirs.contains(&path) {
            return Err(StatusCode::NoSuchFile);
        }
        Ok(Handle {
            id,
            handle: self.open_handle(Opened::Dir(path, false)),
        })
    }

    async fn readdir(&mut self, id: u32, handle: SftpHandle) -> Result<Name, StatusCode> {
        let Some(Opened::Dir(path, sent)) = self.handles.get_mut(&Self::key(&handle)) else {
            return Err(StatusCode::Failure);
        };
        if *sent {
            return Err(StatusCode::Eof);
        }
        *sent = true;
        let path = path.clone();
        let state = self.state();
        let child = |entry: &String| parent(entry) == path && *entry != path;
        let name = |entry: &String| entry.rsplit('/').next().unwrap_or_default().to_string();
        let mut files = vec![
            File::new(".", attributes(DIR_MODE, 0)),
            File::new("..", attributes(DIR_MODE, 0)),
        ];
        let tree = &state.tree;
        files.extend(
            tree.dirs
                .iter()
                .filter(|entry| child(entry))
                .map(|entry| File::new(name(entry), attributes(DIR_MODE, 0))),
        );
        files.extend(
            tree.files
                .iter()
                .filter(|(entry, _)| child(entry))
                .map(|(entry, bytes)| File::new(name(entry), attributes(FILE_MODE, bytes.len() as u64))),
        );
        files.extend(
            tree.links
                .iter()
                .filter(|(entry, _)| child(entry))
                .map(|(entry, target)| File::new(name(entry), attributes(LINK_MODE, target.len() as u64))),
        );
        Ok(Name { id, files })
    }

    async fn mkdir(&mut self, id: u32, path: String, _: FileAttributes) -> Result<Status, StatusCode> {
        let tree = &mut self.state().tree;
        let path = tree.resolve(&path, false)?;
        if !tree.dirs.contains(&parent(&path)) {
            return Err(StatusCode::NoSuchFile);
        }
        if tree.exists(&path) {
            return Err(StatusCode::Failure);
        }
        tree.may_create(&path)?;
        tree.dirs.insert(path);
        Ok(ok(id))
    }

    async fn remove(&mut self, id: u32, path: String) -> Result<Status, StatusCode> {
        let tree = &mut self.state().tree;
        let path = tree.resolve(&path, false)?;
        if !tree.exists(&path) {
            return Err(StatusCode::NoSuchFile);
        }
        tree.may_remove(&path)?;
        if tree.dirs.contains(&path) {
            return Err(StatusCode::Failure);
        }
        tree.files.remove(&path);
        tree.links.remove(&path);
        Ok(ok(id))
    }

    /// The plain SFTP rename: OpenSSH (`link(2)` and `unlink(2)`) refuses an existing target with `Failure`, after a
    /// missing source.
    async fn rename(&mut self, id: u32, from: String, to: String) -> Result<Status, StatusCode> {
        let state = &mut *self.state();
        state.log.plain_renames += 1;
        let from = state.tree.resolve(&from, false)?;
        let to = state.tree.resolve(&to, false)?;
        if !state.tree.files.contains_key(&from) && !state.tree.links.contains_key(&from) {
            return Err(StatusCode::NoSuchFile);
        }
        if state.tree.exists(&to) {
            return Err(StatusCode::Failure);
        }
        state.tree.move_entry(&from, &to).map(|()| ok(id))
    }

    async fn extended(&mut self, id: u32, request: String, data: Vec<u8>) -> Result<Packet, StatusCode> {
        if request != russh_sftp::extensions::POSIX_RENAME {
            return Err(StatusCode::OpUnsupported);
        }
        let mut bytes = bytes::Bytes::from(data);
        let rename: russh_sftp::extensions::PosixRenameExtension =
            russh_sftp::de::from_bytes(&mut bytes).map_err(|_| StatusCode::BadMessage)?;
        let state = &mut *self.state();
        state.log.posix_renames += 1;
        let from = state.tree.resolve(&rename.oldpath, false)?;
        let to = state.tree.resolve(&rename.newpath, false)?;
        state.tree.move_entry(&from, &to).map(|()| Packet::Status(ok(id)))
    }
}
