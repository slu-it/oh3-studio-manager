# 0010. Settings and window geometry through eframe persistence

- **Status:** Accepted; amended 2026-12-19 (backup settings)
- **Date:** 2026-12-13

## Context
The Configuration page lets the user pick the UI language and the theme, and both must survive a restart. The user
chose eframe's persistence over a SQLite table: these are per-machine preferences, separate from the studio data in
the database (ADR 0003). eframe's `persistence` feature also remembers window size and position.

Measured in the eframe 0.38 source (not by running): `NativeOptions::persistence_path` is the full file path
(`wgpu_integration.rs` hands it to `FileStorage::from_ron_filepath`). `FileStorage` keeps a string map in a RON file.
It writes with `File::create` on its own thread, not with a temp file and rename (`file_storage.rs`, `save_to_disk`).
`read_ron` logs a warning and returns `None` for an unparsable file, and the map then starts empty.
`from_ron_filepath` is `pub(crate)`, so the behaviour on a garbage file is pinned by the window test
`a_damaged_settings_file_still_gives_a_window_and_a_clean_exit`, not by a unit test.

## Decision
- eframe feature `persistence` (it brings `serde` and `ron`). The settings are plain strings through
  `eframe::Storage::get_string/set_string`: key `language` = `system|de|en`, key `theme` = `system|light|dark`.
  Unknown or missing values mean System. The codes and choices live in `oh3_core` (`LanguageChoice`, `ThemeChoice`).
- The file is `settings.ron` in the data folder (`oh3_storage::default_data_dir()`, so `OH3_DATA_DIR` moves it too and
  dev runs never touch the real settings), set through `NativeOptions::persistence_path`. Without a data folder eframe
  uses its default place. Window size and position stay on (`persist_window`), in the same file.
- egui's own memory (key `egui`: theme preference, scroll offsets, open areas) is not persisted
  (`App::persist_egui_memory` returns false): it would be a second store for the theme. The file holds only
  `language`, `theme` and eframe's `window` geometry. eframe still loads a leftover `egui` key at startup (the
  creator overrides its theme) and keeps it in the file; no released build wrote it.
- The settings are read once in the `run_native` creator from `cc.storage` and applied before the first frame (locale,
  theme, window title). They are written by `eframe::App::save`, which eframe calls on exit and every 30 s. The storage
  worker (ADR 0008) is not involved.
- A change on the Display tab applies at once: `rust_i18n::set_locale`, `ctx.set_theme`, and the window title command.
  "System" for the language is the OS locale resolved once at startup (ADR 0005).
- `OH3_THEME=dark|light` wins over the stored theme at startup (for checks); the tab still shows and changes the
  stored choice.

## Consequences
- eframe writes the file in place: a crash during the write can leave a damaged file. The next start then reads it as
  empty (System defaults, window default size) and does not crash; the next save replaces it. Acceptable for
  preferences.
- Deleting the data folder resets the settings and the window geometry.
- On an eframe upgrade, re-check the write and the parse behaviour above and the window test.
- The settings file is not part of the database backup story; nothing there is irreplaceable.

## Amendment: backup settings (2026-12-19)

The backups of ADR 0024 keep their two settings in the same file, through the same `eframe::Storage` strings:

- `backup_folder`: the picked folder's path. Missing or empty means the default folder `backups` in the data folder
  (`BackupTarget::Default`); any other text is a picked folder (`BackupTarget::Picked`), which is never created. The
  picker refuses a path that is not UTF-8, so the stored text is the path.
- `backup_interval`: `off|15|30|60|120|240` (`oh3_core::BackupInterval`); missing or unknown means `60`.
- They live in `oh3_ui::settings::BackupSettings`, apart from the `Copy` `Settings` (a path is not `Copy`), with their
  own `load` and `save`, read and written where `Settings` are.

## Amendment: upload settings (2026-12-20)

The website upload of ADR 0027 keeps its settings in the same file, through the same `eframe::Storage` strings, in
`oh3_ui::settings::UploadSettings` (read and written where `BackupSettings` are; the app reads them in its
constructor):

- `website_upload`: `on|off`; missing or anything else means off.
- `website_upload_host`, `website_upload_user`, `website_upload_folder`: text, saved trimmed; missing means empty.
- `website_upload_port`: 1 to 65535; missing or anything else means 22.
- `website_upload_host_key`: the trusted host key as `<algorithm> <base64>`, empty for none, and
  `website_upload_host_key_for`: the `host:port` it was trusted for. A key that does not parse, or whose `host:port`
  differs from the loaded host and port, is none; saving with another host or port drops it.
- The password is never in this file (ADR 0027, "The password").
