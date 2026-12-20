# Docs index

Grep this file for your task's words; open only matching docs. Row format:
`| [title](path) | summary (≤120 chars) | keywords (≤12, comma-separated) | related |`

## Guides

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Architecture](architecture.md) | Crates, dependency direction, public surface, external dependencies with reasons | crates, workspace, dependencies, layering, pub | ADR 0002 |
| [Testing](testing.md) | Test kinds, subsets, script tests, red first, mutation runs, choosing the level, fakes, portability, real app | tests, nextest, kittest, ui tests, seed, prove-red, check-red, mutation runs, mutants.toml, test-inventory, app-drive, merge-package | ADR 0006 |
| [Safety](safety.md) | Rules protecting the studio's data: files, DB, destructive actions, commands, network, secrets | data loss, database, schema, network, secrets, delete | ADR 0003 |
| [UI conventions](ui-conventions.md) | Strings, i18n keys, theme colours, touch sizes, icons, popups, tables, long-running work, stacked sheets, stored state | ui, i18n, strings, theme, dark, threads, touch, icons, table, sheet, focus, popup | ADR 0005, ADR 0009 |
| [Process lessons](process-lessons.md) | Incidents behind the agent-workflow rules, for humans | process, incidents, lessons, hooks, rules | ADR 0001 |
| [Releasing](releasing.md) | Master builds, making a tagged release, first start of the unsigned macOS build, data folders | release, tag, version, live, 1.0, dmg, gatekeeper, unsigned, packaging, ci artifacts, icon, make-icons | ADR 0007, ADR 0020 |

