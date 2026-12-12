<!-- begin generated line -->
The driven side: one adapter for each supplier.
<!-- end generated line -->
Each imports `ports`, `domain`, `utils` and its supplier, if one.

## Map

<!-- begin generated map -->
- [`anchor-file/`](anchor-file/AGENTS.md): the anchor as a file: the store port's anchor in one file outside what a backup restores, written whole.
- [`anchor-object/`](anchor-object/AGENTS.md): the anchor as an object: the store port's anchor kept in one object of an object store, written whole by a conditional write.
- [`identity-oidc/`](identity-oidc/AGENTS.md): the identity seam over OIDC: tokens checked by each issuer's keys.
- [`store-embedded/`](store-embedded/AGENTS.md): the embedded store: the store's port kept in SQLite, the one crate that reaches it.
- [`store-postgres/`](store-postgres/AGENTS.md): the store on Postgres: the store's port kept in a schema of a database it is given, the one crate that reaches Postgres.
<!-- end generated map -->
