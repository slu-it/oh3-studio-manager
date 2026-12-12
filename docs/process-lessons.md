# Process lessons

The incidents behind agent-workflow rules. Kept for humans; agents read the rules, not this page.
Add a row whenever a rule, hook or script is added because something went wrong.

| Date | What happened | Rule / script that fixes it |
|---|---|---|
| 2026-12-12 | Inherited from the previous project: unbounded `until …; sleep` loops ran for hours after agents reported. | PreToolUse hook refuses sleep loops without `timeout`. |
| 2026-12-12 | Inherited: ~38% of reviews found a test that could not fail. | Red before green + `mutation-check.sh` over every package. |
| 2026-12-12 | Inherited: docs not linked from an index were never found by agents. | `check-docs-index.sh` as PostToolUse hook. |
| 2026-12-12 | Inherited: built-in Explore/Plan agents ran on the expensive model and ignored role files. | PreToolUse hook denies them. |
