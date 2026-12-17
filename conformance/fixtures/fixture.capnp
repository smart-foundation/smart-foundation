@0x9f3a7c21b4d8e5a6;
# A FIXTURE schema — deliberately OUTSIDE the canonical contract tree, and
# deliberately NOT compiled into any client.
#
# It exists to prove one thing: a client can call a schema it has NEVER
# compiled. The fixture host serves this interface (it compiles the fixture
# for ITSELF, the way a real service compiles its own contract), and a client
# reaches it through the GENERIC path: the registry names the method, the
# service publishes the schema's node tree, and the client addresses the call
# from the contract's own introspection — with no generated binding on the
# client side at all.
#
# PORTED from `smart-cli-ng/tests/fixtures/fixture.capnp`, with three
# additions the conformance suite needs to exercise the FAILURE paths
# honestly (a provider that can only say "yes" cannot prove an error model):
#
#   * `broken @2` — the fixture host does NOT implement it. A client that
#     calls a method the provider does not serve must be told so, with a
#     reason (the published exit-code table's row 3).
#   * `hang @3` — the fixture host answers it with NOTHING, ever. Only the
#     caller's deadline ends it (row 5).
#   * `fail @4` — the fixture host answers it with the contract's generic
#     failure (row 1).
#
# The ORIGINAL property is preserved: the ordinals are SEQUENTIAL, so the
# method a client addresses generically is NOT the first one. A client that
# addresses ordinal 0 by habit (or by a hand-written table) calls the wrong
# method and the proof fails loudly, not quietly.

struct EchoRequest {
    host @0 :Text;
    count @1 :UInt32 = 1;
}

struct EchoResponse {
    pong @0 :Text;
    count @1 :UInt32;
    ok @2 :Bool;
}

interface Echo {
    # The ordinals are SEQUENTIAL, so the method the client addresses generically
    # is NOT the first one: a client that addresses ordinal 0 by habit (or
    # by a hand-written table) calls the wrong method and the proof fails
    # loudly, not quietly.
    ping @0 () -> (response :EchoResponse);
    echo @1 (host :Text, count :UInt32 = 1) -> (response :EchoResponse);
    # Not implemented by the fixture host: the "unavailable, with a reason" path.
    broken @2 (host :Text) -> (response :EchoResponse);
    # Never answered by the fixture host: the caller's deadline path.
    hang @3 () -> (response :EchoResponse);
    # Answered with the contract's generic failure: the "the call failed" path.
    fail @4 (host :Text) -> (response :EchoResponse);
}
