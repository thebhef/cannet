---
n: 86
title: Bus-like graph topology layout
status: open
sev: un
src: backlog
kind: '[ui]'
area: Graph view (and bus topology)
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Same-lane stacking
(plot/trace sharing a row counter) is fixed, but the lane scheme
isn't the bus-rail layout the user wants — gateway at one end of
each bus, the bus running long horizontally, consumers branching
off alongside. Reach for a real auto-layout (dagre / elkjs) or a
hand-rolled "rail per bus" pass; today's `LANE_X`/`LANE_Y_OFFSET`
in [graphNodeLayout.ts](../apps/gui/src/graphNodeLayout.ts)
is a workable pipeline layout but doesn't read as a bus topology.
