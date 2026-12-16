//! Reusable controls shared by the pages.

pub(crate) mod banner;
pub(crate) mod list_row;
pub(crate) mod month_picker;
pub(crate) mod ordered_list;
pub(crate) mod segmented;
pub(crate) mod swatches;
// No page shows a table before the Customers page does (P5).
#[cfg_attr(not(test), expect(dead_code, reason = "used from P5 on"))]
pub(crate) mod table;
