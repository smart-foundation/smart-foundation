# Smart Foundation Gates

Which machine check enforces each law, and where that check lives. A law
whose gate is "not yet machine-enforced" says so plainly and names the work
item that will enforce it. No gate is invented here: every command below is
a real script in this repository or in the protocol repository.

Two gates run in this repository:

- `sh scripts/check-foundation.sh` : the self-check. Required entry point
  files present, `inventory.json` valid and matching a fresh generation,
  the generator deterministic (two runs byte-identical, with and without
  `--no-timestamp`), every law L1 to L8 mentioned in `LAWS.md` and here,
  and a receipt heading for decisions 0001 to 0005.
- `python3 scripts/foundation_gate.py` : the gate runner over
  `inventory.json` against the trees on disk. Exit 0 means no law below is
  violated, 1 means violations, 2 means the inventory is missing or
  malformed.

The protocol repository gates are `python3 scripts/validate.py` (schema
invariants E1 to E18, with E13 checking interface method ordinals are
sequential and declared in order) and `python3 scripts/check_docs.py`
(documented counts must match the schema tree), both in
`smart-protocol-official/scripts/`.

## L1 Contract first, contract only coupling

- **Gate:** `scripts/foundation_gate.py`, check "clients depend on no
  implementation crate". It reads each client artifact's `Cargo.toml`
  itself (dependencies, dev-dependencies and build-dependencies, including
  optional ones) and reports a violation if any dependency resolves to an
  implementation crate such as `smart-lib`.
- **Also by construction:** the conformance crate in `conformance/` depends
  on the contract crate and the capnp runtimes only, never on an
  implementation crate.

## L2 Additive contract

- **Gate (partial):** `smart-protocol-official/scripts/validate.py`, rule
  E13 (method ordinals sequential and in declared order) and rule E12 (no
  type name declared in two schemas), run in that repository's CI.
- **Not yet machine-enforced:** retired ID reuse and reuse of a published
  schema ID under a changed shape. No script compares today's IDs against
  a released ID registry.
- **Work item:** add an ID registry check to
  `smart-protocol-official/scripts/validate.py` that fails when a
  published schema or type ID reappears with a different shape, or when a
  retired ID is reused.

## L3 Decoupling

- **Gate (partial):** `scripts/foundation_gate.py` check for L1 covers
  client to implementation crate coupling through Cargo manifests.
- **Not yet machine-enforced:** app to desktop, app to frontend and app to
  platform coupling. No script yet scans an app crate for desktop-only,
  toolkit-only or OS-branched product code.
- **Work item:** extend `scripts/foundation_gate.py` with per-app manifest
  and source scans for the decoupling laws in `LAWS.md` L3, as the
  automated form of app gate checks 2, 5 and 6 in the ecosystem map.

## L4 Honesty

- **Gate:** `scripts/foundation_gate.py` check "no hand-authored counts":
  inventory summary numbers are recomputed from the filesystem and
  compared, listed artifacts must exist on disk, and the gate script
  audits itself for hand-written literal counts. Drift is reported by
  `python3 scripts/inventory.py --check` and by
  `scripts/check-foundation.sh`. Documented schema and interface counts
  are enforced by `smart-protocol-official/scripts/check_docs.py`.
- **Not yet machine-enforced end to end:** availability honesty
  (REAL, DEGRADED, UNAVAILABLE). The conformance suite in `conformance/`
  contains the availability assertions, but no backend has a recorded
  conformance result in `inventory.json` yet, so the labels are not yet
  machine-checked for any shipped backend.
- **Work item:** record a conformance result per backend in the inventory
  when its suite run passes, and make `scripts/foundation_gate.py` fail a
  backend that claims REAL with no such record. Until then every backend
  in the inventory carries conformance status unknown, which is the
  honest value.

## L5 Proof before merge

- **Gate:** the exit codes of the scripts above. `validate.py`,
  `check_docs.py`, `sh scripts/check-foundation.sh` and
  `python3 scripts/foundation_gate.py` each exit non-zero on failure, and
  CI on a core repository's default branch is required to run them before
  a merge counts as proven.
- **Not yet machine-enforced:** the two-signature rule (Master Agent plus
  the Change Reviewer as second signer) and the six identity questions.
  These are process gates recorded in decision receipts, not script
  checks, and branch protection requiring green CI is not yet configured
  on every core repository.
- **Work item:** configure branch protection on the core repositories so
  the script gates above and two approvals are required by GitHub itself,
  not by convention.

## L6 One truth, one name, fair merge authority

- **Gate:** `scripts/foundation_gate.py` check "one canonical contract
  tree": exactly one contract tree may be canonical (the inventory marks
  `smart-protocol-official/schema`), every other contract tree found on
  disk must be recorded in `inventory.json` as frozen or superseded, and
  a crate name declared more than once is a violation unless a duplicate
  copy is recorded as frozen or superseded in the inventory.
- **Not yet machine-enforced:** contributor fairness and credit. Fair
  treatment is a Foundation duty recorded in decision receipts; no script
  can check it.
- **Work item:** none planned as a script. The checkable half (is this
  contribution recorded, credited and licensed) belongs in the review
  checklist that accompanies the branch protection work under L5.

## L7 Ship gate and neutral certification

- **Gate:** `scripts/foundation_gate.py` check "publish-ready artifacts
  are shippable": an artifact the inventory marks publish ready must have
  a documented install path, a test, and a conformance status that is not
  unknown. In the current inventory no artifact is marked publish ready,
  because no artifact yet has all three evidences recorded; the gate
  therefore finds nothing to violate, and marking one ready without the
  evidences would fail here.
- **Not yet machine-enforced:** certificate issuance and the certified
  list. The suite exists in `conformance/` and can be run by a third
  party, but no certificate has been issued and the public certified list
  is not generated yet.
- **Work item:** define the certificate record the suite emits on a pass
  and generate the certified list from those records in `conformance/`,
  then teach `scripts/foundation_gate.py` to require the record behind
  any artifact that claims certification.

## L8 Openness and freeze

- **Gate:** `scripts/foundation_gate.py` check "no schema deleted against
  HEAD" (a tracked `.capnp` file deleted in any scanned repository is a
  violation), plus `scripts/check-foundation.sh` requiring the inventory
  and the freeze documents to exist.
- **Not yet machine-enforced:** the freeze receipt itself. `FROZEN.md`
  defines the receipt and `FREEZE-TEMPLATE.md` is its form, but no script
  yet checks that a frozen tree in the inventory has a matching receipt.
- **Work item:** add a receipt check to `scripts/check-foundation.sh` (or
  `scripts/foundation_gate.py`) that fails when a tree recorded frozen in
  `inventory.json` has no receipt under `decisions/` naming its successor.
