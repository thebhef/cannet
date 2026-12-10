---
n: 58
title: '`cannet-gui` `PlotPanel.tsx`: **cursor A/B marker chips and the x-axis intermittently don''t render**'
status: open
sev: un
src: backlog
kind: '[bug]'
area: Plot panel
created: '2026-07-25'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Reachable state where the
cursor marker titles/text disappear, and possibly where the x-axis
itself stops drawing. Not yet reproduced deterministically; likely a
draw-hook / rebuild timing window in `PlotArea.tsx`'s uPlot
create/destroy path. Capture the repro before fixing. (Task 32 QA.)
