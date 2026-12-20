# Backup

The studio's database is copied to a backup folder while the app runs, when it closes and before an update. Decision
and reasons: ADR 0024; the thread beside the storage worker: ADR 0008. The Backup tab (folder, interval, "Back up now",
status) is described below, and so is the restore: its button, the confirmation, the layer and each way it ends.

## Behaviour
- **When.**
  - Interval: every 15, 30, 60 (default), 120 or 240 minutes, or never, counted on the wall clock; nothing is written
    when nothing changed since the last backup of the session.
  - Manual: "Back up now" on the Backup tab (`OH3App::backup_now()` sends it).
  - Exit: when the window closes, after the last write; the app waits up to 30 s for it, after the website's exit,
    which comes first and takes up to 15 s ([website calendar](website-calendar.md#upload)): closing takes up to 45 s
    at worst.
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
- **Exit.** `Drop` for `OH3App` first ends the website thread (`finish_website`: what is left of the website files is
  made and uploaded, with the data read from the store, which still runs then; up to 15 s, nothing when nothing is
  left), then drops the `Store` and waits for the exit backup, so the backup holds the last write and its connection
  is the last to close (`-wal` and `-shm` go). At worst closing waits 15 s for the website and 30 s for the backup. With
  no database there is neither thread.
- **Pre-update failing.** No folder works: nothing is migrated and the startup error window says so
  ([data storage](data-storage.md)).

## The Backup tab
`pages/backup.rs`, the fourth tab of the Configuration page ([configuration](configuration.md)), in the style of the
Planning tab: label above control, 44 pt targets. The rows scroll in a vertical area of their own (`backup-scroll`) in a
small window; everything that takes the focus keeps it in view. Top to bottom (German / English):
1. **Folder**, "Sicherungsordner" / "Backup folder": the path below it, wrapping and selectable ("Standard: <path>" /
   "Default: <path>" for the default folder). Then a row of buttons: "Ordner wählen …" / "Choose folder …" (disabled
   while a dialog is open), "Standard" / "Default" (disabled on the default folder; sets the folder to none) and "Im
   Finder zeigen" / "Show in Finder" (macOS) or "Ordner öffnen" / "Open folder" (elsewhere). Under them, in the error
   colour, the refusal of the last pick or "Ordner nicht gefunden: <path>" / "Folder not found: <path>". A refusal goes
   with the next good pick; the not-found line also when the folder changes by any route or a later "Show in Finder"
   works. A not-found answer about a folder that is no longer the current one is not shown.
2. **Interval**, "Automatisch sichern" / "Back up automatically": a segmented control "Aus"/"Off", "15 Min."/"15 min",
   "30 Min.", "1 Std."/"1 h", "2 Std.", "4 Std.".
3. **"Jetzt sichern" / "Back up now"**; while any backup runs it is disabled and reads "Wird gesichert …" / "Backing up
   …", at the width of the wider text. A held Space or Enter clicks once.
4. **Status line**, weak, wrapping, the deciding word first: "Letzte Sicherung: <when> (<kind>)" / "Last backup: …" (a
   written backup, or the newest one found in the folder), "Keine Änderung seit der letzten Sicherung (geprüft <time>)" /
   "No change since the last backup (checked <time>)", "Sicherung fehlgeschlagen (<when>): <detail>" / "Backup failed
   (<when>): <detail>" in the error colour, "Noch keine Sicherung in diesem Ordner." / "No backup in this folder yet.".
   `<when>` is the Berlin time as `format::table_day` + ", " + `format::clock` ("Fr., 18.12.2026, 18:05"); `<kind>` is
   "automatisch", "manuell", "beim Beenden", "vor Update", "vor Wiederherstellung" / "automatic", "manual", "on exit",
   "before update", "before restore".
5. **Explanation**, weak, wrapping: what is backed up when, and what is kept (the last 12 automatic ones, the last one from
   exit, all manual ones).

- **Picking.** `pickers.rs`: the dialog (rfd 0.18: `NSOpenPanel` on macOS, the XDG portal or zenity on Linux) runs on
  a thread `oh3-picker` behind the `Picker` seam (tests pass a fake), starts in the current folder (the default one, made
  when missing, if that is gone) and answers through a channel with a repaint. The answer is checked on that thread
  (`check_pick`): a path that is not UTF-8, the staging folder and any folder inside it are refused with a text; the
  default folder (compared canonicalized) is stored as none; a folder that is not writable is not checked (the next
  backup says). No answer (a cancel, or no dialog available) changes and says nothing. The next good pick clears a
  refusal. The thread is never joined; at exit the OS closes a dialog left open.
- **Show in Finder.** `reveal.rs`: `open <folder>` / `xdg-open <folder>` as an argument list on a thread `oh3-reveal`,
  killed after 10 s; a non-zero exit or a spawn error is only logged. The default folder is made first when missing, a
  missing picked folder is not made: the tab says "Ordner nicht gefunden".
- **Ids.** The buttons have fixed ids (`backup-choose`, `backup-default`, `backup-reveal`, `backup-now`,
  `backup-restore`), so the focus stays on one while the lines around it change length.
- **Wiring.** The tab reports `BackupChanges { settings, now }` through `PageContext::set_backup_settings` and
  `backup_now`; `BackupTabState` (the dialog, the reveal answer, the last refusal, the data folder) is one field of
  `OH3App`.

## Restore (the app's side)
- **Button.** "Wiederherstellen …" / "Restore …" (`CLOCK_COUNTER_CLOCKWISE`, id `backup-restore`) below "Jetzt
  sichern". Disabled while a backup runs, a dialog is open or a restore runs (`BackupStatus::restoring`). It opens the
  native dialog through `PickerState::start_file_pick` (`PickRequest::File`: the current backup folder, else the
  default one; filter "SQLite", `sqlite3`; rfd's `pick_file`). A file pick has its own channel and `poll_file()`; it is
  not checked as a folder is: storage checks the file during the restore. A cancel changes nothing. The picked file
  waits in `BackupTabState` (`take_restore_pick()`) while a sheet or dialog is open, and the app opens the
  confirmation with it once they are closed.
- **Confirmation** (`oh3-sheets/src/restore_confirm.rs`, opened with `Dialogs::open_restore(path, label)`, answered by
  `Dialogs::take_restore_confirmed()`): title "Daten wiederherstellen?" / "Restore data?"; first line "Sicherung vom
  <when> (<kind>)" for a file whose name parses (`BackupName::parse`, as on the status line), else "Datei: <name>" /
  "File: <name>"; then "Alle jetzigen Daten werden durch diese Sicherung ersetzt. Vorher sichert die App die jetzigen
  Daten (vor Wiederherstellung)." / "All current data is replaced by this backup. Before that, the app backs up the
  current data (before restore)."; buttons "Abbrechen"/"Cancel" (emphasised, has the focus) and
  "Wiederherstellen"/"Restore" (destructive colour). Escape, Cancel and Enter on Cancel close it. The first frame
  drops the Enter that may have opened it and later frames the repeats of a held one; Escape counts once.
- **Restoring.** On "Wiederherstellen" the app drains the store's last events, takes the `Store` out of `State::Ready`,
  and hands it over with `Backups::restore`. `State::Restoring`: the window shows only the layer "Daten werden
  wiederhergestellt …" / "Restoring data …" (no buttons, nothing below drawn), `send` drops commands, backup events are
  drained as usual, and the window looks again every second to notice a thread that ended. Without a thread, or when
  `restore` gives the store back (the thread is gone), the app stays `Ready` and the banner says "Wiederherstellen
  fehlgeschlagen"; the status line then shows the backup thread as ended.
- **Done.** `State::Ready(new store)` and the app starts again as if fresh (`start_again()`: `with_state`'s defaults
  for the lists, `Directory`, entries, watch, dialogs, page states and calendars; `last_error` is empty; the Overview
  opens). Kept: the display and backup settings (the calendars' mode and zoom as they are at that moment), the backup
  thread's handle, status and tab, the clock and the OS language. The status line reads "Wiederhergestellt: <file name>"
  / "Restored: <file name>" (`LastBackup::Restored`).
- **Refused, Failed.** `Ready(store)`, the page stays; the banner (`FailureKind::Restore`, title "Wiederherstellen
  fehlgeschlagen" / "Restore failed") shows the detail, followed by "Die bisherigen Daten wurden wiederhergestellt." /
  "The previous data was put back." when `put_back`. When the store is a new one (`reopened`: every Failed, and a
  Refused after a failed pre-restore backup), the quick saves (a status or paid pick) still waiting are dropped: the old
  store finished their writes when it closed, so the value stays as picked and the new store's lists show the real one.
  A sheet save or a delete dialog's check waiting then (not reachable in practice: the pick waits until no sheet is
  open) fails with "the restore replaced the storage worker; check whether it was saved". A Refused with the store
  handed over (`reopened` false) changes nothing: it still answers its saves, and is not told the watch again. (After
  Done the fresh start drops them with the old session.) The lists are not cleared: the new store sends them at start;
  the watch
  is sent again so the calendars get their entries.
- **Lost.** `State::Failed(StartupError::RestoreLost)`: "Die Wiederherstellung ist fehlgeschlagen, und die bisherigen
  Daten konnten nicht wieder geöffnet werden. Sie liegen hier: <path>. Bitte die App neu starten." with the technical
  detail below in monospace. **Cut off.** The thread ended without an answer: `StartupError::RestoreCutOff`, "Die
  Wiederherstellung wurde abgebrochen; bitte die App neu starten."
- **Exit while restoring.** `Drop` has no store to drop and calls `finish_with_exit` as usual; the thread runs the exit
  after the restore.

## Restore (the thread's side)
`Backups::restore(picked, store)` hands the app's `Store` to the backup thread. The
thread runs the steps of ADR 0024 in `backup/restore.rs` and answers with one `BackupEvent::Restored(RestoreOutcome)`
(ADR 0008, the amendment on backups):
- **Refused** (nothing changed): the picked file is no database of this app, is damaged or in use (`stage_restore`; the
  same store comes back, `reopened` false), or the pre-restore backup failed (its `Running` and `Failed` come first, as
  for any backup; a new store on the unchanged data comes back, `reopened` true, as the one handed over was closed
  first).
- The store handed over is closed before the pre-restore backup, so the backup holds every write still queued.
- **Done** (a new store on the restored file): the pre-restore backup (`…_pre-restore.sqlite3` in the backup folder,
  with its `Running` and `Done`) holds the data replaced; an older file was migrated after its pre-update backup.
- **Failed, not put back** (a new store on the old data): the swap was refused, because another connection still has
  the database open (`-wal` or `-shm` beside it), or the rename failed.
- **Failed, put back** (a new store on the old data): the restored file did not open or migrate; the pre-restore backup
  was swapped back in. A pre-update backup of the restored file may be in the folder.
- **Lost** (no store): the old data did not open again either; `old_data` names where it is: the database file when
  the pre-restore backup had failed, else the pre-restore backup.
- `backup-staging/` is empty after each of them, except after a removal that failed (logged) or a crash. If the thread
  has ended, `restore` gives the store back at once.
- Commands and the exit sent after `restore` run after it: the exit backup holds the restored data. The next interval
  backup after a restore is always written.

## Code
- `crates/oh3-ui/src/backup.rs` (+ `backup/`): the thread, `Backups`, `BackupCommand`, `BackupEvent`, `ExitOutcome`,
  `RestoreOutcome`; the restore's steps in `backup/restore.rs`, its tests in `backup/restore_tests.rs`;
  `settings/backup.rs`: `BackupSettings`.
- `crates/oh3-app/src/app/backup_status.rs`: `BackupStatus`, `LastBackup`, `banner_for()`;
  `app/backup_wiring.rs`: draining events, the setters, `finish_backups()`, called from `Drop`;
  `startup.rs`: the open with the pre-update backup; `main.rs`: the creator.
- `FailureKind::Backup` and `FailureKind::Restore` in `crates/oh3-ui/src/store.rs`, their titles in
  `widgets/banner.rs`.
- The tab: `crates/oh3-app/src/pages/backup.rs` (+ `backup/`), `pickers.rs`, `reveal.rs`.
- The restore: `app/restore_wiring.rs` (the handover, the answers, `start_again()`, the layer), its tests in
  `app/restore_tests.rs`; `app/startup_error.rs` (`StartupError`); the confirmation in
  `crates/oh3-sheets/src/restore_confirm.rs`.
- Tests: `app/backup_tests.rs`, `startup.rs`, `tests/window_backup.rs` (the creator and the exit, in a real window).
