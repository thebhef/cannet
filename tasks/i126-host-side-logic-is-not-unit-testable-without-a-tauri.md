---
n: 126
title: Host-side logic is not unit-testable without a Tauri app, and the mock runtime does not load on Windows
status: open
sev: un
src: backlog
kind: '[test]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-23'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Task 86 phase 3
recorded that `dbc_watcher::reload_one` cannot be unit-tested; task 27
phase 1 tried to close that by adding `tauri = { features = ["test"] }`
as a dev-dependency and probing `tauri::test::mock_app`, and the whole
`cannet-gui` lib test binary then failed to start —
`exit code: 0xc0000139, STATUS_ENTRYPOINT_NOT_FOUND`, before any test
ran. Not one test failing: the suite unable to load. Most likely a
missing DLL export, probably the WebView2 loader the `test` feature
links differently. Reverted.
**Owner ruling 2026-08-19: do not chase the mock runtime.** The
entanglement is the problem, not the harness — `reload_one`'s decision
logic (did it read, did it parse, is it still loaded, what changed) has
no Tauri in it, and is untestable only because the function reaches
`AppHandle` for `state()`, the `sys_*!` macros and event emission. The
expected resolution is **lifting the host-side model into its own
Tauri-free crate**, after which nothing under test needs a Tauri app to
exist and the mock runtime stops mattering. Revisit when that
extraction is scoped; a per-command seam (a pure core returning an
outcome, plus a thin shell mapping it to logs and events) is the
fallback if it does not happen. Two things ride on this: **task 27's
exit criterion 4** rests on the harness that does not exist, so
accepting or rejecting it is a judgement call rather than deferred
implementation; and [task 83](0083-cycle-follow-ups.md)'s
project-command test harness gap is the same complaint about different
commands, closed by the same extraction.
