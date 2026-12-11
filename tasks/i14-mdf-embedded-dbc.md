---
n: 14
title: 'Task 84: An MF4''s Embedded Databases Decode Its Frames'
status: doing
sev: un
src: pending
kind: Pending close-out · task 84
area: plans/tasks/pending-closeout
created: '2026-08-16'
updated: '2026-12-06'
found: plans/tasks at doc-closeout-2 (9923a4c)
prs:
- number: 590
  title: 'MDF: the census says which bus channels a capture''s databases are for'
  state: open
review:
- date: '2026-12-06'
  kind: acceptance
  state: open
  by: review queue
  text: |-
    **Task 84 — DBCs embedded in an MF4** (`mdf-attachment-channels` →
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
---

> Opened by owner ruling 2026-08-16. Groomed with the owner
> 2026-11-20; in progress.

## Problem

An MF4 can carry the databases it was recorded against as `##AT`
attachments. Import parses them into the loaded set under
`<capture>#<attachment name>`, but nothing follows from that:

- **They decode nothing.** A database assigned to no bus applies to no
  frame, an embedded one is installed assigned to nothing, and the only
  place a bus is assigned — the project panel's DBC list — never learns
  it exists.
- **They leak.** The frontend's DBC list is replaced by the host's whole
  set on the next add, remove or window reload. From then on the
  embedded database is in the project's list, and a save writes its
  `#` identity into the project file as a path that cannot be read back.
- **Reload DBCs drops them**, because it re-reads every listed path from
  disk.
- **Save Capture to MDF drops them**, because it reads each attachment's
  bytes back from disk by path.

## Design (owner rulings, 2026-11-20)

- **Assignable, not saved.** A capture's databases appear in the project
  panel's DBC list, marked as the capture's, with the ordinary bus
  assignment. They are never written into a project file.
- **The import dialog assigns.** It lists the capture's databases beside
  the channel → bus rows, and each is assigned to the buses chosen
  there. Nothing is assigned that the dialog did not say.
- **A file may say which channels a database is for**, and the dialog
  starts from what it says. The one way read is the one python-can
  writes and asammdf decodes by: a frame group's `CAN_DataFrame`
  channel links the attachment (`cn_at_reference`). It ties a database
  to a channel *group*, so what it names is the bus channels that
  group's frames were recorded on. cannet invents no mechanism of its
  own. A file that links nothing says nothing.
- **The dialog is the channel-mapping dialog**, with a *Databases*
  section under the channel rows when the capture carries any: one row
  per database with a bus picker (several buses, or none). A row starts
  on the buses its named channels are mapped to, follows the channel
  rows until the user changes it, and is inert while *CAN messages* is
  unticked.
- **An import adds to them.** Importing another MF4 keeps the databases
  an earlier capture brought, so an MF4 can be how a set of databases
  arrives; a capture replaces only what it carries its own copy of, by
  the attachment's name. The project's own are untouched. The Database
  view marks each with the capture file it came from.
- **Save Capture to MDF says it too.** Data frames are written one
  `CAN_DataFrame` group per bus channel, and each group links the
  databases assigned to its bus — a link names a whole group, so one
  group for every channel could only say "every channel". A capture's
  own databases are carried through a save from the bytes they arrived
  with.
- **Restore brings them back.** A capture restored from its scratch
  restores the databases it arrived with and their bus assignments —
  they are written beside the capture, stamped with its identity, and
  reinstalled before its signal caches are judged. An MF4 with
  databases reads as a project: its channels are buses, its attachments
  the DBC list.

### Open with the owner

- The dialog's starting assignment for a database the file names no
  channel for. Assumed until ruled: the one mapped bus when the file has
  a single channel, unassigned otherwise.

## Phases

1. **The MDF crate reads the channel reference.** A channel block with
   attachment links parses (its fixed fields sit after a variable link
   list), and the census reports each attachment with the bus channels
   the capture names for it.
2. **Host.** The scan the dialog reads carries the databases and their
   channels; the import takes the dialog's assignments; a capture's own
   databases survive a re-export.
3. **Frontend.** The dialog's database rows; the project panel lists
   capture databases as assignable and unsaved; Reload DBCs and project
   save leave them alone.
4. **Restore.** A restored capture brings back its databases and their
   assignments.

## Out of scope

- Name-matching file-backed signals against DBC definitions, and enum
  labels for file-backed content resolving through the capture's own
  database. Both wait on this task and are not part of it.
- Extracting an embedded database to disk.

## Exit criteria

- Importing an MF4 whose frame channel links a database opens the
  dialog with that database assigned to the buses its channels map to;
  importing decodes the frames with it.
- An MF4 that links nothing imports with whatever the dialog assigned.
- Save Capture to MDF then re-import opens with the same assignment,
  and keeps a capture's own databases.
- A project saved after an MF4 import names no capture database.
- Reload DBCs keeps a capture database loaded and assigned.
- A capture restored from its scratch comes back with its databases
  assigned as they were.
- README § MDF import and export, `docs/CONTEXT.md` and the MDF crate's
  rustdoc say what the code does.

## Status

- 2026-11-20 — phase 1 done: `cannet-mdf` reads a channel block with
  attachment links and the census reports each attachment's bus
  channels. Checked against an asammdf-written capture and a copy of it
  whose frame channel links its databases; asammdf opens the copy.
- 2026-11-20 — the import assigns: the scan lists the capture's
  databases with their channels, the channel-mapping dialog has its
  *Databases* section, and `import_mdf` assigns each database to the
  buses chosen. Still to do: the project panel listing (and with it the
  leak into a saved project and Reload DBCs), a capture's own databases
  surviving a re-export, and restore.
- 2026-11-20 — the writer groups data frames by bus channel and links
  each group's databases; Save Capture to MDF writes the assignment and
  carries a capture's own databases. The asammdf oracle reads the new
  layout and decodes each bus with the database linked to it.
- 2026-11-20 — the project panel lists a capture's databases, marked,
  assignable and removable; a saved project and Reload DBCs leave them
  out. The panel's label for a database on no bus says so.
- 2026-11-20 — restore: the capture's scratch keeps its databases and
  their buses, and restoring the capture reinstalls them. Every piece
  is covered by tests; the paths end to end — import to decoded trace,
  relaunch to restored assignment — are not exercised in the app, and
  wait on the owner. A capture is only ever restored for an open
  project file, so a session with none restores nothing, as before.
- 2026-11-20 — owner ruling: a new MF4 import drops the previous
  capture's databases, and the Database view says which capture a
  database came from. Both in.
