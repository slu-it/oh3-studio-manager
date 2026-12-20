//! The plan of a mirror run (ADR 0027, "What is uploaded"): which local files go up, in which order, and which remote
//! entries are removed. Pure: the caller lists, reads and acts.

use std::collections::BTreeMap;

use oh3_website::{COMBINED_STEM, is_generated};

use crate::{EntryKind, RemoteEntry, UploadMap};

/// What one run does, in this order: the uploads, then the removals.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Plan<'a> {
    /// The local files whose bytes differ from the map or that the listing lacks: all `.json`, then all `.ics`, then all `.html`, each by name.
    pub(crate) uploads: Vec<(&'a str, &'a [u8])>,
    /// The remote files to remove, by name.
    pub(crate) removals: Vec<&'a str>,
}

/// Plans a run from the local generated files (name to bytes), the remote folder's listing and the map of what went
/// up before.
///
/// A local file goes up when its bytes differ from the map's or when the listing lacks it as a regular file (someone
/// removed or replaced it on the server).
///
/// A remote entry is removed only when it is a regular file and either a generated name (`is_generated`) that is not
/// local and not one of the combined `studios.*`, or our temp file `.<generated name>.tmp` of a file not going up
/// now (that upload writes and renames it away itself). Every other name, folder and symlink stays.
pub(crate) fn plan<'a>(local: &'a BTreeMap<String, Vec<u8>>, listing: &'a [RemoteEntry], map: &UploadMap) -> Plan<'a> {
    let mut uploads: Vec<(&str, &[u8])> = local
        .iter()
        .filter(|(name, bytes)| !map.holds(name, bytes) || !listed_as_file(listing, name))
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    uploads.sort_by_key(|(name, _)| (rank(name), *name));
    let going_up = |name: &str| uploads.iter().any(|(upload, _)| *upload == name);
    let mut removals: Vec<&str> = listing
        .iter()
        .filter(|entry| entry.kind == EntryKind::File)
        .map(|entry| entry.name.as_str())
        .filter(|name| match temp_of(name) {
            Some(generated) => !going_up(generated),
            None => stale(name, local),
        })
        .collect();
    removals.sort_unstable();
    Plan { uploads, removals }
}

/// Whether the listing has `name` as a regular file.
fn listed_as_file(listing: &[RemoteEntry], name: &str) -> bool {
    listing
        .iter()
        .any(|entry| entry.name == name && entry.kind == EntryKind::File)
}

/// The upload order of a generated name: the data first, then the subscriptions, then the pages that read the data.
fn rank(name: &str) -> u8 {
    match name.rsplit('.').next() {
        Some("json") => 0,
        Some("ics") => 1,
        _ => 2,
    }
}

/// The generated name inside our temp file's name `.<name>.tmp`.
fn temp_of(name: &str) -> Option<&str> {
    let generated = name.strip_prefix('.')?.strip_suffix(".tmp")?;
    is_generated(generated).then_some(generated)
}

/// A generated name that is not local, other than the combined calendar's files.
fn stale(name: &str, local: &BTreeMap<String, Vec<u8>>) -> bool {
    is_generated(name) && !local.contains_key(name) && name.split('.').next() != Some(COMBINED_STEM)
}

#[cfg(test)]
mod tests;
