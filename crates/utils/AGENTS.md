<!-- begin generated line -->
Plumbing that carries no policy, each crate named for its one job.
<!-- end generated line -->
The row `utils`. Its crates import nothing of the workspace; every row may import them.

## Rules

- **A crate here carries no policy: no rule of the plane, no guardrail of its own choosing, nothing about the rows above it;** what it is told to allow, its caller passes in, so that it is machinery any row can trust to do one job. Held by MAP-001, since a crate here imports nothing of the workspace.
- **A crate here is named for its one job, never `common`,** and is made when two users need it, or when its plan names its second, as `egress`'s names the push to an A2A endpoint. Otherwise the thing is a module of its user.

## Map

<!-- begin generated map -->
- [`egress/`](egress/AGENTS.md): the outbound call to an address that a user registered, guarded against a forged address.
- [`listen/`](listen/AGENTS.md): an HTTP listener that holds every caller to the bounds its user gives it.
- [`postgres-address/`](postgres-address/AGENTS.md): the address of a Postgres database, read one way: its keys decoded, each given once, each one the store reads, and no password in it.
<!-- end generated map -->

## Pointers

- [The rows and what each may import](../map.toml)
