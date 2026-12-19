//! Which columns a table shows and where, from its width.

use egui::Rangef;

use super::{Column, Width};
use crate::style::TABLE_CELL_PADDING;
use crate::widgets::list_row::{ICONS_WIDTH, TEXT_INDENT};

/// Space between the row's edges and its outer cells: with the cells' padding, texts start and end `TEXT_INDENT` inside.
const EDGE: f32 = TEXT_INDENT - TABLE_CELL_PADDING;

/// The width of a row's pencil and trash, if it has them.
pub(super) fn icons_width(actions: bool) -> f32 {
    if actions { ICONS_WIDTH } else { 0.0 }
}

/// The columns shown in a row `available` points wide and their x ranges from the row's left edge; with `actions`, the
/// row's pencil and trash take the right end. When the least widths do not fit, columns are dropped by rank.
pub(super) fn layout<C: Copy>(available: f32, columns: &[Column<C>], actions: bool) -> Vec<(C, Rangef)> {
    let room = (available - 2.0 * EDGE - icons_width(actions)).max(0.0);
    let mut shown: Vec<&Column<C>> = columns.iter().collect();
    while shown.iter().map(|column| demand(column).1).sum::<f32>() > room
        && let Some(index) = first_to_drop(&shown)
    {
        shown.remove(index);
    }
    let mut left = EDGE;
    shown
        .iter()
        .zip(widths(room, &shown))
        .map(|(column, width)| {
            let x = Rangef::new(left, left + width);
            left = x.max;
            (column.key, x)
        })
        .collect()
}

/// The index of the column to drop first: the one with the highest rank, the last of them on a tie; none of rank 0.
fn first_to_drop<C>(columns: &[&Column<C>]) -> Option<usize> {
    (0..columns.len())
        .filter(|&index| columns[index].rank > 0)
        .max_by_key(|&index| columns[index].rank)
}

/// What a column needs: its weight among the shares (0 for a fixed one) and its least width.
fn demand<C>(column: &Column<C>) -> (f32, f32) {
    match column.width {
        Width::Fixed(width) => (0.0, width),
        Width::Share { weight, min } => (weight, min),
    }
}

/// The widths of `columns` in `room` points: the shares split what the others leave by weight, but a share that would
/// get less than its minimum gets that instead. If the least widths do not fit, all shrink by the same factor.
fn widths<C>(room: f32, columns: &[&Column<C>]) -> Vec<f32> {
    let demands: Vec<(f32, f32)> = columns.iter().map(|column| demand(column)).collect();
    let least = |demands: &[(f32, f32)]| demands.iter().map(|(_, min)| min).sum::<f32>();
    let needed = least(&demands);
    if needed > room {
        return demands.iter().map(|(_, min)| min * room / needed).collect();
    }
    let (fixed, mut sharing): (Vec<_>, Vec<_>) = demands.iter().partition(|(weight, _)| *weight == 0.0);
    let mut rest = room - least(&fixed);
    // What one unit of weight gets. A share held at its minimum takes room from the others, so they are checked again.
    let unit = loop {
        if sharing.is_empty() {
            break 0.0;
        }
        let unit = rest / sharing.iter().map(|(weight, _)| weight).sum::<f32>();
        let (enough, held): (Vec<_>, Vec<_>) = sharing.iter().partition(|(weight, min)| weight * unit >= *min);
        if held.is_empty() {
            break unit;
        }
        rest -= least(&held);
        sharing = enough;
    };
    demands.iter().map(|(weight, min)| min.max(weight * unit)).collect()
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
