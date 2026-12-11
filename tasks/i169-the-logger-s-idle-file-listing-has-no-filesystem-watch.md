---
n: 169
title: The logger's idle file listing has no filesystem watch
status: open
sev: un
src: backlog
kind: '[defect]'
area: GUI chrome and cross-cutting
created: '2026-10-08'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

—
it refreshes only on `loggers-changed`, so BLFs moved into the folder
by hand are never noticed until something else triggers a listing.
`notify` is adopted already (`dbc_watcher`, `project_watch`,
`rbs/watch` share one watcher). Detail: 0137 § Status log, 2026-09-22.
