---
n: 64
title: Mux arm membership is invisible outside the Database panel
status: open
sev: un
src: backlog
kind: '[ui]'
area: DBC view
created: '2026-08-27'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Task 63 groups a multiplexed message's signals under their arm in the
Database tree, but the plot panel's signal picker (`list_signals`) and
the signals view still list them flat — for the BMS service-event
message that's 46 entries with no clue which of the 9 events each
rides. Consider carrying the arm label into the picker's entry text.
