---
n: 108
title: An MDF import reads "Done" while its signal fill is still running
status: open
sev: un
src: backlog
kind: '[cannet-gui]'
area: Packaging and naming
created: '2026-08-30'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

`import_mdf`'s pump emits `log-finished` at its own
end, but the file-backed signal fill (`fill_file_backed_signals`)
runs *after* that emit — on a signal-heavy file the UI presents a
finished capture while the host is still minutes into filling
caches, and Cancel in that window is inert (the cancelled check
happens before the fill starts, deliberately, so a cancelled import
skips it — but a *running* fill can no longer be stopped). Either
the fill moves ahead of the completion event, or the load state
gains a "filling signals" phase with the same Cancel. Noticed
2026-08-27 during the cancel-keeps-the-capture change.
