---
n: 70
title: UI density / type scale
status: open
sev: un
src: backlog
kind: '[feat]'
area: GUI chrome and cross-cutting
created: '2026-08-06'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Task 45 Stage 5 listed "theme
and density (dark-only, fixed type scale)" as one item; the theme
half shipped (the dark / light / lighthk theme menu, 2026-08).
Density stays here — it fails for its own reason:
- **A type scale would break the virtualised views.** The rem side
  looks cheap — ~595 rem lengths against ~307 px, most of them 1–4 px
  borders and radii — but the scroll geometry is px in JavaScript:
  `traceViewport.ROW_HEIGHT` (22) drives the trace and signal
  viewports, `SystemMessagesPanel` and `dbcPanelViewport` carry their
  own, and every one of them converts scroll offsets to row indices.
  Grow the rendered rows without those constants and rows overlap,
  scroll extents lie, and the index maths goes wrong. Column widths
  are px integers too — persisted in projects *and* in the
  `trace_columns` / `signal_columns` settings — so text would grow
  inside fixed columns, and `PlotArea.tsx` hard-codes its canvas
  font. Threading a scale through all of that is a design-system
  change.
