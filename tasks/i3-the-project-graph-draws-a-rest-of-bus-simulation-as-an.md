---
n: 3
title: The Project Graph draws a rest-of-bus simulation as an empty white box
status: open
sev: lo
kind: Confirmed in code
area: GUI Project Graph panel
created: '2026-12-10'
updated: '2026-12-10'
found: 10 Dec 2026, screenshot capture; still holds at doc-closeout-2 (c09c27c)
---

### Cause
`apps/gui/src/projectGraph.ts` pushes a node for every element except colour maps, generators and loggers, so an RBS element becomes a node of kind `rbs`. `NODE_TYPES` in `apps/gui/src/ProjectGraphPanel.tsx` (line 763) has no `rbs` entry, so React Flow falls back to its default node, which has no label and the wrong styling. Seen with `examples/ev-demo`.

The node is also **unwired on purpose**: `projectGraph.ts` (about line 175) skips RBS edges because the buses an RBS transmits onto live in its `.cannet_rbs`, which the pure graph derivation can't see. So a renderer alone gives a labelled but floating node.

### Suggested fix
Either drop RBS elements from the graph the way generators and loggers are dropped (smaller), or add an `RbsNode` renderer matching the transmit node and have the host pass the RBS file's bus list into the graph inputs so it can be wired. A unit test that every kind the graph emits has an entry in `NODE_TYPES` would stop this recurring.
