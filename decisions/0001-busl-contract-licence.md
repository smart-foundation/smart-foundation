# Decision 0001: BUSL-1.1 for the contract, "source available" wording

- Decided: 2026-12-17
- Decided by: owner of Smart Foundation

## Context

The contract layer (`smart-protocol-official` schemas and the
`smart-protocol-rs` bindings) is the Foundation's core asset and the thing
outsiders must be able to read, implement and build on. Permissive licences
(MIT, BSD, Apache) let anyone embed the contract's value in a competing
closed product without giving anything back, and copyleft (AGPL, SSPL)
costs adoption: companies will not implement a grammar they cannot ship.
Both protocol repositories already carry the BUSL-1.1 licence file and
declare `license = "BUSL-1.1"`.

## Decision

The contract layer is licensed BUSL-1.1 throughout: free to use in
production, not free to offer third parties a product whose primary
function is substantially the same interface or contract. The accurate
public phrase is "source available". The words "open source" are not used
for the contract layer, because BUSL is not an OSI approved licence.

## Reason

BUSL-1.1 protects the moat (the contract cannot be re sold as someone
else's closed product) while charging nothing for adoption, and its change
date converts the work to a permissive licence automatically after the
term. That is the balance the owner asked for: open and fair, but not
exploitable.

## What would reverse it

A later decision receipt, after counsel review, changing the contract
licence (for example to the MPL-2.0 change licence earlier, or to Apache
2.0 outright) if evidence showed BUSL costing more adoption than it saves
in protection. Until such a receipt exists, "source available" stands.
