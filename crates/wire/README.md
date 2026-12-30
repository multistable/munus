# munus-wire

The published language of munus: the shapes that its command line speaks, with their JSON Schemas (`schemas/`) and the registry of its reasons and codes as data (`registry.v1.json`).

Of munus's crates, only this one and `munus-client` promise a stable interface. A shape changes only in a way that an older client can read, but for the four that a server and a door exchange (`bell.v1`, `rung.v1`, `call.v1`, `called.v1`), which are in preview and may change in any release.

The documentation is at <https://docs.rs/munus-wire>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
