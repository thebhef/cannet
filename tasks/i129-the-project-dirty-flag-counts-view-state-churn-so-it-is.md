---
n: 129
title: The project dirty flag counts view-state churn, so it is almost always set
status: open
sev: un
src: backlog
kind: '[gui]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-30'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Opening panels, moving columns, toggling filters
— all mark the project dirty, so the disk watch's silent-apply path
(clean + disconnected) is practically unreachable: every external
edit lands as the changed-on-disk notice, and the dirty marker
carries no signal about *document* changes. Wants a split between
view-state dirt and document dirt (or view churn excluded from the
flag) — task-112-adjacent, where view state and document state get
distinct owners. (Owner observation, 2026-08-30: "it pretty much
always is [dirty]".)
