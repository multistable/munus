# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Says which artefacts a registry already holds, byte for byte, so that a
publishing job uploads the rest and a run can be started again: a version
that a registry holds with the same digest is left out, one it holds with
other bytes stops the job, since a version is never published twice, and a
failure in transit is mended by running again, never by a new version.

Run in a publishing job, with the registry reachable:

- `published.py crates DIR` prints `-p NAME` for each `.crate` in DIR that
  crates.io does not hold, for `cargo publish`.
- `published.py pypi FILE...` prints each wheel and source distribution
  FILE, in the order given, that PyPI does not hold; a project PyPI does not
  hold yet holds none of them.
- `published.py npm FILE...` prints each package FILE, in the order given,
  that npm does not hold.
- `published.py github TAG FILE...` prints each FILE that the release TAG
  on GitHub does not hold.
- `published.py check CASES` reads registry answers from the JSON file
  CASES instead, each `{"registry", "answer", "name", "digest"}`, and prints
  `publish`, `skip` or `stop` for each, one a line: the stage `release` of
  `cargo xtask verify` holds the three outcomes for each registry so.
- `published.py cases` runs each registry's whole path above on recorded
  answers, in place of the registry: nothing held publishes, the same bytes
  are left out, other bytes stop; for the stage `release`.

Each crate's version is its own, or the workspace's that it inherits. Standard
library only; npm and GitHub are asked through their own command lines.
"""

import base64
import contextlib
import hashlib
import io
import json
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class Stop(Exception):
    """A registry holds the version with other bytes."""


def decide(held: str | None, ours: str, what: str) -> str:
    """`publish` when the registry holds nothing, `skip` when it holds the
    same digest; `Stop` when it holds another."""
    if held is None:
        return "publish"
    if held == ours:
        return "skip"
    raise Stop(f"published.py: the registry holds {what} with another content; a version is never published twice (docs/release.md says what to do).")


# What each registry answers, read: the digest it holds of `name`, or None.


def crates_held(answer: str, name: str, version: str) -> str | None:
    """crates.io's sparse index file of the crate: one JSON line a version."""
    for line in answer.splitlines():
        entry = json.loads(line) if line.strip() else {}
        if entry.get("vers") == version:
            return entry.get("cksum")
    return None


def pypi_held(answer: str, name: str) -> str | None:
    """PyPI's JSON of a release: each file with its SHA-256."""
    for file in json.loads(answer).get("urls", []) if answer.strip() else []:
        if file.get("filename") == name:
            return file.get("digests", {}).get("sha256")
    return None


def npm_held(answer: str) -> str | None:
    """`npm view <name>@<version> dist.integrity`: the integrity, or nothing."""
    return answer.strip() or None


def github_held(answer: str, name: str) -> str | None:
    """`gh release view --json assets`: each asset with its digest."""
    for asset in json.loads(answer).get("assets", []) if answer.strip() else []:
        if asset.get("name") == name:
            return (asset.get("digest") or "").removeprefix("sha256:") or "unknown"
    return None


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fetch(url: str) -> str:
    """The body at `url`, or nothing when it does not exist."""
    try:
        with urllib.request.urlopen(url, timeout=30) as answer:
            return answer.read().decode()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return ""
        raise


def crate_versions() -> dict[str, str]:
    """Each member's name and version: its own, or the workspace's that it
    inherits."""
    with (ROOT / "Cargo.toml").open("rb") as file:
        workspace = tomllib.load(file)["workspace"]
    found = {}
    for member in workspace["members"]:
        with (ROOT / member / "Cargo.toml").open("rb") as file:
            package = tomllib.load(file)["package"]
        own = package.get("version")
        found[package["name"]] = own if isinstance(own, str) else workspace["package"]["version"]
    return found


def crates_index(name: str) -> str:
    """The address of a crate's file in crates.io's sparse index."""
    lower = name.lower()
    if len(lower) <= 2:
        return f"https://index.crates.io/{len(lower)}/{lower}"
    if len(lower) == 3:
        return f"https://index.crates.io/3/{lower[0]}/{lower}"
    return f"https://index.crates.io/{lower[:2]}/{lower[2:4]}/{lower}"


def crates(folder: Path, ask=fetch, versions=crate_versions) -> None:
    for name, release in sorted(versions().items()):
        crate = folder / f"{name}-{release}.crate"
        if not crate.is_file():
            continue
        # A crate crates.io does not hold at all is made only by a person's
        # credential, at a placeholder `0.0.0` (docs/release.md, "A name no
        # release has published yet"): trusted publishing needs a crate that exists.
        index = ask(crates_index(name))
        if not index.strip():
            sys.exit(f"published.py: crates.io holds no crate `{name}`: a person publishes it first at the placeholder 0.0.0, holding no code, and sets its trusted publisher, as docs/release.md says; then run this job again.")
        held = crates_held(index, name, release)
        if decide(held, sha256(crate), f"`{name}` {release}") == "publish":
            print(f"-p {name}")


