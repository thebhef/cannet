---
n: 236
title: 'Task 67: Server Shutdown Hang and Logging Parity'
status: done
sev: un
src: history
kind: Task 67 · completed
area: Task history
released: v0.9.0
created: '2026-08-14'
updated: '2026-08-15'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0067-server-shutdown-and-logging.md @ 68252eb^
prs:
- number: 263
  title: 'docs(task67): root-cause the shutdown hang and the PCAN close warn'
  state: merged
  merged: '2026-08-15'
  planning: true
- number: 264
  title: 'feat(gui): hang up on every server when the app exits'
  state: merged
  merged: '2026-08-15'
- number: 265
  title: 'feat(sidecar): give the supervisor a bounded stop with a tree kill'
  state: merged
  merged: '2026-08-15'
- number: 266
  title: 'refactor(log): share the rolling log writer between both hosts'
  state: merged
  merged: '2026-08-15'
- number: 268
  title: 'docs(task67,task68): close out task 67, open task 68 clock awareness'
  state: merged
  merged: '2026-08-15'
  planning: true
---

Opened 2026-08-14.

Owner feedback from live use of the Task 41/42 server (2026-08-13).
Two legs: a shutdown defect (investigation-first) and logging parity
with the GUI host.

Removed from the roadmap on 2026-08-14 (`68252eb`); the task file was deleted on 2026-08-14 (`68252eb`) and lives in git history.

Last version: `plans/tasks/0067-server-shutdown-and-logging.md` at `68252eb^`
