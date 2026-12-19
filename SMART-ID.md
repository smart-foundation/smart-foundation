# Smart ID, in one page

## What a Smart ID is

A Smart ID is a proven capability, not a name. It proves that a holder can
do one specific thing (a named capability in the contract) on agreement
both sides can check: the schema IDs of the contract, and a handshake in
which the other side announces which schemas it serves. The identity lives
in the capability layer of the contract (`capability.capnp`: issue,
attenuate, transfer, revoke), so it is verified by capability, not by a
name. A username can be typed by anyone; a capability either is presented
and accepted under the contract, or it is not.

What it deliberately does **not** do: it is not an account, not a login, not
a tracking identity, and not a certificate issued by a central authority.
There is no password database, no central registry of people, and no
Foundation-run service to ask. The Foundation owns the nouns and the
referee (the contract and the conformance suite); it owns no running
service, and a third party can run the suite without our permission.

## Verify it yourself, in three steps

1. **Read the contract.** Clone
   `https://github.com/smart-foundation/smart-protocol-official` and read
   `docs/implementer.md`, `docs/GLOSSARY.md` and `docs/FAQ.md` in it. No
   build is needed to read the grammar.
2. **Add the published crate.** In a new Rust project:
   `cargo add smart-protocol --git https://github.com/smart-foundation/smart-protocol-rs`
   (with the `std` and `domain-ai` features enabled). The generated
   bindings expose the contract's own facts, for example
   `smart_protocol::contract::schema_id("ai")` returning the ai schema ID
   quoted below.
3. **Meet the fixture host.** In this repository, the conformance suite's
   fixture host is a provider with nothing installed behind it, written
   from the schema alone. Its binary runs as
   `fixture-host --socket /tmp/smart-fixture.sock` (usage in
   `conformance/src/bin/fixture-host.rs`) and answers the contract's own
   ABI handshake, announcing namespace `smart-protocol` and the schema IDs
   it serves (`conformance/src/fixture/servers.rs`). **Not yet:** a small
   standalone client program that performs that handshake against the
   fixture host is not published yet; the handshake client code today
   lives inside the conformance crate (`Connection::connect` in
   `conformance/src/transport.rs`).

## One worked example, honestly labelled

The handshake half is real in the tree today. The ai schema carries ID
`@0xa1b2c3d4e5f60109` (`schema/ai.capnp:1` in smart-protocol-official;
decimal 11651590505119482121, the value Master's stranger run printed from
the published crate). The abi schema carries `@0xa1b2c3d4e5f60036`
(`schema/abi.capnp:1`). When a client connects, it declares the schemas
its build speaks; the fixture host answers with namespace
`smart-protocol`, version 0.1.0, and its served schema IDs. That exchange
is the shape of Smart ID verification: both sides prove, in contract IDs,
exactly which grammar they speak, before any capability is trusted.

The personal half is the shape it will take, with the one gap named: a
person proving an identity to one app on one device through an issued
capability has **not yet** been run end to end. It waits for the R1
carrier in the ship plan. Do not read this page as that proof.

## What we are NOT doing

- No account, login, password or profile service, run by us or required
  from anyone.
- No central issuer whose certificate everyone must trust.
- No tracking identity: nothing here follows a person between apps.
- No required desktop, toolkit or daemon: apps stay framework-agnostic
  and cross-platform; the desktop is one optional client, never a
  dependency.

## Surviving a device change

This is the hard part, and today it is **not yet** solved. The shape is
clear because the capability layer already speaks it: capabilities can be
issued, attenuated, transferred and revoked (`capability.capnp`), so an
identity should move by issuing or transferring the capability on the new
device and revoking the old one, with no central account to migrate and
nothing stored about the person anywhere else. What does not exist yet is
the ceremony that makes that safe and easy for a person: how the new
device is recognised, what happens if the old device is lost, and who may
approve the transfer. The ship plan names identity key ceremony and
federation as later scopes, each with its own definition. Until that
definition exists and is proved, Smart ID proves a capability on one
device; it does not yet promise the same person, everywhere, forever.
