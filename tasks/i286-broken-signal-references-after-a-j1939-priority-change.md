---
n: 286
title: Broken signal references after a J1939 priority change
status: open
sev: un
src: page
kind: '[feat]'
area: DBC view
created: '2026-12-11'
updated: '2026-12-11'
found: Owner, from a field case (2026-12-10)
summary: 'A DBC update that moves a message to a new CAN ID (here a J1939 priority change, 6 → 7) leaves every project reference to its signals unresolved, with no replacement offered. Proposal: on DBC load, find references that no longer resolve, rank candidates by ordered match rules (J1939 priority masking only for J1939 messages), pre-select unambiguous ones in the signal panel, rewrite every reference form together, and treat filter-derived references as their own class. Repro DBCs included.'
---

> Filed 2026-12-11 by the owner from a field case, written up with synthetic names: the message, signal and node names, IDs and both DBCs below are made up for the reproduction, and nothing here comes from the project or databases where it was seen.

Related: item 34 (task 112, the signal reference registry — references that stop resolving), item 251 (task 89, the signal mapping panel this would extend), item 39 (task 132, J1939).

## Summary

When a DBC update moves a message to a new CAN ID, every project reference to its signals stops resolving, and CANnet offers no replacement. In the field case, a J1939 priority change moved dozens of messages and broke over a hundred references: plots, traces, math signals and DBC-tree state went blank. Every reference had exactly one unambiguous match in the new DBC, so CANnet could have remapped them itself.

**Success:** after the DBC reloads, the combobox in the signal panel lists the match options for each broken reference, with the unambiguous match pre-selected. In the field case it listed none, and the signals were replaced by hand.

Some of the affected signals had been added to views through the filter regex rather than picked one by one. Those should not be remapped one by one. The signal mapping panel should show them as their own class of row and flag any filter that broke.

## What changed in the DBC

The DBC is a J1939 database. The update raised the J1939 priority field (bits 26–28 of the 29-bit ID) from 6 to 7. The PGN and source address did not change, so each message is the same J1939 message at a new numeric CAN ID.

| Change | Example | Count |
| --- | --- | --- |
| Priority 6 → 7, PGN and source address unchanged | `0x18FF8911` → `0x1CFF8911` | every message |
| Message renamed along with the ID change | `MsgB` → `MsgB_Renamed` | a few |
| Signal names unchanged | every referenced signal exists in the message at its new ID | all |

Three DBC features make a naive match fail:

- **Long names.** Signal names over 32 characters are shortened in `SG_` lines, and the full name is in `BA_ "SystemSignalLongSymbol"`. Messages use `SystemMessageLongSymbol` the same way. The project stores long names, so matching on `SG_` names misses them.
- **Multiplexing.** A signal can become multiplexed (`m100`) in the new DBC while keeping its name and message.
- **Shared signal names.** The same signal name can exist in more than one message, so a name-only match is ambiguous.

## Where the project stores references

The project identifies a signal by bus, numeric message ID and signal name. The message name is kept only as a label. When an ID moves, every form below breaks at once.

| Form | Where | Example |
| --- | --- | --- |
| Object `{busId, messageId, extended, messageName, signalName}` | plot areas, signal views, math-signal operands | `messageId: 419399953, signalName: "SigA_1"` |
| Signal key `bus\|x:<id>:<signal>` | `primarySignalKey`, keys of `signal_dbc_picks` | `b1\|x:419399953:SigA_1` |
| Message key `bus:<id>:x` | trace `expanded` rows | `b1:419406097:x` |
| DBC-tree key `msg:<bus>::<n>:<dbc>::x<id>` | DBC panel `expanded` | `msg:b1::1:repro.dbc::x419406097` |
| Filter regex | views populated through the filter | open question: stored as the regex, or as the expanded signal list? |

The same layout is also copied into `.cannet/state.json`. The two copies have to be fixed together, or the stale copy may be restored on open.

Stale keys can also go unnoticed. Two `primarySignalKey` values in the field project already pointed at signals renamed in an earlier DBC update, and nothing in the UI showed it.

## Proposed behavior

When a DBC loads or reloads, CANnet should find references that no longer resolve and rank candidate replacements. The candidates should fill the signal panel's combobox. Unambiguous ones are pre-selected, and the rest wait for the user.

**Match rules, tried in order.** The first rule with exactly one match wins.

| # | Rule | Applies to | Field case |
| --- | --- | --- | --- |
| 1 | Same message name, signal name present (ID changed) | any DBC | all but the renamed messages |
| 2 | Same ID with priority bits masked (`id & 0x03FFFFFF`), signal name present | **J1939 messages only** | all, including the renamed |
| 3 | Signal name unique across all loaded DBCs | any DBC | most; ambiguous for shared names (`SharedState`) |
| 4 | Fuzzy signal name within the matched message | any DBC | suggest only, never auto-apply |

