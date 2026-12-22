# Human todos

What only the user can check, because it needs the Mac (Retina, VoiceOver, trackpad, macOS itself, packaging, signing),
and decisions only the user can make. Behaviour that is the same on Linux is covered by the automated tests and the
agent's real-app checks in the sandbox (both themes, German and English, 1200 × 800 and 800 × 500) and is not listed.
Tick a box when done, or write a note under the item; notes become bug reports for the next round. Grouped by topic;
a round adds its items to the topics they belong to.

## Before the first start of a new build
- [ ] Updating the studio from 1.0.0 to 1.1.0 (migrations 2 and 3; `docs/releasing.md`): with 1.0.0 closed, copy
      `~/Library/Application Support/de.oh3-studios.manager/` somewhere safe, and install 1.1.0 on every Mac that
      opens the same data before any of them starts it (1.0.0 refuses the file once 1.1.0 has opened it). At the
      first start, `backups/` in that folder holds one `oh3-backup_…_pre-update.sqlite3`; every studio, booking and
      entry is still there, the Planning tab shows a break of 30 minutes and Einstellungen › Eintragsarten the roles
      named under "Decide". Never delete the database to get past an error: send the startup error text instead.
- [ ] Updating the studio from 1.1.0 to 1.2.0 (migration 4, the rest days): the same steps, copy first, the new
      build on every Mac before any of them starts it (1.1.0 refuses the file once 1.2.0 has opened it). At the
      first start one more `…_pre-update.sqlite3` is in `backups/`, everything is still there, and Einstellungen ›
      Planung shows "Ruhetage: Keine".

## CI, release, install (never ran: the sandbox cannot run GitHub Actions or build a dmg)
- [ ] Push `master`. The `ci` run is green on Linux and macOS and lists three package artifacts
      (`…-linux-x86_64.tar.gz`, `…-macos-arm64.tar.gz`, `…-macos-arm64.dmg`) kept for 7 days, plus `test-reports-*`.
      If anything is red: download `test-reports-*` into `tmp/` and say "CI failed" (skill `ci-failure`).
- [ ] Push a tag `v1.2.0` (`git tag v1.2.0 && git push origin v1.2.0`) on the newest `master` commit with version
      1.2.0 whose master run passed (the release run tests again, so not on an older one that failed): the
      `release` run attaches the three files to the GitHub Release "OH3 Studio Manager 1.2.0". Optional: a wrong tag
      (e.g. `v9.9.9`) on a throwaway commit stops at "Validate tag"; delete it afterwards.
- [ ] Open the dmg, drag the app to Applications, start it. Expect a Gatekeeper warning (unsigned); open it via System
      Settings › Privacy & Security › "Open Anyway" (steps in `docs/releasing.md`). The database then exists in
      `~/Library/Application Support/de.oh3-studios.manager/`. The window and the Dock show "OH3 Studio Manager".
- [ ] `cargo run` works natively (rustup installs the pinned toolchain 1.100.1 on first use); `./local-dev.sh` keeps its
      data and settings in `tmp/dev-data`; with `brew install watchexec`, `./local-dev.sh --watch` restarts the window
      when a `.rs` file is saved and Ctrl-C stops everything (restart time acceptable?).

## macOS integration
- [ ] Theme "System" follows the macOS appearance, also when it changes while the app runs; the window's title bar
      follows the chosen theme.
- [ ] Language "System" follows the macOS language (English → English, otherwise German).
- [ ] Quit and start again: language, theme, window size and position come back from `settings.ron` in Application
      Support, also with two displays, after unplugging one, and after moving the window between a Retina and a
      non-Retina display (same visual size).
- [ ] The close button and Cmd-Q quit at once (also with a sheet open and text typed: acceptable?); Console.app shows no
      "storage worker panicked".
- [ ] The copy buttons on a customer's page put the email and the phone on the macOS clipboard (paste somewhere).
- [ ] Live resizing by the window's edge (day and week view): the hour at the top stays in place without flicker; in a
      very low window the hours stay readable and scroll.
