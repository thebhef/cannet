---
n: 45
title: Typed Tauri command bindings via `tauri-specta`
status: open
sev: un
src: backlog
kind: '[ci]'
area: CI / checks
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The
`invoke<T>(cmd, args)` signature types only the return value; `args`
is `unknown`, so a snake_case/camelCase wire-name mismatch between a
JS payload and the Rust struct's `#[serde(rename_all = ...)]` is a
silent runtime error (recent example: `TransmitPanel.tsx` sent
`bus_id` against a `camelCase` `TransmitRequest`, surfacing only as
Tauri's deserialization error string in the panel toolbar). Derive
`specta::Type` on each command's arg structs, run the build step to
emit a generated `commands.ts`, and call `commands.transmitFrame({
request: { busId: ... } })` from the frontend so `tsc` rejects the
wrong-case key. Evaluate properly (and land in
[technology-inventory.md](../plans/technology-inventory.md)) before adopting.
