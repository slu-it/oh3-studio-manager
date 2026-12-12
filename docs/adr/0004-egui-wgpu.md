# 0004. GUI toolkit: egui/eframe with the wgpu renderer

- **Status:** Accepted
- **Date:** 2026-12-12

## Context

The app is a business tool (forms, tables, later a calendar) built mostly by agents in a Linux sandbox without a
GPU, shipped on macOS arm64. The toolkit must be testable without a display. The user chose egui/eframe over Slint
and iced.

Measured in the sandbox (eframe 0.38, Debian trixie, Xvfb + openbox, Mesa 25.0.7), with `run-app.sh`:
- eframe 0.38's default renderer is wgpu. Under Xvfb, wgpu found two adapters (Vulkan llvmpipe/lavapipe, GL
  llvmpipe), picked Vulkan and rendered the window correctly in dark and light theme (screenshots checked).
- winit chose Wayland because the sandbox sets `WAYLAND_DISPLAY=wayland-0` without a compositor, and the app
  exited with `WaylandError(Bind(NotPresent))`. With `WAYLAND_DISPLAY` unset it uses X11.
- A warning `egui_system_font_provider: Failed to parse locale "C"` appears without `LANG`; harmless.

## Decision

- egui/eframe 0.38 with its default features: wgpu renderer (Metal on macOS, Vulkan/GL on Linux), X11 + Wayland,
  AccessKit, system fonts.
- Software rendering in the sandbox and CI: Mesa lavapipe (`mesa-vulkan-drivers`) or llvmpipe GL; scripts and the
  window test unset `WAYLAND_DISPLAY`.
- The theme follows the system. `OH3_THEME=dark|light` (exact lowercase) forces one, for the real-app check.

## Consequences

macOS rendering (Metal), Retina scaling and the native title bar are verified only by the user (human-todos).
If wgpu ever fails on a target, eframe's `glow` feature is the fallback, decided by a new ADR.
