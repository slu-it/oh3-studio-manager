# Configuration

## Behaviour
- The Configuration page (sidebar entry "Einstellungen" / "Configuration") has the page header and below it a tab
  control: a row of equal segments in a rounded container, the selected one filled, each at least 44 pt tall. The
  shown tab is the one of the open page; a click on a segment navigates to that tab ([navigation](navigation.md)).
  There are two tabs: "Darstellung" / "Display" and "Terminarten" / "Entry types" ([entry
  types](entry-types.md)).
- Display tab, two rows (label above a segmented control):
  - "Sprache" / "Language": System, Deutsch, English (names in their own language). System is the OS language, resolved
    once at startup (ADR 0005).
  - "Erscheinungsbild" / "Theme": System, Hell / Light, Dunkel / Dark.
  Both default to System. A change applies at once: labels follow in the next frame, the window title is set again,
  the theme switches.
- Each segment is a button for screen readers with its selected state, can be focused and is activated with Enter or
  Space.

## Persistence
- The choices are saved by eframe (on exit and every 30 s) as strings `language` (`system|de|en`) and `theme`
  (`system|light|dark`) in `settings.ron`, together with the calendars' mode and zoom, once for the Overview and
  once for the studio pages: `overview_mode`/`studio_mode` (`day|week|month`), `*_hours` (the zoom's hours as a
  decimal number, "14") and `*_weeks` (the month view's weeks, whole number 2 to 6, "6"; defaults Overview Day,
  studios Week; [calendar](calendar.md); the old `calendar_*` keys are not read), whether the Overview's panel of
  unpaid bookings is open (`overview_unpaid_open`, `true|false`, default and any other value `true`;
  [unpaid bookings](unpaid-list.md)) and the window size and position (key `window`, eframe's). Nothing else is written: egui's memory is not persisted (ADR 0010); a file from before
  the split keeps its old, unread `calendar_*` keys, which eframe writes back.
- The file is in the data folder, next to the database ([data storage](data-storage.md)): macOS
  `~/Library/Application Support/de.oh3-studios.manager/settings.ron`, Linux
  `~/.local/share/oh3-studio-manager/settings.ron`; `OH3_DATA_DIR` replaces the folder.
- Unknown or missing values mean System (the calendar: Week, 14 hours and 6 weeks; hours outside 3 to 24 and weeks outside 2 to 6 are clamped). An
  unreadable file is ignored (defaults) and replaced on the next save.
- `OH3_THEME=dark|light` wins over the stored theme at startup; the tab still shows the stored choice.

## Code
`crates/oh3-app/src/{settings.rs,pages/configuration.rs,pages/entry_types.rs,widgets/segmented.rs}`; the choices in
`crates/oh3-core/src/settings.rs`; strings under `display.` in `crates/oh3-app/locales/app.toml`.
