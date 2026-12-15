<!-- begin generated line -->
Driving adapters. Each adapts a transport, and never decides.
<!-- end generated line -->
The layer `api` of the plane: each crate imports `application`, `wire` and `utils`, and reaches a machine through `machine::Speak` alone.

## Map

<!-- begin generated map -->
- [`api-a2a/`](api-a2a/AGENTS.md): A2A 1.0 over a machine: an agent for each address, its card and its tasks, over both HTTP bindings.
- [`api-http/`](api-http/AGENTS.md): the HTTP API of munus: the routes of its version 1 over a machine, who calls, the problem form
<!-- end generated map -->
