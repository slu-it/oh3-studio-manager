# 0020. App icon

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

The packaged macOS app had no icon, so Finder and the Dock showed a generic one. At runtime eframe 0.38 makes it worse:
when the viewport has no icon, eframe's `native/epi_integration.rs:246-250` falls back to `load_default_egui_icon()`,
and on macOS its `native/app_icon.rs` passes that image to `NSApplication.setApplicationIconImage`, which overrides the
bundle icon while the app runs. On Linux it is the window icon. Without our own icon the Dock would show eframe's
white "e".

## Decision

- **Source:** the header logo of www.oh3-studios.de ("NEU LOGO WEISS - klein-1920w.png"; the 48x48 favicon was too
  small). Design: "OH3" between two edge-to-edge white rules (the logo's rules), the letters traced with potrace, on a
  charcoal gradient #3a3a3a to #141414 with a faint light edge (a flat #1c1c1c vanished on dark-mode backgrounds), on
  the macOS icon grid (824 px shape in 1024 px, transparent margin, shadow below).
- **The SVG master** `packaging/icon/AppIcon.svg` is the source. `packaging/icon/make-icons.sh` renders it with
  `rsvg-convert` and writes two outputs that are committed: `packaging/macos/AppIcon.icns` and
  `crates/oh3-app/assets/app-icon.png` (512x512 RGBA). Committed, because CI needs neither `rsvg-convert` nor
  `iconutil`.
- **Own icns writer** `packaging/icon/write-icns.py` (stdlib): PNG entries (icp4, icp5, ic07 to ic14) in a fixed order,
  no timestamps, so the output is byte-identical on every run and works on Linux.
- **Bundle:** `package-macos.sh` copies the icns to `Contents/Resources/AppIcon.icns`; `Info.plist` names it
  (`CFBundleIconFile` = `AppIcon`).
- **Runtime:** `main.rs` passes `app_icon::app_icon()` (the 512 px PNG, same art) to `ViewportBuilder::with_icon` on
  every platform.

## Consequences

- After any SVG change rerun `make-icons.sh` and commit both outputs. `test-packaging.sh` checks that the icns parses
  and that its 512 px entry equals the runtime PNG, so the two cannot drift apart.
- Legacy icns, no Icon Composer `.icon` / `Assets.car`: macOS 26 may draw the icon inside a grey squircle. The fallback
  is an asset catalog built with `actool` on the macOS runner (a later ADR). Looking at it on a Mac is in
  `docs/todos/human-todos.md`.
- On Linux the icon keeps its transparent margin, so it looks a little smaller than full-bleed icons; the tar.gz ships
  no `.desktop` or icon file.
