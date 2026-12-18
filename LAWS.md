# Smart Foundation Laws

Eight laws. The numbering follows the existing gate runner
(`scripts/foundation_gate.py`) and the conformance crate, so the law codes
printed by the gates mean the same thing here as they do in CI output. Each
law has a statement and the reason behind it. `GATES.md` maps every law to
the machine check that enforces it, or says plainly where no such check
exists yet.

## L1 Contract first, contract only coupling

**Statement:** The schema is the authority. Clients and implementations
depend on the contract and its runtime only, never on an implementation
crate, not even optionally and not even as a dev-dependency.

**Reason:** If a client links an implementation, the implementation becomes
the real contract and every other implementation becomes a fork. Contract
first is what lets a new client, host or language appear without editing
anything that already exists.

## L2 Additive contract

**Statement:** The contract only grows additively. A changed shape takes a
new ID, retired IDs are never reused, unknown fields and unknown variants
are tolerated, and old clients keep working.

**Reason:** A published ID is a promise somebody may already speak. Reusing
or silently reshaping an ID makes two meanings share one name, and peers
then lie to each other while believing they agree. Additive change is the
only kind that survives ten years of toolkits and hardware changing around
it.

## L3 Decoupling

**Statement:** No app is coupled to a desktop, a frontend, a daemon or a
platform. There is no app to desktop coupling, no app to frontend coupling,
no app to daemon coupling and no app to platform coupling. Cross-platform
means the same contract plus a per-host backend crate, never an OS branch
in the app. The desktop is one optional client, the frontend is a
disposable pixel drawer behind an adapter, and a service is an optional
second carrier, never a requirement for basic function.

**Reason:** Coupling is how temporary choices become permanent prisons.
Decoupled layers can be replaced one at a time, which is the whole point of
having a contract worth keeping.

## L4 Honesty

**Statement:** Availability is stated honestly as REAL, DEGRADED or
UNAVAILABLE, with a reason when it is not REAL. DEGRADED is never claimed
as REAL. Every number in a Foundation document is generated or derived,
never written by hand.

**Reason:** A system that hides a missing capability behind a confident
claim wastes everyone's time and breaks trust at the exact moment trust
matters. Generated numbers cannot drift into fiction the way remembered
numbers do.

## L5 Proof before merge

**Statement:** Nothing merges without proof: a reproducible check passes,
AI written code is checked exactly like human code, and the change answers
the identity gate (timeless value, decoupling, proof, neutrality, fair
treatment of contributors, active phase and named gap). A "no" on any
identity question blocks the merge.

**Reason:** Unproven code is a loan taken against the future, at high
interest. Proof before merge keeps the contract singular and keeps
contributors, human or machine, on the same fair footing: the gate, not
the author, decides.

## L6 One truth, one name, fair merge authority

**Statement:** There is one canonical contract tree and one published name
per artifact. Every other contract tree and every duplicate copy is
recorded as frozen or superseded in the inventory. The Foundation holds
merge authority, contributors are credited fairly, and community work is
never exploited.

**Reason:** Two truths is a broken contract and two crates with one name is
a broken install. Singular names keep installs unambiguous, while fair
merge authority keeps the community willing to offer good work in the
first place.

## L7 Ship gate and neutral certification

**Statement:** Nothing publish ready ships without a documented install
path, a test, and a conformance result that is not unknown. Certification
is neutral: a third party can run the suite and produce a certificate the
mark honours, without the Foundation's permission and without running any
service of ours.

**Reason:** Publish ready is a claim, and claims need evidence. Neutral
certification is what makes the referee trustworthy: the Foundation cannot
sell a pass, because anyone can run the suite and check.

## L8 Openness and freeze

**Statement:** A new implementation, client or language adds a file; it
never edits the contract to make room for itself. Nothing is deleted. A
tree that stops being live is frozen with a receipt naming its owner and
successor, and removal happens only with the owner's word.

**Reason:** Openness that requires editing the centre is not openness, it
is a queue. And silent deletion destroys the record of why things were
built, which the next person needs in order not to rebuild the swamp.
