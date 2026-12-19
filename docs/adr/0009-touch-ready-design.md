# 0009. Touch-ready design: large text, 44-pt targets, sidebar navigation

- **Status:** Accepted
- Since 2026-12-16 the code calls a booking of this ADR a calendar entry (`CalendarEntry`).
- **Date:** 2026-12-13

## Context

Studio staff may run the app on a touchscreen (a convertible or a touch monitor at the front desk), not only with
mouse and keyboard. Apple's Human Interface Guidelines for iPad apps are the guide: hit areas of at least 44 × 44 pt,
17-pt body text, a sidebar for top-level navigation, page titles in large type. egui's defaults are built for the
mouse: about 13-pt body text (14 pt on screen), interactive widgets about 20 pt tall (`spacing.interact_size`
40 × 20), small button padding. Read in egui 0.38 (`style/spacing.rs`, `style/text_style.rs`), not measured on a
touch device.

## Decision

- **Sizes** live in `crates/oh3-ui/src/style.rs` (the calendar's and the app's own in `crates/oh3-calendar/src/style.rs`
  and `crates/oh3-app/src/style.rs`) and are applied once at startup to both themes by `style::apply` (main's creator
  closure; view tests use the same function through `app::test_harness`): body and button text 17 pt, large title
  (`TextStyle::Heading`) 28 pt, small text 13 pt, monospace 15 pt; `spacing.interact_size` 44 × 44, so every button,
  text field, combo box and checkbox row is at least 44 pt tall; button padding 14 × 8, item spacing 12 × 10, checkbox
  icons 22 pt.
- **Layout:** a sidebar on the left, fixed 280 pt wide, not resizable, scrolling vertically; the open page on the
  right with a margin of 24 pt left and right and 20 pt top and bottom (`style::CONTENT_MARGIN`). The sidebar's
  background is the panel colour moved 8 % toward the text colour (`style::sidebar_fill`): a shade lighter than the
  content in the dark theme, a shade darker in the light one; a 1-pt separator line divides them. Top-level rows are
  48 pt tall and span the sidebar, submenu rows are 44 pt tall and indented; long names are truncated with "…", never
  wrapped. The sidebar uses egui's solid scroll bar, which takes its own room right of the rows: the default floating
  one lies over the rows' right end and took the clicks meant for the chevrons (measured with kittest, 30 studios).
- **Accordion:** at most one submenu is open. A top-level label opens its page and expands its submenu (collapsing
  the other); a chevron at the right end of a row (own square hit area, as tall as the row: 48 × 48 pt) only toggles
  the submenu. The open page's row is highlighted with `visuals.selection`; a section row is highlighted only while
  the submenu holding the open page's row is collapsed. Navigation state is not persisted. Model:
  `oh3_core::Navigation`.
- **Accessibility of rows:** each row reports role Button, its label and whether it is selected as AccessKit
  `toggled`, as egui's own selectable widgets do (`WidgetInfo::selected`); egui 0.38 has no hook for AccessKit's
  `selected` or `expanded`, so the chevron's state is in its name ("… aufklappen" / "… zuklappen").
