---
n: 73
title: Persist the ephemeral view state that still isn't persisted
status: open
sev: un
src: backlog
kind: '[feat]'
area: GUI chrome and cross-cutting
created: '2026-08-11'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

A reopened session restores the capture and its origin
(ADR 0002 DS-7 + ADR 0024) but not *where each view was looking*.
Part of this has since closed by another route: a plot panel's
`followLive`, cursor mode and cursor placements, and a trace panel's
`autoScroll` all ride the element's `PanelViewConfig` and come back
with the project. What is still lost on reopen is the **plot
x-window** (`winStart` / `winEnd` are not in the panel's `persist`
call) and every view's **scroll offset** (no `scrollTop` anywhere in
the project types), so a reopened session lands at the live tail
rather than where you left it. Decide what to snapshot and where it
rides (scratch alongside `session_start_ns`, or the project file).
Surfaced during the plot window-start-origin fix (ADR 0024).
