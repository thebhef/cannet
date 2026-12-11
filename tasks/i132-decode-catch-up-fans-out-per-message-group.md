---
n: 132
title: Decode catch-up fans out per message group
status: open
sev: un
src: backlog
kind: '[host/perf]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-09-23'
updated: '2026-09-23'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

A math
set over a wide pattern mints one cache per member and catch-up
scans the capture once per `(message, extended)` group — the
1000-member benchmark's cold build (~8 s over 125k frames, release)
is mostly this. A shared single scan across the batch's groups would
cut it roughly by the group count. (Found benchmarking task 135's
pattern-set fix, 2026-09-06.)
