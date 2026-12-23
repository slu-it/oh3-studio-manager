---
paths:
  - "crates/oh3-website/assets/**"
  - "crates/oh3-website/js-tests/**"
---

# Web page (the public calendars, ADR 0026)

- The page's JavaScript is tested with node through `verify.sh oh3-website` (`js-tests/`, run by `tests/js.rs`).
- Code that reads a time zone (JS dates, the visitor's clock) is tested in zones far from the sandbox's
  (`TZ=Europe/Berlin`) and CI's (UTC), one behind and one ahead of UTC: both give the same answers for local and UTC
  getters.
- Node tests do not see CSS: the look is checked in headless Chromium by the main session (`delegate` skill); subagents
  list what needs a look.
