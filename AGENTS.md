munus is built from one text, the kernel specification of an agent network, and checked against its models.
The root hub: read it first; the hub nearest a changed file adds to it.

## Rules

- **The specification is the source.** `docs/spec/kernel.md` and `models/` change in one pull request, because the code is tested against both.
- **Every file states its licence, and every published crate's package holds `LICENSE` and `NOTICE`,** so that the licence travels with each. Held by `reuse` and `package`.
- **Cite only what is in this repository,** so that every citation resolves. Held in the hubs by GUIDE-001.
- **Dependencies run in one direction,** as `crates/map.toml` allows each row and layer, so that what may import what is a fact. Held by MAP-001 to MAP-005, MAP-007 and MAP-012.
- **A suppression names its lint and its reason, in place,** so that it is judged where it sits; the list of known findings only shrinks. Held by `allow_attributes`, `allow_attributes_without_reason`, LINTS-002, KNOWN-001 and `known`.
- **A closed sum is matched in full, with no wildcard arm,** so that a new case fails where it is not handled. Held by `wildcard_enum_match_arm`, `match_wildcard_for_single_variants` and SUM-001.
- **No panic and no `unsafe`,** so that a failure is a value its caller sees. Held by `unsafe_code`, `unwrap_used`, `expect_used` and `panic`.
- **A file holds at most 500 lines besides its tests' docstrings, a function 80, a folder 15 modules,** so each is read in one sitting. Held by STRUCT-001, `too_many_lines` and STRUCT-006.
- **A unit test does no input or output and is deterministic,** so that a failure repeats. Held by TEST-002.
- **Each test has a time allowance,** so that a slow test is found when it lands. Held by TEST-027.
- **Ports arrive as one value, and there is no global slot,** so that a test sees every port it uses. Held by PORT-001. A port's fake passes its port's suite; the store has no fake: a test that needs one runs on the embedded store in memory, behind a wrapper that injects faults.
- **No test is removed, skipped or loosened without a trailer, and every test asserts something and says its scenario,** so that coverage never falls in silence. Held by TEST-016, TEST-017 and TEST-005.
- **A change reaches `main` by `cargo xtask land`,** which makes the checks that `tools/xtask/src/args/land.rs` tables and refuses with the move that clears the refusal, so that no step of landing rests on memory. Held by `tools/xtask/tests/land/`.
- **Nothing prints but the one output,** so that output parses and a log carries no content. Held by OUT-001. An event's name is fixed, and what varies is a field. A log holds ids, counts and states only.
- **Hubs are `AGENTS.md` files, and no `CLAUDE.md` sits beside one,** because Claude Code then skips the hub beside it.
- **Every crate, every folder between a crate and the root, and every member has a hub,** written in the change that first puts a file under it. Held by GUIDE-003.
- **A hub keeps its order and its allowance, and for a rule a clause, its reason and what holds it,** so that it stays short. No notes, no history, no dates. Held by GUIDE-002 and GUIDE-003.
- **Change this file in the change that adds or drops a member or a rule.**

## Map

<!-- begin generated map -->
- [`crates/`](crates/AGENTS.md): the Rust workspace: every crate of the product, in the folder of its row, its context and its layer.
- [`docs/`](docs/AGENTS.md): the one copy of the public prose. It holds the kernel specification.
- [`models/`](models/AGENTS.md): the executable model of the kernel, in Python: the oracle that the code is tested against.
- [`sdk/`](sdk/AGENTS.md): other languages' clients.
- [`site/`](site/AGENTS.md): the portal: it publishes `docs/` as a website, with each page's Markdown at its own address.
- [`tools/`](tools/AGENTS.md): the repository's own tools: `xtask` judges a change, lands it, answers an agent's session, writes the generated files and checks the pinned tools; `replay` and `replay-machine` replay the kit's vectors.
<!-- end generated map -->

## Commands

```sh
cargo xtask  # every command
cargo xtask verify  # judges a change: exit 0 clean, 1 findings, 2 a tool failed
cargo xtask explain ID  # a lint's rule, reason, fix, holder and case that must fail
cargo xtask gen  # writes every generated file; `--check` names a stale one
cargo xtask doctor  # every pinned tool against the version in use
cargo xtask land N --message FILE  # merges pull request N, or refuses with the move
gh pr checks <n> --watch  # until `ci-ok`, the one required check, answers
gh run view <id> --log-failed  # a red run's failed steps; each job's summary says what to read
```
