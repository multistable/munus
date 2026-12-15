# munus

The program `munus`, whose command is `munus`. From a clone of the repository, `cargo install --path crates/hosts/munus` builds it. No release of it has been made yet: crates.io, PyPI and npm hold at most a placeholder that keeps the name and holds no program, and `docs/release.md` in the repository says how each will carry it. It has one command, `munus describe`, which describes a command of its tree, a reason, a code or a word of the specification; it answers one line of JSON, or a readable form with `--human`.

It is a program and offers no library: of munus's crates, only `munus-wire` and `munus-client` promise a stable interface.

The specification and the guides are in the repository, <https://github.com/multistable/munus>.
