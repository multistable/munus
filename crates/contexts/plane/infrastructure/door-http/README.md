# munus-door-http

The door's adapter of munus over HTTP: a bell rung as a `POST` of JSON to the door's URL, carrying the workload's token and the body's `Content-Digest`, through `munus-egress`, which refuses a forged address; a reply read from an answer of status 200, and anything else taken as no reply.

It promises no stable interface: of munus's crates, only `munus-wire` and `munus-client` do.

The documentation is at <https://docs.rs/munus-door-http>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