- **Page header:** every page starts with its title (28 pt, wrapping, AccessKit role Heading) on the left and its
  actions (Edit and Delete on a studio's page) right-aligned: `pages::header`.
- **Icons:** egui-phosphor (Regular), installed into the fonts at startup, for an SF-Symbols-like look. Every
  icon-only button carries a translated accessible name (`Response::widget_info` label), e.g. "Studios aufklappen".
- **Forms and confirmations:** forms open as sheets, destructive actions confirm in a dialog. Both are `egui::Modal`s
  (`crates/oh3-sheets/src/`): centred, over a dimmed backdrop that blocks the rest of the window. A click outside
  does not close them (it would lose typed text); Escape cancels. Sheet and dialog share one layout: the title, the
  body, and a right-aligned button row at the bottom (Cancel, then the action), buttons at least 128 x 44 pt and
  growing with their label. This replaces an iPad-style sheet header (Cancel, centred title, Save), because German
  titles collided with its buttons. The sheet is about 480 pt wide with an emphasised Save; the dialog names what is
  lost, has Cancel (emphasised, the default; no button has focus, so Enter does nothing) and Delete in the destructive
  red. Errors of a failed change show in a dismissible banner above the page header (`widgets/banner.rs`). See
  `features/studios.md`.
- **Inset-grouped list** (shared `widgets/ordered_list.rs`; the Studios page and the booking types tab): a rounded card
  in `style::sidebar_fill` holding 48-pt rows with 1-pt separators inset from the left; the row's name area is one
  button, trailing icon buttons are 44 x 44 pt (pencil, trash in the destructive red; a row without a page of its own,
  like a booking type, has a plain-text name, no button), the last row is an add row with a plus in the accent colour
  (`visuals.hyperlink_color`).
- **Table** (`widgets/table.rs`, see `ui-conventions.md`): a 44-pt header row over the list's card with its 48-pt rows,
  pencil and trash; cells have 8 pt of padding left and right, the sort caret follows its title after 4 pt.
- **Drag to reorder** (shared `widgets/ordered_list/drag.rs`): a row is moved only by its grip, six dots drawn
  like the row's pencil in a 44-pt-wide area at the row's right end, as tall as the row. The grip senses only drags
  (the drag starts on the press, no click delay; no Tab stop), so a press elsewhere in the row stays a tap and, on a
  touch screen, a drag there scrolls the page. While dragging, the row is dimmed in place (the hover highlight, its
  name weak) and a 2-pt line in the accent colour marks the drop place; Escape, a focus loss or a new press cancels.
  A page with grips uses egui's solid scroll bar, as the sidebar does: the floating one lies over the grips (measured
  with kittest, 40 studios). The solid bar is 6 pt wide with a 4 pt inner margin (egui's `ScrollStyle::solid()`), far below
  44 pt, so it is no touch target; it shows whenever the content overflows (egui 0.38 uses the dormant opacities only for
  floating bars). On a touch screen the page scrolls by dragging. Known limit.
- **Destructive red:** Delete buttons, the dialog's Delete and the error banner (fill, stroke, icon) use
  `style::destructive`, a hard-coded iOS-like system red with a dark value (#FF453A) and a light one (#FF3B30), chosen by
  `visuals.dark_mode`. egui's own `error_fg_color` is pure red, harsh and low-contrast on the dark grey buttons.

- **Exception, the calendar:** a month chip is 20 pt tall, a block's resize handles are at most 8 pt, and a block of
  15 or 30 minutes is short. They are no 44 × 44 pt targets; the larger target is the booking sheet that a click
  on them opens, or the day's cell in the month view, which is at least 44 pt. Known limit for touch.

- **A page that fills the window and scrolls where it must** (a booking's page, 2026-12-16): its calendar fills what is left
  of the window, but the day grid is at least 300 pt high (`style::MIN_DAY_VIEW`; with its header row: about 13 hours at their
  least height); below that the whole page scrolls, with the solid scroll bar. egui's inner
  scroll area keeps a wish to be in view to itself, so the calendar asks the page too when a block gains the focus. A page
  less than 823 pt wide has its actions in the row of the way back instead of the title's, and its paid checkbox under the
  status instead of beside it, so that the title keeps 200 pt.

## Consequences

- Less fits on a screen; the minimum window size (800 × 500) still holds the 280-pt sidebar and a page.
- Custom widgets (the sidebar rows, the colour swatches with their 44-pt hit areas) must report role, label and
  selected state to AccessKit themselves, or kittest and screen readers cannot see them.
- Colours, spacing and the look of the chevrons are verified only in the real app, in both themes; the feel on a
  touchscreen and the look on a Retina display only by a human.
