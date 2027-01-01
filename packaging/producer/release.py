# SPDX-License-Identifier: Apache-2.0
"""What `release.toml` and the workspace state, read once: the release's paths, names and versions, and the project that hatchling builds a platform's wheel from."""

import json
import re
import sys
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent.parent
RELEASE = ROOT / "packaging" / "release.toml"
LAUNCHER = ROOT / "packaging" / "npm" / "munus.js"
WHEEL_HOOK = ROOT / "packaging" / "wheel" / "hatch_build.py"
# What builds the wheel, and the `uv` that `prove-musl` installs on Alpine:
# each a lock of one version and its hashes per package.
BUILD_LOCK = ROOT / "packaging" / "wheel" / "build.txt"
UV_LOCK = ROOT / "packaging" / "musl" / "uv.txt"
# The licence policy for what the project depends on: `allow` of `[licenses]`.
POLICY = ROOT / "deny.toml"
PROGRAM = "munus"
PROGRAM_CRATE = ROOT / "crates" / "hosts" / PROGRAM
# The Python client: its project, whose own `pyproject.toml` names it, and its
# package, which its wheel and source distribution hold.
CLIENT = ROOT / "sdk" / "python"
CLIENT_PACKAGE = "munus_client"
# The licence files each archive, wheel and npm package holds: the project's
# own, and the notices of every crate the program links, which the job
# `notices` writes with cargo-about (`packaging/notices/`) and `platform` and
# `chooser` take as `--notices`.
NOTICES = "THIRD-PARTY-NOTICES"
# The two attestations of each bundle, by the word its file carries and its
# predicate's type, as `actions/attest` makes them.
ATTESTATIONS = (("provenance", "https://slsa.dev/provenance/v1"), ("sbom", "https://cyclonedx.org/bom"))
LICENCE_FILES = ("LICENSE", "NOTICE", NOTICES)
# A fixed time for every entry of a zip or a tar, so that a rebuild is the
# same file: the earliest a zip can hold.
EPOCH = (1980, 1, 1, 0, 0, 0)
EPOCH_SECONDS = 315532800


# The forms a release's version takes, which all three registries read alike:
# `X.Y.Z`, or a pre-release `X.Y.Z-alpha.N`, `X.Y.Z-beta.N` or `X.Y.Z-rc.N`;
# never build metadata (`+…`). PyPI spells a pre-release `X.Y.ZaN`, `X.Y.ZbN`,
# `X.Y.ZrcN`, which orders as SemVer does.
VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-(alpha|beta|rc)\.(0|[1-9][0-9]*))?")
PYTHON_PRE = {"alpha": "a", "beta": "b", "rc": "rc"}


def python_spelling(version: str) -> str:
    """The version as PyPI spells it: `1.2.3` stays, `1.2.3-rc.1` is `1.2.3rc1`.
    Refuses any other form."""
    found = VERSION.fullmatch(version)
    if found is None:
        sys.exit(f"package.py: the workspace's version `{version}` is not `X.Y.Z` or `X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`, the forms a release takes.")
    major, minor, patch, pre, number = found.groups()
    return f"{major}.{minor}.{patch}" + (f"{PYTHON_PRE[pre]}{number}" if pre else "")


def npm_tag(version: str) -> str:
    """The dist-tag npm publishes `version` under: `latest` for `X.Y.Z`, and
    the pre-release's word for a pre-release, `alpha`, `beta` or `rc`, since
    npm publishes no pre-release without a tag and `latest` is a release's
    alone.
    Refuses any other form."""
    python_spelling(version)
    found = VERSION.fullmatch(version)
    return (found.group(4) if found else None) or "latest"


def read_toml(path: Path) -> dict:
    with path.open("rb") as file:
        return tomllib.load(file)


def pins() -> dict:
    """`[package.metadata.pins]` of `tools/xtask/Cargo.toml`: each tool's one
    version, the release's Node among them."""
    return read_toml(ROOT / "tools" / "xtask" / "Cargo.toml")["package"]["metadata"]["pins"]


