# Owner review queue

An index for the owner to walk when time allows — detail stays in the
task files' status logs; this points at it. A resolved item is
**deleted** (record the ruling in the task file first; git history
keeps the queue's copy). This file shrinks every time it is walked.

## 1. Behaviour changes needing a yes or no

- **New project now runs the seeded views from 0 in every case.** The
  trace windows moved to the host, and the host's clear (which New
  already runs) starts every window. Before, a New with no prior
  session left them stopped until the next connect, and the result
  raced two in-flight commands. Accept, or want New to leave them
  stopped? Detail: 0143 § Status log, 2026-11-14 phase 2.

- **A reload does not bring back four transient things**: an export's
  and a prior-capture restore's progress chips, a pending "project
  changed on disk" notice, and the last import's done / error notice
  (and its file name in the title). The work itself is unaffected.
  Each needs a small host fact; fold into a later task, or accept?
  Detail: 0143 § Blockers / side effects.

## 2. Fix on this stack (owner-ordered 2026-09-16)

Owner rulings 2026-10-07 (queue walk) — each ordered fixed on this stack:

- **160 phase 2: the virtual bus behaves like a physical bus** — the
  bridge carries the `Tx` frames it pulls from the far side instead of
  dropping them. "This obviously breaks our expected behavior. Needs to
  get fixed." (0121 § Blockers → 0160 § Status log, 2026-10-07.)
- **151 follow-on: the units collection relies on SI prefixes** — the
  owner sees `mV, V, kV, MV` listed as separate units in the Units
  section; one base unit with prefixes is wanted. (0151 § Status log,
  2026-10-07.) Needs grooming (task 149's library is the surface).
  Owner 2026-12-06: still not accepted. Still the case in the code that
  day: every unit a built-in spelling reads as gets its own row.
- **153: iterate on search/filtering** — works as the owner wants in the
  Database and trace views "but is slow, and maybe could yield some
  results early." The haystack change itself is kept. (0153 § Status
  log, 2026-10-07.) Needs grooming.
- **The ruff 0.16 uplift** — done 2026-10-19 on `fix-ruff-default-rules`
  (eb744f6b, above the stack): ruff's own default applies under the
  `>=0.16,<0.17` pin, 379 findings fixed, no `ignore`, no `noqa` (the
  41 catch-alls log their traceback instead; module loggers renamed
  `_log` → `_logger`). Delete on acceptance. (0136 §
  Post-completion notes.)
- **A failed manual send is reported** — done 2026-10-19 on
  `task160-failed-send-feedback` (fa96488d): a system-log warn row on a
  refused manual send, refused periodic batch, or failed Duplicate; a
  warning mark on the frame's row in the transmit panel until its next
  accepted send. Your check: send once on a frame whose bus is not
  connected. Delete on acceptance. (0160 § Status log.)
- **The closing window says it is writing the capture on every exit**,
  even when the project was opened from its cache and nothing was
  captured (owner, captured by hand). `closing.rs::run_shutdown` flushes
  unconditionally unless *Clear scratch cache on exit* is on; no
  "nothing changed since load" check exists. Not started.

## 3. Fix later

- **A PEAK channel in an ack storm hears everything 6–16 s late**
  (163 phase 9b, 2026-10-06, trials 4–12): ~80 k error frames queue in the
  PEAK driver during a pull, the rx pump reads ~2.5 k/s, so the channel's
  delivery runs behind wall clock by the backlog until it drains. ADR
  0060 capped error *rows*, not frames *read*. Candidate: the Vector
  precedent at the driver — `PCAN_ALLOW_ERROR_FRAMES` off once an episode
  passes the row cap, on again when the controller leaves passive/bus-off.
  Awaits the owner: groom as a 163 phase, or a later task.

- **A reopen does not reset the published state** (bus-off backstop and
  queue-full reopen alike): a stale error-passive stays shown until the
  fresh channel's first poll (0161, 2026-10-04).

- **Possible flaky test** — `PlotPanel.dom` "moves the crosshair and
  places a cursor without one series repaint" failed once in a scoped
  run during 166 phase 2 (2026-10-14) and passed on re-run with no
  related change; two full-suite runs the same day were green. Not
  investigated. Awaits the owner: chase it (repeat-run under load) or
  watch.

## 4. Finished tasks awaiting acceptance

Grouped by area. Each entry lists what to look for when checking it, or
points at the task file that does. Tasks 84, 131, 143 and 174–177 are
on the open stack beneath `doc-closeout-2`; the rest are on `main`.

### Plot

