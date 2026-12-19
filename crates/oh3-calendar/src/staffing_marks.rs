//! The staffing marks on the day and week grid's blocks (ADR 0018): where a block part's bars go (pure geometry, in
//! points on the screen), painting them inside the block's rounded shape, the hover text that names the partners, and the
//! end of the accessible name.

use std::collections::HashSet;
use std::sync::Arc;

use egui::epaint::{RoundedRect, tessellator::path::rounded_rectangle};
use egui::{Color32, Id, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    Busy, CalendarEntry, Conflicts, EntryConflicts, EntryId, EntryType, Planning, Staffed, TimeRange, clip_to_range,
    day_range, local, staffed_entries,
};
use rust_i18n::t;

use super::{CalendarData, block};
use crate::style::BEHIND_OPACITY;
use oh3_ui::directory::Directory;
use oh3_ui::format;
use oh3_ui::names::studio_name;
use oh3_ui::staffing_colors::{self, ConflictKind};
use oh3_ui::style::BLOCK_CORNER;

/// How thick a bar is, inside the block.
const BAR: f32 = 6.0;

/// The staffing conflicts of the entries the calendar draws, as of `today`: the marks show on today and later.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Staffing<'a> {
    pub(crate) conflicts: &'a Conflicts,
    /// The Berlin date of the app's clock.
    pub(crate) today: Date,
}

/// The last frame's conflicts, and what they were worked out from.
#[derive(Debug)]
struct Cached {
    busy: Vec<Busy>,
    planning: Planning,
    conflicts: Arc<Conflicts>,
}

/// The staffing conflicts of `data`'s entries with the people working and the break of `planning`. A cancelled booking's entries keep nobody busy, also
/// on its own page, where they are drawn ([`Directory::shows`](oh3_ui::directory::Directory::shows) with no page).
/// Worked out again only when the entries that keep someone busy, their times, the number of people or the break changed
/// since the last frame: for 2 000 entries the sweep takes about 0.7 ms, the comparison 16 µs (release build).
pub(crate) fn conflicts(ctx: &egui::Context, data: &CalendarData<'_>, planning: Planning) -> Arc<Conflicts> {
    conflicts_of(ctx, busy(data), planning)
}

/// [`conflicts`] with the entry `id` running `time` instead of its stored time: what they would be after a drop there.
/// An entry that keeps nobody busy (no such type, a cancelled booking) changes nothing.
pub(crate) fn conflicts_moved(
    ctx: &egui::Context,
    data: &CalendarData<'_>,
    planning: Planning,
    (id, time): (EntryId, TimeRange),
) -> Arc<Conflicts> {
    let mut busy = busy(data);
    if let Some(moved) = busy.iter_mut().find(|entry| entry.id == id) {
        moved.time = time;
    }
    conflicts_of(ctx, busy, planning)
}

/// The entries of `data` that keep someone busy; a cancelled booking's keep nobody, also on its own page.
fn busy(data: &CalendarData<'_>) -> Vec<Busy> {
    busy_of(data.entries, data.entry_types, data.directory)
}

/// The entries among `entries` whose type in `types` binds a person, without those of a cancelled booking (they keep
/// nobody busy, also on the booking's own page: [`Directory::shows`](oh3_ui::directory::Directory::shows) with no
/// page). The calendar and the entry sheet both count the same entries.
pub fn busy_of(entries: &[CalendarEntry], types: &[EntryType], directory: &Directory) -> Vec<Busy> {
    let cancelled: HashSet<EntryId> = entries
        .iter()
        .filter(|entry| !directory.shows(entry.link, None))
        .map(|entry| entry.id)
        .collect();
    let mut busy = staffed_entries(entries, types).bound;
    busy.retain(|entry| !cancelled.contains(&entry.id));
    busy
}

