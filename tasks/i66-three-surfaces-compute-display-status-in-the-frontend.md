---
n: 66
title: Three surfaces compute display status in the frontend
status: open
sev: un
src: backlog
kind: '[arch]'
area: GUI chrome and cross-cutting
created: '2026-08-27'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(owner-review-queue 3.47, backlogged 2026-08-26): the view-signals
attention count, the RBS button badge re-running `rbsSignalsFilter`,
and client-side sorting of the RBS grid. Owner's skepticism recorded:
*"the signal mapping and sorting feel defensibly frontend/display
concerns. RBS maybe not as much, but it's also more of an online
check than a report."* Note: task 112's registry answers the
attention count host-side anyway (it names paging the panel as an
exit criterion), so revisit this after 112 lands.
