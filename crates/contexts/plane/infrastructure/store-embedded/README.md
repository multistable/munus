# munus-store-embedded

The embedded store of munus: the store's port kept in SQLite, which it compiles in, with its database in memory or in a file. It is the one crate of munus that reaches SQLite.

It promises no stable interface: of munus's crates, only `munus-wire` and `munus-client` do.

The documentation is at <https://docs.rs/munus-store-embedded>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