- [ ] Scroll bars with macOS "Show scroll bars: Always" and "When scrolling"; momentum scrolling feels right.
- [ ] Text fields with a dead key pending (`´` then Enter) and with an input method composing (e.g. Japanese): Enter and
      Escape in the sheets do not save or cancel half-typed text; note anything odd.

## Look on Retina (both themes)
- [ ] Text and icons are sharp; every icon renders (Phosphor font), none shows as a box. Sidebar, cards, rows and sheets
      read as iPad-like; the red of Löschen and the bins; the selection in the sidebar.
- [ ] Studio colours: the eight swatches, the dots (sidebar, lists, titles, chips); red vs pink and teal vs blue told
      apart; white block text on red, blue, purple, pink and light teal, black on the rest (ADR 0021); a blue dot on the blue sidebar selection is visible.
- [ ] Calendar: grid and half-hour lines, the now line and its dot, the off-hours shade, the selected range's tint, a
      dragged entry's faded original and time tag, patterned types (faint on yellow), the month view's day numbers and
      chips; the grey of a rest day under them and its small weak "Ruhetag" (header cells, month cells).
- [ ] Booking looks on blocks and chips in all eight colours: requested (paler, whole outline), cancelled on its booking's
      page (dashed outline, the dashes sharp), and on a booking's page the other entries at 25 % behind its own, their
      text greyed to 3:1: clearly not the booking's, yet still readable?
- [ ] Entry type patterns (ADR 0015) in all eight colours: stripes, reverse stripes, dots and wide stripes told apart
      at a glance in the week view; on yellow the patterns are faint (the 20 % rule moves toward white): still told
      apart? Dots and wide stripes on 20-pt month chips and half-hour blocks (only fragments fit): acceptable? The grey
      swatches in the type sheet's picker and the entry types list, wide stripes as one centred band.
- [ ] Status icons: Angefragt ?, Bestätigt calendar with check, Nachbearbeitung magic wand (Zauberstab), Abgeschlossen
      check, Storniert prohibition sign, told apart at a glance in the bookings table, the status filter's button (four
      icons in a row) and its open list (Abgeschlossen's check beside a ticked checkbox: confusing?), the sheet's
      dropdown, on blocks and on month chips. On blocks at one and a half times the small text's size beside the first
      two lines: readable, not too heavy? In half-hour and narrow blocks (four side by side in the week view at 1200
      wide) three quarters of it: still readable? The euro icon of the Paid column and of the payment filter's button and
      list, in both themes on Retina: told apart from the status icon beside it at a glance, as strong as it? The hover text
      over the empty cell of an unpaid booking (its name only, no icon): does it help, or is a tooltip over nothing odd?
- [ ] Email and phone icons: size and baseline beside the text on a customer's page, in the picker's small second line
      (also in its highlighted row) and in the similar-customers warning.
- [ ] Layers: the backdrops of two and three stacked sheets (dark enough, not too dark?); the segmented controls'
      selected segment; the focus ring and the focused swatch's highlight (faint in the dark theme?).
- [ ] The (i) icon beside "Titel" in the booking and entry sheets: big enough to notice, faint enough not to distract?
      Its focus ring and hover highlight, and the grey placeholder in the empty title (told apart from a typed title?).
- [ ] The Overview's to-do panel (ADR 0017, ADR 0025): its shade beside the calendar, the two halves with their
      13-pt subheadings and counts under the headline, the cards (lighter on it, the hover and focus highlight, the
      focus ring), the overdue day in the warning colour (orange: read as "late"?), the
      collapsed strip with its small total and the headline turned to read upwards under it (its place and sharpness on Retina, in
      both themes).
- [ ] Staffing conflicts (ADR 0018): the warning tape (6 pt, amber or red with black or white stripes) on all eight
      studio colours, in 15- and 30-minute blocks and behind a booking's own entries (mixed with the panel: still
      noticed?); text cut cleanly at the tape; the 4-pt tape on month chips; the drag preview's time tag below its top
      bar. Amber and red told apart at a glance?
