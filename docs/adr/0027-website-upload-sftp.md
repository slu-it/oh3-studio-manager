# 0027. Website upload: mirror the generated files to the web host by SFTP

- **Status:** Accepted
- **Date:** 2026-12-20

## Context

The app writes the website calendars (HTML, JSON, `.ics`; ADR 0026) into `<data folder>/website/`. They reach the
studio's web space only when someone copies them by hand, so the staff's iPhone subscriptions (the `.ics` files) and
the pages on the website go stale. The Website tab is to copy the files to the studio's web host by SFTP when the user
switches that on. The settings are host, port, user, password and an optional folder. The password must be kept
safely on every platform: the macOS Keychain, the Linux Secret Service, and a file where there is none.

This is the app's first network access. `docs/safety.md` allows none "unless an ADR decided it": this ADR decides it.

Read (crates.io and GitHub, 2026-12-20):
- russh 0.66.2 (2026-12-15): a pure-Rust SSH client. All 7 RustSec advisories against earlier versions are fixed in
  it. Its default features pull in `aws-lc-rs` (a C and assembler build); the `ring` feature replaces it.
- russh-sftp 4.0.0: the SFTP client over a russh channel, with `posix-rename@openssh.com`.
- keyring 4.2.0 wraps keyring-core 1 and the platform store crates (`apple-native-keyring-store`,
  `zbus-secret-service-keyring-store`, a pure-Rust D-Bus client).

Measured in the spike (2026-12-20, scratch folder `spike-sftp/out/`, against OpenSSH 10 on localhost with a
password user and a chrooted `internal-sftp` user; the spike's `spike-client` driven from a plain `std::thread` with
a current-thread tokio runtime):
- **Build.** russh with `default-features = false, features = ["ring"]`, russh-sftp and tokio (`rt`, `net`, `time`):
  90 crates, 7.5 s clean release build, no C toolchain beyond `ring`'s. With `key-rsa`, `key-ecdsa`, `kex-ecdh`,
  `cipher-aes-ctr` and `cipher-aes-gcm`: 119 crates, 8.7 s.
- **Host keys** (`hostkey-reject.txt`, `rsa-only.txt`, `wide-rsa-only.txt`). `check_server_key` sees the key
  (algorithm, OpenSSH line, `SHA256:` fingerprint) before any authentication; refusing it ends the connection with
  "Unknown server key" and sends no password. With `ring` alone the client offers only `ssh-ed25519`, and a server
  with RSA and ECDSA host keys only refuses it ("No common Key algorithm"); with `key-rsa` and `key-ecdsa` the same
  server is reached.
- **Login** (`auth.txt`, `penalty.txt`). A wrong password and an unknown user both give `Failure` after about 70 ms.
  After 4 wrong passwords in a row, OpenSSH 10's `PerSourcePenalties` refused the next correct login for 19 s
  ("Connection reset by peer").
- **Network** (`net.txt`, `net-drop.txt`, `stall.txt`). A refused port fails in 0.1 ms, an unknown name in 2 ms; a
  dropped SYN and a server that never sends its banner both hang until the client's own 15 s connect timeout;
  russh-sftp's per-request timeout gives `Timeout` on a stalled link.
- **SFTP operations** (`sftp-ops.txt`):
  - `posix_rename` over an existing file gives `Ok(true)`; a missing source or target folder gives `NoSuchFile`
  - a plain `rename` onto an existing file fails with `Failure`
  - `create_dir` with a missing parent gives `NoSuchFile`, on an existing folder `Failure`
  - `remove_file` on a missing file gives `NoSuchFile`, on a folder `Failure`
  - a write or mkdir in a folder without permission gives `PermissionDenied`
  - `read_dir` gives bare names, each with a kind: File, Dir or Symlink
  - `""` and `.` land in the login folder; a chrooted login lands in `/`, which is not writable
    (`PermissionDenied`)
- **Speed** (`upload.txt`). 15 files of 20 KB, each as temp file plus `posix_rename`: 72-88 ms in all, login
  included.
- **A test server** (`fake.txt`). An in-process russh server with a russh-sftp handler over an in-memory tree served
  the client and gave the same answers as OpenSSH for every operation above.
