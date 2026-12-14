# SPDX-License-Identifier: Apache-2.0
"""The Python client, `munus-client`: its wheel and its source distribution, built by hatchling from the client's own modules at the program's version, twice, and refused unless both builds agree and the wheel built again from the source distribution is the same bytes; each held to the one list of what it may hold; and its bill of materials."""

import importlib
import importlib.metadata
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path

from producer.archives import write_bytes
from producer.bills import steady_bom
from producer.release import CLIENT, CLIENT_PACKAGE, EPOCH_SECONDS, ROOT, Release
from producer.wheels import record_line

# The licence files the client's wheel and source distribution hold: the
# project's own. The client holds nothing of another's, so no notices.
CLIENT_LICENCES = ("LICENSE", "NOTICE")
# The version `sdk/python/pyproject.toml` states, which no release carries:
# the producer puts the program's in its place.
UNSTAMPED = "0.0.0"
# The marker that says the package is typed (PEP 561), which the wheel and the
# source distribution hold beside the modules.
MARKER = "py.typed"


def client_fields(release: Release, text: str | None = None) -> dict:
    """The client's `[project]`, from `sdk/python/pyproject.toml`, its one
    home (or `text`, in the producer's cases); refused unless it names the
    project `pypi-client-project` states, at `0.0.0`, and depends on
    nothing."""
    text = (CLIENT / "pyproject.toml").read_text(encoding="utf-8") if text is None else text
    project = tomllib.loads(text)["project"]
    problems = []
    if project.get("name") != release.client:
        problems.append(f"it names the project `{project.get('name')}`, and `pypi-client-project` of `release.toml` `{release.client}`")
    if project.get("version") != UNSTAMPED:
        problems.append(f"it states the version `{project.get('version')}`, where the producer stamps the program's in place of `{UNSTAMPED}`")
    if project.get("dependencies", []):
        problems.append("it names a dependency, and the client depends on nothing")
    if problems:
        sys.exit("package.py: `sdk/python/pyproject.toml` is wrong: " + "; ".join(problems) + ".")
    return project


def modules() -> list[tuple[str, bytes]]:
    """Each module of the client's package, by its path under `src/`, in
    order, with its bytes, then its typed marker, `MARKER`: what the wheel and
    the source distribution hold of it. Refused where the tree lacks the
    marker."""
    source = CLIENT / "src"
    package = source / CLIENT_PACKAGE
    marker = package / MARKER
    if not marker.is_file():
        sys.exit(f"package.py: `sdk/python/src/{CLIENT_PACKAGE}/{MARKER}` is missing, and the client's wheel says its package is typed (PEP 561).")
    held = [(path.relative_to(source).as_posix(), path.read_bytes()) for path in sorted(package.rglob("*.py"))]
    return [*held, (marker.relative_to(source).as_posix(), marker.read_bytes())]


def client_project(release: Release) -> str:
    """The `pyproject.toml` hatchling builds the client from: the client's own
    fields, with the program's version as PyPI spells it, its readme and
    licence files, the repository, core metadata 2.4, and the package under
    `src/`. Strings are written as JSON writes them, which TOML reads alike."""
    q = json.dumps
    fields = client_fields(release)
    return "\n".join(
        [
            "[build-system]",
            f"requires = [{q('hatchling')}]",
            f"build-backend = {q('hatchling.build')}",
            "",
            "[project]",
            f"name = {q(release.client)}",
            f"version = {q(release.python_version)}",
            f"description = {q(fields['description'])}",
            f"readme = {{ file = {q('README.md')}, content-type = {q('text/markdown')} }}",
            f"license = {q(fields['license'])}",
            f"license-files = [{', '.join(q(name) for name in CLIENT_LICENCES)}]",
            f"requires-python = {q(fields['requires-python'])}",
            "",
            "[project.urls]",
            f"Repository = {q(release.repository)}",
            "",
            "[tool.hatch.build.targets.wheel]",
            f"packages = [{q('src/' + CLIENT_PACKAGE)}]",
            f"core-metadata-version = {q('2.4')}",
            "",
            "[tool.hatch.build.targets.sdist]",
            f"core-metadata-version = {q('2.4')}",
            "",
        ]
    )


def sources(release: Release) -> dict[str, bytes]:
    """What the source distribution holds beside `PKG-INFO`, by its path
    under the distribution's folder: the project the producer writes, the
    readme, the licence files, the modules and the typed marker, and nothing
    else."""
    held = {"pyproject.toml": client_project(release).encode(), "README.md": (CLIENT / "README.md").read_bytes()}
    held |= {name: (ROOT / name).read_bytes() for name in CLIENT_LICENCES}
    held |= {f"src/{name}": data for name, data in modules()}
    return held


BUILD = "import sys\nfrom hatchling.build import build_sdist, build_wheel\nkind, out = sys.argv[1:]\nprint((build_sdist if kind == 'sdist' else build_wheel)(out))"


