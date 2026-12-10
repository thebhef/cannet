---
id: b017
n: 93
title: '`signalCatalogContext.tsx`: the `dbc-changed` listener has the same attach-gap race `useHostMirror` was built to close (…'
status: open
sev: un
src: backlog
kind: '[bug]'
area: Plot panel
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

`signalCatalogContext.tsx`: the `dbc-changed` listener has the
same attach-gap race `useHostMirror` was built to close (a change
landing between the snapshot fetch and the async `listen()` attach is
lost) — inherited from the pre-consolidation panel code. Migrate the
provider onto `useHostMirror`, or add the post-listener refetch.
(2026-07-26 task-30 closeout review.)
