# Human todos

Checks and decisions only the user can do (macOS, packaging, signing, real hardware). Newest section first.
Tick a box when done, or write a note under the item; notes become bug reports for the next round.

## 2026-12-17 — Changes after the first test (icons, contact data, entries, status filter)

- [ ] Status icons at Retina size, both themes: Bestätigt is a calendar with a check, Abgeschlossen the plain check; both
      told apart at a glance in the bookings table, on calendar blocks (also 30-minute ones) and on month chips.
- [ ] A booking's page: the other entries at 25 % behind the booking's own, both themes. Still enough to see that the
      studio is taken, yet clearly behind? Their text stays black or white for contrast: does it stand out too much?
- [ ] Email and phone icons: size and baseline beside the text on the customer's page (body text), in the picker's
      small second line and in the similar-customers warning; the picker's highlighted row. A long email in the picker
      cuts the phone to "…": acceptable?
- [ ] The similar-customers warning lists the phone before the email (the phone is what may have made them similar),
      while the picker shows the email first: fine, or should both follow one order?
- [ ] A customer's page, Termine: their own entries and those of their bookings, with the status icon; cancel one of
      the bookings while the page is open: its entries go at once. "Buchungen (n)" counts all their bookings, the
      customers table's "Buchungen" column only those not cancelled: confusing?
- [ ] Customers table: the Buchungen column, sorted both ways; at 800 × 500 it goes first.
- [ ] Bookings page: the filter starts without Storniert (four icons on the button); tick and untick with the mouse and
      with Space, the list stays open; Escape closes it and the focus is back on the button; none ticked reads "Kein
      Status" and the table "Kein Status gewählt". At 800 × 500 the filter wraps under the period control: does the list
      fit? With the list open, a click on "Neue Buchung" closes it and also opens the sheet (as before this round):
      should the click only close the list?
- [ ] VoiceOver: the status filter's button and checkboxes, the facts' values ("E-Mail anna@…").

## 2026-12-17 — Fixes from the cross-package review (customers and bookings round, P11)