- **Task 131 — Follow + Fit** (`follow-and-fit`).
  - Follow + Fit on with a trace running: the left edge stays on the
    first sample and the right edge follows the live edge.
  - The chip, the `g` binding, and the `f` / `l` hand-offs; Follow on
    its own behaves as before.
  - Not exercised on a live bus by the implementer (0131 § Status).
- **Task 174 — plots fetch only what they draw**
  (`plots-fetch-only-what-they-draw`).
  - A hidden or solo-masked signal is not fetched; un-hiding one on a
    stopped capture draws it without a pan or zoom.
  - Owner, live: a fresh launch restores the capture with the
    576-signal plots open and the renderer survives.
- **Task 176 — decimated plots share their columns**
  (`decimated-plots-share-their-columns`).
  - Owner, live: the "all groups" view with all 576 signals draws
    without hanging the renderer.

### Project and startup

- **Task 168 — duplicate a project element** (#568 → #569).
  - Project panel → element row → Duplicate: a copy named
    `<original> (copy)` right after the original; one undo removes it.
  - Edit the copy: the original does not change, plot areas included.
  - Duplicate a transmit element: each owns its frames; remove one,
    the other's frames stay.
  - A Duplicate that fails warns in the system log and marks the frame
    (#573).
  - The Duplicate button draws a copy icon (two overlapping sheets),
    not the plus (`duplicate-copy-icon`): the change owed from the
    2026-12-06 walk.
- **Task 148 — connect with a bus set to no interface**
  (`task148-no-interface-binding`).
  - The bus interface combo offers "— no interface —"; it survives
    save and reopen.
  - Two buses, one bound and one no-interface: connect works; the
    bound bus goes live, the other reads "unbound"; the chip reads
    `1 / 1` and names the no-interface bus in its tooltip.
  - A bus with no interface row at all is still refused with the
    existing message.
  - All buses no-interface: no connect action, with the reason shown.
  - Older project files open unchanged.
  - Owner 2026-12-06: "I haven't seen this one work." Hands-on check
    owed.
- **Task 143 — a webview reload rejoins the running session**
  (`task143-all-data` → `task143-rejoin`).
  - Connected, a logger writing, a periodic transmit running, one view
    paused and one stopped: reload, and nothing changes.
  - A reload with unsaved edits keeps them and stays dirty.
  - Two yes/no questions: § 1. Phase 5 (one reload per stalled
    heartbeat) is still open (0143 § Exit criteria).
- **Task 175 — the host outlives a dead renderer**
  (`the-host-outlives-a-dead-renderer`).
  - Windows, live: kill the renderer process of a running cannet — the
    window reloads into the same session.
  - Close a window whose renderer is dead: a clean exit, the capture
    written.
- **Task 177 — a capture imported into an unsaved project gets a
  temporary project** (`temporary-project-on-import`).
  - Import a capture with a never-saved project open, close, relaunch:
    the trace, the virtual buses, the bus assignments and the capture's
    databases return.
  - A project you saved yourself is left alone; the capture lands in
    it.
  - Four implementer defaults to overrule or keep: 0177 § Design.

### Capture import

- **Task 84 — DBCs embedded in an MF4** (`mdf-attachment-channels` →
  `mdf-multibus-fixtures`).
  - Import an MF4 that attaches DBCs: the channel-mapping dialog lists
    them with a checkbox per bus, pre-ticked where the file links the
    database from that bus's frame group.
  - After the import the frames decode; the Project panel and the
    Database view mark each database as from the capture.
  - Relaunch: the databases and their bus assignments return with the
    capture. Importing another MF4 keeps them, replacing only a
    same-named attachment.
  - Not exercised in the app by the implementer.

### Clients and wire protocol

- **Task 136 — python-can cannet client** (`task136-core-bus` →
  `task136-clock-detect`).
  - `can.Bus(interface="cannet", server=..., channel=...)` against a
    trusted server: recv, iteration, Listener/Notifier, send, shutdown
    and state work.
  - Timestamps are corrected to the client's clock; a server that
    answers no probes falls back to raw stamps without blocking.
  - `can.detect_available_configs()` lists one config per interface
    per reachable trusted server.
  - TLS: a pinned connect works; a wrong pin is refused at the
    handshake (test landed 2026-10-02).
- **Task 144 — cannet-client CLI** (`task144-client-cli`).
  - `cannet-client list`: browse and trust store merged, trust state
    and presence per row; a known but silent server still appears.
  - `cannet-client connect`: all four paths with their prompts; a pin
    mismatch is refused; success is verified with an authenticated
    RPC; the GUI reads the stored entry unchanged. A pinned server
    that is down is refused (confirmed 2026-09-21).
  - `cannet-client forget` removes the entry; the next connect is
    trust-on-first-use again.
- **Task 145 — an explicit wire protocol version**
  (`task145-server-info`, ADR amending 0051).
  - `ServerInfo` answers on both servers with no token: packages
    served, build version, instance name.
  - Rust client, GUI, python client and CLI each refuse a server that
    does not serve `cannet.v1` with "serves <pkgs>; this client speaks
    cannet.v1"; the GUI no longer retries an UNIMPLEMENTED.
  - The Servers section greys out a row whose `proto=` lacks
    `cannet.v1` before any connect; `cannet-client list` shows a
    protocol column.
  - Against a server older than `ServerInfo`: the GUI says the server
    is older than the client, not that the token was refused; the
    server logs connections and refusals (#576).
  - Lockfile re-lock owed (§ 5).
  - Owner 2026-12-06: not yet accepted — the specs get a read first;
    from here on any change must be purely additive, never breaking.

### Never listed here before

Found 2026-12-06 in `pending-closeout/` with no queue entry. Each task
file's exit criteria say what to check.

- **Task 141 — bench rework** (0141 § Exit criteria).
- **Task 149 — every unit the library has** (0149 § Exit criteria
  verdicts; accepted with follow-ups 2026-09-22, phase 3 since).
- **Task 150 — the project caches list names projects** (0150 § Exit
  criteria verdicts; accepted with follow-ups 2026-09-22, phase 3
  since).
- **Task 154 — colour a selection at once** (0154 § Exit criteria
  verdicts).
- **Task 160 — only the wire writes data** (0160 § Exit criteria;
  phase 2 is § 2 above).

## 5. Housekeeping owed at close-out

- Perf reports at the tip (2026-10-03, `60ee06cf`, four 60 s ev-zonal
  captures in `docs/performance-measurements/frontend/`): warm runs
  green on all 31 gated metrics; `tx_late_ms_max` sits at 33–59 ms vs
  a 15 ms stored baseline, but the same-day `main` control reads 31–35,
  so it is the machine, not the stack. Fold into `baseline.json` or
  delete at close-out; never promote without the owner.
- Perf reports at the new tip (2026-10-03, `e04f9087`, four 60 s
  ev-zonal captures, same files): all 31 gated metrics green on all
  four. Two shifts worth reading, both from 121 (the wire writes the
  Tx row): `tx_late_ms_max` **fell** 33–72 → 4–5 ms and `flush_ms_max`
  13–65 → 8 ms (the scheduler thread no longer appends a row per
  frame); `lag_ms_max` **rose** 2–6 → 7–17 ms warm (limit 40.8) and the
  host now ingests twice the frames (`hardware-peak ingest_fps`
  999 → 1999: each transmit comes back as an echo row). Memory flat
  (host 65 MB, renderer ~325 MB, tree ~750 MB). `tx_fps` 1603–1606
  measured from echoes — the PEAK echo arrives at full rate. Below the
  owner's stop threshold (not >10 ms across all runs); recorded, not
  acted on.

- Perf series review + baseline fold-in (owner ruling 2026-09-06:
  collect during the campaign, never gate; judge the series at
  close-out). Watch `tx_late_ms_max` in that read: it straddles its
  55.7 ms limit on an unchanged 139-6 build (six runs, 9.5–85 ms)
  the diff can't reach.
- **Review the tiered-verification scheme** (owner, 2026-09-06): the
  `implement-phase` § 3 rewrite — scoped per-phase checks, full
  matrix once per task — gets reviewed at this campaign's close-out:
  did anything slip through a scoped phase to the task-final run, and
  is the tier split right?
- **Re-apply the parked ev-zonal layout autosave** on the stack tip:
  `git apply <scratchpad>/ev-zonal-autosave.patch` (a full copy of the
  file is beside it). Overseer holds the path; it is the owner's
  undispositioned edit, not part of any branch.
- **Re-lock the sidecar and client lockfiles** after the `grpcio-tools`
  pin (0145): `servers/cannet-local-sidecar/uv.lock` and
  `clients/cannet-python-client/uv.lock` still carry the wire package's
  old `>=1.80` `requires-dist`; a plain `uv run` re-locks the sidecar
  one (one line). Belongs on `task136-core-bus` as an amend + restack;
  CI's `uv sync --frozen` does not catch it. Patch parked in the
  overseer's scratchpad.
- **Dispose of the tip perf report**
  `docs/performance-measurements/frontend/2026-09-20-25ffdf9e-feedback-tip-run1.json`
  (fold into the series review above or delete).
- **0146's phase-4 status log** carries the tip perf reading
  (uncommitted edit on the tip, for the close-out planning commit).

