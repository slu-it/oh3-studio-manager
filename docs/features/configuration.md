# Configuration

## Behaviour
- The Configuration page (sidebar entry "Einstellungen" / "Configuration") has the page header and below it a tab
  control: a row of segments in a rounded container (equal ones, or as wide as their labels where equal ones would cut a
  label: [ui conventions](../ui-conventions.md)), the selected one filled, each at least 44 pt tall. The
  shown tab is the one of the open page; a click on a segment navigates to that tab ([navigation](navigation.md)).
  There are five tabs: "Darstellung" / "Display", "Eintragsarten" / "Entry types" ([entry
  types](entry-types.md)), "Planung" / "Planning", "Datensicherung" / "Backup" and "Website"
  (`ConfigTab::{Display, EntryTypes, Planning, Backup, Website}`, in this order in the sidebar's sub rows and the
  segments; the open tab is not stored).
- Display tab, two rows (label above a segmented control):
  - "Sprache" / "Language": System, Deutsch, English (names in their own language). System is the OS language, resolved
    once at startup (ADR 0005).
  - "Erscheinungsbild" / "Theme": System, Hell / Light, Dunkel / Dark.
  Both default to System. A change applies at once: labels follow in the next frame, the window title is set again,
  the theme switches.
- Planning tab (`pages/planning.rs`; it scrolls in a small window, and everything that takes the focus scrolls into view),
  top to bottom: the label "Personen im Dienst" / "People working" over a stepper, the
  label "Pause nach jedem Eintrag" / "Break after each entry" over a second stepper, and under both the weak, wrapping
  explanation ("So viele Kalendereinträge, die eine Person aus dem Team binden, können gleichzeitig laufen. Nach jedem
  braucht die Person die eingestellte Pause. Kalender und Eintragsdialog warnen ab heute, wo das nicht reicht."/"This many
  calendar entries that need a team member can run at the same time. After each, that person needs the break set here. From
  today on, the calendar and the entry sheet warn where this is not enough."; ADR 0018). Both steppers are one function
  (`stepper`) with their own ids, names and value text. A stepper is a `−` button (Phosphor `MINUS`), the value and a `+`
  button (`PLUS`); each button is at least 44 × 44 pt.
  - People: buttons "Weniger"/"Fewer" and "Mehr"/"More"; the value is the number, a label named "Personen im Dienst: 2"/
    "People working: 2". It is 1 to 9: `−` is disabled at 1 and `+` at 9 (`PeopleWorking::fewer()`/`more()` return none).
    Ids `people-fewer`, `people-more`.
  - Break: buttons "Kürzer"/"Shorter" and "Länger"/"Longer"; the value shows "30 Min."/"30 min", a label named "Pause nach
    jedem Eintrag: 30 Minuten"/"Break after each entry: 30 minutes". It is as wide as the widest value ("60 Min.") and at
    least a button, so the stepper keeps its width while stepping. A click steps by 5 minutes, 5 to 60: `−` is disabled
    at 5 and `+` at 60 (`BreakLength::shorter()`/`longer()`). Ids `break-shorter`, `break-longer`.
  - Both: until the worker has said the stored planning the value shows "–" and both buttons are disabled. A click shows the
    new value at once and sends `SetPeopleWorking(n)` / `SetBreakLength(b)`, the other value left as it was; nothing asks
    first, it is reversible. The worker sends the stored planning again after every such command, so a failure shows in
    the error banner and the stored value comes back. The buttons' ids come from fixed names, so the focus stays on `+`
    while the value changes (Space twice gives two steps). A button that reaches its limit is disabled and loses the focus,
    so the other button of the same stepper takes it when the stepped one had it.
  - Rest days ([ADR 0028](../adr/0028-rest-days.md)): below the steppers and their explanation the label "Ruhetage"/"Rest
    days", a dropdown and the weak, wrapping explanation ("An Ruhetagen ist das Studio geschlossen: Ab heute sind sie im
    Kalender grau und auf der Website für alle Studios gesperrt."/"The studio is closed on rest days: from today on they
    are grey in the calendar and blocked for all studios on the website."). The dropdown is a tick list (`widgets/tick_list.rs`,
    [ui conventions](../ui-conventions.md)) with a checkbox per weekday, Monday first, full names. Its button shows the
    short names in week order ("Mo, So"), "Keine"/"None" for none, and is as wide as all seven need, so it never changes
    width. It is named "Ruhetage: Montag, Sonntag"/"Rest days: Monday, Sunday". Until the worker has said the planning it
    shows "–", is disabled and is named "Ruhetage: –". A tick shows at once and sends one `SetRestDay { day, rest }`; the
    planning the worker sends back replaces it.
  The tab reports what was picked (`PlanningStep::{People, Break, RestDay}`) through `PageContext::planning_step`;
  `app/page_requests.rs` (`set_planning`, which calls `set_people_working`, `set_break_length` or `set_rest_day`) applies
  and sends it.
