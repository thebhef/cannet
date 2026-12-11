---
n: 200
title: 'Task 24: Cross-Cutting Polish'
status: done
sev: un
src: history
kind: Task 24 · completed
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-07-12'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0024-cross-cutting-polish.md @ f59883d^
---

Opened 2026-06-10.

The remaining small UX and infrastructure items that don't deserve
their own task: the **trace virtualizer rework** (real windowed
virtualizer with a synthetic-height spacer vs. the current scaled
approach), the **auto-scroll re-pin race** under fast streams, the
**by-ID paused-snapshot tighten** (return latest of each id within
`[since, end)` rather than reading the global latest index), a
**GUI-wide dark "scope" restyle**, **dock / undock** a panel as a
separate OS window, a **global UI FPS / responsiveness readout**,
**`cannet-server` multi-client** support, the **plot vs trace divider

…

Removed from the roadmap on 2026-07-12 (`f59883d`); the task file was deleted on 2026-07-12 (`f59883d`) and lives in git history.

Last version: `plans/tasks/0024-cross-cutting-polish.md` at `f59883d^`
