---
n: 110
title: '`list_dbc_content` ships the whole DBC tree over IPC'
status: open
sev: un
src: backlog
kind: '[cannet-gui]'
area: Packaging and naming
created: '2026-07-27'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The command serialises every loaded DBC's full message/signal
tree (~5 MB on the reference 5-DBC project), and the DBC panel
re-pulls all of it on every `dbc-changed` event and every bus/scope
edit ([`apps/gui/src/DatabasePanel.tsx`](../apps/gui/src/DatabasePanel.tsx)
`refreshContent`). The DBC-panel rework that surfaced this ruled it
explicitly out of scope — the layout cliff it was chasing was
DOM-side and is fixed — but the
payload is still the largest single round-trip in the app and the
panel still holds the whole tree in frontend state. If it bites,
page `list_dbc_content` the way the trace and signal views are paged
(host-side flatten + row window) rather than shipping the tree.
