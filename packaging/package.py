# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Packs the program, built once for a platform, into each artefact of a release.

Run with `uv run --no-project packaging/package.py <command>`:

- `matrix [--musl]` prints the platforms of `release.toml`, with their
  artefacts' names, as the workflow's matrix.
- `bundles --within D` prints each bill of materials with the artefacts it
  describes, all in D, as the workflow's matrix.
- `files` prints every file a release holds, one a line, sorted.
- `manifests` prints, as JSON, the `package.json` of each npm package, the
  TypeScript client's among them, the wheels' `METADATA` and the Python
  client's, which need no binary, for the stage `release` to judge.
- `crates` prints the crates that are published, one a line, in the order of
  `members` of the root `Cargo.toml`.
- `boms --out D` writes into D, with `cargo cyclonedx`, the bill of
  materials of the program on each platform and of each published crate.
- `answer FILE [--command C]` checks that FILE holds what `munus describe`
  answers, or `npm/client.mjs` where C is `client`: one line of JSON, `ok`
  true.
- `version` prints, as JSON, the workspace's version, PyPI's spelling of it,
  the release's tag `v<version>`, whether it is a pre-release, the npm package
  that chooses, the TypeScript client's npm package, the project on PyPI and
  the repository.
- `npm-tag` prints the dist-tag npm stages the version under: `latest` for
  `X.Y.Z`, and `alpha`, `beta` or `rc` for a pre-release.
- `pin TOOL` prints the version that `[package.metadata.pins]` of
  `tools/xtask/Cargo.toml` pins for TOOL, so that the workflow installs it
  at its one pin; `checksum TOOL` the SHA-256 that
  `[package.metadata.checksums]` gives its archive, in hex.
- `platform --target T --binary B --notices N --out D` writes, from the binary B built
  for T, the archive, the wheel and T's npm package into D. hatchling writes
  the wheel, so this command runs with the interpreter of an environment
  installed from `wheel/build.txt`.
- `chooser --notices N --out D` writes the npm package that chooses a platform's
  package into D, and its folder unpacked.
- `bom-folder --platforms P --out D` writes into D a `package.json` of the
  package that chooses whose optional dependencies are the platforms'
  packages in P, as local files, so that `npm sbom` lists all four from a
  lockfile, whatever the runner's platform. It is never packed.
- `check-wheel FILE...` checks each file PyPI receives against the one list
  of what it may hold, by its name: a platform's wheel, and its tags against
  PyPI's own rule, and the client's wheel and source distribution; every such
  file is checked so when it is written, again where it is run, and before it
  is uploaded.
- `installed`, run by the interpreter of an environment made from the
  client's wheel alone, refuses unless it holds the client at the version,
  and nothing else, and its package imports.
- `client --out D` writes into D the Python client's wheel and source
  distribution, at the program's version, by hatchling, so it runs with the
  interpreter of an environment installed from `wheel/build.txt`; and the
  client's bill of materials, from `SOURCE_DATE_EPOCH`.
- `client-npm --dist D --out O` writes into O the TypeScript client's npm
  package, from `sdk/typescript/package.json` and D, the `dist/` its build
  compiled, at the program's version, and its bill of materials, from
  `SOURCE_DATE_EPOCH`.
- `npm-order --within D` prints the npm packages in D in the order npm
  receives them: every platform's, the package that chooses, then the
  TypeScript client.
- `build-licences` checks the licence of every package of the build's
  environment against `allow` of `deny.toml` and `release.toml`'s one
  exception, run by that environment's interpreter.
- `runtime node|python` prints the exact Node or Python of the release's
  jobs: `node` of the pins in `tools/xtask/Cargo.toml`, the Node CI runs,
  or `python` of `release.toml`.
- `npm-can-publish VERSION` refuses an npm too old to publish by trusted
  publishing.
- `notices-cover --notices F --boms D` refuses notices that do not name
  exactly the crates the program links on the released targets (`cargo
  tree -p munus -e normal --target <each>`), and a platform's bill in D that
  does not name exactly those its binary links; it prints, of each crate's
  bill, what the program does not link.
- `steady-bom FILE...` makes each bill the same bytes on every run of one
  commit: its time from `SOURCE_DATE_EPOCH`, its serial from its content.
