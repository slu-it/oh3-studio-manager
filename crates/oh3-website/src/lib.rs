//! The public availability calendars (ADR 0026): per studio and combined a JSON file with the studios' items per day,
//! names and colours, an HTML page that shows it, and an iCalendar file (`.ics`) to subscribe to, written into a
//! folder of our own. No thread, no clock, no network: the caller runs it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use jiff::civil::Date;
use oh3_core::{DayBusy, StudioEntry, StudioId};

mod ics;
mod render;
mod write;

pub(crate) use render::{render_html, render_json};
pub use write::{is_generated, write_calendars};

/// The folder's name inside the data folder (the caller joins it).
pub const FOLDER_NAME: &str = "website";

/// The window of hours the views show (start, end), a constant of the generator.
pub(crate) const HOURS: (u8, u8) = (10, 22);

/// What one studio's calendar shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioCalendar {
    pub studio: StudioId,
    /// The studio's name as the user wrote it: user text, written escaped into the JSON.
    pub name: String,
    /// The studio's colour as `#rrggbb` (lowercase): its blocks, its lane's tint and its swatch.
    pub color: String,
    /// The text colour on `color` as `#rrggbb` (lowercase): black or white.
    pub text: String,
    /// The studio's items per Berlin day, each day's parts sorted by start, then until. A rest day holds one part over
    /// the whole day instead, while `entries` keeps its bookings; the caller closes the days
    /// ([`oh3_core::close_rest_days()`]).
    pub days: BTreeMap<Date, Vec<DayBusy>>,
    /// The studio's entries with their own times and type names ([`oh3_core::studio_entries()`]): the iCalendar
    /// events are made from them, one per entry.
    pub entries: Vec<StudioEntry>,
}

/// What a run of [`write_calendars()`] did; `changed` and `removed` count files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    pub studios: usize,
    pub changed: usize,
    pub removed: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum WebsiteError {
    #[error("{}: {source}", path.display())]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{} is not a folder", .0.display())]
    NotAFolder(PathBuf),
    /// Something that is not a regular file (a symlink, a folder) has the name of a file we write; it stays.
    #[error("{} is not a regular file", .0.display())]
    NotAFile(PathBuf),
}

/// The file stem of the combined calendar of all studios: `studios.html`, `studios.json` and `studios.ics`.
pub const COMBINED_STEM: &str = "studios";

/// `studio-<uuid>` (lowercase, hyphenated): the file stem of a studio's files.
pub fn file_stem(studio: StudioId) -> String {
    format!("studio-{}", studio.0.hyphenated())
}