- **Keyring** (`keyring-*.txt`).
  - keyring 4.2 with `default-features = false` does not build: "At least one of the features 'v1' or 'cli' must be
    enabled", and `v1` brings the Windows store too.
  - With `v1`, a mock store set as the default was replaced by the Secret Service store as soon as one was reachable.
  - keyring-core 1 with the Apple store (macOS) and the zbus store (Linux, `crypto-rust`): 101 crates, 8.8 s. Its mock
    store sets, gets, deletes and injects errors (`NoStorageAccess`). Without a session bus, the platform store fails
    with "zbus error: Failed to connect"; with a bus and no Secret Service, with `ServiceUnknown`; with an unlocked
    gnome-keyring under `dbus-run-session`, set, get and delete work. A locked one asks through a prompter and fails
    without a display ("prompt dismissed").

## Decision

Decided with Stefan on 2026-12-20, with the changes the spike brought (marked "spike").

### Settings and the tab

- **Section.** A section "Hochladen (SFTP)" / "Upload (SFTP)" on the Website tab, after the hint and before the file
  list (lists after status and actions). It starts with the checkbox "Auf einen Server hochladen (SFTP)" / "Upload to
  a server (SFTP)". The fields show only while it is ticked: server (host), port (default 22), user, password
  (masked), folder (optional), the buttons "Speichern" and "Verbindung testen", and the upload's status line.
- **Saving.** The checkbox and every field take effect only on "Speichern"; unsaved edits are dropped when the tab or
  page is left. Saving with the upload on stores the settings; the first upload comes at the next run (a change, a
  new date, app start or "Jetzt erzeugen"), not at once, and sends all files. Ticking shows the fields at once and
  unticking hides them; whether the upload is on is stored only on "Speichern", which stays visible while the box is
  unticked and unsaved, so that "off" can be saved.
- **Folder.** Empty is the folder the login lands in; "kalender" is inside it; "/html/kalender" is absolute. Missing
  levels are created one by one. A trailing `/` and empty levels (`a//b`) are dropped; `.` and `..` are kept as
  given. A symlink on the way counts as the folder it points to (SFTP `STAT`), as a web root `/html` linked to the
  docroot is common.
- **Chrooted logins** (spike). A chrooted login lands in `/`, which is often not writable. The connection test says
  so (the folder cannot be written), and the user sets a subfolder.
- **Validation.** Host not empty, user not empty, port 1-65535. "Speichern" and "Verbindung testen" are disabled while
  anything is invalid, and the invalid field says why under itself.
- **Stored in `settings.ron`** (nothing secret; the pattern of the backup settings): `website_upload` (on/off),
  `website_upload_host`, `website_upload_port`, `website_upload_user`, `website_upload_folder`, and
  `website_upload_host_key` (the trusted key as `<type> <base64>` with the host and port it belongs to). A missing or
  damaged value gives its default (off, port 22, empty). Changing the host or the port forgets the trusted key.

### The password

- **The field** is masked. With a password stored, it shows the hint "gespeichert" / "saved" and stays empty. An empty
  field on save keeps the stored password; typed text replaces it. The password never goes into `settings.ron`, a
  log, an error text or a `Debug` output: the type that holds it shows `***`, the target (host, port, user, folder)
  has no password, and no upload error carries it.
- **Where it is kept:** the system keychain, through keyring-core 1 with the Apple store crate (the login Keychain)
  and the zbus Secret Service store crate (GNOME Keyring, KWallet), service `de.oh3-studios.manager`, account
  `website-upload` (spike: not keyring 4, which cannot be trimmed to these two stores and replaced a test's mock store
  with the platform store).
- **The fallback.** Where no keychain is available, it goes to `<data folder>/website-upload.secret`, created with
  permissions `0600` (temp file plus rename) and read back with a limit of 1 KB. The tab then says, in the warning
  colour: "Kein Schlüsselbund gefunden: Das Passwort liegt in einer Datei, die nur Ihr Benutzer lesen kann." / "No
  keychain found: the password is in a file only your user can read." Once the keychain works again, the next save
  goes there and removes the file. Loading tries the keychain first, then the file.
- **The store** (`oh3-upload::secret`, `SecretStore`). It is set up once: `new` makes the platform store and sets it
  as keyring-core's default; where none can be made at all (no session bus, no Secret Service, an unsupported OS) it
  remembers `Where::File`. **A store that exists but refuses** (a dismissed prompt, a locked keyring:
  `NoStorageAccess`) is an error on save and load, never a reason to use the file: the user refused the
  keychain, so the password is not quietly written to a file. `save` returns where the password went, so the tab can
  show the warning for `File`.
