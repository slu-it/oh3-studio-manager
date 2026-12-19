//! The hover text of a marked block part: a line per partner of its staffing conflicts (ADR 0018, ADR 0023).

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{CalendarEntry, EntryConflicts, EntryId, Planning, day_range, local};
use rust_i18n::t;

use crate::{CalendarData, block};
use oh3_ui::format;
use oh3_ui::names::studio_name;

/// The most lines of partners a hover text has; more are counted in a line of their own.
const HOVER_LINES: usize = 3;

/// The hover text of a block part on `day` whose entry has `conflicts`: a line per partner, the overlaps first, then
/// those that keep everybody busy while it needs somebody free ("nobody free"), then those whose break it starts in,
/// then those that start in its break, each by start (as `conflicts` has them); at most
/// [`HOVER_LINES`], then "+N more". Partners are found in `data`'s entries; one not there is left out. The break the lines
/// name is that of `planning`, the one `conflicts` were worked out from.
pub(crate) fn hover_text(conflicts: &EntryConflicts, day: Date, data: &CalendarData<'_>, planning: Planning) -> String {
    let partners = |ids: &[EntryId]| -> Vec<&CalendarEntry> {
        ids.iter()
            .filter_map(|id| data.entries.iter().find(|entry| entry.id == *id))
            .collect()
    };
    let text = |entry: &CalendarEntry| {
        let main = block::main_text(entry.details.title(), entry.link, data.directory);
        main.unwrap_or_else(|| t!("calendar.entry")).into_owned()
    };
    let studio = |entry: &CalendarEntry| studio_name(data.studios, entry.studio);
    let at = |time: Timestamp| moment(time, day);
    let minutes = planning.break_length.minutes();
    let overlaps = partners(&conflicts.overlap_partners).into_iter().map(|entry| {
        let (start, end) = (at(entry.time.start()), at(entry.time.end()));
        t!(
            "calendar.staffing_overlap",
            text = text(entry),
            studio = studio(entry),
            start = start,
            end = end
        )
    });
    let nobody_free = partners(&conflicts.no_one_free_partners).into_iter().map(|entry| {
        let (start, end) = (at(entry.time.start()), at(entry.time.end()));
        t!(
            "calendar.staffing_no_one_free",
            text = text(entry),
            studio = studio(entry),
            start = start,
            end = end
        )
    });
    let after = partners(&conflicts.starts_too_close).into_iter().map(|entry| {
        let end = at(entry.time.end());
        t!(
            "calendar.staffing_after",
            minutes = minutes,
            text = text(entry),
            studio = studio(entry),
            end = end
        )
    });
    let before = partners(&conflicts.ends_too_close).into_iter().map(|entry| {
        let start = at(entry.time.start());
        t!(
            "calendar.staffing_before",
            minutes = minutes,
            text = text(entry),
            studio = studio(entry),
            start = start
        )
    });
    let mut lines: Vec<String> = overlaps
        .chain(nobody_free)
        .chain(after)
        .chain(before)
        .map(std::borrow::Cow::into_owned)
        .collect();
    if lines.len() > HOVER_LINES {
        let more = lines.len() - HOVER_LINES;
        lines.truncate(HOVER_LINES);
        lines.push(t!("calendar.more", count = more).into_owned());
    }
    lines.join("\n")
}

/// `HH:MM` of `time` on the Berlin wall clock, as seen from `day`: on another day with that day before it ("Di 15.12.
/// 09:00"), except the midnight that ends `day`, "24:00".
fn moment(time: Timestamp, day: Date) -> String {
    let (date, minutes) = local(time);
    if date == day {
        format::clock(minutes)
    } else if time == day_range(day).end() {
        format::clock(24 * 60)
    } else {
        format!("{} {}", format::day_header(date), format::clock(minutes))
    }
}