/// The conflicts of `busy` with `planning`, from the last frame's when they are the same.
fn conflicts_of(ctx: &egui::Context, busy: Vec<Busy>, planning: Planning) -> Arc<Conflicts> {
    let id = Id::unique("calendar staffing");
    let cached = ctx.data(|data| data.get_temp::<Arc<Cached>>(id));
    if let Some(cached) = cached.filter(|cached| cached.planning == planning && cached.busy == busy) {
        return Arc::clone(&cached.conflicts);
    }
    // No watched entries yet: the calendar draws no warning that nobody is free (ADR 0023).
    let staffed = Staffed {
        bound: busy,
        watched: Vec::new(),
    };
    let conflicts = Arc::new(oh3_core::conflicts(&staffed, planning));
    let cached = Cached {
        busy: staffed.bound,
        planning,
        conflicts: Arc::clone(&conflicts),
    };
    ctx.data_mut(|data| data.insert_temp(id, Arc::new(cached)));
    conflicts
}

/// The conflicts the part on `day` of the entry `id` shows: `None` before `staffing`'s today ([`shown_on`]), for an entry
/// without conflicts, and without `staffing` (the planning is not known yet).
pub(crate) fn of_part(staffing: Option<Staffing<'_>>, id: EntryId, day: Date) -> Option<&EntryConflicts> {
    staffing
        .filter(|staffing| shown_on(day, staffing.today))
        .and_then(|staffing| staffing.conflicts.of(id))
}

/// Whether a block part on `day` shows its entry's staffing marks, as of `today`: today and later; all of today, also
/// its hours that are past.
pub(crate) fn shown_on(day: Date, today: Date) -> bool {
    day >= today
}

/// What a block part shows of its entry's conflicts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PartMarks {
    /// The entry starts too close to others, and the part holds its start: a bar along the top.
    pub(crate) top: bool,
    /// The entry ends too close to others, and the part holds its end: a bar along the bottom.
    pub(crate) bottom: bool,
    /// The entry's overlap spans on the part's day, in minutes since its midnight: bars along the sides.
    pub(crate) overlaps: Vec<(u16, u16)>,
}

/// What the part of the entry running `time` on the day `day` (its [`oh3_core::day_range`]) shows of the entry's
/// `conflicts`.
pub(crate) fn part_marks(conflicts: &EntryConflicts, time: &TimeRange, day: &TimeRange) -> PartMarks {
    PartMarks {
        top: !conflicts.starts_too_close.is_empty() && time.start() >= day.start(),
        bottom: !conflicts.ends_too_close.is_empty() && time.end() <= day.end(),
        overlaps: conflicts
            .overlaps
            .iter()
            .filter_map(|span| clip_to_range(span, day))
            .collect(),
    }
}

/// The marks a block part shows: the bars of `conflicts` for the entry running `time` on the day `day`, at `block` (`y_at`
/// as in [`bars`]); `None` without a bar. `behind`: the entry stands behind the booking's own on its page.
pub(crate) fn marked(
    conflicts: &EntryConflicts,
    (time, day): (&TimeRange, &TimeRange),
    block: Rect,
    y_at: impl Fn(u16) -> f32,
    behind: bool,
) -> Option<Marked> {
    let marks = part_marks(conflicts, time, day);
    let bars = bars(block, &marks, y_at);
    let thick = |bar: bool| if bar { BAR } else { 0.0 };
    let side = !marks.overlaps.is_empty();
    (!bars.is_empty()).then_some(Marked {
        bars,
        behind,
        inset: Inset {
            left: thick(side),
            top: thick(marks.top),
            right: thick(side),
            bottom: thick(marks.bottom),
        },
    })
}

/// One bar on a block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bar {
    pub(crate) rect: Rect,
    pub(crate) kind: ConflictKind,
}