def pypi(files: list[Path], ask=fetch) -> None:
    """Each of `files` that PyPI does not hold, by the project and version
    its name gives: a wheel's first two parts, and a source distribution's
    two, `<project>-<version>.tar.gz`; any other file stops the job."""
    for file in files:
        if file.name.endswith(".whl"):
            parts = file.name.split("-")[:2]
        elif file.name.endswith(".tar.gz") and file.name.count("-") == 1:
            parts = file.name.removesuffix(".tar.gz").split("-")
        else:
            sys.exit(f"published.py: `{file.name}` is neither a wheel nor a source distribution, `<project>-<version>.tar.gz`, and PyPI receives no other file.")
        project, python_version = parts
        answer = ask(f"https://pypi.org/pypi/{project}/{python_version}/json")
        if decide(pypi_held(answer, file.name), sha256(file), f"`{file.name}`") == "publish":
            print(file)


def npm(packages: list[Path], run=subprocess.run) -> None:
    for package in packages:
        with tarfile.open(package) as tar:
            member = tar.extractfile("package/package.json")
            if member is None:
                sys.exit(f"published.py: `{package}` holds no `package/package.json`.")
            manifest = json.load(member)
        # A package npm does not hold at all is created only by a person's
        # sign-in, at a placeholder (docs/release.md, "A name no release has
        # published yet"): trusted publishing is set on a package that exists.
        exists = run(["npm", "view", manifest["name"], "name"], capture_output=True, text=True)
        if exists.returncode != 0:
            if "E404" in exists.stderr:
                sys.exit(f"published.py: npm holds no package `{manifest['name']}`: a person publishes it first at a placeholder, holding no code, and sets trusted publishing on it, as docs/release.md says; then run this job again.")
            sys.exit(f"published.py: `npm view {manifest['name']}` failed: {exists.stderr.strip()}")
        spec = f"{manifest['name']}@{manifest['version']}"
        asked = run(["npm", "view", spec, "dist.integrity"], capture_output=True, text=True)
        if asked.returncode != 0 and "E404" not in asked.stderr:
            sys.exit(f"published.py: `npm view {spec}` failed: {asked.stderr.strip()}")
        integrity = "sha512-" + base64.b64encode(hashlib.sha512(package.read_bytes()).digest()).decode()
        if decide(npm_held(asked.stdout), integrity, f"`{spec}`") == "publish":
            print(package)


def github(tag: str, files: list[Path], run=subprocess.run) -> None:
    asked = run(["gh", "release", "view", tag, "--json", "assets"], capture_output=True, text=True)
    if asked.returncode != 0 and "release not found" not in asked.stderr:
        sys.exit(f"published.py: `gh release view {tag}` failed: {asked.stderr.strip()}")
    answer = asked.stdout if asked.returncode == 0 else ""
    for file in files:
        if decide(github_held(answer, file.name), sha256(file), f"`{file.name}` in `{tag}`") == "publish":
            print(file)


def check(cases: Path) -> None:
    """Each case's outcome, from a registry's answer given as text."""
    for case in json.loads(cases.read_text(encoding="utf-8")):
        registry, answer, name, digest = case["registry"], case["answer"], case["name"], case["digest"]
        held = {
            "crates": lambda: crates_held(answer, name, case.get("version", "")),
            "pypi": lambda: pypi_held(answer, name),
            "npm": lambda: npm_held(answer),
            "github": lambda: github_held(answer, name),
        }[registry]()
        try:
            print(decide(held, digest, name))
        except Stop:
            print("stop")


