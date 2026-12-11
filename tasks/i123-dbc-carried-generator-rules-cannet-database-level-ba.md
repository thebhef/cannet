---
n: 123
title: DBC-carried generator rules (`Cannet*` database-level `BA_`)
status: open
sev: un
src: backlog
kind: '[feat]'
area: Task 51–53 carry-forwards (2026-08-06)
created: '2026-08-11'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The shipped regex generators store their rules
project-side; the
DBC-carried form — so a BMS DBC ships its own `/Cell(\d+)/`
coloration to anyone who opens it — is deferred, not rejected.
Confirmed feasible with zero library work: `can-dbc` already
parses database-scope `BA_ "Name" "value";` into
`attribute_values_database`, which `parse.rs` never reads. Open
design point: encoding several rules in one STRING value (one
value per attribute name at database scope; ADR 0043 rules out
JSON-in-STRING). (Owner, task-56 grooming 2026-08-07.)