- `image-digest` pulls `IMAGE` (the PyPI action's image, by its tag) and
  refuses unless its digest is `IMAGE_DIGEST`, the recorded one.
- `image-context --archives A --out D` writes into D the image's build
  context: `image/Containerfile`, and the program of each Linux archive in A
  as `munus-<architecture>`, its bytes as the archive holds them.
- `image-pack --layout L --archives A --out D` holds the OCI layout L that
  `docker buildx` wrote to the image the release states (one index of
  `linux/amd64` and `linux/arm64`, each running as `65532:65532` from
  `/munus`, the program of its archive in A, byte for byte) and writes it
  into D as `munus-<version>-image.oci.tar`, the same bytes on any machine,
  and its index as `munus-<version>-image-index.json`, whose SHA-256 is the
  image's digest.
- `image-pushed --index I` refuses unless what standard input holds, the
  index a registry gives back for the image pushed, is the index I that the
  sums name, byte for byte, and prints its digest.
- `image-pin base|buildkit|buildx` prints the image's base or BuildKit, by
  digest, or the version of `buildx` that builds it.
- `image-name archive|index` prints the name of the image's layout, as one
  tar, or of its index.
The image's commands take, in place of the release's archives, a folder of
`<target>/munus` for each Linux target, as `.github/workflows/image.yml`
builds them on `main`.
- `notices-name` prints the name of the notices as a file of the release.
- `check` runs the producer's own cases, for the stage `release`.

Every artefact takes the version of the workspace, `version` of
`[workspace.package]` in the root `Cargo.toml`, in one of the forms of
`VERSION`, and its names from `release.toml`; nothing here states either. The
standard library only, but for the wheels and the client's source
distribution, which hatchling writes from the lock's environment, a platform's
wheel through `wheel/hatch_build.py`; every file it writes is the same for the
same input, byte for byte, whatever machine or Node writes it: the npm
packages are packed here, not by `npm pack`, and each of hatchling's files is
built twice and refused unless both builds are the same bytes.
"""

import sys

if sys.version_info < (3, 11):
    sys.exit("package.py needs Python 3.11 or later, which reads TOML.")

import argparse
import importlib.util
import json
import os
import tomllib
from pathlib import Path


def own(name: str):
    """Loads `name`, a module beside this script or a folder of modules, from
    this script's own folder alone, by a path made from this file's: never
    from the working directory, the environment or a site's packages, which
    `python3 -I` leaves out and which this path does not search. It writes
    no cache beside the module, so that a run leaves the tree as it was."""
    sys.dont_write_bytecode = True
    folder = Path(__file__).resolve().parent
    package = (folder / name).is_dir()
    path = folder / name / "__init__.py" if package else folder / f"{name}.py"
    spec = importlib.util.spec_from_file_location(
        name, path, submodule_search_locations=[str(folder / name)] if package else None
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


own("producer")
from producer.archives import archive, npm_package, write_bytes
from producer.bills import boms, notices_cover, steady_boms
from producer.binaries import meets_tags
from producer.client import client, client_checks, client_project, installed
from producer.client_npm import client_npm, client_npm_manifest
from producer.cases import self_check
from producer.image import context as image_context, pack as image_pack, pushed as image_pushed
from producer.licences import build_licences
from producer.registries import NPM_PUBLISHES, answer, image_problem, npm_can_publish, npm_order
from producer.release import LAUNCHER, PROGRAM, ROOT, Release, pins, read_toml
from producer.wheels import check_wheels, wheel


def pin(tool: str) -> None:
    pinned = pins()
    if tool not in pinned:
        sys.exit(f"package.py: `tools/xtask/Cargo.toml` pins no `{tool}`.")
    print(pinned[tool])


def checksum(tool: str) -> None:
    sums = read_toml(ROOT / "tools" / "xtask" / "Cargo.toml")["package"]["metadata"]["checksums"]
    if not sums.get(tool, "").startswith("sha256:"):
        sys.exit(f"package.py: `tools/xtask/Cargo.toml` gives no `sha256:` checksum of `{tool}`.")
    print(sums[tool].removeprefix("sha256:"))


def main() -> None:
    parser = argparse.ArgumentParser(prog="package.py", description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    matrix = commands.add_parser("matrix")
    matrix.add_argument("--musl", action="store_true", help="only the platforms whose wheel installs with musl")
    bundles = commands.add_parser("bundles")
    bundles.add_argument("--within", required=True, help="the folder that holds every artefact")
    attestations = commands.add_parser("attestations")
    attestations.add_argument("--bundles", required=True, type=Path, help="the folder that holds the bundles")
    attestations.add_argument("--subjects", required=True, type=Path, help="the folder that holds what they attest")
    attestations.add_argument("--name", help="one bundle's name, as `attest` makes it")
    for name in ("files", "manifests", "crates", "version", "npm-tag"):
        commands.add_parser(name)
    answered = commands.add_parser("answer")
    answered.add_argument("file", type=Path)
    answered.add_argument("--command", dest="said", choices=["describe", "client"], default="describe")
    commands.add_parser("boms").add_argument("--out", required=True, type=Path)
    commands.add_parser("pin").add_argument("tool")
    commands.add_parser("checksum").add_argument("tool")
    platform = commands.add_parser("platform")
    platform.add_argument("--target", required=True)
    platform.add_argument("--binary", required=True, type=Path)
    platform.add_argument("--out", required=True, type=Path)
    platform.add_argument("--notices", required=True, type=Path)
    chooser = commands.add_parser("chooser")
    chooser.add_argument("--out", required=True, type=Path)
    chooser.add_argument("--notices", required=True, type=Path)
    cover = commands.add_parser("notices-cover")
    cover.add_argument("--notices", required=True, type=Path)
    cover.add_argument("--boms", required=True, type=Path)
    commands.add_parser("check-wheel").add_argument("files", nargs="+", type=Path)
    commands.add_parser("client").add_argument("--out", required=True, type=Path)
    client_npm_command = commands.add_parser("client-npm")
    client_npm_command.add_argument("--dist", required=True, type=Path)
    client_npm_command.add_argument("--out", required=True, type=Path)
    commands.add_parser("installed")
    commands.add_parser("npm-order").add_argument("--within", required=True)
    commands.add_parser("check")
    commands.add_parser("notices-name")
    commands.add_parser("image-digest")
    image = commands.add_parser("image-context")
    image.add_argument("--archives", required=True, type=Path)
    image.add_argument("--out", required=True, type=Path)
    packed = commands.add_parser("image-pack")
    packed.add_argument("--layout", required=True, type=Path)
    packed.add_argument("--archives", required=True, type=Path)
    packed.add_argument("--out", required=True, type=Path)
    commands.add_parser("image-pushed").add_argument("--index", required=True, type=Path)
    commands.add_parser("image-pin").add_argument("name", choices=["base", "buildkit", "buildx"])
    commands.add_parser("image-name").add_argument("name", choices=["archive", "index"])
    commands.add_parser("steady-bom").add_argument("files", nargs="+", type=Path)
    commands.add_parser("build-licences")
    commands.add_parser("runtime").add_argument("name", choices=["node", "python"])
    commands.add_parser("npm-can-publish").add_argument("version")
    bom_folder = commands.add_parser("bom-folder")
    bom_folder.add_argument("--platforms", required=True, type=Path)
    bom_folder.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()

    if args.command == "answer":
        return answer(args.file, args.said)
    if args.command == "pin":
        return pin(args.tool)
    if args.command == "checksum":
        return checksum(args.tool)
    release = Release()
    if getattr(args, "notices", None) is not None and args.command in ("platform", "chooser"):
        release.notices = args.notices.read_bytes()
    if args.command == "matrix":
        include = [
            {
                "target": platform["target"],
                "runner": platform["runner"],
                "wheel": release.wheel_name(platform),
                "npm": release.npm_file(platform["npm"]),
                "chooser": release.npm_file(PROGRAM),
                "client": release.npm_file(release.npm_client),
            }
            for platform in release.platforms
            if not args.musl or any(tag.startswith("musllinux") for tag in platform["wheel"])
        ]
        print(json.dumps({"include": include}))
    elif args.command == "crates":
        print("\n".join(release.crates))
    elif args.command == "check-wheel":
        check_wheels(release, args.files, client_checks(release))
    elif args.command == "client":
        for written in client(release, args.out):
            print(written)
    elif args.command == "client-npm":
        for written in client_npm(release, args.dist, args.out):
            print(written)
    elif args.command == "installed":
        installed(release)
    elif args.command == "npm-order":
        print("\n".join(f"{args.within.rstrip('/')}/{name}" for name in npm_order(release)))
    elif args.command == "check":
        self_check(release)
    elif args.command == "notices-name":
        print(release.notices_file())
    elif args.command == "steady-bom":
        steady_boms(args.files)
    elif args.command == "image-context":
        for written in image_context(release, args.archives, args.out):
            print(written)
    elif args.command == "image-pack":
        for written in image_pack(release, args.layout, args.archives, args.out):
            print(written)
    elif args.command == "image-pushed":
        print(f"the registry holds {image_pushed(args.index, sys.stdin.buffer.read())}, the image the sums name")
    elif args.command == "image-pin":
        print(release.image[args.name])
    elif args.command == "image-name":
        print(release.image_archive() if args.name == "archive" else release.image_index())
    elif args.command == "image-digest":
        image, wanted = os.environ["IMAGE"], os.environ["IMAGE_DIGEST"]
        problem = image_problem(image, wanted)
        if problem:
            sys.exit(f"package.py: {problem}.")
        print(f"{image} is {wanted}, as the record holds")
    elif args.command == "notices-cover":
        notices_cover(release, args.notices, args.boms)
    elif args.command == "build-licences":
        build_licences(release)
    elif args.command == "runtime":
        print(pins()["node"] if args.name == "node" else release.python)
    elif args.command == "npm-can-publish":
        if not npm_can_publish(args.version):
            sys.exit(f"package.py: npm {args.version} cannot publish by trusted publishing; it needs npm {'.'.join(map(str, NPM_PUBLISHES))} or later.")
        print(f"npm {args.version} publishes by trusted publishing")
    elif args.command == "npm-tag":
        print(release.npm_tag)
    elif args.command == "version":
        print(json.dumps({
            "version": release.version,
            "python": release.python_version,
            "tag": f"v{release.version}",
            "prerelease": release.npm_tag != "latest",
            "chooser": release.npm_name(PROGRAM),
            "client": release.npm_name(release.npm_client),
            "project": release.project,
            "repository": release.repository,
        }))
    elif args.command == "boms":
        for written in boms(release, args.out):
            print(written)
    elif args.command == "files":
        files = [name for bundle in release.bundles() for name in [*bundle["subjects"], bundle["bom"]]]
        files.append(release.notices_file())
        files += [release.image_archive(), release.image_index()]
        print("\n".join(sorted(files)))
    elif args.command == "manifests":
        packages = [release.platform_manifest(platform) for platform in release.platforms]
        packages.append(release.chooser_manifest())
        packages.append(client_npm_manifest(release))
        project = tomllib.loads(client_project(release))["project"]
        stated = f"Name: {project['name']}\nVersion: {project['version']}\n"
        print(json.dumps({"packages": packages, "metadata": release.metadata(), "client": stated}))
    elif args.command == "attestations":
        print("\n".join(release.attestations(args.bundles, args.subjects, args.name)))
    elif args.command == "bundles":
        within = args.within.rstrip("/")
        include = [
            {
                "name": bundle["name"],
                "subjects": "\n".join(f"{within}/{subject}" for subject in bundle["subjects"]),
                "bom": f"{within}/{bundle['bom']}",
            }
            for bundle in release.bundles()
        ]
        print(json.dumps({"include": include}))
    elif args.command == "platform":
        found = release.platform(args.target)
        binary = args.binary.read_bytes()
        meets_tags(found, binary)
        print(archive(release, args.target, binary, args.out))
        print(wheel(release, found, binary, args.out))
        manifest = release.platform_manifest(found)
        print(npm_package(release, found["npm"], manifest, (f"bin/{PROGRAM}", binary), args.out))
    elif args.command == "bom-folder":
        manifest = release.chooser_manifest()
        for platform in release.platforms:
            local = args.platforms.resolve() / release.npm_file(platform["npm"])
            if not local.is_file():
                sys.exit(f"package.py: `{local}` is missing, and the bill of materials lists every platform's package.")
            manifest["optionalDependencies"][release.npm_name(platform["npm"])] = f"file:{local}"
        write_bytes(args.out / "package.json", (json.dumps(manifest, indent=2) + "\n").encode())
        print(args.out)
    else:
        launcher = (f"bin/{PROGRAM}.js", LAUNCHER.read_bytes())
        print(npm_package(release, PROGRAM, release.chooser_manifest(), launcher, args.out))


if __name__ == "__main__":
    main()
