---
name: feature
description: Plan a new feature with the user by asking until nothing is open, then build it with the delegate skill. Use when the user brings a feature idea or asks for new behaviour.
---

# Plan and build a feature

1. **Plan mode.** Nothing but the plan file changes until the user approves.
2. **Orient:** read `docs/ui-conventions.md` (and `docs/safety.md` if files, commands, data or secrets are
   involved); grep `docs/index.md` for the feature's words and read the matching ADRs and feature pages. Send wide
   code research to `explorer` and tool behaviour to `spiker` (a GUI spike gets a display from 93-99 that no brief
   uses).
3. **Suggest optional extras** when the request is open. Extras kept for later go to `docs/ideas/` (with an index
   row).
4. **A new rule** (what counts, what is marked) gets hand-worked examples in the Decisions for its awkward cases: two
   things ending together, one kind meeting another, the edges of a day or a range, and the mirror of each (one
   splitting into two, two joining into one). Work them before asking.
5. **Ask until nothing is open:** rounds of up to four questions, each with 2–4 concrete options, the recommended
   one first. Cover: behaviour and corner cases (empty, huge, invalid, concurrent, errors), layout and defaults,
   entry points, key bindings, persistence and migrations, German and English wording, platforms, naming, and what
   is out of scope. Don't ask what the code answers.
6. **Plan file sections:** Context; Decisions (every answer — this is the spec); Packages (sized per the delegate
   skill, each with model, files, test levels, docs; a package that adds crate-private API also uses it, or clippy's
   dead-code lint fails it); Interactions (which thread does what, who starts and
   stops background work, which package owns which migration and shared type); Order;
   Verification; Network (every host a download needs, asked once).
7. **After approval:** write a round note in memory (plan path, decisions, progress line with clock times per step).
   A resumed session checks `git log` first.
8. **Build** with the `delegate` skill. Report what was built, commits, Sonnet/Opus counts, Nits dropped, what was
   not verified, timings per package.
9. **Close the round:** lessons go where they belong (one-line rule in `.claude/rules/`, workflow step in a skill,
   role behaviour in `.claude/agents/`, the story in `docs/process-lessons.md` or the ADR); user checks go to
   `docs/todos/human-todos.md` (only what needs the Mac or the user's decision, added to its topic; behaviour the tests
   and the sandbox's app checks cover stays out, and so do release and update steps; update items the round
   changed); agent-side leftovers to an open-follow-ups memory note; delete the round note.
