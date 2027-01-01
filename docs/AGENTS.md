The one copy of the public prose. It holds the kernel specification.
A member outside the Rust workspace.

## Rules

- **One home for each fact,** so that two documents never disagree.
- **Plain Markdown,** so that each page reads the same in any viewer.
- **Every file here but a hub is a page of the portal, at its path without `.md`** (a folder's page is its `index.md`), and a page links to another by its relative `.md` path, so that a link works on disk, on the forge and on the site. A link or an anchor that does not resolve, or a `slug`, an `id`, a number prefix or a `README.md` that moves a page from its path, fails the portal's build.
- **What the code needs to know has its home here before the code that uses it lands:** a line of the specification, or a plain reference page with no argument in it, so that the repository stands on its own.

## Map

- `a2a/`: a page and a schema for each of the edge's A2A extensions, `a2a/<name>/v1.md` and `v1.json` (send's three, `v1.request.json`, `v1.answer.json` and `v1.params.json`), at the path its address names; the schemas are written by `cargo xtask gen`, the pages by hand.
- `images/`: the pictures of `../README.md`, each drawn for a light page and a dark one; no page shows them.
- `install.md`: how to install the program and run it: the channels, a server, what its log says, a session, and what the release leaves out.
- `plans.md`: a plan, a send to a list held back until its author reads and applies it: the path as printed, a pass that fails, the refusals on the path and a plan's digest by hand.
- `a2a.md`: A2A over munus: a session with the client example, an agent's card, who calls, the operations, a task read, the extensions, the errors, production's settings, an A2A agent behind an address with a session with the agent example, and what is not served. Its tables of states, operations and errors are written between their markers by `cargo xtask gen` from the edge's own; edit the edge's tables, never the page's.
- `chart.md`: the Helm chart that runs one server on Kubernetes: its values, the store's volume, Postgres, a stop, the pod's security and how the chart is checked.
- `tokens.md`: the token a platform mints for the plane under `oidc`: its issuer's settings, the claims, a person's, an operator's and a run's, and the roles checked at mint.
- `profile.md`: the command line's profile: where it is, the server, the credential's command and the form, their order, how a credential is got and never shown, the refusals, and which leaves reach a served munus.
- `doors.md`: a door over HTTP: opening one, a bell and its headers, the reply, and which addresses a bell reaches; munus's transport until the specification settles one.
- `reasons.md` and `reasons/`: every refusal's reason, a page each at `reasons/<reason>.md` with its code, exit class, causes, fix and details, and their index, written by `cargo xtask gen` from the wire's registry of reasons; edit the registry, never a page.
- `settings.md`: a server's settings, written by `cargo xtask gen` from the settings' table; edit the table, never the page.
- `events.md`: the log's events, each name with its level and the fields its line carries, written by `cargo xtask gen` from the log's registry; edit the registry, never the page.
- `kit.md`: the conformance kit: how an implementation replays the vectors of `../spec/vectors/`, and the format they are written in.
- `release.md`: what a release is and each step of one, for a maintainer and an agent.
- `review.md`: the review standard: how a change is read before it is accepted, what a finding is, what every read answers, the planted faults, the report and the record.
- `spec/`: the kernel specification, `kernel.md`: the text to build from; and its page, `index.md`, which says which version it is, and that a rule marked `[awaits the model]` belongs to no conformance claim; §13's table of the served profile is written by `cargo xtask gen` from the wire's lists and the kit, never by hand.
- `store.md`: what a store must give: the list, the calls in their groups, the one commit and the anchor.
- `versioning.md`: what a version promises, the surfaces and their tiers, and the form of a change's file under `../changes/`, from which `../CHANGELOG.md` is written.

## Language

Owns:

- **specification**: `spec/kernel.md`, which states the kernel exactly enough to be implemented twice and checked by a model.
- **must**: marks what an implementation has to do.
- **clause**: one of the twelve of §9, the contract.
- **property**: what a model of the kernel must hold in every reachable state, P1 to P20, and L1 to L5 under a fair courier (§11).

Every other word is the specification's own, with one meaning; §12 lists those it does not define where it first uses them.

Synonyms to avoid: token, for a credential (§12: a token is what a holder shows at a resource).

## Pointers

- [The kernel specification](spec/kernel.md), §12 for its words
- [The portal, which publishes these pages](../site/AGENTS.md)