- [ ] The Planning tab's steppers (− value +): people disabled at 1 and 9, the break ("30 Min.") disabled at 5 and 60,
      its value as wide at "5 Min." as at "60 Min."; the person and flag icons after a type's name in the entry types list; the
      three radios of "Personalplanung" and its (i) in the entry type sheet (radio look on Retina, both themes); the entry sheet with the warning boxes
      ("+N weitere" on the title row), and the tighter title row of every warning box (the similar-customers one too).
- [ ] The Backup tab (path, buttons, interval, status line in its error colour), the five Configuration tabs at the
      smallest window, the Website tab, the "Datensicherung fehlgeschlagen" banner, the restore confirmation and the "Daten werden
      wiederhergestellt …" layer.

## Trackpad, mouse, touch
- [ ] Pinch over the calendar zooms the hours around the pointer (day, week) and steps the month view's weeks;
      Cmd + two-finger scroll zooms; over the toolbar nothing happens.
- [ ] Two-finger scroll where scroll areas are nested: the booking page's day view at 800 × 500 (the day first, then the
      page), a customer's table with hundreds of bookings (the table, at its end the page). Pleasant, or does the
      wrong one move?
- [ ] Drags with the trackpad: a range on empty space, an entry to another time and day, its top and bottom edge, a
      booking's entry sideways (it stays on its day: clear enough why?), a studio by its grip. Two-finger scroll during
      a drag; Cmd-Tab away and Escape end it without a change; past the window's edge and back it never drops by itself.
- [ ] Cursors: vertical resize over a block's edges (easy to hit on a 15- or 30-minute block?), the closed hand while
      moving, the open and closed hand on a studio's grip.
