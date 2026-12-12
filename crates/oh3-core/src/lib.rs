//! Toolkit-free model and logic of OH3 Studio Manager.
//!
//! No GUI, database or I/O types belong here: commands go in, state comes out, and everything is testable as plain
//! Rust.

mod language;

pub use language::Language;
