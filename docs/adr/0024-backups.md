# 0024. Backups: VACUUM INTO on a thread of its own, new names only, retention per kind, restore in place

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

Since release 1.0 the studio's data is real, and it lives in one SQLite file in the data folder (ADR 0003). There is no
backup. The user wants backups in a folder they pick, by default `<data folder>/backups`. Usually that folder is synced
by a cloud client (iCloud Drive and the like), which uploads whatever file it sees, half-written or not. The backups run:
- every interval (60 min by default, can be changed or turned off),
- on "Back up now",
- when the app closes,
- before a schema migration.

A backup can also be restored in place.

Measured on 2026-12-19 with rusqlite 0.44 (bundled SQLite) on Linux, in a scratch spike:
- `VACUUM INTO` works on a connection opened `SQLITE_OPEN_READ_ONLY` on the WAL database. While another connection
  held `BEGIN IMMEDIATE` with uncommitted rows, it returned in under 1 ms without them; it neither waited nor failed. In
  60 copies taken while another thread committed 222 times, every copy passed `integrity_check`, and the longest took
  3.3 ms.
- The copy is in rollback (DELETE) mode: header bytes 18/19 are 1/1, against 2/2 of the live WAL file. Opening it
  read-only and running `quick_check` leaves no side file. While `VACUUM INTO` writes, it briefly creates and deletes
  `<copy>-journal` next to the copy (strace).
- `PRAGMA data_version` of connection B rises when another connection commits a change. It stays the same after B's own
  `VACUUM INTO`, after an empty commit, after an update that changes nothing, and after a PASSIVE checkpoint. A
  TRUNCATE checkpoint raises it. The baseline is B's first read: changes before that are not seen. During an open read
  transaction of B the value is frozen.
- When the last read-write connection closes, `-wal` and `-shm` are deleted. A read-only connection that closes last
  leaves them (a 0-byte `-wal` and the `-shm`), and so does a connection that is never closed.
- A stale `-wal` next to a database file is applied to it even when it belongs to another database. A restored file got
  the old database's rows back. Where the stale WAL held page 1, `integrity_check` failed. The salt does not prevent this.
- `std::fs::rename` onto an existing file replaces it silently. `std::fs::hard_link` onto an existing name fails with
  `AlreadyExists`, but filesystems without hard links (exFAT, some network shares) refuse it altogether (read, not
  measured).
- rfd 0.18.0 with `default-features = false, features = ["xdg-portal"]` builds on aarch64 Linux with 5 extra crates
  (libc, log, percent-encoding, pollster, raw-window-handle). On Linux it loads `libdbus-1.so.3` at runtime and falls
  back to `zenity`. With neither a portal nor zenity, `pick_folder` and `pick_file` return `None` within 3 ms, with no
  hang or panic, and that `None` cannot be told apart from a cancel.
- On macOS (read, not measured): `NSOpenPanel.runModal()`, which blocks the calling thread. Called from another thread,
  it is dispatched to the main thread, and that needs a running `NSApplication`. `set_directory` and `add_filter` work
  there.

## Decision

**Thread and connection**
- A thread `oh3-backup` (in `oh3-ui`, like the storage worker of ADR 0008) owns its own connection to the database file.
  It opens it read-write but only reads: only `VACUUM INTO` and pragmas run on it. Read-write, so that whichever
  connection closes last removes `-wal` and `-shm`. `PRAGMA query_only` is left off: `VACUUM INTO` fails with it
  ("attempt to write a readonly database"), measured by a test in `oh3-storage`.
- The thread reads `data_version` right after opening, as the baseline. The storage worker is never involved and never
  blocked.

**Writing a backup** (`oh3-storage`)
1. `VACUUM INTO` a staging file in `<data folder>/backup-staging/`, a local folder, so that the short-lived `-journal`
   never lands in a synced folder. An old staging file of the same name is removed first, because `VACUUM INTO` refuses
   an existing target.
