---
n: 214
title: 'Task 44: GUI Render & Idle Cost'
status: done
sev: un
src: history
kind: Task 44 · completed
area: Task history
released: v0.6.0
created: '2026-08-04'
updated: '2026-08-04'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0044-gui-render-and-idle-cost.md @ ab400d8^
prs:
- number: 128
  title: 'perf(plot): stop re-sampling on every trace-grew tick'
  state: merged
  merged: '2026-08-04'
- number: 129
  title: 'test(plot): characterise Fit Data over a parked window'
  state: merged
  merged: '2026-08-04'
- number: 130
  title: 'perf(plot): coalesce the follow-live slide to one frame per panel'
  state: merged
  merged: '2026-08-04'
- number: 131
  title: 'perf(signal-cache): decode one frame at a time without a Vec'
  state: merged
  merged: '2026-08-04'
- number: 142
  title: 'docs(perf): the expected-rate gate is a band, not a floor'
  state: merged
  merged: '2026-08-04'
  planning: true
---

Opened 2026-08-04.

The GUI does substantially more work per unit of displayed change than
it needs to, and it does not go quiet when nothing is happening. This
task is the systematic pass over that: find the always-dirty sources,
remove the redundant per-tick work, and give the render path an honest
cadence control instead of the fictional one that was just deleted.

It exists because a symptom kept resurfacing from different directions
— idle render churn at display rate, `PlotArea` rendering ~8× per
resample, a "max Hz" plot control that demonstrably did nothing — and a

…

Removed from the roadmap on 2026-08-04 (`ab400d8`); the task file was deleted on 2026-08-04 (`ab400d8`) and lives in git history.

Last version: `plans/tasks/0044-gui-render-and-idle-cost.md` at `ab400d8^`
