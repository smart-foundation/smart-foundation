# Smart Foundation Charter

## What Smart Foundation is

Smart Foundation builds timeless software. The only constant is change, so
the Foundation exists to solve the problems that deserve solutions built to
last: creative apps, productive apps, tools and libraries. Its full shape is
deliberately not fixed today. What is fixed is how anything enters, is proved,
is certified and is retired.

The Foundation is a neutral referee. It owns the agreement that lets many
implementations, many clients, many toolkits and many products exist without
editing anything that already exists. Only two things are singular, by
necessity and not by preference: the contract tree (two truths is a broken
contract) and each published artifact name (two crates with one name is a
broken install).

## What the Foundation owns

- **The contract**: the grammar of schemas, IDs and vocabulary, in the
  `smart-protocol-official` tree and its Rust bindings in
  `smart-protocol-rs`. The contract is source available under BUSL-1.1.
  The accurate words are "source available", never "open source" for the
  contract layer.
- **The conformance suite**: the shared tests in `conformance/`, written from
  the schema alone, that any implementation or client can run.
- **The certification mark and the certified list**: a machine produced
  certificate from a suite run is honoured by the mark, and certified
  implementations are listed publicly.
- **The laws and gates in this repository**: `LAWS.md`, `GATES.md`, the gate
  scripts and the generated `inventory.json`.
- **Merge authority**: outside code and suggestions are welcome from people,
  communities and AI. The Foundation decides which additions are merged, and
  merges only what is proven correct and architecturally right.

## What the Foundation is not

- It runs **no service**. It owns no daemon, no host, no relay and no
  required background process. Certification never depends on the
  Foundation's permission: a third party can run the suite and produce a
  certificate the mark honours.
- It blesses **no toolkit, no platform, no transport, no model and no
  product**. Choosing one today is what makes another impossible tomorrow.
- It owns **no implementation internals**. Internal mechanisms stay inside
  the component that implements them. The contract sees only what crosses
  the wire.
- It is **not a UI framework, not an operating system, not a library and not
  a daemon**. It is the agreement that makes those things replaceable.
- It does not endorse a "winning" implementation. A foundation that needs
  its owners to win is a product with better branding.

## Openness without exploitation

The Foundation likes open source and is fair. People and communities are one
with the Foundation: they may contribute freely and safely, AI written code
is welcome when it is proven correct, and contributors are treated fairly
and never exploited. In return the Foundation holds merge authority and
keeps the singular things singular, so work offered in good faith is not
quietly forked into a second truth.

## The durability test

For every decision: would this still be true in ten years if the toolkits,
the company size and the hardware all changed? If not, it is not adopted.

## Money

Money is not decided yet. As the value of the Foundation grows, the ways to
earn multiply. Nothing in this charter is a revenue promise; earning follows
proven value, and nothing is sold before a third party is certified.
