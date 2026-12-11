---
n: 208
title: 'Task 35: View Navigation History, Undo/Redo, and Keyboard View Actions'
status: done
sev: un
src: history
kind: Task 35 · completed
area: Task history
released: v0.2.0
created: '2026-07-12'
updated: '2026-07-13'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0035-view-nav-undo-keyboard.md @ f59883d^
prs:
- number: 75
  title: add view undo/redo and some navigation commands
  state: merged
  merged: '2026-07-13'
---

Opened 2026-07-12.

Make moving between views and mutating the layout keyboard-driven and
reversible: a browser-style back/forward history over focused views,
undo/redo of view-state changes (reopen a closed view, undo a layout
move), and the missing tab/window chords. Absorbs the **undo/redo on
view-state changes** item from [Task 24](0024-cross-cutting-polish.md).

Builds on the command framework from ADR 0018 (`commands.ts` registry,
code-declared bindings, `keybindings.ts` dispatcher) — every action
below lands as a palette-visible command with a default binding, not an
ad-hoc key handler.

Removed from the roadmap on 2026-07-12 (`f59883d`); the task file was deleted on 2026-07-12 (`f59883d`) and lives in git history.

Last version: `plans/tasks/0035-view-nav-undo-keyboard.md` at `f59883d^`