- [ ] A tap that moves a little on the trackpad still counts as a click (rows, buttons, a studio's name).
- [ ] If a touchscreen is at hand: a swipe scrolls (also from a block), a finger resting about 0.4 s then moving drags
      (is 0.4 s right?), a tap opens; a finger resting on a paler entry behind a booking's own does not move it.
- [ ] The (i) icon beside "Titel" with the trackpad (and a finger, if at hand): easy to hit (its target is 44 wide but only
      as tall as the label's row)? Hover shows the text, a tap opens it, a tap beside it closes it.

- [ ] Staffing: a marked block explains itself only on hover (which entry, which kind); on a touchscreen the entry
      sheet's box does. Enough? The (i) beside the label "Personalplanung" in the entry type sheet: its 44-pt target is
      beside the label, over no radio. A problem with the trackpad?

## Keyboard shortcuts on the Mac keyboard
- [ ] Cmd+N (new entry, customer or booking by page), Cmd+F (search), Cmd + `+`/`=`/`-` (calendar zoom); Cmd+0 does not
      scale the whole UI; ←/→, T, D, W, M in the calendar, silent while a sheet or a text field has the focus.
- [ ] Held keys with the Mac's key repeat: holding Escape in a dialog closes only that layer; holding Enter on "Neuer
      Kunde …" or "Neuer Eintrag" does not save the sheet it opens; Escape, then Enter after a moment, does not save.

## VoiceOver (the names are tested; whether VoiceOver reads them sensibly is not)
- [ ] Sidebar and headings; the way back ("Zurück zu Kunden"); table rows
      ("Bestätigt, Nicht bezahlt, Mi., 16.12.2026, Anna Weber, …"), their pencil and bin; the status icons by name; the
      status filter ("Status: Angefragt, Bestätigt, …", a list of checkboxes); the rest days button on the Planning tab
      ("Ruhetage: Montag, Sonntag", the same kind of list); the payment filter ("Zahlung: Alle Zahlungen", a dropdown of
      three); segments (selected or not). Is "Nicht bezahlt" on every unpaid row sensible or noise?
- [ ] The customer picker's button ("Kunde, …"), its rows ("Anna Weber, E-Mail …, Telefon …") and last row; moving the
      highlight with the arrows is not announced while the search field has the focus: a problem?
- [ ] A customers table row ends in the bare bookings count ("…, 2"): understandable? A customer's facts ("E-Mail
      anna@…") and copy buttons; a calendar block ("…, Buchung bestätigt"), a month chip,
      the booking dropdown; the studio colour swatches as radio buttons ("Blau", selected); the pattern swatches
      ("Punkte", selected) and the note "Auch bei: …" in the entry type sheet; an entry types row ("Mietstudio,
      Gegenstreifen").
- [ ] The (i) icon beside "Titel" ("Hinweis zum Titel"): does VoiceOver read its description (the fallback rule)? Does it
      read the empty title field's placeholder (the customer's name or the booking's title)?
- [ ] The to-do panel: a card ("Bestätigt, Do., 17.12.2026, Anna Weber, Shooting, Überfällig"; one in editing without
      "Überfällig"), the subheadings "Offene Zahlungen (3)" and "Nachbearbeitung (2)", the buttons "Zu erledigen
      zuklappen" and "Zu erledigen aufklappen, 5 offen"; the way back
      "Zurück zur Übersicht" on a booking opened from the Overview.
- [ ] A booking opened from a customer's page: the way back "Zurück zu Anna Weber" (full name, also where the button
      shows it cut with "…"); after saving a new booking, does VoiceOver tell that the booking's page opened?

- [ ] Staffing: a marked block or chip ends in ", Personalkonflikt"; an entry types row ("Fotoshooting, bindet eine
      Person"); the steppers ("Weniger", "Mehr", "Personen im Dienst: 2"; "Kürzer", "Länger", "Pause nach jedem
      Eintrag: 30 Minuten"); the radio group "Personalplanung" in the entry type sheet (VoiceOver: the label, the three
      names, which is selected; a Marker row's ", nur Markierung") and its (i); the warning box's lines ("Überschneidung: 12:30–14:00 Familie
      Kaya, Studio C").

## Backups
- [ ] A picked backup folder on an SMB share or an exFAT stick: does a backup work? `File::sync_all` on macOS is
      `F_FULLFSYNC` with no fallback to `fsync`, and a backup fails when the copy cannot be synced, so such a folder may
      fail every backup (ADR 0024). A failed sync of the folder after the rename is only logged.
- [ ] "Ordner wählen …" on the Backup tab opens the macOS folder panel (NSOpenPanel) in the current backup folder; a
      folder in iCloud Drive (`~/Library/Mobile Documents/com~apple~CloudDocs/…`) can be picked, and the first backup
      into it works without or after a macOS permission prompt (note which). Cancel changes nothing.
- [ ] With such an iCloud folder: Finder and iCloud on another Mac never show a `.…tmp.nosync` file or a
      `-journal`, only finished `oh3-backup_…sqlite3` files; at most 12 `…_interval` and one `…_exit` stay.
- [ ] "Im Finder zeigen" opens the backup folder in Finder (also the default one before the first backup).
- [ ] Cmd-Q and the close button write one `…_exit.sqlite3` into the backup folder (look in Finder), and the app quits
      without a noticeable delay.
- [ ] "Wiederherstellen …" opens the file panel in the backup folder, filtered to `.sqlite3`; restoring a backup from
      iCloud that is not downloaded yet (cloud icon in Finder) works (macOS downloads it first) or fails with a clear
      banner, never with half the data.

## Website calendars (ADR 0026)
- [ ] "Im Finder zeigen" on the Website tab opens `~/Library/Application Support/de.oh3-studios.manager/website` in Finder,
      with one `studio-….html`, `.json` and `.ics` per studio, and `studios.html`, `studios.json` and `studios.ics`.
- [ ] The list "Dateien je Studio" at the end of the Website tab: a file name marked with the mouse and copied with ⌘C
      pastes as exactly that name (the sandbox cannot read the clipboard back).
- [ ] Serve that folder (`cd …/website && python3 -m http.server`) and open a studio's page in Safari on the Mac and on an
      iPhone in the same network (`http://<Mac's IP>:8000/studio-….html`): day and week view, the shading of the past,
      the "… belegt" blocks at the right times, ‹ Heute › and Tag | Woche, German and English by the browser's
      language. With rest days set: one grey block "Ruhetag" / "Closed" over the whole day, today from now on; on the
      iPhone's week view the word is cut ("Ru…") and a tap shows it whole.
- [ ] `studios.html` in Safari on the Mac and on an iPhone: each studio in a lane of its own in the day view with a
      small header (dot, name, cut with "…" in a narrow lane), thin coloured lanes without text in the week view, the
      studios' colours and the faint tint of the lanes (free time reads as that studio's, the grey of the past lies
      over it), the text on the blocks legible in its colour.
- [ ] The same at a frame 400 px wide (iPhone portrait, the day view) with three or four studios: lane headers and
      block texts cut with "…", nothing overflows.
- [ ] Tap line on an iPhone: a tap on a block shows "Studio 1 belegt 09:30–12:30" under the toolbar (the block's real
      times, even where it is drawn from 10:00 or from now: not a bug), a tap on another block replaces it, a tap
      elsewhere or ‹ › Heute Tag Woche clears it; VoiceOver announces it.
- [ ] The legend at the bottom: a swatch and the name per studio, in the studios' order; wraps in a narrow frame.
- [ ] Blocks of one studio that touch (a rental 10–12 and one 12–14) read as two blocks with a hairline, overlapping
      ones as one.
- [ ] The rule on real data: a day with shootings shows the break before and after them, and every studio busy where
      nobody is free; a requested booking shows nowhere. Is that what visitors should see?
- [ ] Subscribe to a studio's `.ics` on the Mac (Calendar → File → New Calendar Subscription, while the folder is served
      as above: `http://<Mac's IP>:8000/studio-….ics`; location iCloud, auto-refresh every 5 minutes): the calendar is
      named after the studio, takes the studio's colour, umlauts show, the events say "<studio>: <type>" ("… belegt"
      without a type), one per entry, at the entry's own times (no breaks), at the right Berlin times (also one over
      midnight), and they do not make you look busy (transparent). With a rest day set, "Ruhetag" shows as an all-day
      event on that one day (not the next one too) and does not make you look busy.
