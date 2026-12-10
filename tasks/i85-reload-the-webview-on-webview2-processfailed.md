---
n: 85
title: Reload the webview on WebView2 `ProcessFailed`
status: open
sev: un
src: backlog
kind: '[host]'
area: GUI chrome and cross-cutting
created: '2026-09-06'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The
precise signal for the black screen a renderer/GPU restart leaves
(six-day ll16 capture, 2026-09-15): hook `ICoreWebView2::
add_ProcessFailed` through `with_webview` and reload. Needs a direct
`webview2-com` dependency and `unsafe` COM calls — the same adoption
ruling task 82 owes — so it waits on that; task 143's heartbeat
watchdog covers the case meanwhile, and the user can reload by hand.
(Owner ruling 2026-09-15: backlog, not in scope.)