## ADRs

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Template](adr/template.md) | Template for new ADRs | adr, template | |
| [0001 Agent workflow](adr/0001-agent-workflow.md) | Orchestrator plus Sonnet/Opus roles, docs index as memory, red before green, scripts over prose | agents, roles, review, workflow, mutation, docs | process-lessons |
| [0002 Workspace layout](adr/0002-workspace-layout.md) | Crate layout core/storage/ui/calendar/sheets/app, toolchain pin, nextest, sandbox CARGO_TARGET_DIR | workspace, crates, toolchain, nextest, target dir, lints | architecture |
| [0003 Storage](adr/0003-storage-sqlite.md) | SQLite file in OS data dir, bundle-id folder, own user_version migrations, refuse newer schema | sqlite, rusqlite, data dir, migrations, schema, user_version, bundle id, OH3_DATA_DIR, local-dev | data-storage, ADR 0019 |
| [0004 egui with wgpu](adr/0004-egui-wgpu.md) | egui/eframe 0.38, wgpu renderer; measured under Xvfb with lavapipe; WAYLAND_DISPLAY workaround | egui, eframe, wgpu, renderer, xvfb, wayland, lavapipe, theme | main-window |
| [0005 i18n](adr/0005-i18n-rust-i18n.md) | rust-i18n v2 TOML file with de+en per key, language from OS locale, completeness test | i18n, rust-i18n, german, english, locale, translation, strings, build.rs, rebuild | ui-conventions |
| [0006 Headless UI testing](adr/0006-headless-ui-testing.md) | egui_kittest for views, one Xvfb window smoke test, run-app.sh, display numbers | kittest, ui tests, xvfb, window test, screenshots, display numbers | testing |
| [0007 CI, packaging, release](adr/0007-ci-packaging-release.md) | Reusable build workflow, pinned actions, scripted .app/dmg/tar.gz, ad-hoc signing, tag release with version check | ci, github actions, release, packaging, dmg, codesign, semver, tag, icon, icns | releasing, ADR 0020 |
| [0008 Storage worker thread](adr/0008-storage-worker-thread.md) | One `oh3-storage` thread owns the Database; commands name the lists sent again; watch, counts, saves; backups, restore | storage worker, oh3-backup, store, channel, request_repaint, fake, save, answer, worker gone, watch, changed lists, directory | ui-conventions, ADR 0018 |
| [0009 Touch-ready design](adr/0009-touch-ready-design.md) | 17/28-pt text, 44-pt targets, 280-pt sidebar accordion, page header with actions, Phosphor icons with labels | touch, ipad, hig, sizes, sidebar, accordion, header, icons, phosphor, style, accessibility | navigation, ui-conventions |
| [0010 Settings via eframe persistence](adr/0010-settings-eframe-persistence.md) | settings.ron in the data dir via eframe persistence; keys language/theme, backup_folder/interval; window; OH3_THEME wins | settings, persistence, eframe, ron, language, theme, window size, settings.ron, OH3_DATA_DIR, backup folder, backup interval | configuration, ADR 0005 |
| [0011 UUIDv7 ids](adr/0011-uuid-v7-ids.md) | Entity ids are UUIDv7 made by the app, stored as 16-byte BLOBs in WITHOUT ROWID tables; StudioId wraps Uuid | id, uuid, uuidv7, blob, primary key, without rowid, StudioId, sync, merge | ADR 0003, data-storage, sync-readiness |
| [0012 Studio colours](adr/0012-studio-colours.md) | Eight named colours stored by key with a CHECK; RGB in studio_colors.rs; new colour = deferred-FK table rebuild | colour, color, palette, studio, swatch, key, check, migration, rebuild, defer_foreign_keys, rgb, dot | ADR 0003, ADR 0011, data-storage, studios, ADR 0021 |
| [0013 Calendar time and bookings](adr/0013-calendar-time-and-bookings.md) | UTC instants stored as seconds, Berlin wall clock via jiff's tzdb, quarter grid, DST rules, seed type ids | calendar, booking, time zone, berlin, dst, jiff, tzdb, quarter, timestamp, unix seconds, seed types, week | ADR 0011, calendar, data-storage |
| [0014 Customers, bookings, archiving](adr/0014-customers-bookings-archiving.md) | Entry link, booking day as text, archive instead of delete, a deleted customer gets nothing upcoming, unique e-mail | customer, booking, kalendereintrag, kunde, buchung, entry link, archive, archived_at, status, email, cancelled, migration 4 | ADR 0012, ADR 0013, data-storage, safety |
| [0015 Entry type patterns](adr/0015-entry-type-patterns.md) | Five patterns per entry type stored by key; migration 5: striped becomes stripes; drawn by type_patterns.rs | pattern, muster, entry type, terminart, eintragsart, striped, stripes, dots, key, migration 5, rebuild | ADR 0012, ADR 0013, data-storage, entry-types |
| [0016 Payment flag, status Editing](adr/0016-payment-flag-and-editing-status.md) | Paid is a flag of every booking, status Editing replaces Paid; migration 6: paid becomes confirmed + flag | paid, bezahlt, payment, zahlung, editing, nachbearbeitung, status, migration 6, rebuild, flag | ADR 0012, ADR 0014, data-storage, bookings |
| [0017 Unpaid list and way back](adr/0017-unpaid-list-and-way-back.md) | Unpaid panel on the Overview; a booking's way back: the Overview, a customer's page or the table | unpaid, offen, offene zahlungen, overview, panel, card, overdue, überfällig, way back, back, origin, badge | ADR 0016, ADR 0009, ADR 0025, todo-panel, navigation, bookings, customers |
| [0018 Staffing conflicts](adr/0018-staffing-conflicts.md) | Flagged types keep a person busy plus a break (5–60 min); people working, break in the DB; overlap, back-to-back marks | staffing, personal, team, people working, back-to-back, break length, overlap, conflict, bindet eine person, booking, planning role, marker | ADR 0013, ADR 0015, ADR 0023, entry-types, calendar |
| [0019 Schema baseline, diagram](adr/0019-schema-baseline-and-diagram.md) | Pre-1.0 migrations folded into one baseline (version 1, start fresh); generated Mermaid ER diagram (.mmd) + golden test | migration, baseline, schema, user_version, append-only, diagram, mermaid, mmd, erd, golden test, OH3_UPDATE_DIAGRAMS | ADR 0003, data-storage, database-schema |
| [0020 App icon](adr/0020-app-icon.md) | OH3 icon traced from the website logo; SVG master, generated icns (own writer) and runtime PNG, `with_icon` | icon, icns, app icon, dock, logo, svg, rsvg-convert, potrace, with_icon, make-icons | ADR 0007, releasing |
| [0021 APCA marks](adr/0021-apca-marks.md) | Block text, swatch check, tape stripes: black or white by APCA Lc, not WCAG 2; white on blue, red, purple, pink | apca, lc, contrast, mark, contrast_mark, wcag, text colour, readability, stripes | ADR 0012, ADR 0015, ADR 0018, calendar, studios, staffing-conflicts |
| [0022 Crate split](adr/0022-crate-split.md) | oh3-ui → oh3-calendar → oh3-sheets → oh3-app; pub only across crates; test-support feature; i18n! + build.rs per crate | crate split, oh3-ui, oh3-calendar, oh3-sheets, layering, test-support, feature, pub, visibility, i18n, workspace, test inventory | ADR 0002, ADR 0005, architecture |
| [0023 Planning role, nobody free](adr/0023-planning-role-and-nobody-free.md) | Entry type role Binds/NeedsFree/Marker (migration 3); a watched entry is warned where everybody working is bound | planning role, staffing role, marker, blockiert, needs free, niemand frei, nobody free, watched, migration 3, needs person | ADR 0018, ADR 0019, entry-types, staffing-conflicts, data-storage |
| [0024 Backups](adr/0024-backups.md) | VACUUM INTO on an own thread, staged copy + rename to new names only, retention per kind, timer, restore in place | backup, datensicherung, vacuum into, retention, icloud, cloud, restore, wiederherstellen, rfd, interval, exit, pre-update | ADR 0003, ADR 0008, ADR 0010, safety, data-storage |
| [0025 To-do panel](adr/0025-todo-panel.md) | Overview panel "Zu erledigen": unpaid and editing lists in fixed halves, strip total + turned title, no pill | todo, zu erledigen, editing, nachbearbeitung, unpaid, offene zahlungen, panel, halves, strip, pill, overview | ADR 0017, ADR 0016, todo-panel, navigation |
| [0026 Website availability](adr/0026-website-availability.md) | Anonymised busy times per studio with break and nobody-free rules; static HTML+JSON in data/website; oh3-website thread | website, availability, public calendar, iframe, json, html, javascript, anonymised, oh3-website, upload, belegt | ADR 0018, ADR 0023, ADR 0024, ADR 0008, ADR 0022, safety |

