---
n: 178
title: '`GridviewFilterBox` is bound to `useGridviewFilter`''s hook object'
status: open
sev: un
src: backlog
kind: '[gui]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-10-08'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(`.input`/`.setInput`, no `list` prop), so the Events panel's
tag filter (2026-10-03) had to rebuild the chip-field shape by hand
instead of reusing it. One shared filter-box component that takes
value/onChange and an optional datalist would remove the copy.
