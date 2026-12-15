# munus-identity-oidc

The identity seam of munus over OIDC: each token is verified against the keys its issuer publishes, at an address the server's settings pin, for the audience the issuer is set to require, and its subject is named under the issuer's own prefix, `<prefix>:<sub>`. It takes RS256 and ES256 alone.

It promises no stable interface: of munus's crates, only `munus-wire` and `munus-client` do.

The documentation is at <https://docs.rs/munus-identity-oidc>, and the specification and the guides are in the repository, <https://github.com/multistable/munus>.