def path_cases() -> None:
    """Each registry's whole path on recorded answers: what it prints when the
    registry holds nothing, the same bytes or other bytes. Prints one line a
    case; exits 1 when one fails."""
    results = []

    def outcome(call) -> str:
        """What a path printed, or `stop`, or `exit` for any other end."""
        out = io.StringIO()
        try:
            with contextlib.redirect_stdout(out):
                call()
        except Stop:
            return "stop"
        except SystemExit:
            return "exit"
        return out.getvalue().strip()

    def answered(stdout: str, code: int = 0, stderr: str = ""):
        return subprocess.CompletedProcess([], code, stdout, stderr)

    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        crate = root / "munus-wire-1.0.0.crate"
        crate.write_bytes(b"crate")
        ours = hashlib.sha256(b"crate").hexdigest()
        versions = lambda: {"munus-wire": "1.0.0"}  # noqa: E731
        for when, answer, wanted in [
            ("crates.io holds no such crate", "", "exit"),
            ("crates.io holds the placeholder alone", json.dumps({"vers": "0.0.0", "cksum": "0" * 64}), "-p munus-wire"),
            ("crates.io holds the same digest", json.dumps({"vers": "1.0.0", "cksum": ours}), ""),
            ("crates.io holds other bytes", json.dumps({"vers": "1.0.0", "cksum": "0" * 64}), "stop"),
        ]:
            results.append((f"crates: when {when}, `{wanted or 'nothing'}`", outcome(lambda: crates(root, lambda url: answer, versions)) == wanted))

        wheels = root / "wheels"
        wheels.mkdir()
        wheel = wheels / "munus-1.0.0-py3-none-any.whl"
        wheel.write_bytes(b"wheel")
        digest = hashlib.sha256(b"wheel").hexdigest()
        held = lambda sha: json.dumps({"urls": [{"filename": wheel.name, "digests": {"sha256": sha}}]})  # noqa: E731
        for when, answer, wanted in [
            ("PyPI holds nothing", "", str(wheel)),
            ("PyPI holds the same digest", held(digest), ""),
            ("PyPI holds other bytes", held("0" * 64), "stop"),
        ]:
            results.append((f"pypi: when {when}, `{'the wheel' if wanted == str(wheel) else wanted or 'nothing'}`", outcome(lambda: pypi([wheel], lambda url: answer)) == wanted))
        sdist = wheels / "case_client-1.0.0.tar.gz"
        sdist.write_bytes(b"sdist")
        asked = []
        both = outcome(lambda: pypi([wheel, sdist], lambda url: asked.append(url) or ""))
        results.append(("pypi: when PyPI holds no version of a project, a source distribution is published beside the wheel, each asked of by its own project", both == f"{wheel}\n{sdist}" and asked == ["https://pypi.org/pypi/munus/1.0.0/json", "https://pypi.org/pypi/case_client/1.0.0/json"]))
        archive = wheels / "munus-1.0.0-x86_64-unknown-linux-musl.tar.gz"
        archive.write_bytes(b"archive")
        results.append(("pypi: an archive of the program, which is no source distribution, stops the job", outcome(lambda: pypi([archive], lambda url: "")) == "exit"))

        package = root / "case-x-1.0.0.tgz"
        manifest = json.dumps({"name": "@case/x", "version": "1.0.0"}).encode()
        with tarfile.open(package, "w:gz") as tar:
            info = tarfile.TarInfo("package/package.json")
            info.size = len(manifest)
            tar.addfile(info, io.BytesIO(manifest))
        integrity = "sha512-" + base64.b64encode(hashlib.sha512(package.read_bytes()).digest()).decode()

        def npm_answers(name: object, version: object):
            return lambda args, **_: name if args[-1] == "name" else version

        for when, name, version, wanted in [
            ("npm holds no such package", answered("", 1, "npm error code E404"), answered(""), "exit"),
            ("npm holds no such version", answered("@case/x"), answered("", 1, "npm error code E404"), str(package)),
            ("npm holds the same integrity", answered("@case/x"), answered(integrity + "\n"), ""),
            ("npm holds other bytes", answered("@case/x"), answered("sha512-other\n"), "stop"),
        ]:
            label = "the package" if wanted == str(package) else wanted or "nothing"
            results.append((f"npm: when {when}, `{label}`", outcome(lambda: npm([package], npm_answers(name, version))) == wanted))

        asset = root / "SHA256SUMS"
        asset.write_bytes(b"sums")
        sums = hashlib.sha256(b"sums").hexdigest()
        assets = lambda sha: answered(json.dumps({"assets": [{"name": "SHA256SUMS", "digest": f"sha256:{sha}"}]}))  # noqa: E731
        for when, answer, wanted in [
            ("GitHub holds no release", answered("", 1, "release not found"), str(asset)),
            ("GitHub holds the same digest", assets(sums), ""),
            ("GitHub holds other bytes", assets("0" * 64), "stop"),
        ]:
            label = "the file" if wanted == str(asset) else wanted or "nothing"
            results.append((f"github: when {when}, `{label}`", outcome(lambda: github("v1.0.0", [asset], lambda args, **_: answer)) == wanted))
    for what, passed in results:
        print(("pass: " if passed else "FAIL: ") + what)
    if not all(passed for _, passed in results):
        sys.exit(1)


def main() -> None:
    args = sys.argv[1:]
    try:
        if len(args) == 2 and args[0] == "crates":
            crates(Path(args[1]))
        elif len(args) >= 2 and args[0] == "pypi":
            pypi([Path(arg) for arg in args[1:]])
        elif len(args) > 1 and args[0] == "npm":
            npm([Path(arg) for arg in args[1:]])
        elif len(args) > 2 and args[0] == "github":
            github(args[1], [Path(arg) for arg in args[2:]])
        elif len(args) == 2 and args[0] == "check":
            check(Path(args[1]))
        elif args == ["cases"]:
            path_cases()
        else:
            sys.exit("Usage: published.py crates DIR | pypi FILE... | npm FILE... | github TAG FILE... | check CASES | cases")
    except Stop as stop:
        sys.exit(str(stop))


if __name__ == "__main__":
    main()
