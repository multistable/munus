# munus

[![ci](https://github.com/multistable/munus/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/multistable/munus/actions/workflows/ci.yml)

munus is built from one text, the kernel specification, which aims to state "the kernel of an agent network exactly enough to be implemented twice and checked by a model". The machine it describes is called the plane: "The plane admits, records, serves, keeps time and projects. It never chooses who does what, and it never reads what is said."

Its page, [`docs/spec/index.md`](docs/spec/index.md), says:

<!-- begin generated notice -->
This is version 6 of the specification, with version 7's changes being brought in. A rule that the reference model does not yet run is marked `[awaits the model]` where the text states it, and belongs to no conformance claim until the model runs it; §13 says what conforms.
<!-- end generated notice -->

## What exists

The repository holds:

- the kernel specification, in [`docs/spec/kernel.md`](docs/spec/kernel.md), which marks `[awaits the model]` each rule that the reference model does not yet run, and its page, [`docs/spec/index.md`](docs/spec/index.md);
- the executable model of the kernel, in Python: [`models/reference`](models/reference);
- the conformance kit, the reference model's scenarios as data, in [`spec/vectors`](spec/vectors), and how it is replayed, in [`docs/kit.md`](docs/kit.md);
- the kernel, in Rust, [`crates/contexts/plane/domain/kernel`](crates/contexts/plane/domain/kernel): pure functions that decide the acts and signals of the specification's sections it has built, each section in a folder of its own, which [its hub](crates/contexts/plane/domain/kernel/AGENTS.md) maps; a check it has not built stops it as not built (§13), never passing;
- the store: its port, [`crates/contexts/plane/ports/store`](crates/contexts/plane/ports/store), which states in code what [`docs/store.md`](docs/store.md) says a store must give; the storage suite that holds every store to it, [`crates/contexts/plane/ports/store-suite`](crates/contexts/plane/ports/store-suite); two stores, one embedded on SQLite and one on Postgres, and the anchor kept as a file or as an object, all under [`crates/contexts/plane/infrastructure`](crates/contexts/plane/infrastructure);
- the program `munus`, [`crates/hosts/munus`](crates/hosts/munus), built from the command tree, [`crates/cli/cli`](crates/cli/cli), which speaks only the published language, [`crates/wire`](crates/wire). Its twenty-two commands are `describe`, which describes a command, a reason, a code or a word of the specification; `serve`, which runs the machine over the embedded store as a development server on the loopback address; `config check` and `config show`, which check a server's settings and show where each came from, with no server; `migrate`, which makes a store on Postgres or moves it forward; `rule`, by which the space's owner declares a role, a fleet's setup; `register` and `session`, which start a session at a seat and show it; the acts a session makes, `send`, `answer`, `report`, `refuse`, `release`, `cancel` and `take`; `again`, which sends an act whose answer was lost again under its id; `card`, by which a session says what its address is for; and `pull`, `attend`, `cursor`, `read` and `wait`, by which a session shows its work, attends its turn, and reads and waits on its work. `munus describe` lists them, each with its form ([`docs/install.md`](docs/install.md));
- the repository's own tools, [`tools/xtask`](tools/xtask), which judges a change, [`tools/replay`](tools/replay), which replays the kit against the kernel, and [`tools/replay-machine`](tools/replay-machine), whose tests replay it through the machine; none is published;
- [`crates/map.toml`](crates/map.toml), which says what each row and layer may import.

The kernel decides part of the specification, not all of it, and how much is measured by the kit: the vectors that the kernel's driver passes, of all the kit's vectors. [`spec/passed.txt`](spec/passed.txt) names each vector that passes, the stage `replay` of `cargo xtask verify` holds it, and a pass leaves it only when no vector holds its steps and a commit says why, or when its name is held to steps recorded again in place, which the model's tests and the read of the change judge; the rest stop at what the kernel has not built. Read the two numbers from the tree:

```sh
grep -vc '^#' spec/passed.txt   # the vectors that the kernel passes
ls spec/vectors | wc -l          # every vector of the kit
```

What does not exist yet: a server for anything but development. `munus serve` listens on `127.0.0.1` alone, and a call that needs a part of the specification the kernel or the machine has not built is refused as not built; a take of a seat, which `munus register` makes, is one today. No release has been made, and each registry holds at most a placeholder that keeps the name ([`docs/release.md`](docs/release.md), "What the registries hold before the first release").

The crates that a release publishes, and which carry the program's version and which an internal `0.0.N` of their own, are listed in [`packaging/release.toml`](packaging/release.toml); [`docs/versioning.md`](docs/versioning.md) says what each number promises.

## Install

The current release, `0.1.0-alpha.4`, is an alpha. Once it is published, each channel installs the same program; [`docs/install.md`](docs/install.md) says why each names the version, how to run a server (`munus serve --data <dir>`) and start a session (`munus register`), and what the alpha leaves out:

```sh
cargo install munus --version 0.1.0-alpha.4
uvx munus@0.1.0a4 describe
npx @munus/munus@0.1.0-alpha.4 describe
```

## Build

`cargo xtask verify` judges a change. It checks the format, the compiler's and Clippy's lints, the documentation and every file's licence, and runs the Rust tests, the doc tests and each model's tests, each only as far as the change against `main` (or `--base REF`) affects it; outside a git repository it runs everything. It exits 0 when it finds nothing, 1 with one finding a line, and 2 when a tool that it runs has failed. It needs [cargo-nextest](https://nexte.st) and [uv](https://docs.astral.sh/uv/), at the versions that `cargo xtask doctor` checks. The tool is built for Unix: CI runs it on Linux, and a build of it for a system that is not Unix's stops with a sentence that says so.

```sh
cargo build --workspace   # the product's crates and the tools
cargo install --path crates/hosts/munus   # the program, from this checkout
cargo run -q -p munus -- describe   # the program describes itself: every command, its form and its refusals
cargo xtask verify
cargo xtask gen
cargo xtask doctor
```

The model also runs its own tests with uv:

```sh
(cd models/reference && uv run pytest -q)
```

## How a change is made

[`CONTRIBUTING.md`](CONTRIBUTING.md) says how to make a change and how each commit says who wrote it; [`GOVERNANCE.md`](GOVERNANCE.md) says who decides, the rule that guards `main` and who merges.

## Releases

A release puts the program on crates.io, PyPI and npm, and makes a release on GitHub that holds its archives and proofs; [`docs/release.md`](docs/release.md) says each step. Each artefact of a release can be checked:

```sh
gh release verify v<version> --repo multistable/munus
gh attestation verify <file> --repo multistable/munus --signer-workflow multistable/munus/.github/workflows/release.yml --source-ref refs/heads/main
uvx pypi-attestations verify pypi --repository https://github.com/multistable/munus pypi:<wheel's file name>
npm audit signatures   # in a project that installed @munus/munus
```

A release up to 0.1.0-alpha.4 was built at `raufer/munus`, where the repository was before; [`docs/release.md`](docs/release.md#verifying-a-release) says how it is checked.

## Licence

Apache License 2.0: [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE), which each published crate's package carries. Each file states its licence in an SPDX line, or in [`REUSE.toml`](REUSE.toml).

What the project depends on is under a licence of `allow` in [`deny.toml`](deny.toml). The project makes one exception: MPL-2.0 for pathspec, which hatchling needs to write the release's wheels, since it runs only at build time and none of its code is in anything the project ships; [`packaging/release.toml`](packaging/release.toml) names it, and no other package is admitted so.