/// The bars of a block part at `block` (on the screen) showing `marks`; `y_at` gives the screen's y of a minute of the
/// part's day. Each lies inside the block, 6 pt thick: amber along the top and the bottom, red along both sides over each
/// overlap span. Amber first, so red is painted over it where they cross.
pub(crate) fn bars(block: Rect, marks: &PartMarks, y_at: impl Fn(u16) -> f32) -> Vec<Bar> {
    let (left, right) = (block.left(), block.right());
    let (top, bottom) = (block.top(), block.bottom());
    // Each bar is cut to the block: a narrow or a low one keeps them inside.
    let bar = |kind, [x0, y0, x1, y1]: [f32; 4]| Bar {
        rect: Rect::from_min_max(pos2(x0.max(left), y0.max(top)), pos2(x1.min(right), y1.min(bottom))),
        kind,
    };
    let mut bars = Vec::new();
    if marks.top {
        bars.push(bar(ConflictKind::BackToBack, [left, top, right, top + BAR]));
    }
    if marks.bottom {
        bars.push(bar(ConflictKind::BackToBack, [left, bottom - BAR, right, bottom]));
    }
    for &(start, end) in &marks.overlaps {
        let (from, to) = (y_at(start), y_at(end));
        bars.push(bar(ConflictKind::Overlap, [left, from, left + BAR, to]));
        bars.push(bar(ConflictKind::Overlap, [right - BAR, from, right, to]));
    }
    bars
}

/// How thick a month chip's stripe is, inside the chip.
const STRIPE: f32 = 4.0;

impl PartMarks {
    /// What kind of conflict the part shows most strongly: an overlap (red) over a short break (amber); `None` without a bar.
    pub(crate) fn kind(&self) -> Option<ConflictKind> {
        if !self.overlaps.is_empty() {
            Some(ConflictKind::Overlap)
        } else if self.top || self.bottom {
            Some(ConflictKind::BackToBack)
        } else {
            None
        }
    }
}

/// The stripe on the left edge of the month chip at `chip` for a part showing `marks`: 4 pt wide over the chip's whole
/// height, red if the part has an overlap, else amber; `None` without a bar. It is painted like a block's bars, inside
/// the chip's rounded shape.
pub(crate) fn stripe(chip: Rect, marks: &PartMarks, behind: bool) -> Option<Marked> {
    let kind = marks.kind()?;
    let rect = Rect::from_min_max(chip.min, pos2((chip.left() + STRIPE).min(chip.right()), chip.bottom()));
    Some(Marked {
        bars: vec![Bar { rect, kind }],
        behind,
        inset: Inset {
            left: STRIPE,
            ..Inset::default()
        },
    })
}

/// How far a marked part's text keeps from each of the part's edges beyond its padding: no text lies on a bar.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Inset {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

impl Inset {
    /// `rect` with each edge moved in by its inset.
    pub(crate) fn apply(self, rect: Rect) -> Rect {
        Rect::from_min_max(
            pos2(rect.left() + self.left, rect.top() + self.top),
            pos2(rect.right() - self.right, rect.bottom() - self.bottom),
        )
    }
}

/// A block part's bars, whether its entry stands behind the booking's own on a booking's page, and the room its text
/// leaves them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Marked {
    pub(crate) bars: Vec<Bar>,
    pub(crate) behind: bool,
    pub(crate) inset: Inset,
}

impl Marked {
    /// Paints the bars in the block at `block`, inside its rounded shape, each a tape: the bar's colour with its diagonal
    /// stripes ([`tape_stripes`]), red over amber. Behind the booking's own, both colours are mixed with the panel as the
    /// block's look is.
    pub(crate) fn paint(&self, painter: &egui::Painter, block: Rect, visuals: &egui::Visuals) {
        let dark = visuals.dark_mode;
        let shade = |color: Color32| {
            if self.behind {
                visuals.panel_fill.lerp_to_gamma(color, BEHIND_OPACITY)
            } else {
                color
            }
        };
        for bar in &self.bars {
            let points = clipped(block, bar.rect);
            if points.len() >= 3 {
                let fill = shade(staffing_colors::fill(bar.kind, dark));
                painter.add(Shape::convex_polygon(points, fill, Stroke::NONE));
            }
            let stripe = shade(staffing_colors::stripe(bar.kind, dark));
            for points in tape_stripes(bar.rect, block) {
                painter.add(Shape::convex_polygon(points, stripe, Stroke::NONE));
            }
        }
    }
}

/// Adds the end of a marked block's accessible name to `label`: ", staffing conflict".
pub(crate) fn name_conflict(label: &mut String) {
    label.push_str(", ");
    label.push_str(&t!("calendar.staffing_conflict"));
}

/// The most lines of partners a hover text has; more are counted in a line of their own.
const HOVER_LINES: usize = 3;