- [ ] Delete a customer whose only entry was earlier this week, then drag that entry to a later day: it stays in its
      place, and the banner names the customer ("… ist gelöscht. Neue oder künftige Termine sind für diesen Kunden nicht
      möglich."). In the entry's sheet, pick a later day: the red
      line under the customer, Save greyed; another customer or "Kein Kunde" clears it. Both themes.
- [ ] A deleted customer's entry without a title reads "Anna Weber (gelöscht)" on blocks and chips; in a narrow block the
      mark is cut first.
- [ ] Hide a studio with the Overview's chips, then "Im Kalender zeigen" on a booking in it: its chip is on again, the others
      are as they were.
- [ ] On the Bookings page and on a booking's page open the status list and click beside it: only the list closes.

## 2026-12-17 — The customer's page (customers and bookings round, P10)

- [ ] A customer's page at 1200 × 800 and at 800 × 500, German and English, both themes: the way back, the name, New booking,
      Edit and Delete (at 800 × 500 the buttons are in a row under the name), email and phone with their copy buttons, the
      notes (five lines), the two segments and the table. Nothing overlaps; the table fills the rest of the window and at
      800 × 500 the whole page scrolls to a table of three rows.
- [ ] The copy buttons: on the Mac the email and the phone are on the clipboard after a click (paste somewhere). The icon reads as
      "copy".
- [ ] The segmented control "Buchungen (3) | Termine (2)": selected segment clearly filled in both themes, the number right.
- [ ] Tab through the page at 800 × 500 with the keyboard: the focus ring is always in view, also on the last row of the
      table (the page scrolls to the table, the table to the row).
- [ ] At 800 × 500 scroll a customer's page and their long notes to the end, go to the table and open the same customer, then
      another one: page and notes start at the top each time. Enlarge the window while the page is scrolled to its end: the name
      is in view again and the page no longer scrolls.
- [ ] At 800 × 500 open a customer's page several times: the page's scroll bar may slide in at each visit and make the page
      narrower over the first frames. Not disturbing?
- [ ] A customer with hundreds of bookings: the wheel and the trackpad scroll the table, at its end the page; no stutter.
- [ ] A click on an entry opens the Overview on that day with the entry's sheet; Cancel leaves the Overview on that day.
- [ ] VoiceOver: the way back says "Zurück zu Kunden"; the copy buttons say "E-Mail kopieren"/"Telefon kopieren"; the segments
      say selected or not.

## 2026-12-16 — The booking's page (customers and bookings round, P9)

- [ ] A booking's page at 1200 × 800 and at 800 × 500, German and English, both themes: the way back, the title with the status
      beside it, Edit and Delete at the right (at 800 × 500 in the row of the way back), the facts, the note, the chips and
      the buttons after them. Nothing overlaps; at 1200 × 800 only the day scrolls, at 800 × 500 the whole page does.
- [ ] The day view: the booking's entries in full colour, the others paler behind them (25 %, opaque): told apart at a glance, the
      others easy to read, also striped ones and those of requested bookings, in both themes?
- [ ] A cancelled booking: its entries at 60 % with a dashed outline, in all eight studio colours and both themes: clearly
      another look than requested (45 %, whole outline); the dashes sharp on Retina; the line left of the zoom.
- [ ] Scrolling with the trackpad over the day view at 800 × 500: the day scrolls first, at its end the page goes on. Pleasant, or
      does the page move when the day was meant?
- [ ] Touch: a swipe on the day view scrolls the day, one above it the page; a finger resting on one of the paler
      entries behind the booking's own does not move it.
- [ ] "Termin zuordnen" on a busy day: the list is below the button, inside the window, six rows high; "bisher Meier" is readable.
- [ ] Another status: the icon and the name change at once; Storniert: the entries get their dashes, and the Overview does not
      have them any more.
- [ ] VoiceOver: the way back says "Zurück zu Buchungen", the customer is a link, a chip says time, studio and type.
- [ ] Four entries of one time in the week view at 1200 wide (type Fotoshooting): every block shows the status icon, none "…".

## 2026-12-16 — Entries and bookings linked in the calendar (customers and bookings round, P8)

- [ ] Blocks and chips on Retina in both themes, with a booking in each status (Angefragt, Bestätigt, Bezahlt, Abgeschlossen): the
      icon at the block's top right and before the chip's time is sharp, small enough and tells the statuses apart; in a
      low block (half an hour at the default zoom) it is left out. With four entries side by side in the week view the icon
      stands alone in the middle of the block's top instead of "…".
- [ ] Entries of a requested booking, in all eight studio colours, both themes: clearly paler than the others, the outline
      visible also between 22:00 and 10:00, the white or black text easy to read, a striped type (Blockiert) still
      recognisable as striped, most of all yellow in the light theme.
- [ ] The entry sheet at 1200 × 800, German and English, both themes: Studio and Terminart side by side, the fields a little
      closer than in the other sheets, nothing scrolls; "Buchung" above "Kunde" with the status icon in the dropdown; at
      800 × 500 the open list is whole inside the window. On a day with many bookings "Neue Buchung …" is second in the
      list; a booking reads "Familienshooting, Änne Özdemir, 4 Personen", cut at the end where it is too long.
- [ ] Pick a booking: the date is greyed with the small hint under it, the customer is plain text with the people. Pick "Ohne
      Buchung": the date is free, the booking's customer is in the picker.
- [ ] "Neue Buchung …", in it "Neuer Kunde …": three sheets above each other (backdrops: dark enough, not too dark?). Save from the
      top down; Escape closes one at a time.
- [ ] "Zur Buchung" opens the booking's page. Type in the title first: the button is grey and "Erst
      speichern oder abbrechen" stands over it without anything moving.
- [ ] Drag a booking's entry sideways in the week view with mouse, trackpad and finger: it stays in its column, up and down
      work. Is it clear enough why it does not go to another day?
- [ ] VoiceOver: a block ("…, Buchung bestätigt"), the booking dropdown and its list ("Bestätigt, Meier, 4 Personen").

## 2026-12-16 — Bookings page, booking sheet, delete (customers and bookings round, P7)

- [ ] The Bookings page on the Mac at 1200 × 800 and at 800 × 500, German and English, both themes: the sidebar row between
      Overview and Customers; the controls row (period control, status filter; in a narrow window the filter wraps
      below the control); the table's six columns (status as an icon alone under its centred title, its name as hover
      text; date never cut; "Änne Özdemir" and long studio names at 1200 × 800), which drop first (People, Title,
      Entries) at a narrow width; cancelled rows weak.
- [ ] The status lists: the page's filter (checkboxes) and the sheet's dropdown, all five statuses with icons, whole inside
      the window.
