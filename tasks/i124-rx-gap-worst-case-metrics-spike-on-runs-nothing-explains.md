---
n: 124
title: '`rx_gap_*` worst-case metrics spike on runs nothing explains'
status: open
sev: un
src: backlog
kind: '[perf]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-23'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Two sightings, both on builds whose diff cannot touch the
ingest path. **(1)** Task 88 phase 2's *control* build — GUI byte-identical
to the previous phase, the commit touched only the perf crate —
`rx_gap_short_frac_worst` read **0.194** against a 0.166 limit on run
1 of 4, with 0.0007 / 0.0002 / 0.0017 on the rest. **(2)** Task 89
phase 4, run 3 of **12**: `rx_gap_short_frac_worst` **0.236** and
`rx_gap_p95_ratio_worst` **3.307** (limits 0.166 / 2.898); the other
eleven runs passed all 213 metrics. Run 3 was the only run of twelve
with tx below 1600 (1530.6) while its rx was second-highest, which
reads as a transmit-side stutter rather than a receive regression;
runs 4–12 were nine consecutive clean runs. The decisive control — a
parent-commit capture — was not run, because it needs a branch switch
and the phase agent was barred from switching branches mid-phase.

Recorded under
[ADR 0031](../docs/adr/0031-gui-performance-automation-self-driving.md)'s
unreproducible-outlier rule (owner, 2026-08-20): documented, not
chased. No baseline promoted, no limit widened in either case.
**Add further sightings to this entry rather than opening a new one**
— the signal worth having is the rate, and two in eight gated phases
is already worth knowing. Note this family is also the one whose
*estimator* is questionable: these are worst-of-N statistics whose
within-build spread exceeds their between-build differences.
