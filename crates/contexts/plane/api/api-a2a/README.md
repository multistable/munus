# munus-api-a2a

A2A 1.0 over a munus machine: each address of a space is an agent with a card of its own, and a client of A2A reads its tasks there, over JSON-RPC or HTTP+JSON. It translates A2A to the machine's calls, and decides nothing.

It promises no stable interface: of munus's crates, only `munus-wire` and `munus-client` do.

The documentation is at <https://docs.rs/munus-api-a2a>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
