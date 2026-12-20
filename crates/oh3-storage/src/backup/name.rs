//! The name of a backup file: `oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3`.

use std::cmp::Ordering;

use jiff::Timestamp;
use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use jiff::tz::Offset;

const PREFIX: &str = "oh3-backup_";
const SUFFIX: &str = ".sqlite3";
/// The shortest text between prefix and suffix: `YYYY-MM-DD_HH-MM-SS+HHMM_` (25) and the kind `exit` (4). It also
/// keeps the fixed splits in `parse` inside the text.
const SHORTEST_BODY: usize = 29;
const TEMP_SUFFIX: &str = ".tmp.nosync";

/// What made a backup; decides its retention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackupKind {
    /// The timed backup.
    Interval,
    /// Started by the user.
    Manual,
    /// Taken when the app closes.
    Exit,
    /// Taken before an update.
    PreUpdate,
    /// Taken before a restore.
    PreRestore,
}

impl BackupKind {
    /// Every kind.
    pub(crate) const ALL: [BackupKind; 5] = [
        BackupKind::Interval,
        BackupKind::Manual,
        BackupKind::Exit,
        BackupKind::PreUpdate,
        BackupKind::PreRestore,
    ];

    /// The kind's part of the file name.
    #[must_use]
    pub(crate) fn code(self) -> &'static str {
        match self {
            BackupKind::Interval => "interval",
            BackupKind::Manual => "manual",
            BackupKind::Exit => "exit",
            BackupKind::PreUpdate => "pre-update",
            BackupKind::PreRestore => "pre-restore",
        }
    }

    /// The kind of a file name part; exact match only.
    #[must_use]
    pub(crate) fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    /// How many backups of this kind are kept; `None` for never pruned.
    #[must_use]
    pub fn keep(self) -> Option<usize> {
        match self {
            BackupKind::Interval => Some(12),
            BackupKind::Exit => Some(1),
            BackupKind::Manual | BackupKind::PreUpdate | BackupKind::PreRestore => None,
        }
    }
}

/// The parsed or to-be-written name of a backup file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupName {
    datetime: DateTime,
    offset: Offset,
    kind: BackupKind,
    n: u32,
}

impl BackupName {
    /// The name for a backup taken at `at` (a zoned time, Berlin in the app), N = 1. The offset is `at`'s offset;
    /// a sub-minute part of the offset (none in tzdb's Berlin) is dropped. The sub-second part of the time is dropped
    /// too, so the name equals the name parsed from its own file name.
    #[must_use]
    pub fn new(at: &ZonedDateTime, kind: BackupKind) -> Self {
        let seconds = at.offset().seconds();
        // Whole minutes only, toward zero: the file name has no seconds of an offset.
        let whole_minutes = seconds - seconds % 60;
        let offset = Offset::from_seconds(whole_minutes).unwrap_or(Offset::UTC);
        Self {
            datetime: at
                .datetime()
                .with()
                .subsec_nanosecond(0)
                .build()
                .unwrap_or(at.datetime()),
            offset,
            kind,
            n: 1,
        }
    }

    /// The same name with suffix N (N >= 2; 1 means none). Used when the plain name is taken.
    #[must_use]
    pub(crate) fn with_n(self, n: u32) -> Self {
        Self { n: n.max(1), ..self }
    }

    /// The kind.
    #[must_use]
    pub fn kind(&self) -> BackupKind {
        self.kind
    }

