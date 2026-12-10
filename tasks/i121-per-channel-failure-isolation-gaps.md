---
n: 121
title: Per-channel failure isolation gaps
status: open
sev: un
src: backlog
kind: '[fix]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-06'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Sidecar
`_handle_subscribe` catches only `KeyError`/`OSError` — a
replacement driver letting `can.CanInitializationError` escape
kills the session, not the channel. Host-side,
`is_per_frame_error_code` treats `UNKNOWN_INTERFACE` as fatal, so
a server-side channel refusal can down sibling channels.
