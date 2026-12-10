---
id: b056
n: 132
title: '`cannet-gui` disk-spill eviction (task 0018 Step 6): **pin note-bearing regions against eviction**'
status: open
sev: un
src: backlog
kind: '[idea]'
area: Host crates, wire, and sidecar
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The windowed-ring cap drops the
oldest frames purely by age; a section the user annotated with a note is
evicted like any other. Preserve a window around each user note — don't
drop segments within `±N` seconds of a note's timestamp — so the frames a
marker refers to survive even as older unannotated history is trimmed.
Needs the eviction mark computation to consult the (timestamp-keyed) note
set and skip / fragment the trimmed range around pinned spans; the mark
stops being a single monotonic floor (it becomes a set of live ranges),
so weigh that complexity against the benefit. Deferred from Step 6 — the
base cap evicts by age only; notes are kept but may dangle below the floor.
