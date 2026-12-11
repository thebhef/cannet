---
n: 74
title: View-chord interception on macOS / Linux webviews
status: open
sev: un
src: backlog
kind: '[test]'
area: GUI chrome and cross-cutting
created: '2026-07-12'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The
view keyboard actions are verified on Windows (WebView2 honours
`preventDefault` for its browser accelerators). Unverified elsewhere:
on macOS, Tauri's default app menu may claim `Cmd+W` before the
webview ever sees the keydown (fix would be removing/rebinding that
menu item), and `Ctrl+Tab` / `Mod+W` interception is untested in
WKWebView and WebKitGTK. If a mac/Linux user reports a dead chord,
this is the diagnosis; verify when hardware is in reach.
