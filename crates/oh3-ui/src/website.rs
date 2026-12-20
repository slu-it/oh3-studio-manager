//! The app's side of the website thread `oh3-website` (ADR 0026, "When it generates"): the commands it takes, the
//! events it answers with and the [`Website`] handle that holds both channels. The thread decides when the public
//! calendars are due (`schedule.rs`), asks the app for their data, runs the rule and writes the files (`worker.rs`); it
//! has no database connection of its own: the app hands it the storage worker's answer.

mod schedule;
