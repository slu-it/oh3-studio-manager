---
name: ci-failure
description: Fix CI failures from report files the user dropped into tmp/ (JUnit XML, logs from the GitHub Actions artifacts). Use when the user mentions a failed CI run or new files in tmp/.
---

# Fix CI from report files

The CI uploads `test-reports-<os>` artifacts (nextest JUnit `junit.xml`, `junit-ui.xml`, and logs); the user
downloads them into `tmp/`.

1. **List** the failing tests per platform (`grep -rl '<failure' tmp --include='*.xml'`, then the `<testcase>` names and
   messages). Note for each whether it passes on the other platform and in the sandbox (`verify.sh -E 'test(=name)'`).
2. **Classify** each failure: test assumption (expects Linux behaviour), product bug, timing (a limit too tight for
   a slower runner), or flake (find the race; never retry it away). Read "Portability" in `docs/testing.md` first.
3. **Reproduce** the platform condition before fixing: fewer cores (`taskset -c 0`), load, a symlinked temp dir
   (macOS `/var` → `/private/var`), case-insensitive names, a smaller thread stack.
4. **Fix the cause**, never by raising a limit or adding a retry. One commit per cause, its test red first.
   Packaging or workflow failures: check the step's log, fix the script, run `shellcheck` and `packaging/test-packaging.sh` locally.
5. **Record** each new kind of cause as a line in the Portability section of `docs/testing.md`.
