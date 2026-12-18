# Decision 0002: Closed app suite and coverage ledger as the anti-swamp mechanism

- Decided: 2026-12-17
- Decided by: owner of Smart Foundation

## Context

The box already held many overlapping app trees, copied prototypes and
duplicate crates. Without a rule for what may enter, the suite grows by
enthusiasm instead of need, every tree becomes a second truth, and the
ecosystem drowns in its own prototypes. The owner required the opposite:
a bounded suite where every member earns its place by proof, and gaps are
visible instead of papered over with another half finished app.

## Decision

The app suite is closed and derived: 29 apps covering 13 fixed human
needs, with 12 named core apps (clipboard, files, editor, terminal,
settings, launcher, search, notifications, packages, update, permissions,
viewer). A new app enters only by filling a named gap in the needs set or
the capability coverage grid; a new need requires a reason a human has.
Coverage is kept in one generated coverage ledger with two grids, capability
coverage per (capability family, reference host) and needs coverage per
need. A cell is filled by a certified backend or shipped app, or by a
generated absence record with the reason. Unowned trees are frozen with a
receipt (see `FROZEN.md`), never silently accumulated or deleted.

## Reason

A closed, derived list is the only mechanism that stops the swamp without
stopping judgement calls: disagreement moves to "which named gap does this
fill", where it can be settled by evidence. The generated ledger makes
gaps visible before anyone argues about them, which hand written surveys
never did.

## What would reverse it

Adding a fourteenth need with its human reason, recorded in a successor
receipt, would reopen the suite by exactly that need. Removing the ledger
or opening the list to apps without a named gap would reverse this
decision outright; nothing short of a receipt with that intent should be
read as doing so.