/// The hover text of a block part on `day` whose entry has `conflicts`: a line per partner, the overlaps first, then
/// those whose break it starts in, then those that start in its break, each by start (as `conflicts` has them); at most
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

/// The points of `bar` (a rect) inside the block at `block` with its rounded corners: a convex polygon, empty where they
/// do not meet.
pub(crate) fn clipped(block: Rect, bar: Rect) -> Vec<Pos2> {
    let mut outline = Vec::new();
    rounded_rectangle(&mut outline, RoundedRect::new(block, BLOCK_CORNER));
    // The outline is cut by each of the bar's four edges in turn, keeping what lies at or inside it.
    let edges = [
        (vec2(1.0, 0.0), bar.left()),
        (vec2(-1.0, 0.0), -bar.right()),
        (vec2(0.0, 1.0), bar.top()),
        (vec2(0.0, -1.0), -bar.bottom()),
    ];
    edges
        .into_iter()
        .fold(outline, |polygon, (normal, at)| cut(&polygon, normal, at))
}

/// The part of the convex `polygon` on the side of a line where `normal · point >= at` (Sutherland–Hodgman); convex too.
fn cut(polygon: &[Pos2], normal: Vec2, at: f32) -> Vec<Pos2> {
    let side = |point: Pos2| normal.x * point.x + normal.y * point.y;
    let mut kept = Vec::with_capacity(polygon.len() + 2);
    for (index, &point) in polygon.iter().enumerate() {
        let previous = polygon[(index + polygon.len() - 1) % polygon.len()];
        if (side(point) >= at) != (side(previous) >= at) {
            let t = (at - side(previous)) / (side(point) - side(previous));
            kept.push(previous + (point - previous) * t);
        }
        if side(point) >= at {
            kept.push(point);
        }
    }
    // A line through a corner makes the corner twice: once as the crossing, once as the kept point.
    kept.dedup_by(|a, b| a.distance(*b) < 1e-4);
    kept
}

/// How wide a tape's stripe is, and how far apart two are, measured along the bar's length.
const TAPE_STRIPE: f32 = 4.0;
const TAPE_PERIOD: f32 = 8.0;

/// `value` (a whole number) as a count, 0 when negative; a float to integer cast saturates.
// A stripe count: far below u16::MAX for any screen.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole(value: f32) -> u16 {
    value.max(0.0) as u16
}

/// The number of the stripe at or before the sum `sum` of x + y, with stripe 0 at `anchor`.
fn stripe_index(sum: f32, anchor: f32) -> f32 {
    ((sum - anchor) / TAPE_PERIOD).floor()
}

/// The tape's stripes on `bar` (a bar of the block at `block`): 4 pt wide, 8 pt apart along the bar's length, at 45°
/// rising to the right, anchored to the block's top left corner, each cut to the bar and the block's rounded shape. The
/// polygons are convex, from the top left on.
pub(crate) fn tape_stripes(bar: Rect, block: Rect) -> Vec<Vec<Pos2>> {
    let shape = clipped(block, bar);
    // A stripe rising at 45° keeps x + y, and over a stripe 4 wide along x or along y that sum spans 4: stripe n holds
    // the sums from `anchor + 8 n` to 4 more. The shape's sums run from `low` to `high`: the stripes from the one at or
    // before `low` to the one at or before `high` (those that miss the shape come out empty). No shape, no stripes.
    let anchor = block.left() + block.top();
    let sums = shape.iter().map(|point| point.x + point.y);
    let (low, high) = sums.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), sum| {
        (low.min(sum), high.max(sum))
    });
    let (first, last) = (stripe_index(low, anchor), stripe_index(high, anchor));
    let count = whole(last - first + 1.0);
    (0..count)
        .map(|n| anchor + (first + f32::from(n)) * TAPE_PERIOD)
        .map(|from| {
            let above = cut(&shape, vec2(1.0, 1.0), from);
            cut(&above, vec2(-1.0, -1.0), -(from + TAPE_STRIPE))
        })
        .filter(|stripe| stripe.len() >= 3)
        .collect()
}

#[cfg(test)]
mod tape_tests;
#[cfg(test)]
mod tests;
