# munus-store-postgres

The store of munus on Postgres: the store's port kept in a schema of a database it is given, which it makes its own tables in and nothing else. It is the one crate of munus that reaches Postgres.

It promises no stable interface: of munus's crates, only `munus-wire` and `munus-client` do.

The documentation is at <https://docs.rs/munus-store-postgres>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
