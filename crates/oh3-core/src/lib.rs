//! Toolkit-free model and logic of OH3 Studio Manager.
//!
//! No GUI, database or I/O types belong here: commands go in, state comes out, and everything is testable as plain
//! Rust.

mod language;
mod studio;

pub use language::Language;
pub use studio::{MAX_NAME_CHARS, NameError, Studio, StudioId, StudioName};
