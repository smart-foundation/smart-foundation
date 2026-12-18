# Decision 0004: Licence policy for the adoption layer

- Decided: 2026-12-17
- Decided by: Master Agent as CEO, under the owner's standing approval

## Context

Decision 0001 settled the contract layer (BUSL-1.1, source available), but
the rest of the ecosystem had no recorded licence: SDKs and generated
bindings, reference backend crates, the CLI, templates, the conformance
suite, apps, the desktop and the OS profile. Nobody can cleanly contribute
code to a crate with no licence, and the Foundation cannot cleanly accept
it either, so this had to be decided before contributions were invited.

## Decision

- Contract layer (schemas, official repository, bindings repository):
  BUSL-1.1, source available (decision 0001).
- Adoption layer (SDKs and generated bindings, reference backend crates,
  CLI, templates, conformance suite): Apache-2.0.
- Apps, desktop and OS profile: BUSL-1.1 unless a specific surface records
  a different licence in its own repository.

Any departure from this policy is recorded in the repository it applies to
and in a successor receipt here.

## Reason

The standard spreads fastest when the pieces needed to adopt it are freely
usable, while the contract itself and the products keep their protection.
Apache-2.0 on the adoption layer removes the licence question for backend
and bindings authors, and BUSL-1.1 on products keeps a competitor from
re selling the finished suite while the contract stays readable by all.

## What would reverse it

Evidence that Apache-2.0 terms are costing adoption the Foundation needs,
or a counsel backed instruction to align layers, recorded in a successor
receipt naming the affected surface. A single surface may record a
different licence for itself without reversing the policy; the policy is
reversed only by a receipt that says so.