**Rule 2 is J1939-specific.** In J1939 the top three ID bits are a priority field, not part of the PGN, so a priority-only change is the same message. On plain extended CAN those bits are ordinary ID bits, and masking them would merge different messages. Apply rule 2 only when the DBC marks the message as J1939 (`BA_ "ProtocolType" "J1939"` with `VFrameFormat` `J1939PG`).

**Requirements**

- Compare long names (`SystemSignalLongSymbol` / `SystemMessageLongSymbol`), not the 32-character `SG_` names.
- Rewrite every reference form at once, including `signal_dbc_picks` keys and expansion keys, and update the stored `messageName`.
- Show filter-derived references as a separate class of row in the signal mapping panel, tagged with the regex and the view it feeds. Don't offer to remap them there. Instead, flag a filter as broken when it matches fewer signals after the reload (or none), and point the user at the filter to fix it.
- Write the project file and `.cannet/state.json` together, so the stale copy can't win on the next open.
- Offer one review step for all changes, grouped by message: old ID/name → new ID/name, the matching rule, and how many references each change affects.
- Mark unresolved references in the UI (a greyed-out signal with a "Find replacement" action) rather than leaving plots blank.
- Back up the project before rewriting it.

**Open question:** should rules 1–2 apply silently with an undo toast, or always go through the review step?

## Reproduction in CANnet

The repro uses two synthetic J1939 DBCs (next section). v2 is v1 with every message moved from priority 6 to 7, plus one example of each edge case. No live bus is needed: the references break at load time.

1. Save the v1 DBC as `repro.dbc`. Create a project, add `repro.dbc` on bus `b1`, and save.
2. Build the references in the table below. Set `SigA_1` as the primary signal, expand `MsgA` in a trace, and expand `MsgB` in the DBC panel.
3. Save and close the project. Confirm `.cannet/state.json` now contains `419399953` (`0x18FF8911`).
4. Overwrite `repro.dbc` with the v2 file, keeping the same file name, and reopen the project.
5. For each row, open the signal in the signal panel and note what the combobox offers.
6. Control run: repeat from step 1 with both files stripped of the `ProtocolType` and `VFrameFormat` lines. Rule 2 must not fire. `SigB_1` should then resolve only through rule 3, and the review step should say so.

| Reference | Built through | Edge case | Expected in mapping panel (rule) | Result |
| --- | --- | --- | --- | --- |
| `SigA_1` | plot area | plain ID change | `MsgA` `0x1CFF8911`, pre-selected (1) |  |
| `SigA_2`, `SigA_3` | signal view, filter regex `^SigA_` | regex-added, filter still matches | one filter row for `^SigA_`, not broken; no per-signal remap rows |  |
| `SigE_Temp01` | signal view, filter regex `^SigE_Temp0` | regex-added, filter stops matching | one filter row for `^SigE_Temp0`, flagged broken (matched 1, now 0); no remap offered |  |
| `SigA_1 * 2` | math signal | operand | operand remapped (1) |  |
| `SigB_1` | plot area | message renamed | `MsgB_Renamed` `0x1CFFA111`, pre-selected (2) |  |
| `SigC_LongNameThatRunsPastThirtyTwoCharacters` | plot area | long name | `MsgC`, matched on the long name (1) |  |
| `SigC_Muxed` | signal view | now multiplexed `m100` | `MsgC`, pre-selected (1) |  |
| `SharedState` in `MsgD` | plot area | name also in `MsgE` | `MsgD` only (1); rule 3 alone would be ambiguous |  |
| `SigE_Temp01` | plot area | signal renamed | `SigE_Temperature01` listed but not pre-selected (4) |  |

After accepting the matches, close and reopen the project once more. Every plot should still show its signal, which confirms `state.json` was rewritten with the project file.

## Test DBCs

Both files parse cleanly with `cantools`. DBC files store extended IDs with bit 31 set, so `2566883601` is `0x18FF8911` (project ID `419399953`) and `2633992465` is `0x1CFF8911`.

**repro-v1.dbc** (priority 6)

