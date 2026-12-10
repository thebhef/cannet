---
n: 117
title: The window hangs or stops rendering after sitting live — needs a reproduction
status: open
sev: un
src: backlog
area: Packaging and naming
created: '2026-08-05'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Observed while scrolling up in the by-ID trace panel
after the app had been live for a while. **RDP was present**, and a
remote-desktop compositor is a plausible participant in a WebView
repaint stall, so the first question is whether it reproduces in a
local session at all — that single observation decides whether this is
our bug. Parked here rather than scheduled because nobody can act on
it until someone reproduces it. Carried out of task 48.