- [ ] The booking sheet: field order, the hint under the date while a booking with entries changes its day, the error
      under the customer for a deleted one, Delete left of Cancel, the stacked customer sheet and delete dialog.
- [ ] Keys: Cmd+N on the page, Cmd+F; Enter in People and Title saves, in the Note it adds a line; Escape per layer.
- [ ] VoiceOver: the rows ("Bestätigt, Mi., 16.12.2026, Anna Weber, …"), the status filter ("Status: Angefragt, Bestätigt, …", a list
      of checkboxes), the pencil and bin names.
- [ ] Leave the page open past midnight: the Upcoming list moves on by itself.

## 2026-12-16 — Customer picker, customer names in the calendar (customers and bookings round, P6)

- [ ] The entry sheet on the Mac at 1200 × 800, German and English, both themes: the field "Kunde" between the times and the
      title looks like the dropdowns around it (text left, the same arrow right).
- [ ] The open list in both themes on Retina: its width, the two-line rows (name, below it phone or email small and weak), the
      highlighted row in the accent colour, the frame around the list after Tab, the scroll bar, the last row with the plus, a
      long name and a long search text; at 800 × 500 the list is whole inside the window.
- [ ] Keys: open with Space, type, ↓ ↑ (down to the last row with the plus), Enter, Escape, Tab through and out; a name nobody has
      and Enter opens the customer sheet; after picking, Enter opens the list again and does not
      save the sheet. With some hundred customers the list follows the typing without lag.
- [ ] "Neuer Kunde …" with and without a search text: the customer sheet above the entry sheet (two backdrops: dark enough, not
      too dark?), save and cancel; the new customer is selected, the typed title and note are still there.
- [ ] Decide: Enter twice on a name nobody has saves the customer at once, with nothing but the name (the first Enter opens the sheet
      with the name, the second saves). Welcome as the fast way, or should the second Enter not count?
- [ ] VoiceOver: the picker's button ("Kunde, …"), the rows ("Anna Weber, E-Mail …, Telefon …"), the last row. Moving the highlight with the
      arrows is not announced while the search field has the focus: is that a problem?
- [ ] In the delete dialog of an entry or a customer press Escape, then, after a moment, Enter: the dialog opens again and nothing
      is saved. Hold Escape there: only the dialog closes. Hold Enter on "Neuer Kunde …": the cursor stays in the name.
- [ ] Entries without a title show the customer's name in the day, week and month views and in the overlap warning.

## 2026-12-16 — Customers page, customer sheet, delete (customers and bookings round, P5)

- [ ] The Customers page on the Mac at 1200 × 800 and at about 800 pt wide, German and English, both themes: the sidebar row
      "Kunden" between Overview and Studios (highlight, hover, no chevron); the header with "+ Neuer Kunde"; the search
      field (magnifier left, hint, ✕ right, full width); the table card (Name, E-Mail, Telefon; at 800 pt the phone column
      is dropped), the sorted title's caret, the pencil and the trash in red; "Noch keine Kunden" and "Keine Treffer".
- [ ] With some hundred customers (add them by hand or from a copy of real data): typing in the search filters at once
      without lag; sorting by each column (empty emails and phones come last either way); scrolling, switching to
      Studios and back keeps the position, search text and sort; a new search starts at the top.
- [ ] Keys: Cmd+N opens the new customer sheet, Cmd+F focuses the search, Escape clears it and then leaves it; none of
      them works while a sheet or dialog is open.
- [ ] The customer sheet in both themes on Retina: the fields, the error under a field, the red "already has this email"
      line, the warning box "Ähnliche Kunden:" (with three and with more than three lines), the failure text after a
      locked database (see the entry sheet item above), the sheet in a window about 400 pt tall (fields scroll, buttons stay),
      Tab through the fields and buttons, a long name (100 characters).
- [ ] Deleting: a customer without bookings or entries from today on can be deleted (the row disappears; past
      bookings and entries show the name with "(gelöscht)" afterwards); one with a booking or an entry today or later shows "Kunde kann
      nicht gelöscht werden" with the counts and only "Schließen"; the dialog looks the same in both themes and its
      buttons do not jump when the answer arrives. Also from the sheet, with the keyboard (Tab to "Löschen", Enter): the dialog
      stays open.
- [ ] The text in the search field and in the one-line fields of all sheets (customer, entry, studio, entry type) is in
      the middle of the field's height; the table's column titles read well in both themes.

