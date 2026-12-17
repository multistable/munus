The Rust workspace: every crate of the product, in the folder of its row, its context and its layer.
What each row and layer may import is `map.toml`.

## Rules

- **A crate's folder is its row, its context and its layer, and each leaf folder is its crate's word,** so that a path says where a crate stands. Held by MAP-002.
- **Imports run downward only:** hosts, connectors, cli, contexts, mechanisms, wire, utils; and in a context, api, application, infrastructure, ports, domain; so that a lower crate never knows a higher one. Held by MAP-001, MAP-004 and MAP-005.
- **The clients' side never imports a context:** connectors and cli reach the server only through wire, because the two stacks split there. Held by MAP-003.
- **Only a host imports infrastructure,** because infrastructure is the only way in for a supplier, one adapter each. Held by MAP-007.
- **A fake (`<port>-memory`) or a suite (`<port>-suite`) is only ever a test's dependency,** because it stands in for the outside world or checks adapters, and no program ships it. Held by MAP-012.
- **The plane never imports search;** search imports the plane's ports and domain, because search advises and never decides. Held by MAP-001.
- **A new row needs a new direction of dependency; a new context, a word that changes meaning; a new crate, a boundary that a module cannot hold or a second program;** a crate of utils also two users today and no policy. Otherwise the new thing is a module.

## Map

<!-- begin generated map -->
- [`hosts/`](hosts/AGENTS.md): programs. They compose, and hold no logic.
- [`connectors/`](connectors/AGENTS.md): the wire joined to one foreign system each, outside the server.
- [`cli/`](cli/AGENTS.md): what speaks only the wire.
- [`contexts/`](contexts/AGENTS.md): the bounded contexts.
- [`wire/`](wire/AGENTS.md): the published language: the shapes that the command line speaks, with their schemas.
- [`utils/`](utils/AGENTS.md): plumbing that carries no policy, each crate named for its one job.
<!-- end generated map -->

## Language

Owns:

- **row**: a folder of `crates/` whose crates import only from the rows below it.
- **layer**: one of a context's five folders, from api down to domain.
- **port**: a trait that application calls and infrastructure implements.
- **adapter**: a crate on either side of a port. A driving adapter, in api, adapts a transport and never decides; a driven adapter, in infrastructure, speaks to one supplier.
- **connector**: a crate that joins the wire to exactly one foreign system or protocol, outside the server.
- **host**: a program somebody runs. It composes, and it neither decides nor translates.
- **supplier**: a third-party crate that speaks to an outside system. A **library** is general machinery.

Never says: `common`, as a crate's name; api for HTTP.

## Commands

```sh
cargo metadata --format-version 1 --no-deps  # the workspace's members
cargo xtask verify --fast  # among the lints, `map`: every crate against map.toml
cargo xtask explain ID  # a rule of the map by its id: its reason, its fix and its case that must fail
```

## Pointers

- [`map.toml`](map.toml)
