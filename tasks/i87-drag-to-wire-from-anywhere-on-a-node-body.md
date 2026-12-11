---
n: 87
title: Drag-to-wire from anywhere on a node body
status: open
sev: un
src: backlog
kind: '[ui]'
area: Graph view (and bus topology)
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Drag-from-
handle works (xyflow `onConnect` is wired to `addEdgeToRegistry`),
but the user has to land on the small handle dots. Long-term,
dragging from a producer node anywhere onto a consumer (no need
to land on a handle) would be more discoverable.
