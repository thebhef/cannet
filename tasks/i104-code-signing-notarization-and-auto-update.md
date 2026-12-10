---
n: 104
title: Code signing, notarization, and auto-update
status: open
sev: un
src: backlog
kind: '[feat]'
area: Packaging and naming
created: '2026-07-12'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Deferred
from the distribution work (former Task 26) so the alpha isn't
blocked on procurement: macOS needs an Apple Developer Program
membership ($99/yr) + notarization; Windows an OV/EV cert or Azure
Trusted Signing — wiring is straightforward once the secrets exist
(`tauri-action` takes the signing env vars). Auto-update
(`tauri-plugin-updater`) additionally needs an update keypair and a
release feed; until then users download manually and click through
Gatekeeper/SmartScreen warnings.
