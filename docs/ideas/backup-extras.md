# Idea: backup extras

Not decided. Backups run, prune and restore as ADR 0024 and [backup](../features/backup.md) say. These came up and were
left out:

- **A list of the backups on the tab.** The tab shows only the last one. A list (name, kind, time, size) would let the
  user pick one to restore instead of finding the file in the file dialog.
- **Backing up `settings.ron`.** Left out: it holds nothing irreplaceable (ADR 0010); a lost file means the defaults.
- **Compression and encryption of backups.** The files are plain SQLite copies, which any tool can open. Compressing
  would save space, encrypting would protect a folder on a shared disk; both need a format the restore reads and a key
  story.
- **A rename that refuses to replace.** The copy into the backup folder checks that the name is free and then renames,
  which leaves a small gap (ADR 0024). `renameat2` with `RENAME_NOREPLACE` (Linux) and `renamex_np` with `RENAME_EXCL`
  (macOS) close it, through OS flags and `unsafe` or a new crate.
- **The dialog's answer is taken only while the Backup tab is drawn.** On Linux the portal dialog does not block, so a
  file picked after the user left the tab asks (to confirm the restore) when they come back to it.
- **`stage_restore` does not refuse a picked file with a hot `-journal` beside it.** Opening the copy would roll the
  journal back into it; only a `-wal` or `-shm` beside the data file stops the swap.
- **zenity on Linux ignores the dialog's start folder** (seen in the sandbox); the dialog opens where it likes.
