//! The combined calendar of all studios (ADR 0026, amendment): each day cut wherever the set of busy studios changes.

use std::collections::BTreeMap;

use jiff::civil::Date;
use oh3_core::DayBusy;

use crate::StudioCalendar;

/// A busy part of a day in minutes since midnight (`until` 1440 is midnight), with the studios busy in it as indices
/// into the calendars, ascending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Piece {
    pub from: u16,
    pub until: u16,
    pub studios: Vec<usize>,
}

/// The days of one studio's own file: its parts, each naming studio `0` (the file's one name).
pub(crate) fn own_pieces(days: &BTreeMap<Date, Vec<DayBusy>>) -> BTreeMap<Date, Vec<Piece>> {
    days.iter()
        .map(|(day, parts)| {
            let pieces = parts
                .iter()
                .map(|part| Piece {
                    from: part.from,
                    until: part.until,
                    studios: vec![0],
                })
                .collect();
            (*day, pieces)
        })
        .collect()
}

/// The days of all studios: per day cut wherever the set of busy studios changes, touching pieces with the same
/// set joined, days without a piece left out.
pub(crate) fn combined(calendars: &[StudioCalendar]) -> BTreeMap<Date, Vec<Piece>> {
    let mut parts_by_day: BTreeMap<Date, Vec<(usize, &DayBusy)>> = BTreeMap::new();
    for (index, calendar) in calendars.iter().enumerate() {
        for (day, parts) in &calendar.days {
            parts_by_day
                .entry(*day)
                .or_default()
                .extend(parts.iter().map(|part| (index, part)));
        }
    }
    parts_by_day
        .into_iter()
        .map(|(day, parts)| (day, cut(&parts)))
        .filter(|(_, pieces)| !pieces.is_empty())
        .collect()
}

/// One day's parts (studio index, part) cut at every start and end, the pieces nobody is busy in dropped, touching
/// pieces with the same studios joined.
fn cut(parts: &[(usize, &DayBusy)]) -> Vec<Piece> {
    let mut edges: Vec<u16> = parts.iter().flat_map(|(_, part)| [part.from, part.until]).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut pieces: Vec<Piece> = Vec::new();
    for window in edges.windows(2) {
        let (from, until) = (window[0], window[1]);
        let mut studios: Vec<usize> = parts
            .iter()
            .filter(|(_, part)| part.from <= from && until <= part.until)
            .map(|(index, _)| *index)
            .collect();
        studios.sort_unstable();
        studios.dedup();
        if studios.is_empty() {
            continue;
        }
        match pieces.last_mut() {
            Some(last) if last.until == from && last.studios == studios => last.until = until,
            _ => pieces.push(Piece { from, until, studios }),
        }
    }
    pieces
}

#[cfg(test)]
mod tests;
