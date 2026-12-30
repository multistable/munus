# Versioning

What a version of munus promises, and how each change is recorded.

## What the number tracks

The number is the program's, `munus`. It tracks the command line, the wire, the two crates that promise a stable interface, `munus-wire` and `munus-client`, and the two clients in other languages, `munus-client (Python)` and `munus-client (TypeScript)`.

The program `munus`, those two crates and the two clients carry the program's version. Every other crate is internal and is numbered `0.0.N`, where N rises at every release. Cargo treats each `0.0.N` as incompatible with the last, so nobody floats onto a break. A break inside an internal crate then never forces a breaking bump on the two stable crates, and an internal crate needs no exact pin on another.

## What a bump means before 1.0

- A bump of the middle number, as from 0.1.3 to 0.2.0, may break a stable surface.
- A bump of the last number, as from 0.1.0 to 0.1.1, never does. Cargo and npm already resolve such numbers this way.
- A changed default is a bump of the middle number.
- A fix that makes the program refuse what its specification already says it must refuse is a bump of the middle number, because a setup that worked can start to be refused.
- The oldest compiler supported is the pinned toolchain, `channel` in `rust-toolchain.toml` at the repository's root. It rises only in a bump of the middle number.
- The oldest Python that the Python client runs on, `requires-python` in `sdk/python/pyproject.toml`, and the oldest Node that the TypeScript client runs on, `engines` in `sdk/typescript/package.json`, rise only in a bump of the middle number.

## The surfaces and their tiers

A surface is a part of munus that a version makes promises about. Each has a tier:

- **stable**: it follows the rules of this page;
- **preview**: it may change or go in any release;
- **internal**: it promises nothing to anyone outside the repository.

What is not on this list promises nothing.

