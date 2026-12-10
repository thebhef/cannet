# Technology Inventory

Running list of third-party libraries, standard protocols, file formats, and
hardware/driver dependencies that the application takes on as it grows. Each
entry should record what it's used for, where it's introduced (which phase),
and the license / platform constraints we need to be aware of.

## Conventions

- Add an entry when a dependency is first proposed, even if not yet committed.
  Mark status as `proposed`, `adopted`, or `rejected`.
- Prefer libraries that are cross-platform (Windows / macOS / Linux) and have
  permissive licenses unless we have a strong reason otherwise.
- For protocols / file formats, link to the spec (or note the version we target)
  so we don't drift between implementations.

## Categories

### GUI / Application Framework

- **Tauri 2** / **React 18 + Vite + TypeScript** — `adopted` in
  Phase 1. Tauri Rust host + system WebView; React/TS/Vite frontend
  inside the WebView. See [`../docs/adr/0003-tauri-shell-react-frontend.md`](../docs/adr/0003-tauri-shell-react-frontend.md).
- **`dockview`** (v6, MIT) — `adopted` in Phase 3 for the
  multi-panel shell. See [`../docs/adr/0005-dockview-panel-layout.md`](../docs/adr/0005-dockview-panel-layout.md).
- **`serde_json`** (Rust) / native JSON (frontend) — adopted Phase 3
  for the project file. Already in the dep graph via Tauri IPC; no
  new crate. See [`../docs/adr/0011-project-file-format.md`](../docs/adr/0011-project-file-format.md).
  Also used by `cannet-spill` for the disk-store reopen manifest
  (`current/manifest.json`: valid-length watermarks, bus-intern table,
  by-id directory) so a prior scratch remaps without an O(capture)
  rebuild scan (ADR 0002 DS-4/DS-7) — same crate, no new dependency.
- **`uuid`** (v1, MIT / Apache-2.0) — `adopted` for `Project::project_id`,
  the stable per-project identity that gates disk-spill scratch reload
  across rename/move (ADR 0002 DS-7). `v4` (random) + `serde` features.
  New direct dependency of `cannet-gui`.