class Release:
    """What `release.toml` and the workspace state, read once."""

    def __init__(self) -> None:
        release = read_toml(RELEASE)
        workspace = read_toml(ROOT / "Cargo.toml")
        crate = read_toml(PROGRAM_CRATE / "Cargo.toml")
        self.project: str = release["pypi-project"]
        self.client: str = release["pypi-client-project"]
        self.scope: str = release["npm-scope"]
        # The TypeScript client's word on npm: the package `<scope>/<word>`.
        self.npm_client: str = release["npm-client"]
        # The words that PyPI and npm list the program under.
        self.keywords: list[str] = release["keywords"]
        self.platforms: list[dict] = release["platform"]
        self.exceptions: list[dict] = release.get("build-licence-exception", [])
        # The notices, when a command that packs is given them.
        self.notices: bytes | None = None
        self.python: str = release["python"]
        # The image's base and the BuildKit that builds it, each by its
        # digest.
        self.image: dict = release["image"]
        self.version: str = workspace["workspace"]["package"]["version"]
        self.python_version: str = python_spelling(self.version)
        self.npm_tag: str = npm_tag(self.version)
        self.licence: str = workspace["workspace"]["package"]["license"]
        self.repository: str = workspace["workspace"]["package"]["repository"]
        self.description: str = crate["package"]["description"]
        self.readme: str = (PROGRAM_CRATE / "README.md").read_text(encoding="utf-8")
        self.members: dict[str, Path] = {}
        self.crates: list[str] = []
        # Each published crate's version: the program's, which a stable crate
        # inherits, or an internal crate's own `0.0.N`.
        self.crate_versions: dict[str, str] = {}
        for member in workspace["workspace"]["members"]:
            package = read_toml(ROOT / member / "Cargo.toml")["package"]
            self.members[package["name"]] = ROOT / member
            if package.get("publish", True) is not False:
                self.crates.append(package["name"])
                own = package.get("version")
                self.crate_versions[package["name"]] = own if isinstance(own, str) else self.version

    def archive_name(self, target: str) -> str:
        return f"{PROGRAM}-{self.version}-{target}.tar.gz"

    def wheel_name(self, platform: dict) -> str:
        name = self.project.replace("-", "_")
        return f"{name}-{self.python_version}-py3-none-{'.'.join(platform['wheel'])}.whl"

    def image_archive(self) -> str:
        """The image's OCI layout, as one tar."""
        return f"{PROGRAM}-{self.version}-image.oci.tar"

    def image_index(self) -> str:
        """The image's index, whose SHA-256 is the image's digest."""
        return f"{PROGRAM}-{self.version}-image-index.json"

    def client_stem(self) -> str:
        """The client's files' common start: the project, as a wheel spells
        it, and the version, as PyPI spells it."""
        return f"{self.client.replace('-', '_')}-{self.python_version}"

    def client_wheel(self) -> str:
        return f"{self.client_stem()}-py3-none-any.whl"

    def client_sdist(self) -> str:
        return f"{self.client_stem()}.tar.gz"

    def client_bom(self) -> str:
        return f"{self.client_stem()}.cdx.json"

    def notices_file(self) -> str:
        """The notices as a file of the release, beside the archives."""
        return f"{PROGRAM}-{self.version}-third-party-notices.txt"

    def npm_file(self, word: str) -> str:
        """The file of `<scope>/<word>`, named as `npm pack` names it."""
        return f"{self.scope.removeprefix('@')}-{word}-{self.version}.tgz"

    def bundles(self) -> list[dict]:
        """Each bill of materials and the artefacts it describes: a platform's
        archive, wheel and npm package hold one program; each crate, the
        package that chooses and each client are their own, the Python
        client's wheel and source distribution one bundle."""
        bundles = [
            {
                "name": platform["target"],
                "subjects": [self.archive_name(platform["target"]), self.wheel_name(platform), self.npm_file(platform["npm"])],
                "bom": f"{PROGRAM}-{self.version}-{platform['target']}.cdx.json",
            }
            for platform in self.platforms
        ]
        for crate in self.crates:
            subject = f"{crate}-{self.crate_versions[crate]}.crate"
            bundles.append({"name": crate, "subjects": [subject], "bom": f"{subject}.cdx.json"})
        chooser = self.npm_file(PROGRAM)
        bundles.append({"name": "npm", "subjects": [chooser], "bom": f"{chooser}.cdx.json"})
        bundles.append({"name": "client", "subjects": [self.client_wheel(), self.client_sdist()], "bom": self.client_bom()})
        client = self.npm_file(self.npm_client)
        bundles.append({"name": "client-npm", "subjects": [client], "bom": f"{client}.cdx.json"})
        return bundles

    def attestations(self, bundles: Path, subjects: Path, name: str | None = None) -> list[str]:
        """Each check of a bundle that `attest` kept: the predicate's type, the
        bundle, and one subject of it, for every subject of each bundle (or of
        `name`'s alone). Exits unless `bundles` holds exactly those bundles,
        so that nothing beside them is attached as a proof."""
        planned = [bundle for bundle in self.bundles() if name is None or bundle["name"] == name]
        if not planned:
            sys.exit(f"package.py: `{name}` names no bundle of the release.")
        checks, expected = [], set()
        for bundle in planned:
            for kind, predicate in ATTESTATIONS:
                file = f"{bundle['name']}.{kind}.sigstore.json"
                expected.add(file)
                checks += [f"{predicate} {bundles / file} {subjects / subject}" for subject in bundle["subjects"]]
        held = {path.name for path in bundles.glob("*.sigstore.json")}
        if held != expected:
            sys.exit(f"package.py: `{bundles}` holds the bundles {sorted(held - expected)} beyond the release's, and lacks {sorted(expected - held)}.")
        return checks

    def platform(self, target: str) -> dict:
        for platform in self.platforms:
            if platform["target"] == target:
                return platform
        sys.exit(f"package.py: `{target}` is no target of `{RELEASE.relative_to(ROOT)}`.")

    def npm_name(self, word: str) -> str:
        return f"{self.scope}/{word}"

    def npm_manifest(self, word: str, extra: dict) -> dict:
        manifest = {
            "name": self.npm_name(word),
            "version": self.version,
            "description": self.description,
            "license": self.licence,
            "repository": {"type": "git", "url": f"git+{self.repository}.git"},
            "publishConfig": {"access": "public"},
        }
        manifest.update(extra)
        return manifest

    def platform_manifest(self, platform: dict) -> dict:
        """A platform's npm package: the program, chosen by `os` and `cpu`."""
        system, cpu = platform["npm"].split("-")
        extra = {"os": [system], "cpu": [cpu], "files": [f"bin/{PROGRAM}", "NOTICE", NOTICES], "preferUnplugged": True}
        return self.npm_manifest(platform["npm"], extra)

    def chooser_manifest(self) -> dict:
        """The package that depends on each platform's package, optionally,
        and runs the one that npm installed, as esbuild ships."""
        optional = {self.npm_name(platform["npm"]): self.version for platform in self.platforms}
        extra = {"keywords": self.keywords, "bin": {PROGRAM: f"bin/{PROGRAM}.js"}, "files": [f"bin/{PROGRAM}.js", "NOTICE", NOTICES], "optionalDependencies": optional}
        return self.npm_manifest(PROGRAM, extra)

    def links(self) -> list[str]:
        """The links that PyPI shows beside each project, as the lines of its
        `[project.urls]`."""
        links = {
            "Repository": self.repository,
            "Documentation": f"{self.repository}/tree/main/docs",
            "Changelog": f"{self.repository}/blob/main/CHANGELOG.md",
            "Issues": f"{self.repository}/issues",
        }
        return [f"{label} = {json.dumps(link)}" for label, link in links.items()]

    def metadata(self) -> str:
        """The name and version that every wheel's `METADATA` carries, as
        hatchling reads them from the project `wheel_project` writes."""
        project = tomllib.loads(wheel_project(self, self.platforms[0]))["project"]
        return f"Name: {project['name']}\nVersion: {project['version']}\n"


