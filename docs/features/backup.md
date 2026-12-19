# Backup

The studio's database is copied to a backup folder while the app runs, when it closes and before an update. Decision
and reasons: ADR 0024; the thread beside the storage worker: ADR 0008. The Backup tab (folder, interval, "Back up now",
the list) and the restore are not built yet.

## Behaviour
- **When.**
  - Interval: every 15, 30, 60 (default), 120 or 240 minutes, or never, counted on the wall clock; nothing is written
    when nothing changed since the last backup of the session.
  - Manual: "Back up now" (no page has the button yet; `OH3App::backup_now()` sends it).
  - Exit: when the window closes, after the last write; the app waits up to 30 s for it.
  - Pre-update: before an older database is migrated, in the creator, before the first frame.
- **Where.** The folder the user picked (settings key `backup_folder`), or `backups/` in the data folder. A picked
  folder must exist; the default one is created. The pre-update backup tries the picked folder, then the default one.
- **Names and retention.** `oh3-backup_<date>_<time><offset>_<kind>.sqlite3`; interval keeps the 12 newest, exit the
  newest one, the other kinds are never deleted (ADR 0024).
- **Settings.** `OH3App::set_backup_settings(new)` keeps the folder and interval and tells the thread only when they
  differ; `eframe::App::save` writes `backup_folder` and `backup_interval` with the display settings.
- **Status.** Each frame the app drains the thread's events into `BackupStatus`: what runs now (`running`), the last
  thing that happened (`LastBackup`: `Found` the newest file at start or after a folder change, `Written`, `Unchanged`
  with the time of the app's clock, or `Failed` with its kind, text and time) and whether the backups are in a run of
  failures (`failing`). `Found` never replaces a newer `Written`, `Unchanged` or `Failed`. Pages read the status and
  the settings through `PageContext` and ask through `set_backup_settings` and `backup_now`, like the planning steps.
- **The banner.** A failed backup shows in the error banner under "Backup failed" / "Datensicherung fehlgeschlagen"
  with the technical text below. Only the first failure of a run is shown, and every failed manual backup; a written or
  unchanged backup ends the run. A backup whose source cannot be opened counts like an interval backup. Like any other
  failure it replaces what the banner showed (`last_error` is one slot).
- **A thread that ended.** The status becomes `Failed` ("the backup thread is not running"), and the banner shows it
  once.
- **Exit.** `Drop` for `OH3App` drops the `Store` first and then waits for the exit backup, so the backup holds the
  last write and its connection is the last to close (`-wal` and `-shm` go). With no database there is no backup thread.
- **Pre-update failing.** No folder works: nothing is migrated and the startup error window says so
  ([data storage](data-storage.md)).

## Code
- `crates/oh3-ui/src/backup.rs` (+ `backup/`): the thread, `Backups`, `BackupCommand`, `BackupEvent`, `ExitOutcome`;
  `settings/backup.rs`: `BackupSettings`.
- `crates/oh3-app/src/app/backup_status.rs`: `BackupStatus`, `LastBackup`, `banner_for()`;
  `app/backup_wiring.rs`: draining events, the setters, `finish_backups()`, called from `Drop`;
  `startup.rs`: the open with the pre-update backup; `main.rs`: the creator.
- `FailureKind::Backup` in `crates/oh3-ui/src/store.rs`, its title in `widgets/banner.rs`.
- Tests: `app/backup_tests.rs`, `startup.rs`, `tests/window_backup.rs` (the creator and the exit, in a real window).
