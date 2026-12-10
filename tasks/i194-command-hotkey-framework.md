---
n: 194
title: 'Task 16: Command / Hotkey Framework'
status: done
sev: un
src: history
kind: Task 16 · completed
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0016-command-hotkey-framework.md @ 70bdb5e^
prs:
- number: 26
  title: 'task 16: model-owned element display names + elementLabel resolver'
  state: merged
  merged: '2026-06-10'
---

Opened 2026-06-10.

A generalised command + keybinding primitive that future tasks and
panels register on. Lifted forward from the original command-palette
work; what's left of that (specialised commands like
`goto.traceRow`, `goto.timeInTrace`, `set-visible-time-range`) stays
in **Task 19**. Reuses the fuzzy-search library Task 12 picked for
the DBC panel.

What lands:

- **Command registry.** Each command:
  `{id, label, category?, context?, run()}`. `context` is a
  predicate over a small typed context object
  (`focusedPanelKind`, `hasProjectOpen`, …); a missing `context`

…

Removed from the roadmap on 2026-06-10 (`70bdb5e`); the task file was deleted on 2026-06-10 (`70bdb5e`) and lives in git history.

Last version: `plans/tasks/0016-command-hotkey-framework.md` at `70bdb5e^`