- **The file** is read only when it is a regular file (`symlink_metadata`: a symlink or a folder is an error, and a
  link is never read through), at most 1024 bytes (a longer one is an error, and at most 1025 bytes are ever read),
  and valid UTF-8; an empty file is "no password". It is written as `.website-upload.secret.tmp` created new with mode
  `0600` (a stale temp file is removed first, so its permissions are never reused), synced, and renamed over
  `website-upload.secret`; our own temp file is removed on an error.
- **Errors** carry the keyring error's text or the file's path, never the value: the keyring variants that hold the
  secret's bytes or values (`BadEncoding`, `BadDataFormat`, `Invalid`, `Ambiguous`) become a fixed text.
- **Blocking.** A call may wait for D-Bus or a macOS prompt, so the caller runs it off the UI thread.
- **macOS.** The app is signed ad hoc, so after an update macOS may see a different app and ask again for access to
  the item ("Immer erlauben" / "Always Allow"); that is a prompt, not an error, and a refused one is a keychain error.

### The connection test ("Verbindung testen")

It uses the values in the fields, saved or not; an empty password field means the stored password. It runs on a thread
of its own, one test at a time, while the button shows that it is working. Steps:
1. Connect (15 s timeout) and check the server key (below).
2. Log in.
3. Open the folder. A missing folder gives "Ordner fehlt, wird beim Hochladen angelegt" and stops there, as a
   success; nothing is created.
4. List the folder; if `.oh3-test.tmp` is there as anything but a regular file (a symlink, a folder), stop with an
   error. Write `.oh3-test.tmp` into the folder, then delete it. One left behind by a failed delete is not a name of ours
   (not `is_generated`): the upload never removes it.
5. Report the result in a line under the buttons: "Verbindung in Ordnung" or the error.

The test changes no saved setting, except trusting a key on a click.

### Server key (host key): trust on first use

- On every connection (test or upload), the server's key is compared with the trusted key **before** the password is
  sent. The comparison uses the algorithm and the whole key, not only the fingerprint.
- **Unknown key:** no login. The tab shows "Neuer Server-Schlüssel (ssh-ed25519): SHA256:…. Vergleichen Sie ihn mit
  den Angaben Ihres Anbieters.", a button "Schlüssel vertrauen" / "Trust key" and the fingerprint as selectable text.
  A click stores the key; the next run (or a new test) continues.
- **Changed key:** uploads stop. The tab shows, in the error colour, "Der Schlüssel des Servers hat sich geändert"
  with the old and the new fingerprint and "Neuen Schlüssel vertrauen".
- **Format.** The fingerprint is OpenSSH's (`SHA256:` and base64 without padding).
- **Algorithms** (spike): russh with `ring` plus RSA and ECDSA host key support (`key-rsa`, `key-ecdsa`, with
  `kex-ecdh` and the AES ciphers), since ed25519 alone fails against hosts with RSA or ECDSA keys only. Not
  `aws-lc-rs`.

### What is uploaded: a mirror of the app's files only

- **When.** After every successful run of `write_calendars` with the upload on: at start, 3 minutes after a change, at
  a new date, on "Jetzt erzeugen", and at exit (below).
- **What.** The website thread keeps, for the session, the bytes it last uploaded per file name (the upload map;
  spike: the bytes themselves, about 300 KB, not a hash: exact and small enough). It uploads every local file of ours
  whose bytes differ from the map, and (Stefan, after the spike) every one the remote listing lacks as a regular file,
  even when the map holds its bytes: a file someone removed or replaced on the server goes up again at the next run.
  The map is emptied by every `SetUpload` (start, save, trust, the answer of a password load), so all files go up
  then. A failed run
  keeps it: the files that went up before the error are up, and the thread does not clear it.
  "Our files" are `studio-<uuid>.html|json|ics` and `studios.html|json|ics`, matched exactly by
  `oh3_website::is_generated`. A local file larger than 8 MiB, a symlink or a folder is not uploaded (the first is an
  error).
