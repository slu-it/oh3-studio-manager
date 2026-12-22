//! Writing the files into the folder (ADR 0026, "Files").

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use oh3_core::RestDays;
use uuid::Uuid;

use crate::ics::{render_combined_ics, render_studio_ics};
use crate::{COMBINED_STEM, StudioCalendar, WebsiteError, Written, file_stem, render_html, render_json};

fn io_error(path: &Path, source: std::io::Error) -> WebsiteError {
    WebsiteError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Writes every studio's three files (`.html`, `.json`, `.ics`) and the combined calendar's three
/// (`studios.html|json|ics`, also without studios) into `folder` and removes the files of studios not in `calendars`
/// and our temp files. `folder` is created when missing, its parent must exist. A file is written only when its
/// bytes differ: into a temp file `.<name>.tmp` beside it, then renamed over the old one. Nothing else in the folder
/// is touched (other names, directories, symlinks). The rest days `rest` of `first..=last` are named in every JSON and
/// get their events in every `.ics` (ADR 0028); closing the calendars' `days` is the caller's work
/// ([`oh3_core::close_rest_days()`]).
///
/// # Errors
/// The folder cannot be made, is not a folder, a symlink or folder has the name of a file to write (it stays), or a
/// file cannot be listed, written or removed.
pub fn write_calendars(
    folder: &Path,
    first: Date,
    last: Date,
    rest: RestDays,
    calendars: &[StudioCalendar],
) -> Result<Written, WebsiteError> {
    make_folder(folder)?;
    let stems: Vec<String> = calendars.iter().map(|calendar| file_stem(calendar.studio)).collect();
    let removed = remove_stale(folder, &stems)?;
    let mut changed = 0;
    for (calendar, stem) in calendars.iter().zip(&stems) {
        let json_name = format!("{stem}.json");
        let json = render_json(first, last, rest, std::slice::from_ref(calendar));
        let html = render_html(&json_name);
        changed += usize::from(write_if_changed(folder, &json_name, json.as_bytes())?);
        changed += usize::from(write_if_changed(folder, &format!("{stem}.html"), html.as_bytes())?);
        let ics = render_studio_ics(first, last, rest, calendar);
        changed += usize::from(write_if_changed(folder, &format!("{stem}.ics"), ics.as_bytes())?);
    }
    let json_name = format!("{COMBINED_STEM}.json");
    let json = render_json(first, last, rest, calendars);
    changed += usize::from(write_if_changed(folder, &json_name, json.as_bytes())?);
    let html = render_html(&json_name);
    changed += usize::from(write_if_changed(
        folder,
        &format!("{COMBINED_STEM}.html"),
        html.as_bytes(),
    )?);
    let ics = render_combined_ics(first, last, rest, calendars);
    changed += usize::from(write_if_changed(
        folder,
        &format!("{COMBINED_STEM}.ics"),
        ics.as_bytes(),
    )?);
    Ok(Written {
        studios: calendars.len(),
        changed,
        removed,
    })
}

fn make_folder(folder: &Path) -> Result<(), WebsiteError> {
    match fs::create_dir(folder) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            if fs::metadata(folder).is_ok_and(|meta| meta.is_dir()) {
                Ok(())
            } else {
                Err(WebsiteError::NotAFolder(folder.to_path_buf()))
            }
        }
        Err(error) => Err(io_error(folder, error)),
    }
}

/// Removes regular files `studio-<uuid>.html|json|ics` of studios not in `stems` and our temp files `.<that name>.tmp`
/// (of every studio, also the ones listed, and of the combined `.studios.html|json|ics.tmp`); returns how many. The
/// combined files themselves are never stale.
fn remove_stale(folder: &Path, stems: &[String]) -> Result<usize, WebsiteError> {
    let mut removed = 0;
    for entry in fs::read_dir(folder).map_err(|error| io_error(folder, error))? {
        let entry = entry.map_err(|error| io_error(folder, error))?;
        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let stale = match name.strip_prefix('.').and_then(|rest| rest.strip_suffix(".tmp")) {
            Some(generated) => is_generated(generated),
            None => stem_of(name).is_some_and(|stem| !stems.iter().any(|known| known == stem)),
        };
        if is_file && stale {
            fs::remove_file(entry.path()).map_err(|error| io_error(&entry.path(), error))?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Whether `name` is one of the files [`write_calendars()`] writes: `studio-<uuid>.html|json|ics` exactly in the form
/// [`file_stem()`] makes, or the combined `studios.html|json|ics`. Our temp files `.<name>.tmp` are not.
pub fn is_generated(name: &str) -> bool {
    stem_of(name).is_some() || is_combined(name)
}

/// Whether `name` is `studios.html`, `studios.json` or `studios.ics`, the combined calendar's files.
fn is_combined(name: &str) -> bool {
    [".html", ".json", ".ics"]
        .iter()
        .any(|extension| name.strip_suffix(extension) == Some(COMBINED_STEM))
}

/// The stem of a generated name `studio-<uuid>.html|json|ics`, exactly in the form [`file_stem()`] writes it.
fn stem_of(name: &str) -> Option<&str> {
    let stem = name
        .strip_suffix(".html")
        .or_else(|| name.strip_suffix(".json"))
        .or_else(|| name.strip_suffix(".ics"))?;
    let id = Uuid::try_parse(stem.strip_prefix("studio-")?).ok()?;
    (stem == format!("studio-{}", id.hyphenated())).then_some(stem)
}

fn write_if_changed(folder: &Path, name: &str, bytes: &[u8]) -> Result<bool, WebsiteError> {
    let target: PathBuf = folder.join(name);
    // Reading and renaming would go through or over a symlink: only a regular file (or nothing) may have our name.
    // Any other error here shows again when the file is read, written or renamed.
    if fs::symlink_metadata(&target).is_ok_and(|meta| !meta.is_file()) {
        return Err(WebsiteError::NotAFile(target));
    }
    if fs::read(&target).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    let temp = folder.join(format!(".{name}.tmp"));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| io_error(&temp, error))?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let renamed = written.and_then(|()| fs::rename(&temp, &target));
    if let Err(error) = renamed {
        // Our own half-written file; the next run would remove it too.
        let _ = fs::remove_file(&temp);
        return Err(io_error(&target, error));
    }
    Ok(true)
}

#[cfg(test)]
mod rest_tests;
#[cfg(test)]
mod studios_tests;
#[cfg(test)]
mod tests;
