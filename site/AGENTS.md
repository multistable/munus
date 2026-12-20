The portal: it publishes `docs/` as a website, with each page's Markdown at its own address.
A member outside the Rust workspace, with a toolchain of its own. It reads `../docs` in place, and nothing imports it.

## Rules

- **It holds no document,** so that each page has one copy: a page is a file of `../docs`, and a hub is not a page.
- **A broken link, a broken anchor or any warning fails the build,** so that nothing is published with a reference that does not resolve. Held by `pnpm run build`.
- **Each page's source is served, byte for byte, at the page's address with `.md` added,** because that is what an agent fetches. Held by `pnpm run build`.
- **A folder's page, `x/index.md`, is served at `/x/` and its Markdown at `/x/index.md`,** because the generator writes `x/index.html` for `/x` and `/x/` alike. Held by `pnpm run build`.
- **A page's Markdown sits at its source's path under `docs/`, and its relative `.md` links lead to served Markdown,** so that a link right in the repository is right on the site. A `slug`, an `id`, a number prefix or a `README.md` moves the page, and fails the build.
- **`llms.txt` links to each page's `.md` address, and `llms-full.txt` holds every page's source whole, in the sidebar's order,** so that an agent that starts from either gets the Markdown as written. `for-agents.js` writes both and the `.md` files. Held by `pnpm run build`.
- **Its Node and pnpm are pinned in `../tools/xtask/Cargo.toml`, pnpm's settings in `pnpm-workspace.yaml`, and no `package.json` names a package manager,** so each install is `pnpm-lock.yaml` exactly and runs no install script. Held by `cargo xtask doctor`.
- **A change under `docs/` or `site/` runs this build as the stage `site` of `cargo xtask verify`,** so that each fault is a finding at its document and line, and a lockfile that does not match is one too.

## Commands

```sh
cargo xtask verify               # from the root: this build, for a change under docs/ or site/
pnpm install --frozen-lockfile   # in site/: the locked packages
pnpm run build                   # in site/: the site in build/; exit 1 on a fault, each printed
pnpm run serve                   # in site/: the built site at http://localhost:3000
```

`SITE_URL` and `SITE_BASE` set where a deployed build is served.

## Pointers

- [The documents it publishes](../docs/AGENTS.md)
