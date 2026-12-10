---
id: b025
n: 101
title: The GUI's `servers.json` writer drops JSON keys it does not know
status: open
sev: un
src: backlog
kind: '[cleanup]'
area: GUI chrome and cross-cutting
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

on every write; the CLI writer preserves them. Bites the day
the store grows a field an older GUI build rewrites away. (0144 § Status
log.)