## 2026-12-16 — Calendar split: own mode and zoom per page, a toolbar that stays put

- [ ] On the Mac at the default window size (1200 × 800), German and English, both themes: the calendar toolbar is one
      row (Today ‹ › Day|Week|Month at the left, zoom − +, New entry at the right) and the label sits in the free
      space between; switch Day, Week and Month and walk the date across a long label ("Donnerstag, 30. September
      2027", the week over the year end): no button moves, the label stays centred. In a narrow window (about 800 pt)
      the label gets its own centred row below the buttons.
- [ ] Set the Overview to Day and a studio page to Week (and another zoom on each), switch pages, quit and start
      again: each page comes back in its own mode and zoom, the date shows today; a day reached on one page is the day
      on the other.

## 2026-12-16 — Calendar round: the entry sheet waits for the save (P9)

- [ ] The failure message of the entry sheet in both themes on Retina (German and English): the warning icon and the
      text in the destructive red above the buttons, the technical text below it small and cut with "…", with and
      without the overlap warning in a short window; and the greyed look of the locked sheet while it saves (a fast
      save must not flash). To see a failure: lock the database with `BEGIN IMMEDIATE` from a second
      connection (`sqlite3`) on a copy of the data folder, and start the app on that same copy with `OH3_DATA_DIR`
      pointing to it; then press Save. The failure comes after the 5 s busy timeout.

## 2026-12-16 — Calendar round: clean-up (P10)

- [ ] An existing database on the Mac (copy the data folder first) opens after migration 3 with its studios kept and the
      five entry types (Fotoshooting, Mietstudio, All-You-Can-Shoot, Blockiert, Event); no studio is lost.
- [ ] The entry types tab: the list, the striped label, the sheet, reordering, and the entry count in the delete
      dialogs of a type and of a studio.
- [ ] The now line and the grid lines on Retina, both themes: the line's weight and the dot, the hour and half-hour lines.
- [ ] VoiceOver: a block (text, time, studio, type), a month cell, a month chip (named like a block), the filter chips
      and the entry sheet (the date button reads "Datum, ..." and the weekday).

## 2026-12-16 — Calendar round: dragging (P8)

- [ ] Trackpad, day and week: drag over empty space (the sheet opens with the range), drag an entry to another time and
      day, drag its top and bottom edge; a plain click still opens the sheet; two-finger scroll during a drag scrolls
      and the preview stays under the pointer; Escape and switching to another app end the drag without a change.
- [ ] Drag past the window's edge and back with the button held: the preview follows again, or the drag has ended without a
      change; it must never drop by itself.
- [ ] The cursor: vertical resize over a block's top and bottom edge, the closed hand while moving; the edges are easy to
      hit on a short (15 or 30 min) block at the default zoom.
- [ ] Look on Retina in both themes: the selected range's accent tint, the faded original, the preview over other blocks
      and the time tag on all eight studio colours.
- [ ] If a touch device is at hand: a swipe scrolls (also from a block), a finger resting about half a second and then
      moving drags, a tap opens the sheet. Is 0.4 s right?

## 2026-12-16 — Calendar: entry sheet and month picker (P7)

- [ ] The entry sheet in both themes on Retina, German and English: layout at 1200 × 800 and in a short window (the
      fields scroll, the warning and the buttons stay in view), the studio dots in the Studio dropdown, the fields'
      error lines, the overlap warning box (accent tint, icon, three lines and "+N weitere"), Delete on the left and
      the delete confirm.
- [ ] The month picker (the sheet's date and the toolbar's range label) in both themes: today's ring, the selected
      day's fill and its text colour, weak days of other months, 44 pt touch targets; a click outside closes it and
      clicks nothing in the calendar grid (the toolbar, the chips and the sidebar still react).
- [ ] Keys in the sheet on a real keyboard: Tab through every field (a field scrolled out of view scrolls in), Enter
      saves from a text field but not from a dropdown, the date button or the note, holding Enter on "New entry"
      does not save, Escape closes a dropdown or the picker before the sheet.

## 2026-12-14 — Calendar round (look)

- [ ] Drag the window's edge to make it lower and taller, day and week: the hour at the top stays there without flicker,
      and in a very low window the hours stay readable and scroll.
- [ ] On Retina, both themes: black block text and the black swatch check on all eight studio colours (5.1:1 at the
      lowest, light purple), and the striped type's light stripes, which are faint on yellow (1.2:1 against the fill
      in light, 1.1:1 in dark). If too faint: stripes may move toward the text where the text keeps 4.5:1 on them.

