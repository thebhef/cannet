---
n: 59
title: '`signalCatalogContext.tsx`: the `dbc-changed` listener has the same attach-gap race `useHostMirror` was built to close (…'
status: open
sev: un
src: backlog
kind: '[bug]'
area: Plot panel
created: '2026-07-27'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

`signalCatalogContext.tsx`: the `dbc-changed` listener has the
same attach-gap race `useHostMirror` was built to close (a change
landing between the snapshot fetch and the async `listen()` attach is
lost) — inherited from the pre-consolidation panel code. Migrate the
provider onto `useHostMirror`, or add the post-listener refetch.
(2026-07-26 task-30 closeout review.)
