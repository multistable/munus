# SPDX-License-Identifier: Apache-2.0
"""The TypeScript client on npm, `<scope>/<npm-client>`: its package, written from the client's own `package.json` and the `dist/` its build compiled, at the program's version, twice and refused unless both are the same bytes; held to what the package may hold; and its bill of materials."""

import io
import json
import os
import sys
import tarfile
import tempfile
from pathlib import Path

from producer.archives import tar_gz, write_bytes
from producer.bills import steady_bom
from producer.release import ROOT, Release, pins

# The client's folder, whose `package.json` is the one home of its fields.
TYPESCRIPT = ROOT / "sdk" / "typescript"
# The version the tree's `package.json` states, which no release carries:
# the producer puts the program's in its place.
UNSTAMPED = "0.0.0"
# The licence files the package holds: the project's own. The client holds
# nothing of another's, so no notices.
LICENCES = ("LICENSE", "NOTICE")
# What the tree's `files` names, and what the package's names after it.
TREE_FILES = ["dist"]
FILES = [*TREE_FILES, *LICENCES]
# What `dist/` must hold: each entry `exports` names, with its declarations.
ENTRIES = ("index.js", "index.d.ts", "serve.js", "serve.d.ts")
# The endings of a file `dist/` may hold: the compiler's JavaScript and its
# declarations.
COMPILED = (".js", ".d.ts")
# The fields that make an install fetch another package, in each spelling
# npm reads: the client depends on nothing, a peer neither.
DEPENDING = ("dependencies", "optionalDependencies", "peerDependencies", "bundleDependencies", "bundledDependencies")
# The fields that bind a package to a system or a processor, or put a program
# on `PATH`: the client runs wherever its Node runs, and is no program.
BINDING = ("os", "cpu", "bin")
# What `publishConfig` is, whole: the package is public. Where it goes, under
# which tag and with what provenance are the release's to say, never the file's.
PUBLISH_CONFIG = {"access": "public"}
# The fields of the tree's `package.json` that the package carries; the rest,
# its scripts and its tools, are the repository's.
PUBLISHED = ("name", "version", "description", "license", "repository", "type", "exports", "files", "sideEffects", "engines", "publishConfig")


def floor() -> str:
    """What `engines.node` says: `>=` the pin `node-floor`."""
    return f">={pins()['node-floor']}"


def field_problems(fields: dict, release: Release, version: str, files: list[str]) -> list[str]:
    """What is wrong with `fields`, a manifest, against the release: its name,
    `version`, `files`, a dependency of any kind, a binding, its Node and its
    `publishConfig`."""
    name = release.npm_name(release.npm_client)
    problems = []
    if fields.get("name") != name:
        problems.append(f"it names the package `{fields.get('name')}`, and `npm-scope` and `npm-client` of `release.toml` `{name}`")
    if fields.get("version") != version:
        problems.append(f"it states the version `{fields.get('version')}`, and wants `{version}`")
    if fields.get("files") != files:
        problems.append(f"its `files` are {fields.get('files')}, and the producer packs {files}")
    problems += [f"it names `{key}`, and the client depends on nothing" for key in DEPENDING if key in fields]
    problems += [f"it names `{key}`, and the client binds no system, processor or program" for key in BINDING if key in fields]
    engines = fields.get("engines", {}).get("node") if isinstance(fields.get("engines"), dict) else None
    if engines != floor():
        problems.append(f"its `engines.node` is `{engines}`, and the client runs on `{floor()}`, the pin `node-floor` of `tools/xtask/Cargo.toml`")
    if fields.get("publishConfig") != PUBLISH_CONFIG:
        problems.append(f"its `publishConfig` is `{json.dumps(fields.get('publishConfig'))}`, and the client's is `{json.dumps(PUBLISH_CONFIG)}` alone: where the package goes, under which tag and with what provenance are the release's to say, never the file's")
    return problems


def client_npm_manifest(release: Release, text: str | None = None) -> dict:
    """The package's manifest: the fields of `sdk/typescript/package.json`
    (or `text`, in the producer's cases) that it carries, at the program's
    version, with the licence files in `files`. Refused unless the tree's
    names the package, at `0.0.0`, with `files` of `dist` alone, nothing it
    depends on or binds, and `engines.node` at the floor."""
    text = (TYPESCRIPT / "package.json").read_text(encoding="utf-8") if text is None else text
    fields = json.loads(text)
    problems = field_problems(fields, release, UNSTAMPED, TREE_FILES)
    if problems:
        sys.exit("package.py: `sdk/typescript/package.json` is wrong: " + "; ".join(problems) + ". Mend it, and run `python3 -I packaging/package.py manifests` again.")
    manifest = {key: fields[key] for key in PUBLISHED if key in fields}
    return {**manifest, "version": release.version, "files": FILES}


