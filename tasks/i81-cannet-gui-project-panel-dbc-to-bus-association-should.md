---
n: 81
title: '`cannet-gui` project panel: **DBC-to-bus association should read as an include list**'
status: done
sev: un
src: backlog
kind: '[ui]'
area: GUI chrome and cross-cutting
released: v0.10.0
created: '2026-06-10'
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Today an empty `DbcRef.buses` means "all
buses" — the row shows "all buses" with no checkboxes ticked, which
reads as "this DBC is assigned to nothing." Surface it as an
explicit include list (all checkboxes ticked = all buses; tick a
subset to scope down; untick all = decode for no bus). Note: this
is specific to DBC scoping; it does **not** imply changing the
other surfaces that default to "every bus" via a wildcard
(sink/source selectors, transmit fan-out, etc.).

## Status log

- 2026-12-10 — status audit: done — an empty `DbcRef.buses` means assigned to nothing; per-bus checkboxes, and an unassigned row reads 'no bus:' (c635067; `ProjectPanel.databases.dom.test.tsx`).
