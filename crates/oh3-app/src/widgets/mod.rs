//! Reusable controls shared by the pages.

pub(crate) mod banner;
#[cfg_attr(not(test), expect(dead_code, reason = "the entry sheet, which shows it, follows"))]
pub(crate) mod customer_picker;
pub(crate) mod list_row;
pub(crate) mod month_picker;
pub(crate) mod ordered_list;
pub(crate) mod search_field;
pub(crate) mod segmented;
pub(crate) mod swatches;
pub(crate) mod table;
