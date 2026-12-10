---
n: 91
title: '`cannet-gui` disk-spill scratch: **two app instances open the same project''s cache and stomp it**'
status: done
sev: un
src: backlog
kind: '[bug]'
area: Host crates, wire, and sidecar
released: Unreleased
created: '2026-07-01'
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Nothing arbitrates exclusive
ownership of a cache directory. [ADR 0002
DS-7](../docs/adr/0002-disk-spill-store.md)'s `project_id` identity
gate decides what a launch *reloads*, but it does not stop a second
concurrent instance from opening the same dir and appending/clearing
into the same segment files as the first — mutual corruption (and a
second instance's capture silently destroys the first's reloadable
session). ADR 0042 §4 narrowed the blast radius: the scratch is no
longer one fixed `current/` dir but a per-project cache dir under the
app cache root, keyed by a uuid-v5 hash of the project directory, so
the collision is now specifically *two instances on the same project*.
Options: an OS advisory lock / lockfile in the cache dir taken at boot
(second instance falls back to a per-pid dir, or refuses, or runs
RAM-only), or a per-instance subdir keyed by pid with the identity
gate scanning siblings. Decide the contract (single-instance-wins vs.
multi-instance-isolated) when picking up.

## Status log

- 2026-12-10 — status audit: done — a project's cache directory is held exclusively for the session with an exclusive lock and holder record (0f54e7c, #524; `crates/cannet-spill/src/scratch_lock.rs`).