- **`@tanstack/react-virtual`** — `adopted` in Phase 1, `removed` in
  Phase 2. The library's count-based virtualizer doesn't handle the
  browser's CSS dimension cap (≈17M-33M px depending on the engine):
  past ~1.5M rows at 22 px each, scrollTo no longer resolves
  individual rows. Replaced with a hand-rolled scaled-scrollbar
  virtualizer (`apps/gui/src/TraceView.tsx`) that caps the scroll
  container at 16M px and maps scrollTop fractionally to absolute
  row index. ~120 lines, no external dep.
  **Re-confirmed `rejected` for the DBC panel** (Task 41): that panel's
  row list is bounded by the DBC set (thousands of rows, not millions),
  so it needs neither the scroll cap nor the fractional mapping — a
  plain prefix-offset window over the flat row array covers it
  (`apps/gui/src/dbcPanelViewport.ts`, ~110 lines with doc comments,
  unit-tested without a DOM). Variable row heights (the "details"
  toggle's per-row detail block) fall out of the prefix table, and the
  same hand-rolled shape is already in use by `SystemMessagesPanel` —
  not worth a dependency for one more call site.
- **`dnd-kit` / `react-dnd`** (drag-and-drop libraries) — `rejected`
  for the gridview cross-panel drag work (task 51). Rationale in
  [`../docs/adr/0045-cross-panel-drag-payloads.md`](../docs/adr/0045-cross-panel-drag-payloads.md):
  raw HTML5 DnD must interoperate with dockview's native tab drag,
  and the hand-rolled surface (one mime type, payload
  encode/decode, dragover feedback) is small and mime-scoped.
- **`tauri-plugin-window-state`** (v2, MIT / Apache-2.0) — `adopted`
  to persist the main window's size / position / maximized / fullscreen
  state across launches (machine-local app state, not project data, so
  it lives in `app_config_dir`, not the project file — see
  [`../docs/adr/0032-machine-local-ui-state-host-side.md`](../docs/adr/0032-machine-local-ui-state-host-side.md)).
  The host owns a small off-screen guard
  (`window_state::ensure_on_screen`) on top of the plugin's restore: the
  window is borderless, so a restored position that lands off every
  connected monitor would leave its title bar unreachable — the guard
  recentres it on the primary monitor.
- **`@xyflow/react`** (formerly `react-flow`, MIT) — `adopted` in
  Phase 6 for the project graph view. See [`../docs/adr/0006-xyflow-project-graph.md`](../docs/adr/0006-xyflow-project-graph.md).
- **`fzf`** (BSD-3-Clause, npm: `fzf`, repo:
  [`ajitid/fzf-for-js`](https://github.com/ajitid/fzf-for-js)) —
  `adopted` in Phase 12 (DBC panel) as the fuzzy / acronym matcher
  used by the DBC panel's search; reused by Task 16's command
  palette (`Cmd/Ctrl+Shift+P`) and go-to-view palette
  (`Cmd/Ctrl+P`). Port of VS Code / fzf's matcher — camelHump and
  abbreviation matching ("MyCanMessage" reachable from "mcmess"),
  ranking, scored result ordering. Synchronous `Fzf` constructor +
  `find(query)` is plenty for the DBC panel's bounded-size
  candidate list; the async variant is available if the command
  palette ever needs it. The package's published name is `fzf` (not
  the `fzf-for-js` from earlier planning notes) — the repo name is
  `fzf-for-js` but it shipped on npm without the suffix. ~70 kB
  unpacked, ships its own TypeScript declarations.
  **Rejected alternatives:** `fuse.js` (popular but Bitap-based —
  no camelHump / acronym matching, lower-quality ranking for
  identifier-shaped haystacks); `kbar`'s built-in matcher
  (only ships as part of `kbar`'s command-palette package and would
  drag `kbar` in for the search-matcher use). See
  [`../docs/adr/0018-command-keybinding-framework.md`](../docs/adr/0018-command-keybinding-framework.md).
- **In-repo Rust port of fzf's scoring** (`apps/gui/src-tauri/src/fuzzy.rs`)
  — `adopted` by owner ruling 2026-09-20 (task 142, the trace panel's
  fuzzy filter). **No new crate**: the chronological trace is host-paged,
  so its rows cannot legally be fuzzy-filtered in JS (ADR 0044), and the
  host therefore has to rank. It has to rank the *same way* the frontend
  does or the app grows a second dialect, so the port transcribes the
  `fzf` package's v2 algorithm, its v1 slab fallback and its
  `casing: "case-insensitive"` path, and the npm package is kept as the
  **oracle**: `apps/gui/scripts/fzf-golden.mjs` runs it over a fixture of
  real ev-zonal DBC names and writes
  `apps/gui/src-tauri/fixtures/fzf-golden.json`, which a Rust test
  replays for identical order *and* identical scores.
  **Rejected alternatives:** the `fuzzy-matcher` / `nucleo-matcher`
  crates (both are fzf-derived but neither reproduces this package's
  scores, so the two halves of one query would rank differently and no
  golden-vector test could pass); a simpler host-side substring or
  subsequence match (would make the host-paged trace feel unlike every
  other search box in the app). The relative floor is stated once —
  `MIN_RELATIVE_SCORE`, in `fuzzy.rs` and mirrored by
  `gridviewFilter.tsx`. Not ported: the package's `normalize: true`
  diacritic folding, which the haystack (DBC identifiers, id spellings,
  bus names) does not reach.
- **`react-jsonschema-form`** (@rjsf, Apache-2.0) — `rejected` (Task 18
  Step 6). Schema-driven settings form generator; the obvious "VS Code-like
  settings" candidate. Rejected as premature: the frontend stack is
  deliberately lean (no component/form library) and the initial settings
  count is two, so a schema-driven framework is an abstraction for
  single-use code with generic styling that fights the app's bespoke
  panels. A flat in-repo panel is used instead. **Revisited when settings
  did proliferate, and still `rejected`:** the answer was an in-repo
  per-setting descriptor served by the host, with the panel generated
  from it, reusing `fzf` for search — no dependency, a schema that lives
  beside the struct it describes, and the app's own styling. See
  [`../docs/adr/0034-settings-vs-state-and-custom-settings-panel.md`](../docs/adr/0034-settings-vs-state-and-custom-settings-panel.md)
  decision 4.

- **External icon set** (lucide, tabler, codicons, …) — `rejected` by
  owner ruling 2026-08-21 (task 108 grooming). The hand-drawn inline-SVG
  icons from the toolbar-redesign prototype are **`adopted`** as the app's
  own icon language: 14 px grid, 1.4 px rounded stroke, one icon = one
  meaning (an icon may repeat only as the same *verb* — save / add /
  search / clear — with the label naming the object). They live as an
  in-repo registry (a shared SVG sprite the frontend consumes), so the
  set stays cohesive and grows deliberately.

  Reference sheet: `plans/prototypes/gui-chip-redesign.html` — the
  toolbar-redesign prototype, kept after implementation (owner ruling
  2026-08-21) as the living reference for the icon registry and the
  chrome design, to support fast iteration.

### CAN / CANFD Abstraction

In-process: a hand-written `cannet-core` crate defines the frame types and
producer/consumer interfaces. No external dependency for the abstraction
itself — kept deliberately small so a network transport can slot in later
without reshaping callers.

- Network transport: **tonic / gRPC over HTTP/2** + **prost** —
  `adopted` (Phase 2). Schema in `crates/cannet-wire`, `tonic-build`
  codegen on both ends. *2026-12-09:* tonic 0.12 → 0.14 and prost
  0.13 → 0.14 (ADR 0064). tonic 0.14 moves prost support out into
  `tonic-prost` (runtime codec) and `tonic-prost-build` (codegen,
  replacing `tonic-build`'s `compile_protos`); both are MIT and new
  to the lock. `tower` 0.4 → 0.5 in `cannet-client` to match tonic.
  Source changes: `TcpIncoming::new` → `TcpIncoming::bind` plus
  `with_nodelay`, and `service::interceptor` → `InterceptorLayer::new`. See [`../docs/adr/0004-grpc-wire-protocol.md`](../docs/adr/0004-grpc-wire-protocol.md).
- **tonic `tls` feature (rustls 0.23)** — `adopted`
  (Task 42) on `cannet-server` and `cannet-client`. *Since tonic
  0.14 (2026-12-09)* it is `tls-aws-lc` on `cannet-server`.
  `cannet-client` takes no tonic TLS feature: its pinned connector
  does the TLS. The crypto
  provider was `ring` until 2026-12-09 and is now `aws-lc-rs`; see the
  entry below and
  [ADR 0064](../docs/adr/0064-post-quantum-key-exchange.md).
  Transport security for the production cannet server's public
  endpoint per
  [ADR 0041](../docs/adr/0041-remote-connection-security.md). Not a
  mere feature flip: rustls was absent from the lock; enabling
  `tonic/tls` added rustls 0.23 + tokio-rustls + rustls-webpki +
  rustls-pki-types + subtle. `cannet-server` also takes `rustls` as a
  direct dep (`default-features = false, features = ["ring", "std",
  "logging", "tls12"]` — the defaults would pull `aws-lc-rs`) to
  install the process-level crypto provider explicitly at startup;
  everything in the tree stays on that one backend (see the Task 42
  plan review, B1). Loopback links stay plaintext; the wire
  crate does not hard-require TLS.
- **rustls `aws-lc-rs` provider (`aws-lc-rs` 1.19 / `aws-lc-sys`
  0.47)** (Rust over C; ISC, Apache-2.0, MIT, BSD-3-Clause — see each
  crate's manifest) — `adopted` 2026-12-09 for `cannet-server` and
  `cannet-client`. It replaces `ring` as the rustls provider, so the
  key exchange can be the post-quantum hybrid X25519MLKEM768, which
  both crates require
  ([ADR 0064](../docs/adr/0064-post-quantum-key-exchange.md)). rustls
  is taken with `features = ["aws_lc_rs", "prefer-post-quantum", "std",
  "logging", "tls12"]`, and `tokio-rustls` with `aws_lc_rs`. The
  `tls12` feature stays only so tests can dial and serve TLS 1.2 and
  see it refused; neither crate's own configuration enables 1.2. The
  lock holds rustls 0.23.48, `rustls-webpki` 0.103.17 and `rcgen`
  0.14.12, all of which carry stable ML-DSA, so a later
  move to an ML-DSA certificate is a change of key type, not of
  versions. The
  earlier reasons for rejecting it did not hold up when tested.
  - **The runtime clash** was about mixing providers, and the explicit
    provider installs already avoid it.
  - **The toolchain cost** did not appear. `aws-lc-sys` built with
    its `CC` builder (no CMake) even with CMake installed, and rustls
    selects the prebuilt-NASM option for Windows.

  Measured cost: a clean build of the two crates with tests went from
  35 s to 52 s (4-core Linux), then 48 s once the tonic 0.14 upgrade
  stopped `ring` building at all. `aws-lc-rs`
  is also a direct dependency of both crates, for SHA-256 and the
  CSPRNG, and `rcgen` runs on it too.
- **A hand-written pinning connector, not `hyper-rustls`** —
  `adopted` (Task 42) for `cannet-client`; `hyper-rustls` 0.27
  `rejected`. tonic 0.12's `ClientTlsConfig` (still true in 0.14) cannot carry a custom
  `ServerCertVerifier`, so a fingerprint-pinning client has to dial
  through `Endpoint::connect_with_connector` with its own
  `rustls::ClientConfig` (and set `alpn_protocols = [b"h2"]` itself —
  nothing on that path does it for you). Both candidates were weighed
  on tree cost and on hand-written surface: `hyper-rustls` is a crate
  the lock does not have, and it buys ~25 lines — connect a
  `TcpStream`, wrap it in `tokio_rustls::TlsConnector`, hand tonic a
  `hyper_util::rt::TokioIo`. `cannet-client` therefore takes `rustls`,
  `tokio-rustls`, `hyper-util` and `tower` as direct deps, all four
  already in the lock as tonic's own dependencies, so the dependency
  tree does not grow at all. `ring`, `base64` and `subtle` become
  direct deps for the same reason (fingerprint digest, its display
  form, constant-time pin compare) — likewise already present.
  Spike outcome that fixed the shape: with tonic's `tls` feature
  compiled in, its internal `Connector` intercepts any `https://` URI
  and refuses it unless *tonic's* TLS config is set, so the pinned
  endpoint is dialled as `http://` and the connector does the TLS.
- **`rcgen` 0.14** (Rust, MIT / Apache-2.0) — `adopted` (Task 42),
  direct dep of `cannet-server`. Generates the server's self-signed
  keypair/certificate on first run (ADR 0041). The de-facto Rust
  cert-generation crate (used by rustls' own test infra); alternative
  is shelling out to `openssl`, which reintroduces a runtime binary
  dependency. Taken with
  `default-features = false, features = ["crypto", "pem", "aws_lc_rs"]`
  *since 2026-12-09* (ADR 0064), so every primitive cannet calls comes
  from one library; before that it was on `ring`, to match rustls. The
  generated key is ECDSA P-384.
- **`ring` 0.17** — `adopted` (Task 42), `rejected` 2026-12-09
  (ADR 0064). It was rustls' crypto backend and the direct source of
  the fingerprint's SHA-256 and the token's CSPRNG. All of those now
  come from `aws-lc-rs`, whose `digest` and `rand` modules have the
  same API. It is no longer a direct dependency. It is still compiled
  in only because tonic 0.12's `tls` feature enables it. (`aws-lc-rs`
  supplies the SHA-256 now, so there is still no `sha2`.) Since the
  tonic 0.14 upgrade it is not built at all. It appears in
  `Cargo.lock` only because `rustls-webpki`'s `alloc` feature names
  `ring?/alloc`, which Cargo records without activating it.
- **`rustls-pemfile` 2** — `adopted` (Task 42), direct dep of
  `cannet-server`; already in the tree under `tonic/tls`. Extracts
  the end-entity certificate's DER from the PEM the fingerprint is
  taken over. The alternative was hand-rolled PEM/DER scanning, which
  is exactly the kind of surface we don't hand-roll.
- **`dirs` 6** (Rust, MIT / Apache-2.0) — `adopted` (Task 42), direct
  dep of `cannet-server`; already in the lock via Tauri. Resolves the
  per-user data directory the generated identity is persisted in. The
  headless server has no Tauri path API, and hard-coding
  `%LOCALAPPDATA%` / `$XDG_DATA_HOME` / `~/Library` per OS is the
  same surface with more ways to be wrong.
- **`base64` 0.22** — `adopted` (Task 42), direct dep of
  `cannet-server`; already in the lock via the perf harness. Renders
  the fingerprint's standard-alphabet unpadded form (and later the
  token's base64url). Pinned to the version already in the lock so the
  build does not carry two `base64` majors.
- **Token-auth support crates** — resolved (Task 42). `ring`'s
  `SystemRandom` supplies the token's CSPRNG bytes and `base64`
  (above) renders the certificate fingerprint, so neither is a new
  dependency. `getrandom`/`rand`/`sha2` — `rejected` as direct deps
  (redundant with ring). No structured-token library (JWT/PASETO) —
  there are no claims to carry (ADR 0041 rejected accounts/tiers).
  **Updated Task 65**: the generated token itself moved from a
  base64url rendering of 256 random bits to a 5-word passphrase (see
  the EFF large wordlist entry below); `ring::SystemRandom` still
  supplies the randomness, now consumed via rejection-sampled word
  indices instead of a byte buffer handed to `base64`.
- **EFF large wordlist** (public data, CC BY 3.0, Electronic Frontier
  Foundation) — `adopted` (Task 65) for `cannet-server`'s generated
  access token: `--token`/`CANNET_TOKEN` stay free-form, but
  `AccessToken::generate()` now produces a 5-word hyphenated
  passphrase (`crates/cannet-server/src/auth.rs`) instead of a 256-bit
  base64url blob, because the operator found the blob "ridiculously
  long and difficult to transcribe across machines" (owner feedback,
  Task 65 grooming). 7776 words × 5 gives ≈64.6 bits of entropy
  (5 × log2(7776)) — ample against the only realistic attack (online
  guessing through the TLS endpoint; the token is stored in plaintext
  on disk either way, so there is no offline crack target to size
  against). The wordlist is committed verbatim as
  `crates/cannet-server/assets/eff_large_wordlist.txt` (EFF's own
  `dice-index<TAB>word` distribution format, 7776 lines,
  `include_str!`-embedded, no new crate dependency) with attribution
  in the sibling `eff_large_wordlist.LICENSE` file. Source:
  <https://www.eff.org/files/2016/07/18/eff_large_wordlist.txt>.
- **`subtle` 2.6** (Rust, BSD-3-Clause) — `adopted` (Task 42), direct
  dep of `cannet-server`; already in the lock as rustls' own
  constant-time primitive. Compares a presented bearer token against
  the server's. It was listed `rejected` as redundant with
  `ring::constant_time` until the code met the crate: ring 0.17.14
  renamed that module `deprecated_constant_time` and deprecated
  `verify_slices_are_equal` as "internal, no promises regarding side
  channels" — precisely the promise a credential compare needs. Both
  crates were named as acceptable when the token was groomed; the
  remaining alternative is hand-rolling the XOR-fold, which is the
  kind of primitive we don't hand-roll.
- **`mdns-sd` 0.21** (Rust, Apache-2.0 OR MIT) — `adopted` (Task 43)
  for **both** sides of discovery per
  [ADR 0040](../docs/adr/0040-production-cannet-server.md): the
  server's `_cannet._tcp` advertisement and the GUI host's browse.
  It is the only credible pure-Rust crate covering register *and*
  browse, so one dependency and one wire behaviour serve both
  consumers instead of two mDNS stacks contending for UDP 5353.
  Runs its own daemon thread and communicates over `flume` channels,
  so the tokio server registers without blocking and the Tauri
  host's browse task awaits `recv_async()` — no async runtime is
  imposed on either side, and none is pulled in. Dep tree is seven
  crates (`fastrand`, `flume`, `if-addrs`, `log`, `mio`,
  `socket-pktinfo`, `socket2`); no tokio. Actively maintained —
  0.21.0 landed 2026-08-10, two days before this eval — with ~157
  direct dependents. Exercised in a two-process spike on Windows 11;
  the Task 43 status log carries the measured latencies and the
  event-shape notes the implementation has to honour.
- **`python-zeroconf` 0.151** (Python, LGPL-2.1-or-later, imported as
  `zeroconf`) — `adopted` (Task 144) as the **browse-only** mDNS stack
  for the `cannet-client` command in
  [`../clients/cannet-python-client`](../clients/cannet-python-client),
  whose `list` and name lookup have to see the same `_cannet._tcp`
  instances the GUI's browse sees. Not the Rust crate of the same name
  rejected below — this is the pure-Python responder/querier, no native
  stack and no third-party runtime install, and it is what python-can's
  own ecosystem already uses for discovery. One transitive dependency
  (`ifaddr`, MIT). **It is never used to register a service**: a client
  that advertised would put instances on the subnet nothing can connect
  to, so only `ServiceBrowser` and `get_service_info` are called, and
  the test suite fakes both rather than binding a multicast socket.
  LGPL is the sidecar's situation, not this one: the client package is
  installed from source into a developer's environment, never frozen
  into a redistributed artifact, so no Combined Work is produced.
  **Rejected alternative:** parsing the GUI's browse results out of
  some exported file — there is no such file, and a sidecar file to
  carry one is exactly what ADR 0010 forbids.
- **`libmdns` 0.10** (Rust, MIT) — `rejected` (Task 43).
  Register-only: no querier surface at all, so adopting it would
  still leave the GUI needing `mdns-sd`, and the GUI-plus-sidecar
  case would run two mDNS implementations in one process tree. The
  spike confirmed it advertises correctly and that dropping its
  `Service` handle emits a goodbye (`mdns-sd`'s browser removed the
  instance ~1.0 s later), so this is a scope rejection, not a
  quality one. Last release 2025-09-06, ~11 months stale against
  `mdns-sd`'s active cadence. It also always answers with the real
  system hostname unless the `_and_hostname` constructor variant is
  used, which is one more thing to get right for no gain.
- **`zeroconf`** (Rust, FFI — the crate, not the Python package
  adopted above) — `rejected` (Task 43). Covers register
  and browse, but binds native stacks: Avahi on Linux, Apple's
  Bonjour / `mDNSResponder` on Windows and macOS. Windows does not
  ship Bonjour, so adopting it would add a third-party runtime
  install to cannet's prerequisites on its primary development
  platform. The repo prefers permissive-license pure Rust, and a
  pure-Rust option that works is on the table.
- **`simple-mdns`** (Rust, MIT) — `rejected` (Task 43). Covers both
  sides and is maintained (0.7.0, 2026-05-15), but has ~90
  downloads/month and 3 direct dependents against `mdns-sd`'s ~684k
  and 157. For a protocol whose failure modes are all in the field —
  interface enumeration, cache expiry, goodbye handling — field
  exposure is the evidence that matters, and there is no
  differentiating capability to trade for it.
- **`agnostic-mdns`** (Rust, Apache-2.0 OR MIT) — `rejected`
  (Task 43). Covers both sides, but its last release is 0.4.2 on
  2025-03-16, ~17 months stale, and it exists to abstract over async
  runtimes — a generality cannet has no use for, since it needs mDNS
  from exactly one tokio process and one Tauri process.
- A **hand-rolled UDP beacon** remains `rejected` — see ADR 0040.
- **Windows native DNS-SD (`dnsapi.dll` —
  `DnsServiceBrowse`/`DnsServiceResolve`, Win10+)** — evaluated
  2026-08-13 for Task 65, to replace the GUI's *browse* side so the
  OS resolver owns UDP 5353 and Windows mints no per-app inbound
  firewall rule for the GUI binary. **The premise holds; no crate
  delivers it.** Measured on the development machine: a probe binary
  built at a path with no firewall rule browsed a live
  `cannet-server` advertisement through the native API and the rule
  table was unchanged across the run (899 rules before and after, no
  entry for the probe's path, no prompt); UDP 5353 was held by
  `svchost`/`dnscache`, for which Windows ships its own built-in
  `MDNS-In-UDP-*` allow rules. Instance name, SRV target host, port,
  and the `ver` TXT key all arrived intact. Two things the browse
  reducer needs did not:
  - **One address per resolve, and which one is a race.**
    `DNS_SERVICE_INSTANCE` carries a single `ip4Address` and a single
    `ip6Address` pointer, and the resolve is answered by whichever
    interface replies first. Four runs against the same server gave
    the VMware adapter's link-local IPv6 three times and a routable
    IPv4 once. The reducer's `dial_rank` treats link-local IPv6 as
    undialable, so on three of four runs the server would not have
    been listed at all. Reconstructing the address set needs either a
    per-interface resolve fan-out or dialling the SRV host name
    instead of an IP — the latter would make the trust store's
    `host:port` key differ by platform for one server.
  - **No removal signal.** With the server hard-killed at t=6 s, no
    removal event arrived in the following 124 s. A one-shot resolve
    of the vanished instance did fail (3 s timeout) at t=130 s, so
    liveness is recoverable — by polling, which is a mechanism the
    event-driven reducer does not have.
  Status is `proposed` and **blocked on an owner decision**: the only
  route that fixes the removal gap is `unsafe` FFI in our own tree
  (diffing the PTR record set the browse callback hands over), and the
  workspace forbids `unsafe` outside `crates/cannet-spill`.
- **`mdns-sd-discovery` 0.3.0** (Rust, MIT) — `rejected` (Task 65).
  The only maintained crate that wraps the native stacks for
  *browsing*: `dnsapi.dll`'s `DnsServiceBrowse`/`DnsServiceResolve` on
  Windows (via `windows` 0.62 + `widestring`), Apple's DNS-SD
  framework on macOS, Avahi over D-Bus on Linux — and it does keep
  `unsafe` inside itself, so adopting it would not have needed a
  workspace lint exception. Rejected on the probe data in the entry
  above, both defects observed through this crate: its Windows backend
  never constructs a `Removed` event at all (the Linux and macOS
  backends do), and it dedupes found instances by name, so the single
  address the first answering interface reported is the only one the
  consumer ever sees. Health is the secondary reason: first release
  2026-06-18, one maintainer, 1 star, an issue tracker that is
  entirely Dependabot, and no human-filed bug — no field exposure for
  a protocol whose failure modes are all in the field. Also
  `rust-version = 1.94` and edition 2024, which the pinned 1.97.1
  toolchain satisfies today but which narrows the toolchain floor.
- **`win-dns-sd` 0.1.1** (Rust, MIT) — `rejected` (Task 65).
  Register-only, and over WinRT (`Windows.Networking.ServiceDiscovery.Dnssd`)
  rather than the Win32 browse API. ~100 lines, last released
  2021-05-13, no browse surface to evaluate.
- **`dns-sd-native` 0.1.1** (Rust, MIT) — `rejected` (Task 65).
  Same platform-backend spread as `mdns-sd-discovery` but "supports
  registration of services only, not browsing/discovery" — the wrong
  half of DNS-SD for the GUI, which never registers.
- **`astro-dnssd` 0.3.6** (Rust, MIT OR Apache-2.0) — `rejected`
  (Task 65). Covers browse and register, but wraps Apple's `dns_sd.h`,
  so on Windows it wants the Bonjour SDK and runtime — the same
  third-party-install objection that rejected `zeroconf` in Task 43,
  and it would not move the firewall problem anyway, since Bonjour's
  `mDNSResponder` is one more userland 5353 socket.
- **`hostname` 0.4** (Rust, MIT) — `adopted` (Task 43 phase 2), direct
  dep of `cannet-server`. Supplies `--name`'s default: the system
  hostname, for the `ServiceInfo` DNS-SD instance name and SRV host.
  No `std` equivalent exists; the crate is a thin, permissively
  licensed wrapper over the platform call (`gethostname(2)` /
  `GetComputerNameExW`) rather than hand-rolled per-OS FFI. Small
  dependency footprint: `cfg-if` plus `libc` on Unix or
  `windows-link` on Windows, both already common in the tree.
- **MDF 4.x library** — evaluated 2026-08-12 for Task 38, covering
  **read and write** in one pass. Outcome is an explicit split:
  **`mdf4-rs` 0.6 `adopted` for reading; the writer is ours.** The
  eval exercised a user-provided logger corpus (14 MF4 4.10 files)
  and a synthetic asammdf-generated fixture matrix
  (sorted/unsorted × finalized/unfinalized × classic/FD × DZ),
  with Python **asammdf** as the oracle.
  - **`mdf4-rs` 0.6** (MIT/Apache-2.0, pure Rust,
    `#![forbid(unsafe_code)]`, ~19.5k LOC) — `adopted` for read.
    Its block layer, record iteration, record-ID demultiplexing,
    unfinalized-file recovery and conversion (CC) handling are
    sound: over the user corpus its decode of plain signal channel
    groups matched asammdf on every one of 3,731 channel rows.
    Three gaps qualify the adoption:
    - **It does not follow `cn_composition`** (the `##CN`
      `component_addr` link), so its own `channels()` never exposes
      `CAN_DataFrame.ID`/`.DLC`/`.DataBytes`/… and it yields no
      frames from any conformant bus-logging file. It *does* parse
      and expose that link, expose the parent structure channel's
      whole record slice, and expose the mmap and block parsers —
      so **cannet owns a thin bus-logging composition layer** on
      top of it. A spike of that layer decoded frames
      byte-identically to asammdf on all 14 corpus files and on 6
      of 7 synthetic fixtures (classic, FD, error + remote frames,
      unsorted, and unsorted-plus-unfinalized).
    - **DZ-compressed data blocks fail to read.** `DzBlock` and its
      `decompress()` exist behind the `compression` feature, but the
      data-block resolver used by the record iterator accepts only
      `##DT`/`##DV`/`##DL`/`##HL` and errors on `##DZ`. CANedge
      writes DZ and the task requires it.
    - **Its `EventType` enum numbers `Marker` 2**, where ASAM MDF 4.x
      puts `EV_T_MARKER` at 6 and assigns 2 to
      `EV_T_ACQUISITION_INTERRUPT` (confirmed against asammdf's
      `v4_constants`). `from_u8` also rejects 3–6 outright, so a
      foreign file using those types silently parses as a marker.
      `cannet-mdf`'s writer stamps the byte directly rather than
      going through the enum; nothing in the reader consults it.
  - **What `cannet-mdf` ends up using** (settled when the reader
    landed, and the reason both gaps above cost less than they
    look). `mdf4-rs`'s *reader* types (`MDF`, `ChannelGroup`,
    `Channel`) are unusable here on their own terms: they borrow a
    file struct the crate only builds privately from a path
    (`MdfFile` and friends are `pub(crate)`), so a streaming
    `CanFrameSource` holding a position across calls would need a
    self-referential struct, and the DZ-aware
    `resolved_data_blocks` is out of reach behind the same privacy.
    So cannet walks `HD → DG → CG → CN` itself and holds records as
    `(chunk, offset)` indices — which makes DZ just another chunk,
    with no temp-file pre-pass and no byte patching, and makes the
    composition layer fall out of the same walk. What stays
    borrowed is the part worth borrowing and 90% of the risk:
    every block parser (`##ID`/`##HD`/`##DG`/`##CG`/`##CN`/`##SI`/
    `##TX`/`##CC`/`##DT`/`##DL`/`##DZ`), the bit-level value
    decoder, the CC conversion machinery, and the DZ inflate with
    its inverse transposition.
    - Cost paid: mdf4-rs 0.6 declares MSRV **rustc 1.97.0**, so
      `rust-toolchain.toml` moved **1.96.0 → 1.97.1** when the crate
      was adopted. The bump was clean — no new clippy pedantic lints
      anywhere in the workspace.
  - **`mdf4-rs`'s writer** — `rejected`. Its bus-logging writer
    emits a proprietary layout: one opaque `CAN_DataFrame` byte
    array per record, no composition, groups split by IDE, and
    `cg_flags` left at 0 with the bus-event bit unset. asammdf opens
    the output but its bus-logging map comes back empty — it does
    not recognise the file as CAN bus logging, so neither would
    Vector or CANape. mdf4-rs's *block serializers* do write
    `component_addr`, so the in-repo writer can build conformant
    composition on top of them; only the high-level writer API is
    unusable. **Settled when the writer landed**: `MdfCaptureWriter`
    does exactly that — `mdf4-rs` serializes every block
    (`##ID`/`##HD`/`##DG`/`##CG`/`##CN`/`##SI`/`##TX`/`##MD`/`##EV`/
    `##AT`/`##FH`), cannet lays them out and writes the composition,
    and asammdf reads the result as CAN bus logging with a non-empty
    `bus_logging_map`.
  - **`mdflib` (ihedvall) via the `mdflib` / `mdflib-sys` crates** —
    `rejected`. The C++ library is the mature reference and covers
    everything the task needs (including `Edl`/`Brs`/`Esi`), but the
    binding does not. Measured costs: `mdflib-sys` vendors ~13 MB of
    C++ and its build script drives **cmake** plus a C++ compiler,
    with **zlib and expat as external `find_package(REQUIRED)`
    dependencies** — vcpkg on Windows, distro packages on
    Linux/macOS — on every developer machine and CI runner across
    three OSes. The Rust binding is ~4.6k LOC with ~326 `unsafe`
    sites, three releases, and is described by its own author as a
    proof of concept; it **does not expose the CAN FD flags at all**,
    which the round-trip fidelity contract makes non-negotiable, so
    adoption would begin by extending someone else's unsafe FFI.
    This is the same shape of gap that
    [ADR 0009](../docs/adr/0009-dbc-blf-readers.md) rejected
    `vector_blf` for.
  - Confirmed still dead on crates.io: `mdf4` 0.0.1 (2022, single
    release) and `asammdf` 0.1.0 (2024, single release); `mdfr` is
    not published on crates.io at all.
  - Python **asammdf** remains a dev/CI-time oracle and fixture
    generator only — never a runtime dependency.
- **`async-stream`** crate (v0.3, MIT) — `adopted` in Phase 2 as a
  wire-crate stream-adapter helper; **removed 2026-07-26**: its last
  consumer (`cannet-wire`'s `batch.rs` stream adapters) was deleted as
  dead code, and `cannet-server` streams via `tokio-stream`'s
  `ReceiverStream` instead. See ADR 0004 § Consequences.
- **`clap`** crate (v4, MIT/Apache) — `adopted` in Phase 2 for the
  `cannet-server` CLI (positional BLF path, `--bind` address). The
  Rust ecosystem standard for derive-macro CLI parsing; small
  enough not to be controversial.
- **`tracing`** + **`tracing-subscriber`** (Rust, MIT) — adopted
  Phase 7. `tracing` was already a transitive dep via tonic / tokio;
  `tracing-subscriber` is newly direct. Used by the host system log
  bus — see [ADR 0014](../docs/adr/0014-host-system-log.md).
- **`crc`** crate (+ its `crc-catalog` companion; Rust, MIT /
  Apache-2.0) — `adopted` in Task 14 for calculated CRC fields on
  transmitted messages and decode-side verification
  ([ADR 0027](../docs/adr/0027-calculated-fields-counter-crc.md)).
  Table-driven, `no_std`, the de-facto Rust CRC implementation;
  `crc-catalog` supplies the named-algorithm catalogue
  (`CRC-8/SAE-J1850`, `CRC-8/AUTOSAR`, …) that cannet exposes
  directly, so the "which named configs ship" question costs zero
  curation. Custom Rocksoft parameter sets use the same
  `Algorithm` struct. **Rejected alternative:** a hand-rolled
  table — the crate is small, vetted, and parameterizable; rolling
  our own is review surface with no upside.

### Hardware Drivers

- **`python-can`** (LGPL-3.0-only) — `adopted` in Phase 8. Wrapped
  by the `cannet-local-sidecar` sidecar. Now **redistributed** — frozen
  into the sidecar onedir, making the installer a Combined Work under
  LGPL-3.0 §4. See [`../docs/adr/0008-python-can-sidecar.md`](../docs/adr/0008-python-can-sidecar.md),
  [ADR 0036](../docs/adr/0036-frozen-python-can-sidecar.md), and
  [`../servers/cannet-local-sidecar/LICENSING.md`](../servers/cannet-local-sidecar/LICENSING.md).

  **Known defect, worked around: the Kvaser backend's receive
  timestamps roll over.** `can/interfaces/kvaser/canlib.py` reads the
  stamp `canReadWait` writes into a 32-bit `c_ulong` — a count of
  `TIMESTAMP_RESOLUTION` = 10 µs ticks — and returns
  `timestamp.value * TIMESTAMP_FACTOR + self._timestamp_offset` with
  no rollover handling. 4.6.1 (the pinned version) and `main` as of
  2026-09-23 both do this, so every stamp after `2**32` ticks —
  42,949.67296 s — is 11 h 56 m earlier than the one before it. Seen
  in the field on a Leaf v3: the host dropped 4 h 46 m of receive as
  pre-session and then carried on 11.93 h stale.

  **Workaround:** `driver_python_can.py` counts rollovers per open
  channel (a stamp more than half a period behind its predecessor)
  and adds one period per rollover before the frame reaches the wire,
  with one WARNING `LogMessage` per rollover. Kvaser only, keyed on
  the backend's own `_timestamp_offset` attribute; every other
  backend's hardware stamps are passed through untouched. Restamping
  receive with the host clock was **rejected** — it throws away the
  hardware stamps Vector and PEAK get right. cannet does not modify or
  petition its python-can dependency, so no upstream issue is filed;
  the workaround stays until an upstream release fixes the defect on
  its own.
- **PyInstaller** (GPL-2.0-or-later **with** the bootloader exception)
  — `adopted` in Task 31 as the freeze tool that builds the sidecar
  onedir. A build tool only: its terms do not attach to our shipped
  artifact (the bootloader exception permits distributing the frozen
  output under any license). See
  [ADR 0036](../docs/adr/0036-frozen-python-can-sidecar.md).
- **`uv`** (Rust, Apache-2.0 / MIT) — `adopted` in Phase 8, now
  **developer-only**. Astral's Python package & project manager. Manages
  the sidecar's venv for local dev (`uv run cannet-local-sidecar`) and feeds
  the frozen sidecar build (Task 31). No longer an end-user runtime
  dependency — end users get the frozen sidecar binary. See
  [ADR 0036](../docs/adr/0036-frozen-python-can-sidecar.md), which
  supersedes the end-user-fetch part of
  [ADR 0015](../docs/adr/0015-fetched-runtime-binaries.md).
- **`grpcio`** + **`grpcio-tools`** (Python, Apache-2.0) —
  `adopted` in Phase 8 as the sidecar's gRPC runtime. `grpcio` is now
  **redistributed** (frozen into the sidecar onedir). See
  ADR 0008.

  **`grpcio-tools` dev pin `>=1.80,<1.81`** — `adopted` 2026-09-20
  (task 145) in `libs/cannet-python-wire`'s `dev` extra, **rejected**
  2026-10-07 (owner, hit on a fresh clone): "a trip hazard that never
  should have been accepted" — `uv lock --check` failed in
  `clients/cannet-python-client`, whose lock still recorded the wire
  package's pre-pin specifier, and the three packages had resolved
  three different grpcio versions and two protobuf majors against
  1.80-era gencode. "I'm generally in favor of updating versions;
  what's not acceptable is whatever half-assed non-attempt to be
  consistent happened here." Versions go forward, and consistently.

  **New rule, same change (task 145 follow-up, fix-python-toolchain):**
  no upper pin on `grpcio-tools`, `grpcio`, or `protobuf` in any of the
  three Python packages (`libs/cannet-python-wire`,
  `servers/cannet-local-sidecar`, `clients/cannet-python-client`).
  Instead, **the three packages are re-locked together, in the same
  change, to one grpcio/protobuf/grpcio-tools version set**, and the
  checked-in gencode is regenerated from the locked `grpcio-tools`
  immediately after. Every generated stub still records the toolchain
  that emitted it and refuses to import under an older runtime —
  `_pb2.py` against protobuf, `_pb2_grpc.py` against grpcio — so
  `libs/cannet-python-wire`'s and `servers/cannet-local-sidecar`'s
  `grpcio`/`protobuf` floors are read off the regenerated stubs'
  `ValidateProtobufRuntimeVersion` / `GRPC_GENERATED_VERSION` checks
  after every regeneration, not held at a fixed value. The
  gencode-drift CI check (ADR 0059) still catches a `_proto/` that
  fell out of sync with `cannet.proto`; a new `uv lock --check` step in
  each of the three Python CI jobs (added with this change) now also
  catches a lock that fell out of sync with its `pyproject.toml`,
  before `uv sync --frozen` fails opaquely. Landed at grpcio 1.84.0 /
  protobuf 7.36.2 / grpcio-tools 1.84.0, checked against CPython 3.14
  (the `.python-version` all three packages pin).
- **Vector XL Driver Library** / **Kvaser CANlib** /
  **PEAK PCAN-Basic** — `adopted` as runtime, user-installed
  vendor dependencies; not bundled. See ADR 0008.
- **`canlib`** (Python, Kvaser's own PyPI wrapper around CANlib) —
  `rejected`. It was never declared as a dependency, yet the sidecar's
  Kvaser enumeration imported it, so Kvaser adapters were silently
  undiscoverable in every shipped build (the frozen sidecar carries
  only what the freeze collects). python-can's bundled `kvaser`
  backend already binds the CANlib calls we need through `ctypes` and
  implements `_detect_available_configs`, so discovery goes through
  `can.detect_available_configs` — the same delegation PEAK uses. One
  backend, no extra wheel to freeze, and the vendor DLL stays
  user-installed as ADR 0008 intends.
- **`windows-sys` (job objects)** / **`libc` (`setpgid` + `killpg`)** —
  `rejected` as the way a host kills a wedged sidecar's whole process
  tree (the backstop when the graceful stdin-EOF stop times out). Both
  are `unsafe` FFI, which the workspace forbids outside
  `crates/cannet-spill`, and a job object additionally has to be created
  and assigned at spawn time. `cannet-sidecar` stays dependency-free
  instead: `std::os::unix::process::CommandExt::process_group` (safe,
  stable) makes the child a group leader on Unix, and each OS's own tool
  does the walking — `kill -KILL -<pgid>` there, `taskkill /T /F` on
  Windows, which follows the parent link Windows already records.

### File Formats

Decisions: [`../docs/adr/0009-dbc-blf-readers.md`](../docs/adr/0009-dbc-blf-readers.md)
— `can-dbc` for DBC parsing (semantics in `cannet-dbc`); for BLF,
our own focused reader/writer in `cannet-blf` (no third-party BLF
crate retained long-term).

- **DBC** — CAN signal database.
  - **`can-dbc`** (v9, MIT/Apache) — adopted Phase 1. See ADR 0009.
- **EDS** — CANopen Electronic Data Sheet. Library TBD; not in scope
  until CANopen work begins.
- **BLF** — Vector binary log format. Implementation lives in
  `cannet-blf`; the per-object-type coverage matrix is maintained
  in [`../docs/blf-feature-support.md`](../docs/blf-feature-support.md).
  - **`blf_asc`** (v0.2, MIT/Apache) — `adopted` Phase 1, `retired`
    Phase 10. The native reader/writer in
    `cannet-blf::format::{reader, writer}` covers everything the
    wrapper used to. See ADR 0009.
  - **`vector_blf`** (Technica-Engineering, C++, GPL-3.0-or-later) —
    `adopted` Phase 10 as a test-only black-box oracle. Cloned at
    a pinned upstream ref into `target/` at test time, never
    vendored, never shipped in cannet's runtime binary; its GPL
    posture stays outside the runtime distribution. Gated behind
    the `vector-blf-oracle` cargo feature so default CI doesn't
    require a C++ toolchain. See ADR 0009 "Test coverage strategy"
    §4.
  - **`flate2`** (v1, MIT / Apache-2.0) — `adopted` Phase 10 for
    `LOG_CONTAINER` zlib inflate/deflate. Default
    backend (`rust_backend` → `miniz_oxide`) keeps the build
    pure-Rust and matches `vector_blf`'s on-the-wire format
    (raw zlib, not gzip). The crate is already in `Cargo.lock`
    transitively, so this is a direct-dep promotion rather than
    a new tree node.

### Storage

- **`memmap2`** crate (Rust, MIT / Apache-2.0) — `adopted`.
  Cross-platform `mmap` syscall abstraction for the disk-spill raw
  store. See [`../docs/adr/0002-disk-spill-store.md`](../docs/adr/0002-disk-spill-store.md).
  Lives in the dedicated `crates/cannet-spill` crate, which owns the
  raw `RawStore` trait, the in-RAM `MemRawStore` test double, and the
  disk-backed `DiskRawStore`. That crate is the *only* place the
  workspace's `unsafe_code = "forbid"` policy is relaxed (to `deny`,
  with justified per-site `#[allow]`s): mapping a file is inherently
  `unsafe`, and containing it to one focused crate keeps the
  failure-mode-rich surface reviewable and every other crate
  `unsafe`-free.
- **`dirs`** crate (Rust, MIT / Apache-2.0) — `rejected` as a direct
  dependency. Was briefly adopted to resolve the per-OS cache directory
  the disk-spill scratch lives under, but that put the scratch at a bare
  `<cache>/cannet/current` while config and logs sat under the app
  identifier (`dev.cannet.app`). The scratch now resolves through
  Tauri's `PathResolver::app_cache_dir()` (ADR 0002 DS-7), which already
  handles the per-OS location (XDG on Linux, `Library/Caches` on macOS,
  `LocalAppData` on Windows) and roots under the same identifier as the
  other host dirs — so no separate crate is needed. `dirs` remains in
  the graph transitively via `tauri`; we just no longer depend on it
  directly.
- **`fs4` / `fd-lock`** crates (Rust) — `rejected` 2026-09-23 for the
  project cache directory's exclusive lock (ADR 0002 DS-7). Both wrap
  `flock` / `LockFileEx` behind one cross-platform call, which is the
  right shape and would have been the honest choice over hand-rolled
  `libc` / `windows-sys` calls — but `std::fs::File::{try_lock,
  unlock}` has been stable since Rust 1.89 and does exactly that, on
  the same two syscalls, with no crate. The toolchain is pinned at
  1.97.1, so the lock is std-only (`crates/cannet-spill/src/scratch_lock.rs`)
  and neither crate is in the tree. Worth revisiting only if the
  toolchain ever has to drop below 1.89.
- **`notify`** crate (Rust, CC0-1.0 / Apache-2.0) — `adopted` in
  Phase 12 follow-up for the GUI host's DBC file watcher
  (`apps/gui/src-tauri/src/dbc_watcher.rs`). Wraps the OS-native
  watchers (FSEvents on macOS, inotify on Linux,
  ReadDirectoryChangesW on Windows) behind one interface; we use
  it to auto-reload a loaded DBC when its file changes on disk
  and emit a `dbc-changed` event the DBC panel + plot panel
  listen for. We watch parent directories with a refcount + filter
  events by exact path because watching a single file directly
  loses the watch on atomic-rename saves on several editors.
  The macOS feature must be **`macos_fsevent`**: from adoption until
  2026-08-29 the crate was built with `macos_kqueue`, under which a
  directory watch delivers *no events* for in-place content writes to
  the files inside it — every macOS auto-reload (DBC, project, RBS)
  was silently dead. Found reviewing the RBS disk watch; the backend
  requirement is pinned by `dbc_watcher`'s in-place-write test.
- **Web Worker + Origin Private File System** (browser platform APIs,
  no package) — `adopted` 2026-11-11 for task 173's frontend hang
  recorder (`apps/gui/src/hangRecorder*.ts`). A dedicated worker has its
  own thread and timer, so it keeps recording through a stall of the
  renderer's main thread; it appends records to an OPFS file through a
  `FileSystemSyncAccessHandle` (worker-only), flushing each one, so what
  a kill leaves is what was written. The records are handed to the host
  over IPC while healthy (`frontend.log`) and by the next launch after a
  hang. Bundled by Vite's `new Worker(new URL(...), { type: "module" })`;
  the CSP is `null`, so no exception is needed. Where either API is
  missing the recorder is off and `cannet.log` says so once — no
  fallback. Confirmed on macOS WKWebView (records written before a
  SIGKILL were read back at the next launch); WebView2 on Windows is
  not yet confirmed. Alternatives:
  - **IndexedDB** — `rejected`: asynchronous and transactional, with
    relaxed durability by default (a flushed-to-disk point needs
    `durability: "strict"` per transaction) — a heavier API than an
    append-only log needs, and one with no synchronous write a worker
    can finish before taking its next message. Not kept as a fallback.
  - **A localhost side channel** (the worker posts to a host HTTP
    endpoint) — `rejected` for now: it is the only way to get a file
    that grows *during* a hang, but adds a port, a token and a CSP
    exception. Can be added behind the same worker later.
  - **`tauri-plugin-log`** — `rejected`: it forwards frontend logs over
    the same IPC the hang blocks, so it records nothing during the
    hang it is meant to explain; the host's existing `cannet-log`
    rolling writer already covers the file.

### Units / Quantities

- **`runtime_units`** (Rust, MIT, 0.6.x) — `adopted` 2026-09-06 for
  task 139 (unit-aware math scaling). Purpose-built for runtime unit
  work: parses unit strings (abbreviations, singular and plural
  names), converts at runtime, feature-gated quantity types, serde
  support, small dependency footprint. Pre-1.0 (API "largely
  stable"), single maintainer — mitigated by wrapping it behind a
  host-side facade (unit id, dimension, affine gain/offset per
  conversion) so the surface we depend on is narrow and a swap stays
  contained.

  **The `All` feature, and no curation** (owner ruling 2026-09-21,
  superseding the original "features trimmed to the quantities the UI
  exposes"): the crate is built with every quantity it has and the
  facade offers every unit of every one of them. Choosing quantities
  was the same omission one level up as choosing units within a
  quantity — a project carrying `LPM` had nothing to map it to because
  volume and volume rate were not among the 15 enabled. The app's only
  shaping is presenting each unit as **prefix + base unit**; the
  picker's grouping and filter are what keep the list usable. In
  numbers: 108 quantities build (`ThermodynamicTemperature` and
  `scaled_length` are not in the crate's own `system!`), giving 109
  facade dimensions — the 108 plus absolute temperature, which is the
  facade's own — over 2289 rows, of which 930 are base units and 1359
  prefixed rungs of one. Cost, measured on one machine the same day:
  compile 137 s → 176 s (+28 %), release `cannet-gui.exe`
  24,467,968 → 25,579,520 bytes (+1.06 MiB, +4.5 %).

  **What 0.6.3 actually delivers, measured while integrating it**
  (2026-09-06) — the adoption stands, with two gaps the facade
  absorbs:

  - **No offsets anywhere.** `UnitDefinition` is a base-dimension
    bitfield plus a single multiplier, and `ThermodynamicTemperature`
    — the quantity whose unit table carries the °C/°F constants — is
    **commented out** of the crate's `system!` invocation, so enabling
    its feature builds nothing. Only `TemperatureInterval` ships, and
    it has the multipliers (K 1, °C 1, °F 5/9) but not the constants.
    The facade therefore owns the three temperature offsets (0,
    273.15, 459.67) over the library's interval multipliers, and DBC
    temperature readings are absolute as ruled.
  - **Base-dimension equality is too coarse to be our conversion
    rule.** The library calls `rpm` convertible to `Hz` (both s⁻¹,
    differing by 2π) and `N·m` convertible to `J` (both kg·m²·s⁻²).
    The facade groups units into its own dimensions instead and
    offers a conversion only within one; a test pins that every
    facade dimension is still one library-convertible family, so the
    multipliers it composes always share a base.
  - **Dimensional algebra exists; the way *back* does not.**
    Corrected 2026-09-07, replacing an earlier note here that said the
    multiplication was missing. `UnitDefinition` *does* implement `Mul`
    and `Div` — the base bitfield's exponents add and the multipliers
    multiply — which is standard dimensional analysis, and is what
    `units::Composed` is built on, so nanoampere × hour is computed
    rather than tabulated. What the crate has no operation for is
    **naming** the result: nothing maps a computed base back to a unit.
    Naming it is the whole point (a math channel integrating amps has
    to be *offered* amp-hours), so the facade searches its own table —
    base unit × SI prefix — for the entry whose definition matches.
    The hand-written rate/integral pairing table the earlier note
    described is gone; composition subsumes it.
  - **The enumerated prefix ladder stops short of the compound
    units.** Each SI base quantity carries the whole yocto–yotta
    ladder, but the compound entries do not: `ElectricCharge`
    enumerates `microampere_hour` through `petaampere_hour` and no
    `nanoampere_hour` — which is exactly the unit that prompted this
    work. The facade takes the crate's enumerated variant where there
    is one and composes base × 10ⁿ where there is not, and
    `every_prefixed_variant_the_crate_enumerates_matches_the_composed_factor`
    cross-checks the composed factor against every pair the crate does
    enumerate (several hundred), so the two never become a second
    source of truth.

  **Two defects in 0.6.3's own data**, found when the facade started
  reading the whole table rather than a hand-picked subset (2026-09-22).
  Neither blocks the adoption; both are guarded by tests.

  - **`DoseEquivalent`**: every sievert above the sievert carries a
    stray `prefix!(centi)` factor, so `decasievert` is 0.1 Sv and
    collides with `decisievert`. The facade's classification rule
    refuses a rung whose number contradicts its name, so those units
    are offered as bases of their own and the real ladder is composed
    from the sievert.
  - **`PressureImpulse`**: `pound_force_per_square_inch_sec` carries
    the *pressure* symbol `lbf/in²`, so that spelling is ambiguous and
    the unique-or-nothing recognition pass refuses it. `psi` itself is
    unaffected.

  Two further gaps are the crate's enumeration API rather than its
  data: `CubeRootScaledLength` gives two units each of three singulars
  and `units()` lists singulars, so three `scaled_*_per_kiloton_tnt`
  units are unreachable (3 of 2285); and the absolute and interval
  Rankine share the symbol `°R`, so no spelling reaches it and its id
  does.

  What the library is used for, then: the unit multipliers, the
  abbreviation/name spellings, and the per-quantity unit enums. Those
  are the parts nobody wants to hand-curate, and they are what the
  adoption was for.
- **`rink-core`** — `rejected` 2026-09-06: the code is MPL-2.0 but its
  units database (`definitions.units`) is GPL-3; shipping a GPL data
  file inside the MIT-licensed app is a licensing entanglement.
- **`uom`** / **`dimensioned`** — `rejected` 2026-09-06: compile-time
  typed unit systems; the unit is a Rust type, so they cannot parse or
  convert units chosen by the user at runtime.
- **Hand-rolled in-repo unit table** — `rejected` 2026-09-06 by owner
  ruling: use a library's unit list rather than curating our own.

### Protocols

- CAN 2.0 A/B
- CAN FD
- CANopen (SDO, PDO)
- **SNTP (RFC 4330) — the algorithm, `adopted`; the NTP wire protocol
  and PTP (IEEE 1588), `rejected` as transport.** Every frame on the
  cannet wire carries Unix-epoch nanoseconds stamped by whichever host
  produced it, so a server whose clock is off silently misplaces
  frames in the trace. Measuring that offset is a solved problem and
  we take the standard solution: RFC 4330 § 5's four-timestamp
  exchange (θ = ((t2−t1) + (t3−t4)) / 2, δ = (t4−t1) − (t3−t2)) with
  minimum-delay sample selection, carried by the `ClockProbe` /
  `ClockReply` envelopes on our existing authenticated `Session`
  stream.
  The exchange repeats on a cadence while the session is open, since
  hosts may be disciplining their own clocks independently, and the
  measured offset is applied to the frames the client delivers —
  slewed at a bounded rate so the corrected timeline stays continuous,
  stepped only for an error too large to work off honestly.
  - *NTP's own wire protocol (UDP 123, stratum, its discipline loop)
    and PTP are rejected as transport*: either one is a second port, a
    second protocol and a second firewall surface next to a
    bidirectional stream we already have open, authenticated and
    pinned. We need one number about one peer, not a time service —
    and the correction we apply is an offset on one stream of
    timestamps, not a servo steering a system clock, so NTP's
    PLL/FLL discipline is not the thing being reimplemented either.
  - *The Rust NTP client crates (`sntpc`, `rsntp`, both permissively
    licensed) are rejected* for the same reason at the code level:
    they implement that UDP client, and expose no seam for running
    the offset math over a caller-supplied exchange. What we would
    reuse from them is the arithmetic, which is four subtractions and
    a shift — written against the RFC in `cannet-client`, in signed
    wide types so `uint64` epoch stamps can't underflow. No new
    dependency.
  - Hosts running NTP or PTP themselves are the *good* case, not a
    conflict: the measured offset collapses to ~0 and the correction
    no-ops. The code path exists because neither can be assumed.

### Plotting / Visualization

- **uPlot** (MIT) — `adopted` in Phase 4 for the plot panel
  renderer. See [`../docs/adr/0007-uplot-plot-renderer.md`](../docs/adr/0007-uplot-plot-renderer.md).

  Reference design: `plans/plot-panel-reference.html` — a
  standalone prototype (5 stacked panes × 4 signals, synced
  x-zoom across panes, per-pane y-zoom, global X cursors +
  per-pane Y cursors with Δt / 1/Δt / Δy readouts, event marker
  lines + user notes, a perf badge strip). The shape the plot
  panel should grow toward; the current single-pane
  `PlotPanel.tsx` is the first step, not the destination.

- **`wide`** (Zlib/Apache-2.0/MIT) — `rejected` for the math-signal
  kernels. Also considered and not benchmarked separately: **`pulp`**,
  which targets the same problem with runtime dispatch and a heavier
  API.

  The question was whether explicit SIMD beats the auto-vectorized
  slice loops in `math_kernels`. Benchmarked on the development machine
  against the exact kernel shape (k contiguous `f64` columns of 4 M
  points reduced pointwise into one output column), best of 7 runs
  after warm-up:

  | kernel | operands | scalar | `wide` `f64x4` | scalar / wide |
  |---|---|---|---|---|
  | sum | 2 | 15.2 ms | 14.8 ms | 1.03× |
  | sum | 8 | 45.7 ms | 43.2 ms | 1.06× |
  | sum | 32 | 174.3 ms | 193.3 ms | 0.90× |
  | max | 2 | 18.1 ms | 20.0 ms | 0.91× |
  | max | 8 | 48.3 ms | 51.2 ms | 0.94× |
  | max | 32 | 195.4 ms | 218.1 ms | 0.90× |
  | scale (1 column, FMA) | 1 | 13.0 ms | 9.4 ms | 1.38× |

  No consistent win, and a consistent *loss* on the reductions — which
  are the set functions, the ones that actually carry several operands.
  At these sizes the loops are memory-bandwidth bound (one 4 M-point
  `f64` column is 32 MB, far past any cache), so the arithmetic width
  is not what decides them. The single-column `scale` is the one case
  where hand-written vectors pull ahead, and it is already the cheapest
  kernel in the set. Rejecting the crate keeps the kernels readable,
  keeps the dependency graph as it is, and costs nothing measurable.

  Revisit if a kernel appears whose arithmetic dominates its memory
  traffic — a true windowed RMS with a square root per point would be
  the shape to re-measure.

### Build / Packaging / CI

- **GitHub Actions** — `adopted` for CI and releases. `ci.yml` runs the
  test + lint suite on pull requests and pushes to main (Linux);
  `release.yml` is dispatched manually and builds bundles on
  `macos-latest` (Apple Silicon) and `windows-latest` (x64). Tauri
  cannot cross-compile, so each target builds on its native runner.
  `release.yml` also takes a **dry-run** input: the same build, no
  remote tag and no release. Every artifact attaches to the workflow
  run in both modes (`actions/upload-artifact`), which is how an
  installable test build reaches a machine with no toolchain on it —
  the only way to exercise vendor hardware CI cannot reach. Kept as one
  mode of the release workflow rather than a second per-PR workflow: a
  test build and a release must be the same build to be worth
  anything, and a cross-platform bundle on every PR would undo the
  cheap-Linux-CI split.
- **Task files: Markdown with a YAML front-matter header** — `adopted`
  2026-12-10 for `tasks/`, replacing `plans/tasks/roadmap.md`,
  `plans/backlog.md` and the owner review queue: one file per item, the
  header carrying status, roadmap order, PR links and review feedback,
  so each is machine-checkable and mirrors 1:1 into the running-backlog
  artifact (a claude.ai artifact whose database is the owner's live
  view). Format in `tasks/README.md`. Rejected: one JSON/YAML file per
  item (task bodies are long prose) and keeping the lists as separate
  Markdown files (three copies of state that drifted). Reconsidered
  2026-12-10 when the owner allowed JSON files to ease the round trip
  with the artifact: kept Markdown, since agents edit the bodies daily
  and a JSON string body diffs as one line; the task-tracker script's
  `pull` / `push` does the round trip instead.
- **PyYAML** — `adopted` 2026-12-10 for the task-tracker skill's `scripts/tasks.py`, the task-file
  checker (pre-commit) and artifact sync helper. Run through
  `uv run --no-project --with pyyaml`, so no project depends on it.
- **Pinned toolchains** — `adopted` so local and CI run identical
  versions (the workspace opts into `clippy::pedantic`, so a floating
  stable would keep breaking the `-D warnings` gate as new lints land).
  Rust is pinned in [`../rust-toolchain.toml`](../rust-toolchain.toml)
  (rustup auto-installs it); pnpm via the `packageManager` field in
  `apps/gui/package.json` (Corepack / `pnpm/action-setup` honour it).
  Bump either deliberately, fixing any new lints in the same change.
- **`tauri-apps/tauri-action`** (`v0`) — `adopted` to drive
  `tauri build` and upload the resulting bundles to a GitHub Release in
  the release workflow. MIT.
- **`vergen`** (v8, `git` + `gitcl` features; build-dependency in
  `cannet-gui`) — `adopted` to stamp the binary with
  `git describe --tags` at build time so a packaged build reports the
  exact tag/commit it was cut from. The committed version stays `0.0.0`;
  the installer/bundle version is injected from the release tag in CI.
  `gitcl` shells out to the `git` already required to build. MIT /
  Apache-2.0. Also a build-dependency of `cannet-server` since Task 43
  phase 2, stamping the same version string into the mDNS TXT record's
  `ver=` key — same pattern, no new crate.
- **PyInstaller** (Python, GPL-2.0-with-bootloader-exception; the
  exception lets the frozen output ship under any license) — `adopted`
  in Task 31 to freeze the `cannet-local-sidecar` sidecar into a
  self-contained onedir binary (embedded CPython + `grpcio` / `protobuf`
  / `python-can`), so an installed cannet launches the sidecar with no
  Python, `uv`, or network. Run via `uv run --with pyinstaller`; the
  dynamic-import collection recipe is pinned in `scripts/build-sidecar`.
  See [ADR 0036](../docs/adr/0036-frozen-python-can-sidecar.md).
- **`pre-commit`** (Python, MIT) — `adopted` as the local commit-gate
  runner ([`../.pre-commit-config.yaml`](../.pre-commit-config.yaml)).
  Used purely as an orchestrator: every hook is `repo: local` /
  `language: system` and invokes the tools already pinned elsewhere
  (`uv`, `cargo`, `pnpm`), so no third-party hook repos / versions are
  imported. Runs only the fast, lint-style checks (ruff, mypy,
  rustfmt, clippy) — tests, builds, rustdoc and the sidecar freeze are
  CI's alone, decided 2026-12-09 after a full commit gate grew past
  five minutes. Also carries two local guard hooks
  (`scripts/check_local_paths.py`, `scripts/relativize_project_paths.py`)
  that keep machine-local absolute paths out of the repo. Installed per-clone via
  `pre-commit install`; the tool itself is a dev-only dependency
  (`uv tool install pre-commit` / `pipx`).
- **`cargo-packager` 0.11.8** (CrabNebula; Rust CLI, MIT / Apache-2.0)
  — `adopted` in Task 64 for the **Windows NSIS server installer only**,
  as a CI/dev tool (`cargo install cargo-packager --locked --version
  0.11.8`), never a workspace dependency. It downloads and caches its own
  pinned NSIS 3.09 toolchain, so no runner needs a separate NSIS install.
  Evaluated hands-on, then shipped: the committed config
  (`crates/cannet-server/packaging/`) installs to
  `%LOCALAPPDATA%\Programs\cannet-server` with the onedir exe-adjacent,
  appends the install dir to the user `PATH`, writes a standard
  uninstall entry, and on uninstall restores the user `PATH`
  byte-for-byte and leaves nothing behind; the installed server,
  launched from an unrelated working directory, found its sidecar and
  enumerated PCAN hardware.
  - The user-`PATH` append has no config field. It rides in
    `nsis.preinstallSection`, which injects verbatim NSIS at top level —
    room for both an install section and an `un.` section, so the entry
    is added and removed symmetrically. The edit itself goes through
    PowerShell's `[Environment]::SetEnvironmentVariable(…, 'User')`: the
    bundled NSIS is built with `NSIS_MAX_STRLEN=1024`, so reading and
    rewriting `PATH` in NSIS strings would silently truncate a long one.
  - The "no Start-menu shortcut" ruling needs `nsis.template` — a
    vendored copy of the upstream 671-line `installer.nsi`. The fork is
    deletion-only (48 lines removed, 623 remain, no line added), so it
    re-applies cleanly across version bumps and a `diff` against the
    pinned upstream copy showing any added line means the fork drifted —
    but it does commit us to re-diffing the template whenever
    `cargo-packager` moves.
  - The install directory has no config field either; `preinstallSection`
    carries an `InstallDir` line, since NSIS accepts that attribute at
    top level. The template's `currentUser` default,
    `$LOCALAPPDATA\<product name>`, is the directory the running server
    already keeps its state in.
  - `rejected` for the Linux `.deb` leg. Its deb writer copies
    `binaries` into `/usr/bin` as real files and `resources` into
    `/usr/lib/<binary>/`, exposes no maintainer-script hook, and its
    `deb.files` map copies through `fs::copy` — so the agreed layout
    (everything under `/usr/lib/cannet-server/`, `/usr/bin/cannet-server`
    a symlink so `current_exe` still resolves beside the onedir) is not
    expressible. The module is `cfg`-gated to Linux/BSD besides, so it
    cannot be exercised on a Windows dev box at all.
  - No macOS flat-package output (formats are `app`, `dmg`, `wix`,
    `nsis`, `deb`, `appimage`, `pacman`), which is why the `.pkg` leg
    uses Apple's `pkgbuild`.
  - Maintenance: 468 stars, repo actively tended (dependency bumps land
    weekly), but the last crates.io release is 0.11.8 from 2025-11-27 and
    62 issues are open. Company-backed (CrabNebula, the Tauri bundler
    extracted for arbitrary binaries), so no single-person bus factor.
  - Rough edges worth knowing: auto-discovery of a standalone
    `packager.toml` fails with an I/O error unless the config sets
    `name`, and the CLI has no version override — the release version
    gets patched into the config (or passed as raw JSON to `-c`) the way
    `tauri.conf.json`'s already is.
- **`cargo-deb` 3.7.0** (Rust CLI, MIT) — `adopted` in Task 64 for the
  Linux `.deb` server package, after `cargo-packager`'s deb writer proved
  unable to express the agreed layout (above). `assets` entries carry an
  explicit target path and octal mode, and a symlink is an asset table of
  `dest` + `link_name` — exactly the shape needed (binary + onedir under
  `/usr/lib/cannet-server/`, `/usr/bin/cannet-server` a symlink). It
  reads `[package.metadata.deb]` from the crate it packages, so the
  config lives with `cannet-server`, and `maintainer-scripts` are
  available if a `postinst` ever becomes necessary (none is planned).
  Single-maintainer project (bus factor 1) but nine years of releases,
  ~2.1M downloads, 23 open issues, 3.7.0 released 2026-05-02.
  - It is pure Rust, so it **built a real `.deb` on the Windows dev
    box** (with a stand-in binary), which is how the layout was checked
    without a Linux runner. Two things only Linux can do: read each
    onedir file's mode (asset `mode` is therefore left off, so the
    frozen launcher keeps its exec bit) and run `dpkg-shlibdeps` for
    `$auto` dependency resolution.
  - `target/release/…` is a magic asset prefix that cargo-deb rewrites
    for whatever `--target` it was given — spelling a cross-compilation
    triple into the config is rejected outright.
  - `--no-strip` is passed so the packaged binary is byte-for-byte the
    one in the tar.gz; the default would strip it, and on this repo's
    profile that also means splitting out debug symbols.
- **`pkgbuild`** (Apple, ships with macOS) — `adopted` in Task 64 to
  build the macOS server `.pkg`: a staged root plus one command in the
  release workflow, no config file. `/etc/paths.d/cannet-server` is how
  the install prefix reaches a login shell's `PATH` — `path_helper`,
  run from `/etc/profile`, reads that directory — so no dotfile is
  edited and uninstalling is `rm` of two paths (a flat package has no
  uninstaller). Present on every macOS runner, so it
  adds no dependency; chosen because `cargo-packager` emits no flat
  package and `.pkg` is the canonical installer for a CLI tool.
- **Code signing / notarization** — `proposed` (deferred). First alpha
  bundles ship **unsigned**; macOS Gatekeeper / Windows SmartScreen warn
  on first run. Signing needs external accounts (Apple Developer Program;
  a Windows OV/EV cert or Azure Trusted Signing) and is wired through
  `tauri-action`'s signing env vars once those exist.

- **`buf`** (`buf breaking`, Buf CLI) — `adopted` 2026-09-20 (task
  145, owner ruling) as a CI check only: `buf breaking` diffs
  `crates/cannet-wire/proto/cannet.proto` against the last release
  tag and fails on any non-additive change inside a package. This is
  the mechanical half of the wire compatibility rule (package-major,
  additive only within a major); the written half lives in the proto
  header and its ADR. A single static binary, pinned by version in
  `ci.yml`; not used for codegen (tonic-prost-build and grpcio-tools keep
  that), so no build dependency changes. Paired with a check that every
  checked-in python gencode tree still matches the proto. Apache-2.0.

### Testing / Profiling

- **Git LFS** — `rejected` 2026-09-18 by owner ruling, after being
  `adopted` 2026-08-26 and wired 2026-08-27 to carry the example
  captures under `examples/`. The whole tracked set came to around
  150 KB, largest file under 60 KB — too small for LFS to buy anything,
  and it cost real failures: a `uv`/`pip` install of the Python client
  from a git URL clones this repo and chokes when `git-lfs` is missing
  or the LFS endpoint is unreachable, and every fresh clone needed
  `git lfs install` plus `git lfs pull` before the Rust suite would
  pass. The captures are plain git blobs now; if a genuinely large
  capture ever has to be committed, LFS can return scoped to it. No
  history rewrite — commits from that window keep their pointers.


- **`tempfile`** crate — `adopted` in Phase 1 (dev-dependency only). Used by
  `cannet-blf` tests to round-trip BLF fixtures through a real file. MIT /
  Apache-2.0.
- **Vitest** (v2, dev-dependency in `apps/gui`) — `adopted` in Phase 2 for
  frontend unit tests. Most suites are the pure logic modules
  (`traceViewport.ts`, `traceColumns.ts`, `trace.ts`, `plotData.ts`,
  `plotCursors.ts`) running without a DOM. Pinned to v2 because v3+
  requires Vite 6+ while the app is on Vite 5. MIT. Run via
  `pnpm --dir apps/gui test`.
- **`@testing-library/react` + `@testing-library/jest-dom` + `jsdom`**
  (dev-dependencies in `apps/gui`) — `adopted` in Phase 4 for the
  occasional React component test where the state machine is worth
  exercising directly (`PlotPanel.dom.test.tsx`: plot-area add/remove,
  picking/moving signals, toggling measurements). uPlot and the Tauri
  `invoke` bridge are `vi.mock`-ed, so these don't need a real canvas or
  backend; the file opts into the `jsdom` environment via a
  `// @vitest-environment jsdom` docblock. MIT. Kept lightweight — the
  pixel-level overlay drawing and canvas event wiring stay untested at
  this layer; their maths live in tested pure modules.
- **`cargo-nextest`** (v0.9.143, MIT / Apache-2.0) — `proposed` then
  **`rejected`** as the runner for the local commit gate. Evaluated
  because it parallelises across test binaries and reports better than
  `cargo test`; measured on Windows (warm target dir), it is *slower*
  here, because it spawns one process per test and Windows process
  creation is expensive:

  | run (warm) | `cargo test` | `cargo nextest run` |
  | --- | --- | --- |
  | `--workspace` (814 tests) | 17.3 s | 18.3 s |
  | `-p cannet-gui` (443 tests) | 4.7–5.2 s | 8.9–9.3 s |
  | `-p cannet-dbc` (111 tests) | 1.0–2.1 s | 3.1 s |

  There is also nothing left to win: the commit gate runs the tests of
  the *touched* crates only, so its test-execution share is 1–5 s, and
  the rest of its cost is codegen and linking, which nextest does not
  change. Against that it would add an unpinned prerequisite for every
  clone (`cargo install cargo-nextest --locked` took 3 m 35 s from
  source here) and would silently stop running doctests — the workspace
  has none today, so nothing is lost yet, but a future one would be
  invisible locally while CI kept running it. Revisit if the workspace's
  test *execution* time (not build time) becomes the gate's bottleneck.

- **`tungstenite`** (v0.30, no default features, `handshake` only) +
  **`ureq`** (v3, no default features) + **`png`** (v0.18) +
  **`base64`** (v0.22), all in `crates/cannet-perf-measurement` — `adopted`
  for the harness's visual-parity check (`screenshot` /
  `screenshot-diff`). The capture drives the shipping GUI's WebView2 over
  the Chrome DevTools Protocol: `ureq` does the one plain-HTTP GET that
  finds the page target (`/json/list`), `tungstenite` carries the CDP
  command channel, `base64` decodes the returned image, and `png`
  decodes/encodes for the pixel diff and its artifact. All four are
  TLS-free here (the endpoint is `127.0.0.1`), which is why the two
  network crates are taken with default features off — no rustls /
  native-tls enters the tree. The alternative, a platform window-capture
  crate, would have added an OS-API dependency for something WebView2
  already exposes, and would have photographed whatever occluded the
  window. Chromium-only by construction, so the check is Windows-only;
  see the crate README. MIT / Apache-2.0.

- **ruff** + **mypy** (dev-dependencies in each Python package —
  `servers/cannet-local-sidecar`, `clients/cannet-python-client`,
  `libs/cannet-python-wire` — pinned via their `uv.lock`s) —
  `adopted` for the Python packages. ruff does both linting and
  black-compatible formatting in one tool; mypy type-checks each
  package (the generated `_proto/` gRPC stubs, now in
  `cannet-python-wire`, are excluded — machine-emitted, not
  hand-maintained — and the dynamically-populated protobuf module is
  treated as untyped). pytest already covered the test suites. All
  four run per package in the CI `python` / `python-client` /
  `python-wire` jobs. ruff is from Astral, like the `uv` already
  in use. MIT / (mypy) MIT.

- **`memory-stats`** crate — `proposed` then **`rejected`** (replaced by
  `sysinfo`, below) for the crash health recorder. It reads only the
  *current* process's RSS; the WebView runs in *separate* processes
  (WebView2 on Windows, WebKitGTK on Linux), which are the larger memory
  consumers and the ones a crash needs accounted for. Capturing those
  requires enumerating the process tree, which `memory-stats` can't do.
- **`sysinfo`** crate (v0.33, runtime dependency in `apps/gui/src-tauri`,
  `system` feature only) — `adopted` for the on-disk crash health
  recorder (`crash.rs`). Once a second it sums RSS over the host process
  and every descendant, so the WebView's processes are folded into the
  `tree_mb` figure on Windows / Linux; the rolling crash log then records
  memory growth up to an instant, uncatchable death (OOM `abort`, stack
  overflow, native crash). The workspace forbids `unsafe`, so a crate is
  required to wrap the per-OS process APIs. **macOS limitation:** the
  WebKit helpers are launchd-owned XPC services, not our descendants, so
  `tree_mb` counts the host only there — attributing them needs the
  private "responsible process" API + `unsafe`, deliberately not pulled
  in for a diagnostic. MIT.

- **`chrono`** crate (v0.4, runtime dependency in `crates/cannet-log`,
  `default-features = false`, `std` only) — `adopted` to render
  ISO-8601 / RFC-3339 UTC timestamps on rolling-log lines. Already
  present transitively, so this only makes the dependency direct; the
  `clock` feature is intentionally off (we format an epoch-ms value,
  never read the wall clock through chrono). Held by `cannet-log` rather
  than by each host, so the GUI's `cannet.log` and the server's
  `cannet-server.log` stamp instants identically by construction.
  MIT / Apache-2.0. **Extended 2026-09-06** (task 137, owner ruling):
  `adopted` as a direct `cannet-gui` dependency for export/logger
  name-template resolution — user strftime format strings pass
  straight through to chrono (no subset), with the host validating
  and returning polished error messages to the frontend. **Narrowed
  2026-10-07** (task 165): the strftime use is withdrawn — see the
  strftime entry below; `cannet-gui` keeps `chrono` for calendar
  arithmetic under the hand-rolled date pattern and for its other uses
  (`chrono::Local` in the logger, and elsewhere).

- **TR35 date patterns (Unicode LDML date format patterns), hand-rolled
  subset** — `adopted` (2026-10-07, task 165, owner ruling;
  [ADR 0062](../docs/adr/0062-one-date-pattern.md)) as the one notation
  for user-written calendar-time formats: the `{start:…}` / `{now:…}`
  name-template tokens now, the display setting next. `yyyy-MM-dd
  HH:mm:ss`. Implemented twice with no new dependency — the host's
  `date_pattern.rs` (over `chrono`'s calendar fields) and the
  frontend's `datePattern.ts` (over `Date`'s UTC fields, `Intl` for the
  display-only zone name) — held identical by one shared vector file
  (`apps/gui/src/datePattern.vectors.json`) both test suites read.

- **strftime (`chrono` format strings) for user-facing patterns** —
  `rejected` (2026-10-07, task 165, owner: "I don't love the strftime
  behavior we've got; it's not as intuitive"). Removed from the name
  templates with no legacy path: a saved `{start:%Y-%m-%d}` reports the
  pattern error until retyped. `chrono` itself stays (entry above).

- **`date-fns`** (`format`) — `rejected` (2026-10-07, task 165) for
  date patterns: frontend only, so it gives the host's file-name side
  nothing and parity would still rest on a hand-rolled Rust twin.

- **ICU4X** (`icu_datetime`) — `rejected` (2026-10-07, task 165) for
  date patterns: no pattern-string API for arbitrary user patterns,
  and megabytes of locale data to render one English format.

- **A dedicated log-file crate rather than `tracing-appender`** —
  `rejected` (2026-08-13) for the server's rolling logfile. The workspace
  already has `tracing` / `tracing-subscriber` (the GUI's dev-stderr
  layer), and `tracing-appender`'s rotation is time-based with a
  background writer thread — neither the size cap nor the
  flush-on-every-write that make an instant death still leave evidence.
  The behaviour wanted is ~40 lines of `std::fs`, so it lives in the
  first-party `crates/cannet-log` and both hosts share it. No new
  external dependency was taken.

*Profiling instrumentation TBD — populated in Phase 7.*
