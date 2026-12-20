//! The UI kit of OH3 Studio Manager: style and theme, studio and staffing colours, entry type patterns, booking
//! status and text, names, the settings, the storage worker (`store`), the backup thread (`backup`), the website thread
//! (`website`), the customer and booking directory, date and time formatting, customer rows and the reusable widgets.
//! The calendar, the sheets and the app build on it (ADR 0022).

pub mod backup;
pub mod booking_status;
pub mod booking_text;
pub mod contact;
pub mod customer_rows;
pub mod directory;
pub mod format;
pub mod names;
pub mod settings;
pub mod staffing_colors;
pub mod store;
pub mod studio_colors;
pub mod style;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod theme;
pub mod type_patterns;
pub mod website;
pub mod widgets;

rust_i18n::i18n!("../../locales", fallback = "de");