def licence_files(release: "Release") -> list[tuple[str, bytes]]:
    """The licence files' names and bytes; the notices are the ones given."""
    if release.notices is None:
        sys.exit(f"package.py: give the notices with `--notices`, the `{NOTICES}` that the job `notices` writes.")
    return [(name, release.notices if name == NOTICES else (ROOT / name).read_bytes()) for name in LICENCE_FILES]


def wheel_project(release: Release, platform: dict) -> str:
    """The `pyproject.toml` from which hatchling writes a platform's wheel:
    the release's names, words, links and version, core metadata 2.4, and the hook with the
    program and the tag. Strings are written as JSON writes them, which TOML
    reads alike."""
    q = json.dumps
    tag = f"py3-none-{'.'.join(platform['wheel'])}"
    return "\n".join(
        [
            "[build-system]",
            f"requires = [{q('hatchling')}]",
            f"build-backend = {q('hatchling.build')}",
            "",
            "[project]",
            f"name = {q(release.project)}",
            f"version = {q(release.python_version)}",
            f"description = {q(release.description)}",
            f"readme = {{ file = {q('README.md')}, content-type = {q('text/markdown')} }}",
            f"license = {q(release.licence)}",
            f"license-files = [{', '.join(q(name) for name in LICENCE_FILES)}]",
            f"keywords = {q(release.keywords)}",
            "",
            "[project.urls]",
            *release.links(),
            "",
            "[tool.hatch.build.targets.wheel]",
            "bypass-selection = true",
            f"core-metadata-version = {q('2.4')}",
            "",
            "[tool.hatch.build.targets.wheel.hooks.custom]",
            f"path = {q(WHEEL_HOOK.name)}",
            f"program = {q(PROGRAM)}",
            f"tag = {q(tag)}",
            "",
        ]
    )