- **How a file goes up.** As `.<name>.tmp`, then `posix-rename@openssh.com` over the old one. Where the server lacks
  posix-rename: the old file is removed (a missing one is fine), then a plain rename follows; the file is missing for a
  moment then. Order: all `.json`, then all `.ics`, then all `.html`, each group by name (a page needs its JSON).
  Where the listing has the file's name or its temp name as anything but a regular file (a symlink, a folder), the run
  stops with an error before that file is written: the server would write through a symlink to wherever it points.
- **Stale files.** The remote folder is listed before the uploads. After them, our files that are no longer local (a
  deleted studio) are removed (one already gone meanwhile is no failure), as are our leftover temp files `.<our name>.tmp` (except the one of a file that went up
  in this run: its upload renamed it away). Nothing else in the remote folder is touched: no other names, no folders,
  no symlinks. `studios.*` are never removed.
- **A run fails as a whole** on the first error: no step after it runs. The map keeps the files that did go up; a
  failed connection or login changes nothing in it.
- **Timeouts:** the connect itself 15 s; a whole upload 60 s (a deadline checked before each remote call, plus the
  transport's own per-call timeouts); at exit 15 s for making and uploading together.
- **Switching off,** or a new server or folder, leaves the files on the old server untouched.

### Failures and retries

- The local files are always written first; an upload failure never touches them.
- **The tab** shows "Hochgeladen: So., 20.12.2026, 14:03" or "Hochladen fehlgeschlagen: <reason>" in the error
  colour. The reason is German or English text first, then the technical detail (with no password in it), by kind:
  server unreachable or name unknown, timeout, login refused (user or password wrong), folder cannot be created or
  written, key unknown or changed, other.
- **The banner** (`FailureKind::WebsiteUpload`, "Die Website-Dateien konnten nicht hochgeladen werden.") shows for the
  first failure of a run of failures, as the generation's banner does.
- **Retries.** After a failure, the thread tries the upload alone again every 5 minutes, without making the files
  again, until one works, and also at every new run. Not retried: an unknown or changed key (it waits for "Schlüssel
  vertrauen"), a missing password (it waits for a save), and (spike) **a refused login**: OpenSSH 10 penalises
  repeated wrong passwords (after four, the next correct login was refused for 19 s) and shared hosts ban addresses,
  so a wrong password waits for a save too.

### At exit

- If a change is still waiting for its 3 minutes, or the last upload failed, the app makes the files and uploads them
  while closing, within 15 s; after that it gives up, and the next start does it. Closing can take up to 15 s longer.
- Without the upload on, the files are still made at exit, so a change made before closing reaches the local files
  too (a small change to ADR 0026's "not at exit").
- Nothing happens at exit when nothing is pending.

### The website thread and the exit, as built

Built in package P3 (2026-12-20).

- **Commands and events.** `WebsiteCommand::SetUpload(Option<UploadConfig>)` (target, password, trusted key; its
  `Debug` shows `***`) replaces the configuration, empties the upload map and ends a pending retry and a stop; it uploads
  nothing by itself. After each `Done` with a configuration set and no stop, the thread calls its uploader (in
  `Setup`, `oh3_upload::upload` in the app, a fake in the tests) with a deadline of 60 s as an `Instant`; the events'
  `at` is the wall clock. `Uploaded { at, uploaded, removed, manual }` and `UploadFailed { at, error, manual }` report
  it.
- **Retry and stop** (`website/retry.rs`, pure, on the wall clock): a failure that `retries()` is due again 5 minutes
  after it (`RETRY`), the upload alone; any other stops the uploads until the next `SetUpload`. The thread's wait wakes
  for it (the shorter of the schedule's and the retry's), and a clock set back brings it to at most 5 minutes from now.
- **The app** loads the password once at start on a thread of its own (`oh3-secret`) when the upload is on and its
  settings complete, then sends `SetUpload`; the load is a parameter of the app's constructor, so no test reaches the
  keychain. A restore keeps the settings, the password and a load that runs. A configuration sent starts a new run of
  upload failures for the banner.
- **The exit protocol.** `Website::finish(budget, read)`, called first in `Drop for OH3App` with `EXIT_BUDGET` (15 s),
  while the storage worker still runs:
  1. The app sends `Exit { deadline }` (now plus the budget); the thread answers on a channel of its own what is left:
     `Nothing`, `Data(date)` (a change waits for its quiet time, or a `Due` for its answer) or `UploadOnly` (a retry
     waits).
  2. For `Data`, the app asks the store for the data and waits for its answer until the deadline
     (`Store::wait_public_calendar`, other events dropped) and hands it over; then it closes the command channel. No
     store (a restore runs) or no answer in time: the channel closes without data.
  3. The thread writes the files from the data (also with the upload off) and uploads them with the deadline; without
     data it only uploads a failed upload again; then it ends.
  4. The app waits for the thread's end (its event channel closing) until the deadline, logging its events; then the
     backups end as before.
  Every wait of the app is a `recv_timeout` on the deadline. When the budget runs out, the thread is detached (its
  handle dropped without a join), logged, and the app goes on: the process ends anyway.
- **The open point on time limits** (see "The transport") is closed this way: while the app runs, an upload holds the
  website thread for as long as the transport's own limits allow (15 s per step, the 60 s deadline for the mirror), and
  the commands queue up meanwhile; at exit, nothing waits for the thread longer than the budget, whatever a name lookup
  or a dead host takes.

### What the tab asks of the app, as built

The tab returns an `UploadRequest` (`pages/website/upload.rs`, passed up like `BackupChanges`) and reads an `UploadView`
the app builds per frame: the saved settings, what is known of the password (`PasswordState`), the save state (`Idle`, `Saving`,
`Saved`, `Failed`), the test state (`Idle`, `Running`, `Done(TestResult)`), the website thread's `LastUpload` and
the pending trust. The app does the work (`app/upload_actions.rs`); no `Debug` of any of it shows a password.

- **Save.** The settings go into the app's `UploadParts.settings` at once (`OH3App::save` writes them; eframe flushes
  soon after, ADR 0010); a trusted key of another `host:port` is dropped by `UploadSettings`; a pending trust for
  exactly this `host:port` is applied. A typed password is stored by `SavePassword` on a thread `oh3-secret-save`
  (`SecretStore::save` may block). Only its answer puts the password in memory and records where it went, and then the
  website thread gets `SetUpload` (`send_upload_config()`). A failed save is shown (`Failed`); the old password stays in
  memory and in the store, and the website thread gets the saved settings with that old password. Without a typed
  password `SetUpload` goes at once, with the password in memory; with the upload on and no password in memory (it
  was off or incomplete at start, so none was loaded) the save also starts the password load, as the start does, and
  its answer sends the configuration. A password saved meanwhile wins over a load still running (the load is dropped).
  A thread that cannot start or ends without an answer is `NotDone`. A save never uploads by itself: the first upload comes
  with the next run. One save at a time; a second `Save` is ignored. A save clears a finished test's result and leaves a running test.
- **Test.** `TestConnection` (`oh3_upload::test_connection`) runs on a thread `oh3-upload-test` with the request's
  target, the typed password or else the one in memory, and the key trusted for that `host:port`: the saved settings'
  or a pending trust. Without any password the result `NoPassword` is there at once, with no thread. One test at a
  time. The result (`Reached(TestOutcome)`, `Failed(UploadError)`, which keeps the keys for the prompt, or `NoPassword`)
  comes with a repaint and names the tested `host:port` (`TestedServer`; while it runs the app's `Testing` holds it), which a `Trust` for its key
  uses, whatever the fields say by then. It stays until the next test, a save or `UploadRequest::ClearTest`, which the
  tab sends when the tab or the page is left (a running test stays running).
- **Trust.** For the saved `host:port` the app trusts the key in the settings (saved with them) and sends `SetUpload`,
  which clears a stop of the website thread. For another server (a test of unsaved fields) the key is a **pending
  trust**: the next save of that `host:port` applies it, and tests of that `host:port` use it; a save of a third server
  leaves it. Trusting clears the test result.
- **The form** lives in `WebsiteTabState` (`upload_view.rs`, `upload_form.rs`): the checkbox, the field texts and the
  typed password, made from the saved settings when the section is first drawn and again when a save changed them.
  Leaving the tab or the page drops unsaved edits (decided 2026-12-20: the next visit starts from the saved settings)
  and sends `ClearTest`. "Speichern" sends the saved settings' clone edited with the fields, so the trusted key
  survives; the typed password is cleared once the request is returned.
- A save or test thread still running at exit is not waited for: it is detached, and the process ends.

### Decided after the cross-package review (2026-12-21)

- **The password state has three values** (`PasswordState`): `Unknown` (not loaded, no load runs), `Loading` and
  `Known(Option<Where>)` (`None`: none stored). With the box ticked and `Unknown`, the tab returns
  `UploadRequest::LoadPassword` once per form; the app starts the load on its thread (`oh3-secret`) whatever the saved
  upload says, so a macOS Keychain prompt follows a user action. Its answer sets the state; only with the saved upload
  on and complete does it also send `SetUpload`. While `Unknown` or `Loading` the password field's hint is "wird
  geladen …" and a missing typed password is no problem (the other checks stay); "Speichern" without one uses
  the app's `load_missing_password`; "Verbindung testen" without one and nothing in memory is `NoPassword`. `Known(None)`
  gives "Bitte ein Passwort angeben." as before. A load that fails or ends without an answer is `Known(None)` too, so
  the tab does not ask again; its status line says why. At start with the upload on and complete and no password
  stored, the status line reads "Kein Passwort gespeichert, es wird nichts hochgeladen." (`LastUpload::NoPassword`).
- **A key prompt goes once its key is trusted.** The tab shows no prompt, from the upload status or a test result,
  whose offered key equals the saved settings' trusted key, but the weak line "Schlüssel vertraut, wird beim nächsten
  Hochladen verwendet."
- **A changed host or port forgets the trusted key for good.** The app's save calls
  `UploadSettings::forget_foreign_key`, so saving host B and then A again does not bring A's old key back.
- **The connection test lists the folder first** and stops with a `File` error ("`.oh3-test.tmp` is not a regular
  file") when that name is a symlink or a folder, as the mirror does; it never writes through a remote symlink.
- **Switching off keeps the stored password.** `SecretStore::forget` is removed (nothing used it); a button to remove
  the password is an idea.
- **Error text.** The folder `.` reads "Anmeldeordner" / "login folder"; a detail of the form `X: X` (OpenSSH repeats its
  status) is shown once.

### Where the code lives

- `oh3-upload` (a new crate, `oh3-ui` → `oh3-upload` → `oh3-website`): the types, the errors, a synchronous `Remote`
  trait (exists, mkdir, list, write, posix_rename, rename, remove), the pure plan, the mirror run over any `Remote`
  (`run`), the connection test's write check (`test_folder`), the host-key check, the russh transport (it runs its own
  current-thread tokio runtime inside and blocks) and the password store. No thread and no clock: the deadline and
  "now" are parameters; the website thread in `oh3-ui` owns timing, retries and the map. An in-memory `FakeRemote`
  under the `test-support` feature reproduces the measured server answers for the tests of the crates above.

### The transport (russh)

Built in package P1b (2026-12-20) as decided above; these are its details.

- **Entry points.** `upload` (connect, log in, the mirror run, close) and `test_connection` (the same, then the
  write check) block the calling thread. Each call builds a current-thread tokio runtime, runs to the end and drops
  it; the `Remote` over the SFTP session blocks on that runtime for each call. No async leaves the crate. Callers are
  the website thread and the connection test's thread.
- **Host key.** russh's `check_server_key` compares the offered key with the trusted one (`check_key`); a key that is
  not trusted ends the handshake with `KeyUnknown` or `KeyChanged`, so the password is never sent (the in-process test
  server counts the attempts: none). The trusted key is kept as `<algorithm> <base64>` (`HostKey::to_line`) and read
  back with `HostKey::parse` (ssh-key, through russh's re-export), which also computes the fingerprint.
- **Time limits.** The TCP connect: `connect_timeout` of 15 s on each resolved address in turn. The SSH handshake,
  the login, opening the SFTP channel and opening the session: `tokio::time::timeout` of 15 s each. Each SFTP call:
  russh-sftp's request timeout of 15 s. The session ends after 30 s without a packet (russh's `inactivity_timeout`).
  The whole run: the caller's deadline, checked by the mirror before each call. One step limit for all of these
  (`Transport::with_timeout`, 15 s by default) lets the tests stall a server for seconds, not minutes. Open point for
  the caller: the deadline does not shorten the steps before the first SFTP call. The name lookup has no limit of its
  own (the system resolver's), and a dead host can hold the caller up to 15 s per address plus 15 s per SSH step;
  the app bounds these from outside at exit (closed in "The website thread and the exit, as built").
- **Errors**, decided by what the library reports, never by its text; every detail is the library's text (russh never
  repeats the password; the tests check every error's `Display` and `Debug` against it):
  - name lookup or TCP connect: the connect timeout is `Timeout`; anything else (unknown name, refused, unreachable,
    reset) is `Unreachable`
  - SSH steps: an I/O error as above; `Disconnect`, closed by the server or the session gone is `Unreachable`; the
    connection, keepalive or inactivity timeout and an elapsed step are `Timeout`; anything else is `Other`
  - a refused password is `LoginRefused`
  - SFTP calls: the status `NoSuchFile`, `PermissionDenied` and `Failure` keep their kind, `NoConnection` and
    `ConnectionLost` are `Disconnected`, the request timeout is `Timeout`; a failure without a status after the
    connection ended is `Disconnected`, otherwise `Other` (the mirror makes `Timeout` and `Disconnected` the run's
    `Timeout` and `Unreachable`)
  - opening the SFTP session: the channel's answer to the subsystem request is awaited, so a server that refuses SFTP
    is `Other` ("the server refused SFTP") at once, not a timeout; a timeout stays `Timeout`, a lost connection
    `Unreachable`, anything else `Other`
- **Listing.** SFTP `READDIR` reports each entry's own attributes (OpenSSH showed a symlink as `Symlink`), so the
  kinds come from the mode's type bits; `exists_dir` is `STAT`, which follows symlinks.
- **Close.** The SFTP session is dropped (its channel gets EOF), the close waits up to 2 s for the server to close the
  channel (`Transport::with_close_wait` for the tests), then the connection ends with a disconnect ("bye"), for which it
  waits up to 2 s more. A healthy server closes at once; a stalled one holds the caller for up to 4 s after the
  mirror's deadline. A task of ours (`read_channel`) reads the channel and ends with its close, instead of russh's
  `Channel::into_stream`: dropping that stream closes the channel from our side, and russh then ignores the server's
  close. All this also happens after a failed mirror run. After a refused password (OpenSSH keeps the session open
  and offers password again), a login that timed out and a refused SFTP session there is only the disconnect.
  Until 2026-12-22 the client left without waiting, so the server's close could reach a closed socket. CI on macOS
  saw the server's session end with `Connection reset by peer` (after the upload, so the files were complete).
- **Tests.** `crates/oh3-upload/tests/sftp.rs` runs both entry points against an in-process russh server with a
  russh-sftp handler over an in-memory tree with folders, files and symlinks (`tests/common/`, password login only,
  `posix-rename@openssh.com` offered or not, stalls on demand; its module comment lists where it answers as OpenSSH
  and where it is simpler), on `127.0.0.1` with a thread and runtime of its own; no sshd, no network beyond
  loopback. It takes the client's bytes off the socket at once (`read_ahead`), for the reset described under Close.

## Alternatives

- **ssh2 / libssh2:** a C library, and OpenSSL to build and sign on the Mac. Rejected for pure Rust with `ring`.
- **The system `sftp` binary:** it takes no password without an askpass helper or a TTY. Rejected.
- **FTP, FTPS or WebDAV:** plain FTP sends the password in the clear; SFTP needs no second protocol and checks the
  server's key. Rejected for now (an idea for later).
- **Trusting the first key silently:** an attacker on the first connection would be trusted for good. Rejected for an
  explicit "Schlüssel vertrauen".
- **Pasting the fingerprint from the provider:** safest, but most providers do not publish it where users find it.
  Rejected for showing it with a prompt to compare.
- **Uploading all files every time:** simple, but about 300 KB per run every 3 minutes of work. Rejected for the map.
- **Deleting the files on the old server on switch-off:** would remove files someone may still link to. Rejected.
- **Never storing the password** (asking at each start): the uploads at start and at exit could not run. Rejected.

## Consequences

- The app's first network code: `docs/safety.md` names the upload as the only network access, to the configured host
  only and only when switched on.
- russh must be kept current: its history has RustSec advisories, so its advisories are checked at each dependency
  update and a new one is a prompt update (there is no audit step in CI yet).
- The ad-hoc signed app gets a new code signature with each update, so macOS asks again for Keychain access after an
  update (a human todo).
- The upload map lives in memory only: after each start, all files go up once.
- Hermetic tests: the mirror run against `FakeRemote`, the transport against an in-process russh server, the password
  store against keyring-core's mock store; no test needs sshd or a Secret Service.
