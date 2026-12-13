# 0001. Agent workflow: orchestrator, roles, docs as memory, red before green

- **Status:** Accepted
- **Date:** 2026-12-12

## Context

The app is built mostly by Claude Code agents under one human's direction. The setup is adapted from a previous
project (a Kotlin/JavaFX IDE) whose rules each came from an incident: vacuous tests under green builds, agents
reading all docs or none, unbounded polling shells, forgotten workarounds in real-app checks, Opus use creeping up.

## Decision

- The main session plans with the user, writes briefs, triages reviews, merges and runs the final gate and the
  real-app check. Implementation and research go to Sonnet subagents (`implementer`, `explorer`, `spiker`); every
  package and every main-session production fix is reviewed by the Opus `reviewer`.
- Docs are the memory: ADRs, feature pages and ideas, all listed in `docs/index.md`, which agents grep instead of
  reading `docs/`. `check-docs-index.sh` enforces the index after every edit below `docs/`.
- Rules are one line each in `.claude/rules/*.md`, scoped by `paths:`; the reasons live in ADRs and
  `docs/process-lessons.md`. One lesson lives in one place.
- Anything an agent can forget is done by a script or hook in `.claude/scripts/`.
- Tests are written red before green, on the lowest level that can show the behaviour; a mutation run over the diff
  checks the tests at the end of each package. The runs are bounded: one over the diff, reruns only over the files
  concerned, window tests once after the review; what no test reaches is a known gap in `.claude/mutants/gaps.tsv`
  (amended 2026-12-13, see `docs/process-lessons.md`).
- What the sandbox cannot show (macOS, packaging, signing) goes to `docs/todos/human-todos.md` and is never claimed.
- The agent commits finished steps on `master`; the user pushes.

## Consequences

Up-front cost in scripts and docs, kept small by adding pieces only when their need shows up (parallel-work scripts,
display pool, test audits come later). Every round report lists Sonnet/Opus counts and unverified items.