- Backup tab (`pages/backup.rs`): the backup folder, the interval, "Jetzt sichern" / "Back up now" and the status line;
  see [backup](backup.md#the-backup-tab).
- Website tab (`pages/website.rs`): the folder of the public calendars with "Im Finder zeigen" / "Show in Finder", the
  last result, "Jetzt erzeugen" / "Generate now", a hint about the 3 minutes, the upload section (SFTP: checkbox, server,
  port, user, password, folder, "Speichern" and "Verbindung testen", the key prompt) and the file names per studio; see
  [website calendar](website-calendar.md#the-website-tab).
- Each segment is a button for screen readers with its selected state, can be focused and is activated with Enter or
  Space.

## Persistence
- The number of people working is not in `settings.ron`: it is a row of the database's planning table
  ([data storage](data-storage.md)), so that every machine on the same data warns alike (ADR 0018). The same row holds
  the break after an entry (`break_minutes`, 5 to 60 minutes in steps of 5, 30 by default; ADR 0018 amendment
  "configurable break"); the Planning tab steps it. The rest days are in the same row (`rest_days`, a bit per weekday;
  ADR 0028), ticked on the Planning tab.
- The choices are saved by eframe (on exit and every 30 s) as strings `language` (`system|de|en`) and `theme`
  (`system|light|dark`) in `settings.ron`, together with the calendars' mode and zoom, once for the Overview and
  once for the studio pages: `overview_mode`/`studio_mode` (`day|week|month`), `*_hours` (the zoom's hours as a
  decimal number, "14") and `*_weeks` (the month view's weeks, whole number 2 to 6, "6"; defaults Overview Day,
  studios Week; [calendar](calendar.md); the old `calendar_*` keys are not read), whether the Overview's to-do
  panel is open (`overview_unpaid_open`, `true|false`, default and any other value `true`;
  [to-do panel](todo-panel.md)) and the window size and position (key `window`, eframe's). Nothing else is written: egui's memory is not persisted (ADR 0010); a file from before
  the split keeps its old, unread `calendar_*` keys, which eframe writes back.
- The backup settings (ADR 0024) are saved the same way, apart from the display settings (`BackupSettings` in
  `oh3-ui`): `backup_folder`, the picked folder's path (missing or empty: the default folder `backups` in the data
  folder), and `backup_interval` (`off|15|30|60|120|240` minutes; default and any other value `60`). The Backup tab
  changes them ([backup](backup.md#the-backup-tab)).
- The upload settings (ADR 0027) are saved the same way (`UploadSettings` in `oh3-ui`): `website_upload` (`on|off`,
  default and any other value off), `website_upload_host`, `website_upload_port` (1 to 65535; default and any other
  value 22), `website_upload_user`, `website_upload_folder` (empty: the login folder), and the trusted host key
  `website_upload_host_key` (`<algorithm> <base64>`; empty for none) with `website_upload_host_key_for`, the
  `host:port` it was trusted for. A key that does not parse, or that belongs to another `host:port`, is none; saving
  with another host or port drops it. Host, user and folder are saved trimmed. The password is never in the file
  ([website calendar](website-calendar.md#upload)).
- The file is in the data folder, next to the database ([data storage](data-storage.md)): macOS
  `~/Library/Application Support/de.oh3-studios.manager/settings.ron`, Linux
  `~/.local/share/oh3-studio-manager/settings.ron`; `OH3_DATA_DIR` replaces the folder.
- Unknown or missing values mean System (the calendar: Week, 14 hours and 6 weeks; hours outside 3 to 24 and weeks outside 2 to 6 are clamped). An
  unreadable file is ignored (defaults) and replaced on the next save.
- `OH3_THEME=dark|light` wins over the stored theme at startup; the tab still shows the stored choice.

## Code
`crates/oh3-app/src/pages/{configuration,entry_types,planning}.rs`,
`crates/oh3-ui/src/{settings.rs,widgets/segmented.rs,widgets/tick_list.rs}`; the choices in
`crates/oh3-core/src/settings.rs`; strings under `display.` and `planning.` in `locales/app.toml`.
