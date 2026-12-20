# Safety: the user's data

The studio's data lives only on the user's Mac. Losing it costs bookings and money.

## Files and the database
- Never overwrite or lose a file silently. Renames never replace an existing file. Replacing a file the user picked
  asks first and writes a temp file plus an atomic rename.
- The app refuses to open a database whose schema is newer than it knows (an old app version must not damage data
  written by a newer one).
- All pending schema migrations run in one transaction; a failed run leaves the database as it was. A migration never
  runs without a `pre-update` backup written first; if no backup folder works, nothing is migrated (ADR 0024).
- Restoring a backup is the one rename that replaces a file (`swap_in`): the UI asks first, the picked file is checked
  and staged as a temp file, and it is renamed over the database only while no `-wal`, `-shm` or `-journal` file lies
  beside the database (ADR 0024).
- The generated `website/` folder (the HTML, JSON and iCalendar files) is the second place where a
  rename replaces a file: each calendar file is written to a temp file `.<name>.tmp` and renamed over the old one, only
  when its bytes changed. The files are generated and can be made again at any time; nothing else in that folder is
  touched (ADR 0026).
- The upload password's fallback file `<data folder>/website-upload.secret` is the third place where a rename replaces
  a file: our own secret file, written to a temp file (created new, mode `0600`, synced) and renamed over the old one
  (ADR 0027). It exists only where no keychain store can be made.

## Destructive actions
- Ask first, name what is lost, Cancel is the default button. Reversible actions don't ask.
- Customers and bookings are never deleted, only archived (`archived_at`, ADR 0014): the app stops showing them, the rows
  stay in the database. For the user that is a delete, because the app cannot bring them back, so it asks first too.
  Single entries, entry types and studios with their entries are deleted for good.
- A restore replaces all data, so it asks first too: the dialog names the backup and says that the current data is
  backed up before ("vor Wiederherstellung"); Cancel is the default and has the focus, and the Enter that opened the
  dialog does not act.
- A customer with a booking from today on that is not cancelled, or an entry of their own, cannot be archived.

## Commands
- Values never become shell code: argument lists, a timeout or cancel, never on the UI thread.
- "Show in Finder" runs `open <folder>` (macOS) or `xdg-open <folder>` (Linux) as an argument list, on a thread of its
  own, and kills the child after 10 s (`crates/oh3-app/src/reveal.rs`; ADR 0024).

## Network
- No network access in the background or on startup unless an ADR decided it. Currently: the SFTP upload of the
  website files to the host configured on the Website tab, only that host and only while the upload is switched on
  (ADR 0027), and the connection test, the second access, which the user starts with a click (to the host in the
  fields, also before saving). Both check the server key before the password is sent.

## Untrusted input
- Imported files are parsed with limits on what is read and tested with hostile input.

## Secrets
- Never logged, shown masked.
- The upload password (ADR 0027) is kept in the system keychain (macOS Keychain, Linux Secret Service), or, where there
  is none, in `<data folder>/website-upload.secret` with permissions `0600`. It never goes into `settings.ron`, a log,
  an error text or a `Debug` output, and its field is masked. A keychain that exists but refuses (locked, a dismissed
  prompt) is an error: the password is never written to the file instead. The file is read only as a regular file (no
  symlink, no folder) of at most 1 KB in UTF-8. Switching the upload off keeps the stored password (there is no
  forget; a button to remove it is an idea).

## Known deviations
- `settings.ron` is written in place by eframe (no temp file plus rename), and a damaged one is replaced by the
  defaults without asking: ADR 0010 accepts both, because the file holds only display choices and window geometry.