## Features

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Main window](features/main-window.md) | Window title/size, theme, language, sidebar + page content, startup database error display | window, theme, language, startup, error, title | ADR 0004, ADR 0005, navigation |
| [Navigation](features/navigation.md) | Sidebar accordion, chevrons, selection, headers, a booking's page and its way back, rule for deleted records | way back, back button, ‹ Übersicht, sidebar, navigation, accordion, chevron, pages, header, selection, studios, overview | ADR 0009, main-window |
| [Configuration](features/configuration.md) | Configuration page, four tabs: Display (language, theme), Entry types, Planning (people, break), Backup; settings file | configuration, settings, display, language, theme, planning, people working, break, tabs, persistence, settings.ron, window size | ADR 0010, ADR 0005, navigation |
| [Backup](features/backup.md) | When backups run, where, status, banner rule, exit order; Backup tab; restore: button, dialog, outcomes | backup, datensicherung, interval, exit, pre-update, banner, BackupStatus, Drop, folder, backup tab, restore, wiederherstellen | ADR 0024, ADR 0008, ADR 0010, data-storage |
| [Data storage](features/data-storage.md) | Database location per OS, start, refusing foreign/newer files, all tables with their rules, rebuild rule | database, sqlite, migration, data folder, startup, OH3_DATA_DIR, customer, booking, entry type, rebuild, planning, foreign key | ADR 0003, ADR 0012, ADR 0013, ADR 0014, ADR 0015, ADR 0016, ADR 0018, ADR 0019, ADR 0023, database-schema, database-schema.mmd |
| [Database schema](diagrams/database-schema.md) | Generated: links the ER diagram, lists table rules and indexes; a golden test keeps it current | schema, generated, table rules, check, index, golden test, OH3_UPDATE_DIAGRAMS | data-storage, ADR 0019, database-schema.mmd |
| [Database schema diagram](diagrams/database-schema.mmd) | Generated Mermaid ER diagram (own file, opens in Mermaid editors): every table, column, check and reference | schema, er diagram, erd, mermaid, mmd, generated, tables, columns, foreign key, golden test, OH3_UPDATE_DIAGRAMS | database-schema, ADR 0019 |
| [Entry types](features/entry-types.md) | Entry types tab: pattern swatches and picker, sheet, name rules, delete dialog with entry count, reorder | entry type, terminart, eintragsart, pattern, radio, staffing, muster, sheet, delete, reorder, planning role, marker | studios, configuration, ADR 0008, ADR 0015, ADR 0018, ADR 0023, safety |
| [Calendar](features/calendar.md) | Calendar views, toolbar, zoom, shortcuts, filter, watch, a booking's day, entry sheet, status icons, month picker, drag | calendar, eintrag, week, month, filter, entry sheet, booking status, go to date, overlap, drag, note, notiz | ADR 0013, ADR 0008, navigation, configuration |
| [Staffing conflicts](features/staffing-conflicts.md) | Marks where entries need more people than work: bars, hover text, live drag, month stripes, entry sheet box | staffing, team, people working, conflict, overlap, back-to-back, break, bars, hover, drag, nobody free, niemand frei | ADR 0018, ADR 0023, ADR 0012, calendar, configuration, entry-types |
| [Bookings](features/bookings.md) | Bookings table, status and payment filters, Paid column, a booking's page (status, paid, entries), sheet, archive | booking, buchung, eintrag, kalendereintrag, status filter, paid, period, cancelled, link entry, show in calendar, customer, archive | ADR 0014, ADR 0016, customers, navigation, ui-conventions, calendar |
| [To-do panel](features/todo-panel.md) | Overview panel "Zu erledigen": unpaid and editing cards in two halves, overdue, opening one, collapsed strip | todo, zu erledigen, unpaid, editing, nachbearbeitung, überfällig, offene zahlungen, overview, panel, card, overdue, strip | ADR 0025, ADR 0017, ADR 0016, navigation, bookings, calendar |
| [Customers](features/customers.md) | Customers page, sheet, picker, a customer's own page, delete = archive after a check, what a deleted customer keeps | customer, kunde, picker, search, table, customer's page, email, phone, icon, bookings count, archive, cmd+n | ADR 0014, navigation, ui-conventions, calendar |
| [Studios](features/studios.md) | Studios page (list, rows, drag reorder); add, edit, delete: name rule, colour picker, dots, sheet, dialog, banner | studio, row, scroll, reorder, drag, add, edit, rename, delete, sheet, colour, swatch | ADR 0008, ADR 0009, ADR 0012, navigation, safety |