def hatchling(kind: str, project: Path, out: Path) -> Path:
    """One build of `kind`, `sdist` or `wheel`, by hatchling from `project`
    into `out`, with `SOURCE_DATE_EPOCH` fixed. hatchling is the one
    installed beside the interpreter that runs this, from
    `wheel/build.txt`; nothing is fetched."""
    out.mkdir(parents=True, exist_ok=True)
    environment = {"PATH": "/usr/bin:/bin", "SOURCE_DATE_EPOCH": str(EPOCH_SECONDS)}
    done = subprocess.run([sys.executable, "-I", "-c", BUILD, kind, str(out.resolve())], cwd=project, env=environment, capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"package.py: hatchling did not write the client's {kind}: {done.stderr.strip()}")
    return out / done.stdout.strip().splitlines()[-1]


def hatchling_build(release: Release, out: Path) -> tuple[Path, Path, bytes]:
    """One build of the client: its source distribution and its wheel, by
    hatchling, from a folder that holds what `sources` gives and nothing
    else; and the bytes of the wheel built again from that source
    distribution, unpacked."""
    with tempfile.TemporaryDirectory() as folder:
        project = Path(folder) / "project"
        for name, data in sources(release).items():
            write_bytes(project / name, data)
        sdist = hatchling("sdist", project, out)
        wheel = hatchling("wheel", project, out)
        unpacked = Path(folder) / "unpacked"
        with tarfile.open(sdist) as tar:
            tar.extractall(unpacked, filter="data")
        again = hatchling("wheel", unpacked / release.client_stem(), Path(folder) / "again")
        return wheel, sdist, again.read_bytes()


def client(release: Release, out: Path, build=None, epoch: str | None = None) -> list[Path]:
    """The client's wheel and source distribution, written by hatchling, and
    its bill of materials. Built twice, and refused unless both builds are
    the same bytes, the wheel built from the source distribution is the
    wheel, and each holds its one list (`wheel_problems`, `sdist_problems`).
    The bill is steady (`steady_bom`), from `SOURCE_DATE_EPOCH`. `build` is
    `hatchling_build`, and `epoch` the variable, but in the producer's own
    cases, which hand them a stand-in and a time."""
    build = build or hatchling_build
    with tempfile.TemporaryDirectory() as folder:
        first = build(release, Path(folder))
        wheel, sdist, again = build(release, out)
        for made, other in zip((wheel, sdist), first[:2]):
            if made.read_bytes() != other.read_bytes():
                sys.exit(f"package.py: two builds of `{made.name}` differ, and the client's files are the same bytes from the same commit.")
    if again != wheel.read_bytes():
        sys.exit(f"package.py: the wheel built from `{sdist.name}` differs from `{wheel.name}`, and a source distribution builds the wheel the release publishes.")
    problems = [f"`{wheel.name}`: {p}" for p in wheel_problems(wheel, release)] + [f"`{sdist.name}`: {p}" for p in sdist_problems(sdist, release)]
    if problems:
        sys.exit("package.py: the client's files are wrong: " + "; ".join(problems) + ".")
    bom = out / release.client_bom()
    epoch = os.environ.get("SOURCE_DATE_EPOCH", "") if epoch is None else epoch
    write_bytes(bom, steady_bom(json.dumps(bill(release)), epoch).encode())
    return [wheel, sdist, bom]


def bill(release: Release) -> dict:
    """The client's CycloneDX bill of materials: the package alone, at the
    version, under its licence, for it depends on nothing."""
    purl = f"pkg:pypi/{release.client}@{release.python_version}"
    component = {
        "type": "library",
        "bom-ref": purl,
        "name": release.client,
        "version": release.python_version,
        "licenses": [{"license": {"id": client_fields(release)["license"]}}],
        "purl": purl,
    }
    return {
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "metadata": {"component": component},
        "components": [],
        "dependencies": [{"ref": purl, "dependsOn": []}],
    }


def fields_of(text: str) -> list[tuple[str, str]]:
    """The fields of core metadata, its lines before the first empty one."""
    lines = text.split("\n\n", 1)[0].splitlines()
    return [tuple(line.split(": ", 1)) for line in lines if ": " in line]


def metadata_problems(text: str, release: Release, where: str) -> list[str]:
    """What is wrong with the client's core metadata, `where` in its file:
    the project at the version, the client's Python, and no dependency."""
    fields = fields_of(text)
    problems = []
    if ("Name", release.client) not in fields or ("Version", release.python_version) not in fields:
        problems.append(f"its `{where}` does not name `{release.client}` at `{release.python_version}`")
    if ("Requires-Python", client_fields(release)["requires-python"]) not in fields:
        problems.append(f"its `{where}` does not require the client's Python")
    if any(key == "Requires-Dist" for key, _ in fields):
        problems.append(f"its `{where}` names a dependency, and the client depends on nothing")
    return problems


def listed(names: list[str], allowed: set[str]) -> list[str]:
    """What a list of entries holds twice, beyond `allowed`, or lacks of it."""
    problems = [f"it holds `{name}` twice" for name in sorted({n for n in names if names.count(n) > 1})]
    problems += [f"it holds `{name}`, which no file of the client may hold" for name in sorted(set(names) - allowed)]
    return problems + [f"it lacks `{name}`" for name in sorted(allowed - set(names))]


