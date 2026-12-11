---
n: 63
title: DBC panel table-tree rework
status: open
sev: un
src: backlog
kind: '[ui]'
area: DBC view
created: '2026-07-12'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The current per-signal detail
presentation isn't liked — rework the tree into more of a table
(hierarchy rows + aligned detail columns for factor/offset/range/
unit/comment, instead of the current detail rendering). Decided
during Task 20 spec grilling: the signal *value* column ships with
Task 20 on the existing tree; this item is the presentation rework
on top.