## Ideas

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Backup extras](ideas/backup-extras.md) | List of backups, settings backup, compression, encryption, no-replace rename, dialog leftovers (not decided) | backup, list, settings, compression, encryption, rename, restore, dialog, zenity, journal | ADR 0024, backup |
| [Calendar extras](ideas/calendar-extras.md) | Recurring entries, drag between studios, all-day, search, export, undo, type filter, pattern legend (not decided) | calendar, entry, recurring, drag, all-day, search, export, ical, undo, type filter, legend, pattern | calendar, ADR 0015 |
| [Customer and booking extras](ideas/customer-and-booking-extras.md) | Merge customers; photographers, services, prices, paid in the calendar, unpaid and to-do panel extras (not decided) | customer, booking, merge, duplicate, photographer, service, price, invoice, editing, paid, todo, unpaid | ADR 0014, customers, bookings |
| [Customer erasure](ideas/customer-erasure.md) | Erase a customer's personal data for good (GDPR), restore archived customers and bookings (not decided) | customer, booking, erase, delete, gdpr, dsgvo, privacy, archive, restore, retention | ADR 0014, safety |
| [Dialog accessibility](ideas/dialog-accessibility.md) | Dialog or AlertDialog role named by the title for all sheets and the delete dialogs; egui Modal has none (not decided) | dialog, modal, sheet, accessibility, accesskit, screen reader, role | ADR 0009, studios |
| [Sheets wait for the save](ideas/sheet-waits-for-save.md) | The studio and entry type sheets stay open until the worker confirms, as the entry sheet does (not decided) | sheet, save, failure, locked, saving, answer, studio, entry type, booking type | ADR 0008, calendar |
| [Staffing extras](ideas/staffing-extras.md) | People per weekday or date, a daily conflict count, naming and assigning people, a type needing several (not decided) | staffing, people working, weekday, conflict count, photographer, assign, team, planning | ADR 0018, entry-types, configuration |
| [Studio details](ideas/studio-details.md) | More fields per studio: size in m², hourly price, description, photo (not decided) | studio, fields, size, price, description, photo | studios |
| [Studio list extras](ideas/studio-list-extras.md) | Reorder studios by keyboard, autoscroll while dragging, reorder in the sidebar (not decided) | studio, reorder, drag, keyboard, autoscroll, sidebar, grip | studios |
| [Sync readiness](ideas/sync-readiness.md) | What UUIDs leave open for syncing/merging: deletes, shared order, change tracking, conflict rules (not decided) | sync, merge, multi-client, tombstone, delete, order, position, conflict, timestamps, change log | ADR 0011 |
| [Website calendar extras](ideas/website-calendar-extras.md) | Upload, per-studio opt-in, studio name, dark mode, hours setting, refetch, rounding, now line (not decided) | website, availability, upload, sftp, opt-in, dark mode, hours, refetch, iframe, public calendar | ADR 0026 |

## Todos

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Human todos](todos/human-todos.md) | Checks and decisions only the user can do: macOS, packaging, signing, look | macos, manual, checks, decide, release | |
