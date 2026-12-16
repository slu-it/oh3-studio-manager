//! A sortable table (docs/ui-conventions.md, "Tables"): so far, which columns it shows and where.

mod layout;

/// A column of the table.
#[derive(Debug, Clone)]
pub(crate) struct Column<C> {
    /// Tells the column from the others; what `Sort` and the cells name.
    pub(crate) key: C,
    /// The text of its header cell.
    pub(crate) title: String,
    pub(crate) width: Width,
    /// When the columns do not fit, the one with the highest rank is dropped first; rank 0 is never dropped.
    pub(crate) rank: u8,
    /// Whether a click on the title asks to sort by the column.
    pub(crate) sortable: bool,
}

/// How wide a column is, in points, the padding of its cells included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Width {
    Fixed(f32),
    /// A share of the room the fixed columns leave, by `weight` (more than 0) among the shares, never below `min`.
    Share {
        weight: f32,
        min: f32,
    },
}