def wheel_problems(path: Path, release: Release) -> list[str]:
    """What is wrong with the client's wheel at `path`, against the one list
    of what it may hold: each module of the package and its typed marker, the
    tree's bytes, and in
    `.dist-info/` the licence files, `METADATA`, `WHEEL` and `RECORD`; each
    once, mode 0o644, and nothing else. `RECORD` names each entry with its
    hash and size, `WHEEL` the one tag `py3-none-any` of a pure wheel, and
    `METADATA` the project at the version."""
    info = f"{release.client_stem()}.dist-info"
    wanted = {name: data for name, data in modules()}
    wanted |= {f"{info}/licenses/{name}": (ROOT / name).read_bytes() for name in CLIENT_LICENCES}
    allowed = set(wanted) | {f"{info}/{name}" for name in ("METADATA", "WHEEL", "RECORD")}
    problems = [] if path.name == release.client_wheel() else [f"it is named `{path.name}`, and the release names it `{release.client_wheel()}`"]
    with zipfile.ZipFile(path) as zip_file:
        entries = zip_file.infolist()
        names = [entry.filename for entry in entries]
        data = {name: zip_file.read(name) for name in set(names)}
    problems += listed(names, allowed)
    problems += [f"`{e.filename}` has mode {oct((e.external_attr >> 16) & 0o777)}, and the list gives it 0o644" for e in entries if (e.external_attr >> 16) & 0o777 != 0o644]
    problems += [f"`{name}` is not the tree's, byte for byte" for name in sorted(wanted) if name in data and data[name] != wanted[name]]
    record = data.get(f"{info}/RECORD", b"").decode().splitlines()
    lines = sorted([record_line(name, data[name]) for name in data if name != f"{info}/RECORD"] + [f"{info}/RECORD,,"])
    if sorted(line for line in record if line) != lines:
        problems.append("its `RECORD` does not give every entry, once, with its hash and size")
    wheel = fields_of(data.get(f"{info}/WHEEL", b"").decode())
    if ("Wheel-Version", "1.0") not in wheel or ("Root-Is-Purelib", "true") not in wheel:
        problems.append("its `WHEEL` is not version 1.0 with `Root-Is-Purelib: true`")
    if [value for key, value in wheel if key == "Tag"] != ["py3-none-any"]:
        problems.append("its `WHEEL` gives other tags than `py3-none-any`, the one tag of a pure wheel")
    return problems + metadata_problems(data.get(f"{info}/METADATA", b"").decode(), release, "METADATA")


def sdist_problems(path: Path, release: Release) -> list[str]:
    """What is wrong with the client's source distribution at `path`, against
    the one list of what it may hold: under its folder, `PKG-INFO` and what
    `sources` gives, each a plain file, once, the tree's bytes, and nothing
    else; `PKG-INFO` names the project at the version."""
    stem = release.client_stem()
    wanted = {f"{stem}/{name}": data for name, data in sources(release).items()}
    allowed = set(wanted) | {f"{stem}/PKG-INFO"}
    problems = [] if path.name == release.client_sdist() else [f"it is named `{path.name}`, and the release names it `{release.client_sdist()}`"]
    try:
        with tarfile.open(path, "r:gz") as tar:
            members = tar.getmembers()
            data = {m.name: tar.extractfile(m).read() for m in members if m.isfile()}
    except (tarfile.TarError, OSError) as error:
        return [*problems, f"it is no gzipped tar: {error}"]
    problems += listed([m.name for m in members], allowed)
    problems += [f"`{m.name}` is not a plain file" for m in members if not m.isfile()]
    problems += [f"`{name}` is not the tree's, byte for byte" for name in sorted(wanted) if name in data and data[name] != wanted[name]]
    return problems + metadata_problems(data.get(f"{stem}/PKG-INFO", b"").decode(), release, "PKG-INFO")


def client_checks(release: Release) -> dict:
    """The check of each of the client's files that PyPI receives, by its
    name, for `check-wheel`."""
    return {release.client_wheel(): wheel_problems, release.client_sdist(): sdist_problems}


def installed(release: Release) -> None:
    """Run by the interpreter of an environment made from the client's wheel
    alone: refuses unless it holds the client at the release's version and
    nothing else, and unless its package imports; prints what it holds."""
    held = list(importlib.metadata.distributions())
    named = sorted((d.metadata["Name"], d.version) for d in held)
    if named != [(release.client, release.python_version)]:
        sys.exit(f"package.py: the environment holds {named}, and the client's wheel installs `{release.client}` {release.python_version} alone.")
    packages = sorted({Path(file).parts[0] for file in held[0].files or [] if not Path(file).parts[0].endswith(".dist-info")})
    if packages != [CLIENT_PACKAGE]:
        sys.exit(f"package.py: the client's wheel installs {packages}, and it installs `{CLIENT_PACKAGE}` alone.")
    importlib.import_module(CLIENT_PACKAGE)
    print(f"{release.client} {release.python_version}, imported as `{CLIENT_PACKAGE}`")