- [ ] The same subscription on an iPhone (Settings → Apps → Calendar → Calendar Accounts → Add Account → Other → Add
      Subscribed Calendar), and `studios.ics` ("Alle Studios", every studio's entries, no events for the time when
      nobody of the team is free). Change a booking in the app: after the 3 minutes and the next refresh the phone shows
      the change; change an entry's type in the app: the phone shows the new title at the next refresh. With a rest day
      set, "Ruhetag" shows as an all-day event on the right single day, once in `studios.ics` (not once per studio), and
      does not make you look busy.
- [ ] A studio with no entries and no rest days set: its `.ics` has no events. Do Apple Calendar (and, once the
      files are on the website, Google Calendar "From URL" and Outlook.com "Subscribe from web") accept the
      empty calendar?
- [ ] Once the files are on the website: the web server sends `Content-Type: text/calendar` for `.ics` (`curl -I
      https://…/studios.ics`), and the `webcal://` link opens the subscribe dialog on the Mac and the iPhone.

## Website upload (ADR 0027)
- [ ] The password store: on the first save of an upload password the Mac asks for access to, or creates, a Keychain
      item "de.oh3-studios.manager" (account "website-upload") in the login Keychain; the password is then there, and
      no `website-upload.secret` file in the data folder. Note what the prompt says.
