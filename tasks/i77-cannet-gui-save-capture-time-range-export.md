---
n: 77
title: '`cannet-gui` Save Capture: **time-range export**'
status: done
sev: un
src: backlog
kind: '[feat]'
area: GUI chrome and cross-cutting
released: Unreleased
created: '2026-06-10'
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Phase 9's
Save Capture writes the entire session buffer to a `.blf`. Add the
ability to pick a start and end time (or start/end frame index) on
the Save Capture dialog so the user can export just a slice rather
than the whole capture. Cursor pairs in plot or trace panels are a
natural source for the range — "Save range as BLF…" alongside the
existing "Save Capture…" action. Frames outside the chosen range
are skipped; `GLOBAL_MARKER` and `EVENT_COMMENT` records whose
timestamps fall inside the range come along; the written
`FileStatistics.measurement_start_time` is the chosen start, not
the session start.

## Status log

- 2026-12-10 — status audit: done — the export dialog takes a time range — bounds, timeline, event ticks and presets including the plot's window (daf9c99, #469). A cursor pair as a range source was not built; the plot-window preset covers it.
