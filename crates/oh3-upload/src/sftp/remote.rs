//! The [`Remote`] over an SFTP session: each call blocks on the connection's runtime until the server answers or the
//! call's timeout ends it.

use std::future::Future;

use russh_sftp::client::error::Error as SftpError;
use russh_sftp::protocol::FileType;
use tokio::runtime::Runtime;

use super::connect::Connection;
use super::errors::sftp_error;
use crate::{EntryKind, Remote, RemoteEntry, RemoteError, RemoteErrorKind};

pub(super) struct SftpRemote<'a> {
    runtime: &'a Runtime,
    connection: &'a Connection,
}

impl<'a> SftpRemote<'a> {
    pub(super) fn new(runtime: &'a Runtime, connection: &'a Connection) -> Self {
        Self { runtime, connection }
    }

    /// Runs one SFTP call to its end.
    fn call<T>(&self, call: impl Future<Output = Result<T, SftpError>>) -> Result<T, RemoteError> {
        self.runtime
            .block_on(call)
            .map_err(|error| sftp_error(&error, self.connection.handle.is_closed()))
    }
}

impl Remote for SftpRemote<'_> {
    /// SFTP `STAT`, which follows symlinks.
    fn exists_dir(&mut self, path: &str) -> Result<bool, RemoteError> {
        match self.call(self.connection.sftp.metadata(path)) {
            Ok(attributes) => Ok(attributes.file_type() == FileType::Dir),
            Err(error) if error.kind == RemoteErrorKind::NoSuchFile => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn mkdir(&mut self, path: &str) -> Result<(), RemoteError> {
        self.call(self.connection.sftp.create_dir(path))
    }

    /// SFTP `READDIR` gives each entry's own attributes (as `LSTAT`: OpenSSH reported a symlink as `Symlink`,
    /// spike-sftp/out/sftp-ops.txt), so a symlink is not followed.
    fn list(&mut self, path: &str) -> Result<Vec<RemoteEntry>, RemoteError> {
        let entries = self.call(self.connection.sftp.read_dir(path))?;
        Ok(entries
            .map(|entry| RemoteEntry {
                name: entry.file_name(),
                kind: entry_kind(entry.file_type()),
            })
            .collect())
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), RemoteError> {
        self.call(self.connection.sftp.write(path, bytes))
    }

    fn posix_rename(&mut self, from: &str, to: &str) -> Result<bool, RemoteError> {
        self.call(self.connection.sftp.posix_rename(from, to))
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), RemoteError> {
        self.call(self.connection.sftp.rename(from, to))
    }

    fn remove(&mut self, path: &str) -> Result<(), RemoteError> {
        self.call(self.connection.sftp.remove_file(path))
    }
}

/// The kind of a listed entry, from the type bits of its mode.
pub(super) fn entry_kind(file_type: FileType) -> EntryKind {
    match file_type {
        FileType::File => EntryKind::File,
        FileType::Dir => EntryKind::Dir,
        FileType::Symlink => EntryKind::Symlink,
        FileType::Other => EntryKind::Other,
    }
}

#[cfg(test)]
mod tests;
