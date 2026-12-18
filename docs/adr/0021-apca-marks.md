# 0021. Marks on a fill by APCA contrast

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

`studio_colors::contrast_mark` picked black or white by the WCAG 2 contrast ratio (ADR 0012). That ratio overrates dark
text on saturated mid-tones: it picked black on all eight studio colours, and black text on the blue blocks was hard to
read. APCA (the lightness contrast of the WCAG 3 draft, version 0.0.98G-4g) models perceived contrast better there.
Lc of black / white text on the palette's light fills, computed with the formula in `studio_colors::apca_lc`:

| fill | black | white |
|---|---|---|
| red | 43 | 67 |
| blue | 38 | 72 |
| purple | 36 | 73 |
| pink | 39 | 70 |
| teal (light) | 54 | 55 |

WCAG 2 picked black on every one of them. `apca_lc` reproduces the reference implementation's values (apca-w3 0.1.9
README: #888888 on white 63.056, white on #888888 -68.541, black on white 106.04, white on black -107.88), pinned in a test.
The prototype `tmp/calendar-text-colours.html` (not versioned) was the mockup the ui rule asks for; the table above is its evidence.

## Decision

- `contrast_mark(fill)` is black when |Lc(black on fill)| >= |Lc(white on fill)|, else white. No bias, no other
  constant. It holds everywhere the function is used: block text, month chips, time tags, the cancelled and behind
  looks, the colour picker's check, the staffing tape's stripes, the grey type swatch's mark.
- Result: white on red, blue, purple and pink in both themes and on teal in the light theme (white 55.0 against black
  54.1); black on orange, yellow, green in both themes and on teal in the dark theme.
- WCAG 2 stays for the 3:1 uses: `block::greyed_mark` and the staffing tape's 3:1 test. `contrast_ratio` and
  `relative_luminance` remain for them.

## Consequences

- The staffing stripes change: amber light white (was black), amber dark black, red light white, red dark white (was
  black). The grey type swatch's mark and its pattern colour follow: white (was black).
- The lowest |Lc| of any own block look (fill and pattern, both themes) is 55.0, teal full in the light theme. The tests
  require |Lc| 50 for small text.
- A new palette colour must reach |Lc| 50 with the mark `contrast_mark` picks (ADR 0012's recipe checks it).
- Black and white tie nowhere on the greys (closest 0.07 Lc, at grey 163), so `>=` only fixes what a tie would do.
