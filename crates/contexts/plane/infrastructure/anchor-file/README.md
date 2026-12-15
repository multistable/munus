# munus-anchor-file

The anchor of munus kept as a file: the era, each space's generation and highest revision issued, the counts of made ids and the last signed checkpoint, in one file on a path that a backup of the store does not cover, written whole by a new file renamed over the old. It reaches nothing but the file system.

It promises no stable interface: of munus's crates, only `munus-wire` and `munus-client` do.

The documentation is at <https://docs.rs/munus-anchor-file>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
