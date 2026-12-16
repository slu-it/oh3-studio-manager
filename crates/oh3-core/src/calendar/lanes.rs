//! Side-by-side lanes for bookings that overlap in one column of one day.

use std::cmp::Reverse;

use jiff::civil::Date;

use super::time::{DAY_MINUTES, TimeRange, day_range, local};

/// Where an item goes in its column: lane `lane` of `lanes` equal-width lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement<K> {
    pub key: K,
    pub lane: usize,
    pub lanes: usize,
}

/// Lanes for `items` (key, start minute, end minute) of one column of one day, in input order. The caller clips the
/// items to the day (0 to 1440 minutes). Items connected by overlaps form a cluster; each item takes the lowest lane
/// free at its start, in order of start (the longer first, then input order), and every item of a cluster gets the
/// cluster's lane count. Touching items do not overlap; a zero-length item counts as one minute.
pub fn lanes<K: Copy>(items: &[(K, u16, u16)]) -> Vec<Placement<K>> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_unstable_by_key(|&i| (items[i].1, Reverse(items[i].2), i));
    let mut placed: Vec<Placement<K>> = items
        .iter()
        .map(|&(key, _, _)| Placement { key, lane: 0, lanes: 1 })
        .collect();
    // The end of the last item in each lane of the current cluster.
    let mut lane_ends: Vec<u16> = Vec::new();
    let mut cluster_first = 0;
    let mut cluster_end = 0;
    for (position, &i) in order.iter().enumerate() {
        let (_, start, end) = items[i];
        let end = end.max(start.saturating_add(1));
        if start >= cluster_end {
            for &j in &order[cluster_first..position] {
                placed[j].lanes = lane_ends.len();
            }
            lane_ends.clear();
            cluster_first = position;
        }
        if let Some(free) = lane_ends.iter().position(|&lane_end| lane_end <= start) {
            lane_ends[free] = end;
            placed[i].lane = free;
        } else {
            placed[i].lane = lane_ends.len();
            lane_ends.push(end);
        }
        cluster_end = cluster_end.max(end);
    }
    for &j in &order[cluster_first..] {
        placed[j].lanes = lane_ends.len();
    }
    placed
}

/// The minutes since Berlin midnight of `date` that `time` covers on that day (the end may be 1440), or `None` if it
/// does not touch the day. Read from the wall clock: on the fall-back day a booking in the repeated hour draws once,
/// where the clock shows it, and one that ends earlier on the wall clock than it starts draws with zero length.
pub fn clip_to_day(time: &TimeRange, date: Date) -> Option<(u16, u16)> {
    clip_to_range(time, &day_range(date))
}

/// `clip_to_day` for a day whose range (`day_range`) the caller has at hand: many bookings clipped to one day convert
/// the day's edges once, and the conversions of a booking that does not touch the day are saved.
pub fn clip_to_range(time: &TimeRange, day: &TimeRange) -> Option<(u16, u16)> {
    if !time.overlaps(day) {
        return None;
    }
    let start = if time.start() <= day.start() {
        0
    } else {
        local(time.start()).1
    };
    let end = if time.end() >= day.end() {
        DAY_MINUTES
    } else {
        local(time.end()).1
    };
    Some((start, end.max(start)))
}

#[cfg(test)]
mod tests;
