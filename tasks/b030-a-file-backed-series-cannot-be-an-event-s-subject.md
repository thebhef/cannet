---
id: b030
n: 106
title: A file-backed series cannot be an event's subject
status: open
sev: un
src: backlog
kind: '[model]'
area: GUI chrome and cross-cutting
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(owner-review-queue 3.31, backlogged 2026-08-26): its `messageId` is
a channel-group index, so `EventSubject`'s structural form (ADR 0056)
has nothing true to say about it — Shift+click over only file-backed
rows names nothing. Closing it means a fourth referent kind, a model
change.