- [ ] After an app update (the app is signed ad hoc), macOS may ask again for access to that item ("Immer erlauben").
      Check whether it does, whether the saved password still loads after "Immer erlauben", and what the app shows if
      the prompt is declined (a keychain error, not a file).
- [ ] With the upload switched off at start, ticking "Auf einen Server hochladen" asks the Keychain once (if a password
      is stored) and then shows "gespeichert"; no prompt comes before the tick.
- [ ] A real upload to the studio's web host: "Verbindung testen" shows the host's key fingerprint; compare it with
      what the host publishes, trust it, save, "Jetzt erzeugen". The files then appear in the chosen folder (on many
      hosts the login folder is not writable: use the web root's subfolder), the page loads from the website, and the
      `.ics` subscription from there works on the iPhone (see the Website calendars topic).
- [ ] The web host serves `.ics` as `text/calendar` (`curl -I https://…/studios.ics`); if not, an `.htaccess` line
      `AddType text/calendar .ics` on Apache hosts.

## Real data size
- [ ] With a copy of real data or some hundred customers and bookings: searching, sorting and scrolling the tables and
      typing in the customer picker without lag on the Mac.
- [ ] Staffing marks with a full month of entries that bind a person or need somebody free (the sweep took 0.7 ms for 2 000 entries in the sandbox,
      cached between frames): the month view and dragging an entry in a busy week without lag on the Mac.
- [ ] The to-do panel with some hundred unpaid bookings (old Done ones from before the paid flag show too): scrolling
      and Tab through the cards without lag on the Mac.

## Decide
- [ ] Enter twice on a name nobody has in the customer picker saves the customer at once with only the name. Welcome as
      the fast way, or should the second Enter not count?
- [ ] The status in the bookings table is an icon alone (its name on hover). Enough, or always with the name?
- [ ] With the status filter's list open, a click on "Neue Buchung" closes the list and also opens the sheet (only the
      table under the list is protected). Should any click beside the open list only close it?
- [ ] The similar-customers warning lists the phone before the email (the phone may be what made them similar), the
      picker the email first. Fine, or one order for both? A long email in the picker cuts the phone to "…": acceptable?
- [ ] "Buchungen (n)" on a customer's page counts all their bookings, the customers table's "Buchungen" column only those
      not cancelled. Confusing?
- [ ] The yellow dot is faint on the light background, and the patterns on yellow are faint: darker yellow in the
      light theme?
- [ ] At 800 × 500 a customer's page may get its scroll bar over the first frames of a visit (the page narrows a little):
      disturbing?
- [ ] The app icon (ADR 0020) on Retina in Finder, Dock, Launchpad/Apps, ⌘-Tab and the dmg window: sharp, and does it
      fit beside other apps in light and dark mode?
- [ ] The Dock icon while the app runs is the same as before launch (the app sets it at runtime too).
- [ ] On the studio Mac's macOS version: does macOS 26 frame it in a grey squircle? If so, an asset catalog
      (ADR 0020) is next.
- [ ] When to set up signing and notarization (Apple Developer account), before the first productive use.
- [ ] The to-do panel's fixed halves (ADR 0025): does a short list's free half feel wasted next to a long one after
      some days of use (the idea: give it to the other list)?
- [ ] With the to-do panel open the Overview's calendar is 280 pt narrower: at 1200 × 800 its toolbar takes three rows,
      at 800 × 500 it is cut at the left until the panel is collapsed (kept so on purpose, ADR 0017). Still right after
      some days of use?
- [ ] Staffing conflicts: one number of people working for every day (per weekday or per date are ideas in
      `docs/ideas/staffing-extras.md`). Right for now?
- [ ] Planning roles after the update (migration 3, ADR 0023): Fotoshooting binds a person, Blockiert is a marker, every
      other type (Mietstudio, All-You-Can-Shoot, Event, your own) needs somebody free, and entries without a type are
      warned too. Right for each type, or should some bind a person or only mark time (Einstellungen › Eintragsarten)?
