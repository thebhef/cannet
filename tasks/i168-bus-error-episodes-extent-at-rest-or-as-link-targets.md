---
n: 168
title: 'Bus-error episodes: extent at rest, or as link targets'
status: open
sev: un
src: backlog
kind: '[idea]'
area: Plot panel
created: '2026-10-08'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

An
episode draws one marker at its first error; its extent (to the last
error) lights only on hover/select, and Link Events refuses it (the
notes store holds durable events only, ADR 0035/0060; episodes are not
exported — the error rows are). Owner, 2026-10-07: backlog for now.
Options when picked up: draw the extent always; or let `link_events`
accept an episode id it does not hold (ADR 0056 amendment). Detail:
0158 § Blockers, 2026-10-03.
