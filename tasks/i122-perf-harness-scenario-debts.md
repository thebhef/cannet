---
n: 122
title: Perf-harness scenario debts
status: open
sev: un
src: backlog
kind: '[chore]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-06'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The startup splash now
covers the first ≥5 s of every ADR-0031 run; the chrono trace is
hidden behind the by-ID tab in the stock gate scenario (a
chrono-visible variant exists from the task-51 heap work).
Added 2026-08-14 (task-63 phase 6): the `scrub` warm-up's 93×
zoom-in lands the plot at a ~0.05 s window on self-driving
captures, so **no committed capture has ever measured the plot at
a realistic follow window** (the follow-window defect is fixed;
this is purely the scenario's zoom target). Fixing the warm-up
changes the workload and therefore requires a deliberate
re-baseline in the same change.
Changing the gate scenario is a baseline decision — take it
deliberately.
Owner note 2026-08-16 on how to measure the wide-window regime
without hours of wall clock (the 5400 s live run this grew out of
measured longtask 95 ms/s / jank 0.44 vs ~0 at a 10 s window —
superlinear somewhere past 300 s): **generate a BLF spanning hours
of timestamps and import it** — the window-width cost is a property
of the data's span, not elapsed time, so import + Fit Data
reproduces it in minutes. For the live-edge half, seed with the
generated file and attach the vbus rig for a short live tail; only
real-time *currency* measurements need real elapsed time.
