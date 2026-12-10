---
n: 127
title: The light theme's warn wash is nearly invisible
status: open
sev: un
src: backlog
kind: '[ux]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-23'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

`--warn-surface-dim` (#fbf7e8) is ~4% off white, so a row tint that
reads instantly in dark mode is close to invisible in light. That
affects anywhere the app tints a row to mean something. Found while
prototyping the signal mapping panel
(task 89, retired to git history), but not scoped to it;
needs grooming before it becomes a task. (Owner, 2026-08-19.)
