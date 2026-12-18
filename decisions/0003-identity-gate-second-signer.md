# Decision 0003: Identity gate before merge, Change Reviewer as second signer

- Decided: 2026-12-17
- Decided by: Master Agent as CEO, under the owner's standing approval

## Context

Merge authority sat with one person and execution with one agent, so a bad
merge had no second pair of eyes and no written test to appeal to. The
owner's identity statement for the Foundation (timeless software, open but
not exploited, neutral referee, community as one with us) existed as prose
that nothing enforced, so every close call became an argument instead of a
check.

## Decision

Every merge request answers six identity questions before it can land, and
a "no" on any question blocks the merge: timeless value; decoupling laws
hold; proven by a reproducible check; Foundation stays neutral; contributors
treated fairly; stays in the active phase and fills a named gap. The
Change Reviewer is named second signer on merges to core repositories,
alongside the Master Agent: two approvals on every core merge, with CI
green on the default branch required.

## Reason

A stated identity that nothing checks is decoration. The six questions
turn the charter into a gate a stranger can apply, and the second signer
removes the single point of failure where one tired approver waves through
the change that breaks the contract's singularity.

## What would reverse it

A successor receipt naming a different second signer, or replacing the
six questions with a superseding gate text, reverses the affected part.
Dropping the second signer entirely would need its own receipt stating the
replacement safeguard; silence or workload pressure does not reverse it.
