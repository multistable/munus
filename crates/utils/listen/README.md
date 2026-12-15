# munus-listen

The HTTP/1.1 listener of munus's servers: it accepts each call within the bounds its user gives it, reads a call's body whole or says it is over its bound, and stops at once or after a drain. What answers a call is its user's.

It promises no stable interface: of munus's crates, only `munus-wire` and `munus-client` do.

The documentation is at <https://docs.rs/munus-listen>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
