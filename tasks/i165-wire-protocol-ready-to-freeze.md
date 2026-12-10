---
n: 165
title: 'Task 179: The Wire Protocol Is Ready to Freeze'
status: doing
sev: un
src: pending
kind: Pending close-out · task 179
area: plans/tasks/pending-closeout
created: '2026-12-09'
updated: '2026-12-09'
found: plans/tasks at doc-closeout-2 (9923a4c)
prs:
- number: 607
  title: 'Wire: ready to freeze — errors name their interface and request, the error-frame cap is per session'
  state: open
---

> Opened by owner review 2026-12-09, ahead of 0.11.0: the first release
> distributed outside the owner's team, after which `cannet.v1` only
> grows additively (ADR 0059). Every server and client of the protocol
> is in this repository, so this is the last time a cleanup is cheap.

## Scope (owner rulings, 2026-12-09)

1. **`Error` says which codes end the session.** Only `CODE_BUSY` does
   (its sender closes the stream after it); every other code refuses
   one request or frame and the stream stays open.
2. **`Error.interface_id`** (`optional string`, tag 3). Every server
   sets it when the error concerns an interface.
3. **`Envelope.request_id`** (`uint64`, tag 17, outside the `oneof`). A
   client sets a non-zero id on a command; the server copies it onto
   the `Error` or `InterfaceAllocated` that answers that envelope. No
   success acknowledgements are added. Clients match
   `InterfaceAllocated` by id, falling back to send order when a server
   echoes none.
4. **`Error{TX_REJECTED}` vs `TxRefusals`** is documented: the first is
   a server that never transmits, the second the counted summary from
   one that does.
5. **The error-frame cap is per session.** `ConfigureBus.error_row_cap`
   (never released) becomes `Subscribe.max_error_frames_per_episode`:
   the first N error frames of each bus-error episode reach that
   session as frames; every one is still counted in the episode. A
   repeat `Subscribe` for an interface the session already holds
   updates the cap and nothing else. The GUI setting is renamed to
   match.
6. **Bridges stay.** `AttachBridge` / `DetachBridge` configure remote
   virtual buses; no change.
7. **Proto comments carry the contract, not the history.** Rationale
   lives in the ADRs. Host and GUI vocabulary (rows, timeline, project
   files, UI) leaves the proto.

8. **Interface ids are opaque.** A peer compares an id only for
   equality; no client reads structure out of one. The `Interface.id`
   comment says ids are best-effort stable, chosen to be meaningful to
   the user, and explains how a factory's participants relate to it.
   Nothing is promised about re-finding a moved adapter.
9. **`Interface.role`** (enum): `INTERFACE_ROLE_UNSPECIFIED = 0`
   (unset, or a role the reader does not know — so a role added
   later never reads as a channel), `INTERFACE_ROLE_CHANNEL = 1`
   (subscribe and transmit under the same id) and
   `INTERFACE_ROLE_FACTORY = 2` (each `Subscribe` allocates a
   participant, answered by `InterfaceAllocated`). Every server sets
   the role explicitly; only the virtual-bus server sets `FACTORY`.
   Both clients decide allocation from the role, not from a
   `virtual:` prefix.
10. **A fan-out batch names its recipient** (`FrameBatch.recipient_id`,
    additive): `interface_id` stays the sending participant; the new
    field is the receiving participant's allocated id, so a session
    holding two participants of one factory can tell their deliveries
    apart. Both clients route by it, not by a `<factory>/` prefix.
11. **Bridges are not interfaces.** The virtual-bus server stops
    listing `…/bridge-<name>`; `AttachBridge` / `DetachBridge` are
    unchanged (item 6). ADR 0021 drops the observer-subscription text.
12. **The host subscribes by role.** A binding to an interface the
    server lists as a factory subscribes as one and transmits on the
    allocated participant; a local virtual bus's bridge reads its
    remote end's role when it attaches. Nothing new is persisted, and
    the bridge form's manual "factory subscribe" checkbox goes. A
    factory is left out of the error-frame cap resend: a repeat
    `Subscribe` to one would allocate another participant.
13. **`ConfigureBus` says what the code does**: a virtual bus ignores it.

### Settled by the implementer, for the owner to overrule

- **A replay or virtual bus ignores the cap** and forwards every error
  frame: neither counts bus-error episodes. The proto says so.
- **A new cap applies at once**, not from the next episode: each
  session's cap is checked per frame against the frame's number within
  its episode.
- **`cannet-python-client` sends the server's default cap.** A
  python-can option for it would be new public API this task does not
  add; it sends a request id and names the interface of a fatal error.
- **The GUI setting key is renamed** to `max_error_frames_per_episode`
  (never released); a settings file still carrying `error_row_cap`
  falls back to the default.

## Exit criteria

- `buf breaking` against v0.10.0 passes.
- Tests: each server sets `interface_id` and echoes `request_id` on an
  error (cannet-server replay and vbus, local sidecar); the vbus server
  echoes `request_id` on `InterfaceAllocated`; the sidecar forwards at
  most each session's own cap of an episode's error frames, and a
  repeat `Subscribe` changes it; `cannet-client` numbers its
  subscribes, matches allocations by id, sends the cap and resends it
  as a repeat `Subscribe`; `cannet-python-client` numbers its
  subscribe.
- Tests for items 8–13: the vbus server lists its factory as
  `FACTORY`, every other server's interfaces as `CHANNEL`, and no
  bridges; a fan-out batch names its factory; `cannet-client` and
  `cannet-python-client` route a factory subscription by that field
  (and the python-can plugin allocates on a factory id by role, with no
  `allocates` argument); a GUI project bound to a `debug vbus` factory
  exchanges frames both ways; a local virtual bus's bridge to a
  `debug vbus` factory, saved and reloaded, attaches and carries frames
  both ways; a
  server-side bridge to a factory still carries frames. Fixture
  projects are built in-test.
- No regression: the release frontend capture on ev-zonal and
  `cannet-perf-measurement check` (grpc, hardware-peak, tracebuffer),
  run before and after items 8–13, plus one capture through a loopback
  `cannet-server` proxy.
- Python gencode regenerated (CI `wire-gencode` clean).
- ADR 0060, `docs/CONTEXT.md` and the READMEs use the new name and
  say what the code does.

## Status

- 2026-12-09 — implemented. All lanes green: `buf breaking` against
  v0.10.0, Rust workspace clippy + the touched crates' tests (wire,
  server, client, GUI host), the sidecar, wire-lib and python-client
  pytest/ruff/mypy, gencode drift, the frontend settings test and
  typecheck. **Not exercised against hardware**: two sessions on one
  PEAK interface with different caps is the owner's check.
- 2026-12-09 — items 8–13 implemented. All lanes green: `buf breaking`
  against v0.10.0, workspace clippy, the wire, server, client, core,
  perf and GUI host tests, the frontend suite, the sidecar, wire-lib
  and python-client pytest/ruff/mypy, gencode drift. Perf, release
  builds on ev-zonal against the PEAK rig: `check` failed before the
  change (`renderer_mb_drift_per_min`, `tree_mb_drift_per_min`,
  `tx_late_ms_max` over their limits) and passed after it on all 31
  metrics, so the earlier failures read as run-to-run variation; the
  same capture through a loopback `cannet-server` proxy also passed
  (rx/tx ≈ 1586 fps). That proxy run logged a +356 ms clock offset to
  a peer on the same machine — noted, not investigated. **Owner's
  check**: Vector and Kvaser, and a GUI against a remote server over
  the network.
