# munus-postgres-address

The address of a Postgres database as munus reads it, one way for every reader: in the form `postgresql://…` or `key=value`, its keys decoded and matched whatever their case, each given once and each one the store reads, and no password in it; written again for the driver, or with every credential redacted for a person to read.

It promises no stable interface: of munus's crates, only `munus-wire` and `munus-client` do.

The documentation is at <https://docs.rs/munus-postgres-address>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
