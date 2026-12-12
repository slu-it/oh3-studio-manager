---
paths:
  - "crates/**/*.rs"
  - "packaging/**"
---

# Safety (details: docs/safety.md)

- Never overwrite or lose a user file silently; replacing writes a temp file plus an atomic rename.
- Never open a database whose schema is newer than the app knows; migrations run in one transaction.
- Destructive actions ask first, name what is lost, default to Cancel. Reversible actions don't ask.
- Commands take argument lists, never shell strings; run with a timeout, never on the UI thread.
- No network access unless an ADR decided it. Secrets are never logged.
- Untrusted input is parsed with read limits and tested with hostile input.