## 2026-12-14 — Calendar: month view, zoom, shortcuts, filter (P6)

- [ ] Trackpad pinch over the calendar zooms the hours (day and week) around the pointer, and steps the month view's
      weeks; Cmd + two-finger scroll zooms and does not scroll the grid. Over the toolbar nothing happens.
- [ ] Cmd + `+`, Cmd + `=`, Cmd + `-` zoom the calendar; Cmd + N opens the entry sheet; Cmd + 0
      no longer scales the whole UI. ←/→, T, D, W, M work and are silent while a sheet or a text field has the focus.
- [ ] Look of the month view in both themes on Retina: the day numbers (today on the accent circle, other months
      weak), the chips and their stripes, "+N weitere" in the accent colour, six rows filling the window, zoomed in
      to two weeks.
- [ ] On Retina in both themes: the mode control, sized from its labels, shows "Tag/Woche/Monat" and "Day/Week/Month"
      whole and the toolbar still fits one row at 1200 × 800 (also in Week and Month, German and English); the dark
      off-hours shade (18 grey) reads as night next to the lighter sidebar; the "09:00" and "23:00" axis labels show
      whole at the default zoom, and "00:00" scrolled to the top.
- [ ] The filter chips on the Overview: filled vs outline reads clearly in both themes, 44 pt tall, wraps with many
      studios; hiding every studio shows the hint.

## 2026-12-13 — Studio colours round

- [ ] An existing database from the studios round opens and every studio shows a blue dot (migration 2).
- [ ] Colours on Retina in both themes: the eight swatches in the sheet, the dots in the sidebar, the Studios list
      and the detail title. Red vs pink and teal vs blue told apart at a glance. The yellow dot is faint on the light
      background (seen in the sandbox): acceptable, or should yellow be darker in the light theme?