| Surface | What it is | Tier |
|---|---|---|
| `munus <path>`, one for each command | a command of the program, with its arguments and flags; `munus describe` lists the commands | stable |
| `exit-classes` | the eight numbers a command exits with, and the code that sets each | stable |
| `output.v1` | the one line of JSON that every command prints, `crates/wire/schemas/output.v1.json` | stable |
| `description.v2` | what `munus describe` returns, `crates/wire/schemas/description.v2.json` | stable |
| `registry.v1` | the registry of reasons and codes as data, `crates/wire/registry.v1.json` | stable |
| `retry.v1` | an act's kept retry, which every client writes and reads, `crates/wire/schemas/retry.v1.json` | stable |
| `health.v1` | what a server answers its operator's read of a space's health (its longest wait, a live registration's door that reads `unreached`, the oldest task or door due, the tasks set aside), `GET /v1/spaces/{space}/health`, `crates/wire/schemas/health.v1.json`; it grows by fields | stable |
| `act.v2`, `advance.v1`, `advanced.v1`, `entry.v2`, `field.v1`, `problem.v1`, `read.v1`, `receipt.v1`, `seen.v1`, `signal.v1`, `signalled.v1`, `waited.v1` | the wire's other published shapes, each `crates/wire/schemas/<name>.json` | stable |
| `metrics` | the page a server answers its space's owner at `GET /metrics`, in the text form collectors read: each series' name, its type and what it measures, and its one label, `reason`; it grows by series | stable |
| `munus-wire` | the crate of the published language | stable |
| `munus-client` | the client crate | stable |
| `munus-client (Python)` | the Python client, the project `munus-client` on PyPI | stable |
| `munus-client (TypeScript)` | the TypeScript client, the package `@munus/client` on npm | stable |
| `store` | the form a server keeps its store in, embedded or on Postgres: its tables, and what the plane wrote in them | stable |
| `log` | the lines a server writes once it listens, and a front's: each event's name, its fields and its `level`; [the log's events](events.md) lists each name with its level and fields, as `munus describe event <name>` gives it | stable |
| `bell.v1`, `rung.v1`, `call.v1`, `called.v1` | what a server and a door exchange when the server rings the door, or calls it to wake what runs there, each `crates/wire/schemas/<name>.json`, and the types of them that `munus-wire` and the Python and TypeScript clients give | preview |
| `a2a` | [A2A over munus](a2a.md): the paths, what a card and a task say, and the address a caller acts as; its extensions change by [their own rule](a2a.md#extensions) | preview |
| `specification` | the kernel specification, [`spec/kernel.md`](spec/kernel.md), which has versions of its own | preview |
| `kit` | the [conformance kit](kit.md)'s vectors, kept by the specification's version | preview |
| `skills` | the skills the program carries, texts for agents: each one's name and text, which `munus describe skill <name>` prints and `munus describe` lists | preview |
| every other crate | each crate that `internal-crates` of `packaging/release.toml` lists | internal |

A change names the surfaces it touches by the names in the first column.

Not on the list, and so promising nothing: a server's settings as keys of its file and as variables (an option of `munus serve` that gives a setting is a flag of that command, and stable), its HTTP paths other than the ones the rows above name, the chart and the image.

The flags `--human` and `--version`, and the variable `MUNUS_OUTPUT` with its values `json` and `human`, belong to the command line and are stable as names and values. The readable form itself is for people: its wording and its layout promise nothing, and a program reads the JSON.

The store is stable by its own rule, which [a store across releases](store.md#a-store-across-releases) gives in full. A release takes a store that any release before it wrote: what the plane wrote, in every spelling since the first; the embedded store's tables, from the first release's; and the Postgres store's, from their fifth version, the first release's. An upgrade moves a store forward and never back: an embedded store's start moves its tables, and on Postgres `munus migrate` moves them, since a server there refuses an older schema as `schema_unmigrated`. From 0.1.0-alpha.5 on, the first release that marks a store, each start that passes its checks, and each `munus migrate` that applies, raises the store's mark to the release's own spelling; and a release started on a store that a later release marked or moved refuses to start, as `store_ahead`, and writes nothing. The releases before it mark nothing, as [the store page's table](store.md#a-store-across-releases) says, and this page promises nothing of them on a later store. So a release may change the store's form without a bump of the middle number. Going back to an earlier release is the way back `docs/store.md` gives.

## What a reader of the wire owes

The program's JSON is the wire. A published shape of a stable surface changes only in a way that an older reader can read, and no schema is closed where a shape may grow. A reader:

- ignores a field that it does not know;
- reads a member of a sum that it does not know as the sum's member for the unknown, which keeps the text it read;
- refuses a major version of the format that it does not know.

The words of a refusal may change in any release: its message, its fix, and the causes that the registry gives its reason. A program reads its `reason` and its `code`.

A server reads the body of a request in munus's own form strictly: it refuses a field that it does not know as `malformed`, naming the field.

A shape's major version is the number in its schema's file name, as in `output.v1.json`. It rises only for a change that an older reader could not read. A reader reads the format's major and minor from `munus describe`.

## What a caller of a client owes

A release may add a kind of failure to a client, and a kind added is not a break. So a caller keeps a branch for a kind it does not know:

- every enum that `munus-client` exports, `Class` among them, is `#[non_exhaustive]`, and a `match` on one ends in a wildcard arm under the members it names;
- a `switch` on the `kind` of the TypeScript client's `Failure` keeps a `default` branch.

## Deprecation

Before 1.0, a deprecated command, flag or JSON field keeps working for at least one release after it starts to warn, and is removed only in a bump of the middle number.

A deprecation is told in four places: a field in the JSON output and a line on standard error, `#[deprecated]` in the crates, and the changelog, as a change of the kind `deprecated`. A test for each deprecated flag holds that it still warns.

## Pre-releases

A pre-release is `-alpha.N`, `-beta.N` or `-rc.N`, and nothing else. No number carries `+build`. So one number is valid on crates.io, PyPI and npm alike. The rules of this page hold from `0.1.0`. A pre-release keeps the store's rule, and promises nothing else of another release.

## A bad release

A published number is used up on every registry. A bad release is fixed forward, by a new number. It is yanked on crates.io and PyPI and deprecated on npm, each with its reason, and the changelog marks it.

## The specification and the kit

The specification has versions of its own; [its page](spec/index.md) says which is current. The kit's vectors are kept by the specification's version, and the kit's number is the specification version it was recorded from and the repository's release. The program's self-description names the specification versions it implements.

## Support

Only the latest release receives fixes. `SECURITY.md`, at the repository's root, says how to report a vulnerability.

## The changelog

The changelog is data. Each pull request that changes a surface adds one file under `changes/` at the repository's root. At a release, the release tool gathers those files into that version's entry, which stays in the repository as data, and removes them. It then writes `CHANGELOG.md` from every version's entry, and attaches the version's entry to the release as JSON. So the page that a person reads and the data that a program reads cannot disagree.

A change's file is TOML, named for the change in lower-case words joined by `-`, as `changes/describe-command.toml`. It opens with its licence's SPDX line, as the example below shows, and holds these fields:

| Field | Value |
|---|---|
| `kind` | one of `added`, `changed`, `deprecated`, `removed`, `fixed`, `security` |
| `breaks` | `true` if the change breaks a stable surface, else `false` |
| `surfaces` | the names of the surfaces it touches, as the table of surfaces gives them, and for a command `munus` and its path; one at least |
| `text` | one sentence for a person, ending with a full stop, on one line |

For example, `changes/describe-command.toml`:

```toml
# SPDX-License-Identifier: Apache-2.0
kind = "added"
breaks = false
surfaces = ["munus describe"]
text = "`munus describe` describes a command of the tree, a reason, a code or a word of the specification, as one line of JSON or, with `--human`, in a readable form."
```

`CHANGELOG.md` lists the versions newest first, each under the heading `## <version> - <YYYY-MM-DD>`, the day of its release, which the version's gathered entry records. Under each, the changes are grouped by kind, in the order that `kind` lists them above. Within a group the changes that break come first, and each part is in the order of the files' names. Each change is one line: its text, then the surfaces it touches in brackets. A change that breaks opens with **Breaks.**

## Not built yet

Parts of this page describe what the tools do not do yet:

- `munus describe` does not yet give a command's tier, the format's major and minor, or the specification versions that the program implements;
- no tool yet gathers the files under `changes/`, writes `CHANGELOG.md`, or holds that a pull request which changes a surface brings its file; until one does, nothing writes `CHANGELOG.md`, and it holds no version, and the maintainer tells a deprecation and marks a bad release by hand, in the release's notes on [the releases page](https://github.com/multistable/munus/releases), which the workflow writes as one fixed sentence;
- nothing yet warns of a deprecation: no field in the JSON output, no line on standard error, no `#[deprecated]`, and no test of a deprecated flag. Until a release carries that warning, no command, flag or JSON field of a stable surface is renamed or removed, in a bump of the middle number either.