2. `quick_check` = `ok` on the staging file, opened read-only.
3. Copy the staging file into the target folder as `.<final name>.tmp.nosync`: hidden, and the `.nosync` suffix keeps
   iCloud from syncing it. fsync the copy.
4. Rename it to the final name, then fsync the folder (a failed folder sync after the rename is only logged, as SQLite
   does for its own folder syncs: the backup is there). If the final name exists, `-2`, `-3`, … are tried instead. The
   existence check comes right before the rename; a race needs a second instance in the same second with the same kind,
   which is accepted. No rename lands on an existing file (`safety.md`). `hard_link` is not used, because of filesystems
   without hard links.
5. On failure the temp and staging files are removed. Temp files of ours in the target folder older than 1 h are
   removed before each backup.

**Names**
- `oh3-backup_2026-12-19_14-00-05+0100_interval.sqlite3`: the Berlin wall clock, the UTC offset, and the kind
  `interval|manual|exit|pre-update|pre-restore`, with an optional `-N` (N ≥ 2). The names are ASCII and independent of
  the UI language.
- Only names of exactly this form count as backups. They are ordered by instant, then N (`BackupName`), never by the
  string. Example: at the DST fall-back, `02-15-00+0100` is newer than `02-30-00+0200`.

**Retention**
- Retention runs after the rename, on the new file's kind in its folder only: interval keeps 12, exit keeps 1, and
  manual, pre-update and pre-restore are kept forever.
- The file just written is always kept, even if the clock was set back. A failed backup deletes nothing. Directories,
  symlinks and foreign names are never touched.

**When**
- Interval: Off, 15, 30, 60 (default), 120 or 240 minutes. The first one is due one interval after start, then one
  interval after the previous due time.
- The timer uses the wall clock, checked at least every 60 s, because `Instant` stops while macOS sleeps. An overdue
  backup runs once, and the next is due one interval later; missed slots are not caught up. A changed interval counts
  from the last backup (or the start), and the backup runs at once if that time is past.
- An interval backup is skipped if `data_version` has not changed since the last successful backup of any kind in this
  session, with the first one of a session always written. A TRUNCATE checkpoint may cause one extra backup; that is
  accepted.
- Manual, exit, pre-update and pre-restore backups are always written.
- Exit: `OH3App` drops the `Store` first (the worker finishes its queued writes and closes its connection; ADR 0008).
  Then it waits up to 30 s for the exit backup, after which the backup thread closes its connection, the last one, so
  the side files go. After 30 s the app exits anyway, and the temp file is removed by a later run.
- Pre-update: at start, when the file has `user_version` from 1 to below the known version, a `pre-update` backup is
  written before the migration transaction. It goes into the configured folder, or the default folder if that fails. If
  both fail, nothing is migrated and the startup error says why. The database is opened in the eframe creator, where the
  settings are known.

**Folder and settings**
- The settings are kept in `settings.ron` (ADR 0010): `backup_folder` (missing or empty means the default) and
  `backup_interval` (`off|15|30|60|120|240`; unknown means 60).
- Only the default folder is created when it is missing. A missing picked folder is a failure, because a missing
  cloud drive must not turn into a local folder.
- A path that is not UTF-8 is refused.

**Pickers**
- rfd 0.18 (`default-features = false`, `xdg-portal`). The dialog runs on a thread of its own and returns its
  `Option<PathBuf>` through a channel with a repaint; it is never called inside `ui()`.
- `None` means "nothing picked", with no message (cancel and "no dialog available" look the same). Tests use a fake
  picker.

**Feedback**
- The Backup tab shows the last result. At start and after a folder change, it shows the newest backup found there.
- `FailureKind::Backup` in the banner: the first failure of a run of failures, and every failed manual backup.