    /// The suffix N; 1 when the name has none. Only the tests read it.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn n(&self) -> u32 {
        self.n
    }

    /// The instant: date and time minus the offset.
    #[must_use]
    pub fn instant(&self) -> Timestamp {
        // A parsed name always converts; a name made from a zoned time too, bar the extreme ends of the range.
        self.offset.to_timestamp(self.datetime).unwrap_or(Timestamp::MIN)
    }

    /// The file name.
    #[must_use]
    pub fn file_name(&self) -> String {
        let dt = self.datetime;
        let seconds = self.offset.seconds();
        let sign = if seconds < 0 { '-' } else { '+' };
        let minutes = seconds.abs() / 60;
        let suffix = if self.n > 1 {
            format!("-{}", self.n)
        } else {
            String::new()
        };
        format!(
            "{PREFIX}{:04}-{:02}-{:02}_{:02}-{:02}-{:02}{sign}{:02}{:02}_{}{suffix}{SUFFIX}",
            dt.year(),
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second(),
            minutes / 60,
            minutes % 60,
            self.kind.code(),
        )
    }

    /// The name of a file name, or `None` when it is not exactly a backup's name.
    #[must_use]
    pub fn parse(file_name: &str) -> Option<Self> {
        let rest = file_name.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
        if !rest.is_ascii() || rest.len() < SHORTEST_BODY {
            return None;
        }
        let (date, rest) = rest.split_at(10);
        let rest = rest.strip_prefix('_')?;
        let (time, rest) = rest.split_at(8);
        let (offset, rest) = rest.split_at(5);
        let rest = rest.strip_prefix('_')?;
        let (kind, n) = split_kind_and_n(rest)?;
        let (year, month, day) = three_numbers(date, [4, 2, 2])?;
        let (hour, minute, second) = three_numbers(time, [2, 2, 2])?;
        let date = jiff::civil::Date::new(
            i16::try_from(year).ok()?,
            i8::try_from(month).ok()?,
            i8::try_from(day).ok()?,
        )
        .ok()?;
        let time = jiff::civil::Time::new(
            i8::try_from(hour).ok()?,
            i8::try_from(minute).ok()?,
            i8::try_from(second).ok()?,
            0,
        )
        .ok()?;
        let datetime = DateTime::from_parts(date, time);
        let offset = parse_offset(offset)?;
        // The instant must be representable, or the name could not be ordered.
        offset.to_timestamp(datetime).ok()?;
        Some(Self {
            datetime,
            offset,
            kind,
            n,
        })
    }

    /// The name of the backup in the making: `.<file name>.tmp.nosync`.
    #[must_use]
    pub(crate) fn temp_name(&self) -> String {
        format!(".{}{TEMP_SUFFIX}", self.file_name())
    }

    /// The name a temp file belongs to, by the same strict rule as [`BackupName::parse`].
    #[must_use]
    pub(crate) fn parse_temp(file_name: &str) -> Option<Self> {
        let inner = file_name.strip_prefix('.')?.strip_suffix(TEMP_SUFFIX)?;
        Self::parse(inner)
    }
}

/// The kind and N of the part after the offset: `<kind>` or `<kind>-<N>`.
fn split_kind_and_n(rest: &str) -> Option<(BackupKind, u32)> {
    if let Some(kind) = BackupKind::from_code(rest) {
        return Some((kind, 1));
    }
    let (code, n) = rest.rsplit_once('-')?;
    let kind = BackupKind::from_code(code)?;
    if n.starts_with('0') || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: u32 = n.parse().ok()?;
    (n >= 2).then_some((kind, n))
}

/// Three numbers of fixed digit counts joined by `-`; ASCII digits only.
fn three_numbers(text: &str, digits: [usize; 3]) -> Option<(u16, u16, u16)> {
    let mut parts = text.split('-');
    let mut numbers = [0u16; 3];
    for (slot, count) in numbers.iter_mut().zip(digits) {
        let part = parts.next()?;
        if part.len() != count || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    Some((numbers[0], numbers[1], numbers[2]))
}

/// `±HHMM`, hours up to 23 and minutes up to 59; `-0000` is refused because the name always writes `+0000`.
fn parse_offset(text: &str) -> Option<Offset> {
    let (sign, digits) = text.split_at(1);
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hours: i32 = digits[..2].parse().ok()?;
    let minutes: i32 = digits[2..].parse().ok()?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    let total = (hours * 60 + minutes) * 60;
    match sign {
        "+" => Offset::from_seconds(total).ok(),
        "-" if total > 0 => Offset::from_seconds(-total).ok(),
        _ => None,
    }
}

impl Ord for BackupName {
    fn cmp(&self, other: &Self) -> Ordering {
        self.instant()
            .cmp(&other.instant())
            .then(self.n.cmp(&other.n))
            .then_with(|| self.kind.code().cmp(other.kind.code()))
            .then_with(|| self.file_name().cmp(&other.file_name()))
    }
}

impl PartialOrd for BackupName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests;