def compiled(dist: Path) -> list[tuple[str, bytes, int]]:
    """Each file of `dist`, as `dist/<path>`, in order, with its bytes, mode
    0o644. Refused where it lacks an entry, or holds a link or a file that is
    not the compiler's."""
    if not dist.is_dir():
        sys.exit(f"package.py: `{dist}` is no folder: build the client first, `pnpm run build` in `sdk/typescript`.")
    problems = [f"lacks `{entry}`" for entry in ENTRIES if not (dist / entry).is_file()]
    files = []
    for path in sorted(dist.rglob("*")):
        where = path.relative_to(dist).as_posix()
        if path.is_symlink() or not (path.is_file() or path.is_dir()):
            problems.append(f"holds `{where}`, which is not a plain file")
        elif path.is_file() and not where.endswith(COMPILED):
            problems.append(f"holds `{where}`, which is not the compiler's JavaScript or declarations")
        elif path.is_file():
            files.append((f"dist/{where}", path.read_bytes(), 0o644))
    if problems:
        sys.exit(f"package.py: the client's `{dist}` is wrong: " + "; ".join(problems) + ". Build it again from `sdk/typescript`, `pnpm run build`, and run `client-npm` again.")
    return files


def package_files(release: Release, dist: Path) -> list[tuple[str, bytes, int]]:
    """What the package holds under `package/`: its manifest, its readme,
    the licence files, then `dist/`."""
    manifest = (json.dumps(client_npm_manifest(release), indent=2) + "\n").encode()
    files = [("package.json", manifest, 0o644), ("README.md", (TYPESCRIPT / "README.md").read_bytes(), 0o644)]
    files += [(name, (ROOT / name).read_bytes(), 0o644) for name in LICENCES]
    return files + compiled(dist)


def pack(release: Release, dist: Path, out: Path) -> Path:
    """The package, `<scope>-<npm-client>-<version>.tgz`, in `out`."""
    return tar_gz(out / release.npm_file(release.npm_client), "package", package_files(release, dist))


def package_problems(path: Path, release: Release) -> list[str]:
    """What is wrong with the package at `path`: an entry outside `package/`
    or not a plain file of mode 0o644, the manifest's fields, a licence file
    or an entry of `dist/` it lacks."""
    problems, names, manifest = [], set(), {}
    with tarfile.open(path) as tar:
        for entry in tar.getmembers():
            if not entry.name.startswith("package/") or not entry.isfile():
                problems.append(f"`{entry.name}` is not a plain file under `package/`")
                continue
            if entry.mode != 0o644:
                problems.append(f"`{entry.name}` has mode {oct(entry.mode)}, and every file 0o644")
            names.add(entry.name.removeprefix("package/"))
            if entry.name == "package/package.json":
                manifest = json.load(io.TextIOWrapper(tar.extractfile(entry), encoding="utf-8"))
    problems += [f"the manifest {p}" for p in field_problems(manifest, release, release.version, FILES)]
    wanted = ["package.json", *LICENCES, *(f"dist/{entry}" for entry in ENTRIES)]
    return problems + [f"it lacks `{name}`" for name in wanted if name not in names]


def client_npm(release: Release, dist: Path, out: Path, packer=None, epoch: str | None = None) -> list[Path]:
    """The package and its bill of materials. Packed twice, and refused
    unless both are the same bytes and the package holds what it may
    (`package_problems`). The bill is steady (`steady_bom`), from
    `SOURCE_DATE_EPOCH`. `packer` is `pack`, and `epoch` the variable, but in
    the producer's own cases, which hand them a stand-in and a time."""
    packer = packer or pack
    with tempfile.TemporaryDirectory() as folder:
        first = packer(release, dist, Path(folder)).read_bytes()
        written = packer(release, dist, out)
        if written.read_bytes() != first:
            sys.exit(f"package.py: two packings of `{written.name}` differ, and the client's package is the same bytes from the same commit.")
    problems = package_problems(written, release)
    if problems:
        sys.exit(f"package.py: `{written.name}` is wrong: " + "; ".join(problems) + ".")
    bom = out / f"{written.name}.cdx.json"
    epoch = os.environ.get("SOURCE_DATE_EPOCH", "") if epoch is None else epoch
    write_bytes(bom, steady_bom(json.dumps(bill(release)), epoch).encode())
    return [written, bom]


def bill(release: Release) -> dict:
    """The package's CycloneDX bill of materials: the package alone, at the
    version, under its licence, for it depends on nothing."""
    name = release.npm_name(release.npm_client)
    purl = f"pkg:npm/{name.replace('@', '%40', 1)}@{release.version}"
    component = {"type": "library", "bom-ref": purl, "name": name, "version": release.version, "licenses": [{"license": {"id": release.licence}}], "purl": purl}
    return {"bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1, "metadata": {"component": component}, "components": [], "dependencies": [{"ref": purl, "dependsOn": []}]}