**Restore**
1. The user picks a file and confirms (Cancel is the default).
2. The app hands its `Store` to the backup thread and shows a blocking layer.
3. The file is checked and staged (step 7): SQLite, `quick_check`, `user_version` from 1 to the known version. A refused
   file gives the same `Store` back, and nothing has changed (`RestoreOutcome::Refused { reopened: false }`). A failed
   pre-restore backup gives a new `Store` (`reopened: true`), as does every `Failed`: what the app still waited for from
   the closed store never gets an answer. The app drops the waiting quick saves without taking their values back (their
   writes were finished when the store closed; the new store's lists show the real values) and fails a waiting sheet
   save, which cannot happen in practice, as the pick waits until no sheet is open.
4. The `Store` is dropped: its worker finishes the writes still queued, so the next step backs up every one of them.
   Backed up first, a write queued at the handover would land in the old file after the backup and be lost with the
   swap. A `pre-restore` backup is then written through the backup connection. If it fails, the restore stops here:
   nothing has changed, the old database is reopened and a new `Store` is started on it.
5. The backup connection is closed, the last one, so it removes the side files.
6. If `-wal` or `-shm` still exists, another program has the file open; a `-journal` would be rolled back into the
   restored file. With any of them the restore stops, the old database is reopened and a `Store` is started on it.
7. At step 3 the picked file was copied into `backup-staging/` in the data folder, checked there, and copied with
   `VACUUM INTO` to `backup-staging/restore.sqlite3`, checked again with `quick_check`. That file is now renamed over
   the database: the same file system, so the rename is atomic. This is the one replace `safety.md` allows: asked
   first, a temp file plus a rename. Once the rename worked, a failed sync of the folder is only logged.
8. `Database::open_in_with_backup` opens the database, migrating an older file with a pre-update backup first. A new
   `Store` is started, and the app restarts as if freshly started (Overview, no sheet, lists cleared).

Any failure after step 5 reopens the old database. Before the rename (step 6 or a failed rename) that is the file as
it was; the staged file is removed. After the rename (the restored file does not open or migrate in step 8, which may
have written its pre-update backup first) the old data is only in the pre-restore backup of step 4: it is checked,
staged and renamed over the database as in steps 3 and 7, and opened. The answer names the first error and says that
the old data was put back.

If the old database does not open again, the restore ends without a `Store` (`Lost`), and the answer names where the
old data is (`old_data`):
- the database file itself, when the pre-restore backup had failed (step 4): nothing was changed, but it does not open;
- the pre-restore backup, when the swap was refused or failed (steps 6 and 7) and the database did not open again;
- the pre-restore backup, when the restored file did not open and putting the backup back failed (say a `-wal` lies
  beside it, or its rename or open fails).

The app shows the startup error screen with that path.

A panic of the backup thread during a restore takes the `Store` it holds with it; the app has no store then. This is
accepted: the app shows a screen that the restore was cut off. So can `finish_with_exit`'s 30 s timeout during a long
restore: it can cut the thread off after the swap and before a put-back. Also accepted: a restore takes milliseconds at
the studio's size, and the pre-restore backup holds the old data.

The thread's side (`Backups::restore`, the drop order, the answers): ADR 0008, the amendment on backups.

## Consequences
- Backups use only the database file and never the storage worker. A backup takes milliseconds for the studio's size.
- Two Macs writing into one folder would prune each other's interval and exit files (`ideas/sync-readiness.md`).
- `backup-staging/` is a new folder in the data folder.
- The `settings.ron` file is not backed up (ADR 0010).
- Human todos (Mac):
  - NSOpenPanel and access to iCloud Drive (TCC).
  - The sync client never shows `.tmp.nosync` files.
  - A picked folder on an SMB share or exFAT stick (`F_FULLFSYNC` has no fallback on macOS).
  - Cmd+Q writes the exit backup.
  - A restore from a file iCloud has not downloaded yet.
  - Finder reveal.
- Revisit on an rfd or eframe upgrade: the picker thread, and the drop order of `App` (ADR 0008).
