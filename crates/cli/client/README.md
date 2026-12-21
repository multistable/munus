# munus-client

The client of munus: it speaks the wire over HTTP to a munus server, an act, a signal, a read or a wait at a time. It calls a server written `https://` over TLS, trusting the platform's roots or a bundle the program gives, and one written `http://` only at an address of this machine or a private network, so that a token never crosses the internet in clear. It tries an act again under its id, and where no answer says whether the act was recorded, it hands back a retry that a later process can send.

`Client::act` sends an act never sent before. An act left unsure is sent again with `Client::again` and its retry, never with `act` under the same id. A retry holds the act whole, the message's content among it, so it is as private as the message.

It promises a stable interface, as `munus-wire` does: of munus's crates, only these two do.

The documentation is at <https://docs.rs/munus-client>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