- [ ] Superseded 2026-12-14: marks on studio colours are now black (see the calendar round's section).
- [ ] A blue dot on the blue sidebar selection is still visible.
- [ ] Tab through the sheet: the focused swatch's highlight is faint in the dark theme (seen in the sandbox): visible
      enough?
- [ ] The dot and the plus of "Studio hinzufügen" line up, and the texts after them start on one line, in the
      sidebar and the list.
- [ ] VoiceOver reads the swatches as radio buttons with the colour name ("Blau") and their selected state.

## 2026-12-13 — Studios round (app shell, Configuration, studios)

### First: remove studio data from before the UUID change
- [ ] Quit the app and delete `oh3-studio-manager.sqlite3*` in `tmp/dev-data` and in
      `~/Library/Application Support/de.oh3-studios.manager/` if present. Files made before ADR 0011 hold integer
      studio ids and are not migrated (the list would fail to load and adding would fail).

### Look and feel on the Mac (both themes: switch in Einstellungen › Darstellung)
- [ ] Sharp text and icons on Retina; sidebar, cards and rows read as iPad-like; chevrons, plus, pencil, trash and
      grip icons render (Phosphor font), none shows as a box.
- [ ] Colours in light and dark: sidebar fill against the content, the Studios card, the selection in the sidebar,
      the red of Löschen/trash (iOS system red), the error banner, bold Abbrechen/Speichern on their fill.
- [ ] Touch feel with trackpad (and a touchscreen if at hand): rows and buttons easy to hit; a tap on a studio name
      opens it, a slightly moving tap still counts; dragging on the list (not the grip) scrolls only on touch.
- [ ] The window title bar follows the chosen theme.
- [ ] With Theme = System, switching the macOS appearance while the app runs switches the app and its title bar.
- [ ] Scroll bars in the sidebar and on the Studios page with macOS "Show scroll bars: Always" and "When scrolling";
      trackpad momentum scrolling feels right.
- [ ] VoiceOver reads the studio rows, "Studios aufklappen/zuklappen", "A bearbeiten/löschen/verschieben", the
      banner's close button and the page headings.
- [ ] At the smallest window size (800 × 500): sidebar, a long studio name on the detail page (wraps) and the sheet
      fit.

### Studios
- [ ] Add, rename (and recolour) and delete a studio; the sidebar follows; deleting the open studio returns to the
      Studios page.
- [ ] Drag a studio by its grip with the trackpad: the open/closed hand cursor, the blue line, the dimmed row; the
      order stays after a restart. Cmd-Tab away mid-drag, come back, click elsewhere: nothing moves.
- [ ] In the sheet: Enter saves and Escape cancels, also with a dead key pending (e.g. `´` then Enter) and with an
      input method (e.g. Japanese) composing; note anything odd.
- [ ] Pasting a name longer than 100 characters into the sheet: note what the field keeps.
- [ ] Cmd-Q with the sheet open and text typed quits without asking: acceptable, or note it.
- [ ] Optional, to see the error banner: quit, `chmod 444` the database file, start, add a studio → banner; then
      `chmod 644`.
- [ ] Tab moves through sidebar and list and the page scrolls to follow; in the delete dialog Tab reaches Abbrechen
      first; in the studio sheet the order is field, the eight colour swatches, Abbrechen, Speichern (changed by
      the colour round).
- [ ] In German at the smallest window size (800 × 500), "Studio bearbeiten": title at the top, the name field,
      the "Farbe" swatch row (it may wrap), Abbrechen and Speichern at the bottom right, nothing overlapping;
      clearing the name shows the hint without the buttons jumping.

### Settings and window
- [ ] After choosing a language and theme and quitting, `~/Library/Application Support/de.oh3-studios.manager/`
      holds `settings.ron`; the next start uses the choices and the last window size and position (also with two
      displays, and after unplugging one).
- [ ] Moving the window between a Retina and a non-Retina display and restarting: it comes back at the same visual
      size.
- [ ] Language "System" follows the macOS language (English → English, otherwise German).
- [ ] `./local-dev.sh` keeps its settings in `tmp/dev-data`, not in Application Support.
- [ ] The close button and Cmd-Q quit at once; Console.app shows no "storage worker panicked".

## 2026-12-13 — local-dev.sh

- [ ] On the Mac: `./local-dev.sh` opens the window; the data lands in `tmp/dev-data`, not in Application Support.
- [ ] `brew install watchexec`, then `./local-dev.sh --watch`: saving a `.rs` file closes and reopens the window;
      Ctrl-C stops everything. Note whether the restart time is acceptable.

## 2026-12-12 — Bootstrap round

### CI and release (never ran: the sandbox cannot run GitHub Actions)
- [ ] Push `master`. Check the `ci` run is green on Linux and macOS, and that it lists three package artifacts
      (`…-linux-x86_64.tar.gz`, `…-macos-arm64.tar.gz`, `…-macos-arm64.dmg`) kept for 7 days, plus `test-reports-*`.
- [ ] If anything is red: download the `test-reports-*` artifact into `tmp/` and say "CI failed" (skill `ci-failure`).
- [ ] Push a tag `v0.1.0` (`git tag v0.1.0 && git push origin v0.1.0`). Check the `release` run and that the GitHub
      Release "OH3 Studio Manager 0.1.0" has the three files attached.
- [ ] Optional: push a wrong tag (e.g. `v9.9.9`) to a throwaway branch commit and check the release run stops at
      "Validate tag". Delete the tag afterwards.

### On the Mac
- [ ] Open the dmg, drag "OH3 Studio Manager" to Applications, start it. Expect a Gatekeeper warning (unsigned);
      open it via System Settings › Privacy & Security › "Open Anyway". Note what macOS shows (steps in
      `docs/releasing.md`).
- [ ] The window opens with title "OH3 Studio Manager" (since the studios round: sidebar and Overview, no longer
      empty), about 1200×800, in dark theme when macOS is dark and light when it is light. Sharp text on Retina.
- [ ] The database exists: `ls ~/Library/Application\ Support/de.oh3-studios.manager/` shows
      `oh3-studio-manager.sqlite3`.
- [ ] Language: with macOS set to English the app's texts are English, with German they are German (only visible in
      the error screen so far; see next item).
- [ ] Optional error screen: quit the app, run
      `sqlite3 ~/Library/Application\ Support/de.oh3-studios.manager/oh3-studio-manager.sqlite3 'PRAGMA user_version=99'`,
      start the app: it must show "Die Datenbank kann nicht geöffnet werden" with an update hint. Then reset with
      `… 'PRAGMA user_version=0'`.
- [ ] `cargo run` works natively on the Mac (rustup installs the pinned toolchain 1.100.1 on first use).

### Decide
- [ ] Decide: an app icon (the .app has none yet; macOS shows a generic icon).
- [ ] Decide: when to set up signing and notarization (Apple Developer account), before the first productive use.