```text
VERSION ""

NS_ :

BS_:

BU_: NODE11

BO_ 2566883601 MsgA: 8 NODE11
 SG_ SigA_1 : 0|16@1+ (0.1,0) [0|6553.5] "" Vector__XXX
 SG_ SigA_2 : 16|8@1+ (1,0) [0|255] "" Vector__XXX
 SG_ SigA_3 : 24|8@1+ (1,0) [0|255] "" Vector__XXX

BO_ 2566889745 MsgB: 8 NODE11
 SG_ SigB_1 : 0|32@1+ (1,0) [0|4294967295] "" Vector__XXX

BO_ 2566885649 MsgC: 8 NODE11
 SG_ SigC_LongNameThatRunsPast_0000 : 0|16@1+ (0.1,0) [0|6553.5] "kW" Vector__XXX
 SG_ SigC_Muxed : 40|16@1+ (0.01,0) [0|655.35] "V" Vector__XXX

BO_ 2566885905 MsgD: 8 NODE11
 SG_ SharedState : 0|8@1+ (1,0) [0|255] "" Vector__XXX

BO_ 2566886161 MsgE: 8 NODE11
 SG_ SharedState : 0|8@1+ (1,0) [0|255] "" Vector__XXX
 SG_ SigE_Temp01 : 8|8@1+ (1,-40) [-40|215] "degC" Vector__XXX

BA_DEF_  "ProtocolType" STRING ;
BA_DEF_ BO_  "VFrameFormat" ENUM  "StandardCAN","ExtendedCAN","reserved","J1939PG";
BA_DEF_ SG_  "SystemSignalLongSymbol" STRING ;
BA_DEF_DEF_  "ProtocolType" "";
BA_DEF_DEF_  "VFrameFormat" "J1939PG";
BA_DEF_DEF_  "SystemSignalLongSymbol" "";
BA_ "ProtocolType" "J1939";
BA_ "VFrameFormat" BO_ 2566883601 3;
BA_ "VFrameFormat" BO_ 2566889745 3;
BA_ "VFrameFormat" BO_ 2566885649 3;
BA_ "VFrameFormat" BO_ 2566885905 3;
BA_ "VFrameFormat" BO_ 2566886161 3;
BA_ "SystemSignalLongSymbol" SG_ 2566885649 SigC_LongNameThatRunsPast_0000 "SigC_LongNameThatRunsPastThirtyTwoCharacters";
```

**repro-v2.dbc** (priority 7, `MsgB` renamed, `SigC_Muxed` multiplexed, `SigE_Temp01` renamed)

```text
VERSION ""

NS_ :

BS_:

BU_: NODE11

BO_ 2633992465 MsgA: 8 NODE11
 SG_ SigA_1 : 0|16@1+ (0.1,0) [0|6553.5] "" Vector__XXX
 SG_ SigA_2 : 16|8@1+ (1,0) [0|255] "" Vector__XXX
 SG_ SigA_3 : 24|8@1+ (1,0) [0|255] "" Vector__XXX

BO_ 2633998609 MsgB_Renamed: 8 NODE11
 SG_ SigB_1 : 0|32@1+ (1,0) [0|4294967295] "" Vector__XXX

BO_ 2633994513 MsgC: 8 NODE11
 SG_ SigC_LongNameThatRunsPast_0000 : 0|16@1+ (0.1,0) [0|6553.5] "kW" Vector__XXX
 SG_ SigC_Mux M : 32|8@1+ (1,0) [0|255] "" Vector__XXX
 SG_ SigC_Muxed m100 : 40|16@1+ (0.01,0) [0|655.35] "V" Vector__XXX

BO_ 2633994769 MsgD: 8 NODE11
 SG_ SharedState : 0|8@1+ (1,0) [0|255] "" Vector__XXX

BO_ 2633995025 MsgE: 8 NODE11
 SG_ SharedState : 0|8@1+ (1,0) [0|255] "" Vector__XXX
 SG_ SigE_Temperature01 : 8|8@1+ (1,-40) [-40|215] "degC" Vector__XXX

BA_DEF_  "ProtocolType" STRING ;
BA_DEF_ BO_  "VFrameFormat" ENUM  "StandardCAN","ExtendedCAN","reserved","J1939PG";
BA_DEF_ SG_  "SystemSignalLongSymbol" STRING ;
BA_DEF_DEF_  "ProtocolType" "";
BA_DEF_DEF_  "VFrameFormat" "J1939PG";
BA_DEF_DEF_  "SystemSignalLongSymbol" "";
BA_ "ProtocolType" "J1939";
BA_ "VFrameFormat" BO_ 2633992465 3;
BA_ "VFrameFormat" BO_ 2633998609 3;
BA_ "VFrameFormat" BO_ 2633994513 3;
BA_ "VFrameFormat" BO_ 2633994769 3;
BA_ "VFrameFormat" BO_ 2633995025 3;
BA_ "SystemSignalLongSymbol" SG_ 2633994513 SigC_LongNameThatRunsPast_0000 "SigC_LongNameThatRunsPastThirtyTwoCharacters";
```
