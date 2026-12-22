Other languages' clients.
A member outside the Rust workspace. It imports nothing of the workspace, and nothing imports it.

## Rules

- **A client's models and refusals are generated from the wire's schemas and registry, never copied,** so that a shape changes in one place. Held by each client's suite, which `verify` runs when `crates/` changes.
- **A client keeps an act's id and bytes across every attempt,** so that a lost answer never lands an act twice. Held by each client's suite.
- **Each client is its own package, with its own lock.**

## Map

<!-- begin generated map -->
- [`python/`](python/AGENTS.md): the Python client, `munus-client`: the wire's shapes as typed models, its refusals as exceptions, and the rules on retrying an act.
- [`typescript/`](typescript/AGENTS.md): the TypeScript client, `@munus/client`: its calls, the wire's shapes as types, its reasons, its failures as errors, and an act's digest.
<!-- end generated map -->
