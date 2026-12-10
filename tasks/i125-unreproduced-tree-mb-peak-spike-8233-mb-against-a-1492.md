---
n: 125
title: 'Unreproduced `tree_mb_peak` spike: 8233 MB against a 1492 MB limit'
status: open
sev: un
src: backlog
kind: '[perf]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-23'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Seen once, on task 88 phase 6's first ADR-0031 gate — a phase
whose only change was consolidating three colour swatches into one
presentational component. That run's `host_mb` and `webview_mb` were
ordinary; two immediate re-captures on the same unmodified binary read
710.9 and 719.8 MB; phases 3–5's first-runs were all ordinary, which
falsifies a "first run after a build" explanation. Six later runs
across task 88 phase 6, task 90 phases 1–2 and task 89 phases 1–3 have
read 705–768 MB, so it has not recurred. Either a real spike nobody
has a mechanism for, or a bad read. Recorded under
[ADR 0031](../docs/adr/0031-gui-performance-automation-self-driving.md)'s
unreproducible-outlier rule (owner, 2026-08-20). **Add sightings to
this entry rather than opening a new one** — the useful signal is
whether it recurs.

**Sighting 2 (task 89 phase 5, 2026-08-20): 982.2 MB**, run 2 of four,
with the other three at 724.5 / 732.6 / 729.7 on the same build. Well
under the 1492 limit so the gate passed, and nothing like the 8233 MB
reading — but it is 35% above the band the other three sit in, and
above the 705–768 range every prior phase produced. Reported, not
chased. Worth noting the shape now differs between the two sightings:
one implausible spike and one merely elevated run, which may or may
not be the same phenomenon.
