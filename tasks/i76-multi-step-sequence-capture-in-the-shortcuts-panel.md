---
n: 76
title: Multi-step sequence capture in the shortcuts panel
status: open
sev: un
src: backlog
kind: '[feat]'
area: GUI chrome and cross-cutting
created: '2026-07-12'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The
keybinding framework parses and dispatches sequence chords (e.g.
`g r`), and `DEFAULT_BINDINGS` may declare them, but the shortcuts
panel's chord capture (ADR 0018 / `ShortcutsPanel.tsx`) records only a
single step — a user can't bind a sequence from the UI. Extend capture
to buffer multiple steps (with a visible in-progress hint and a commit
key). Deferred from the shortcuts-editor work.
