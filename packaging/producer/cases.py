# SPDX-License-Identifier: Apache-2.0
"""The producer's own cases, which the stage `release` runs through `package.py check`."""

import ast
import contextlib
import email
import gzip
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import warnings
import zlib
from pathlib import Path

from producer.image_cases import image_cases
from producer.archives import archive, npm_package, tar_gz, write_zip
from producer.bills import bill_crates, cut, differ, linked_crates, named_crates, steady_bom
from producer.client import client_project
from producer.client_cases import client_cases
from producer.client_npm import client_npm_manifest
from producer.client_npm_cases import client_npm_cases
from producer.binaries import meets_tags, stand_in_binary
from producer.licences import build_licence_problems, build_licences, licences_of, lock_problems, locked
from producer.registries import answer, image_problem, npm_can_publish, npm_order
from producer.release import BUILD_LOCK, NOTICES, POLICY, PROGRAM, ROOT, Release, UV_LOCK, licence_files, npm_tag, read_toml, wheel_project
from producer.wheels import pypi_accepts, record_line, wheel, wheel_problems


def self_check(release: Release) -> None:
    """The producer's own cases, which the stage `release` runs: the list of
    what a wheel may hold refuses each fault planted in a good wheel, PyPI's
    tag rule passes and refuses its cases, and npm receives the platforms
    before the package that chooses. Prints one line a case; exits non-zero
    when one fails."""
    platform = release.platforms[0]
    program = b"\x7fprogram"
    release.notices = b"THIRD-PARTY NOTICES\n\n- serde 1.0.0\n"
    results: list[tuple[str, bool]] = []
    stem = f"{release.project.replace('-', '_')}-{release.python_version}"
    info = f"{stem}.dist-info"
    script = f"{stem}.data/scripts/{PROGRAM}"
    tags = "".join(f"Tag: py3-none-{tag}\n" for tag in platform["wheel"])
    # A wheel laid out by hand as hatchling lays it out, for the cases: the
    # stage runs them with no hatchling installed.
    files = [(script, program, 0o755), (f"{info}/METADATA", f"Metadata-Version: 2.4\n{release.metadata()}".encode(), 0o644)]
    files += [(f"{info}/WHEEL", f"Wheel-Version: 1.0\nRoot-Is-Purelib: false\n{tags}".encode(), 0o644)]
    files += [(f"{info}/licenses/{name}", data, 0o644) for name, data in licence_files(release)]
    files.append((f"{info}/RECORD", "".join(f"{record_line(n, d)}\n" for n, d, _ in files).encode() + f"{info}/RECORD,,\n".encode(), 0o644))
    with tempfile.TemporaryDirectory() as folder:
        good = write_zip(Path(folder) / "good" / release.wheel_name(platform), files)

        def stand_in(differ: bool):
            """A builder that writes the laid-out wheel, its second build one
            byte off the first when `differ`."""
            builds = []

            def build(release, platform, binary, out):
                builds.append(out)
                changed = [(n, d + b"\n" if differ and len(builds) == 2 and n.endswith("/METADATA") else d, m) for n, d, m in files]
                return write_zip(out / release.wheel_name(platform), changed)

            return build

        twice = wheel(release, platform, program, Path(folder) / "twice", stand_in(differ=False))
        results.append(("a wheel whose two builds are the same bytes is written", twice.read_bytes() == good.read_bytes()))
        try:
            wheel(release, platform, program, Path(folder) / "apart", stand_in(differ=True))
            apart = False
        except SystemExit as stop:
            apart = "two builds of" in str(stop.code)
        results.append(("a wheel whose second build differs by one byte is refused", apart))

        def planted(name: str, change, words: str, binary: bytes | None = None) -> None:
            with warnings.catch_warnings():
                # zipfile warns of the planted duplicate, which is the point.
                warnings.simplefilter("ignore", UserWarning)
                path = write_zip(Path(folder) / name / good.name, change([*files]))
            found = wheel_problems(path, release, platform, binary)
            results.append((f"a wheel that {name.replace('-', ' ')} is refused", any(words in p for p in found)))

        results.append(("the release's wheel holds what the list gives", wheel_problems(good, release, platform, program) == []))
        planted("holds-one-more-file", lambda f: [*f[:-1], ("munus/__init__.py", b"", 0o644), f[-1]], "which no wheel of the release may hold")
        planted("holds-a-file-of-pathspec", lambda f: [*f[:-1], ("pathspec/__init__.py", b"", 0o644), f[-1]], "`pathspec/__init__.py`, which no wheel")
        planted("holds-a-file-of-hatchling", lambda f: [*f[:-1], ("hatchling/build.py", b"", 0o644), f[-1]], "`hatchling/build.py`, which no wheel")
        planted(
            "names-a-dependency",
            lambda f: [(n, d + b"Requires-Dist: pathspec\n", m) if n.endswith("/METADATA") else (n, d, m) for n, d, m in f],
            "names a dependency",
        )
        planted("lacks-the-program", lambda f: f[1:], f"lacks `{script}`")
        planted("holds-the-program-unexecutable", lambda f: [(f[0][0], f[0][1], 0o644), *f[1:]], "has mode 0o644")
        planted("holds-another-program-than-its-record", lambda f: [(f[0][0], b"other", 0o755), *f[1:]], "`RECORD`")
        planted("holds-the-program-twice", lambda f: [f[0], *f], "twice")
        planted("is-made-from-another-binary", lambda f: f, "not the binary", b"another")
        planted(
            "gives-other-tags-in-wheel",
            lambda f: [(n, d.replace(b"Tag: py3-none-", b"Tag: py3-none-x"), m) if n.endswith("/WHEEL") else (n, d, m) for n, d, m in f],
            "its `WHEEL` gives the tags",
        )
    try:
        with tempfile.TemporaryDirectory() as folder:
            wheel(release, {**platform, "wheel": ["linux_x86_64"]}, program, Path(folder))
        refused = False
    except SystemExit as stop:
        refused = "PyPI refuses the platform tag `linux_x86_64`" in str(stop.code)
    results.append(("the producer refuses to write a wheel that the list refuses", refused))
    for tag in ("macosx_10_12_x86_64", "macosx_11_0_arm64", "manylinux_2_17_aarch64", "manylinux2014_x86_64", "musllinux_1_1_x86_64"):
        results.append((f"PyPI's rule accepts `{tag}`", pypi_accepts(tag)))
    for tag in ("linux_x86_64", "macosx_11_5_arm64", "macosx_16_0_arm64", "musllinux_1_1_ppc64", "manylinux_2_17_riscv32"):
        results.append((f"PyPI's rule refuses `{tag}`", not pypi_accepts(tag)))
    results.append(("every platform of `release.toml` carries tags PyPI accepts", all(pypi_accepts(t) for p in release.platforms for t in p["wheel"])))
    build_lock, uv_lock = BUILD_LOCK.read_text(), UV_LOCK.read_text()
    results.append(("the build's lock and uv's lock each pin one version a package, with hashes", lock_problems(build_lock) == [] and lock_problems(uv_lock) == []))
    results.append(("a lock line with a range is refused", any("one package at one version" in p for p in lock_problems(build_lock.replace("hatchling==", "hatchling>=", 1)))))
    unhashed = "\n".join(line for line in build_lock.splitlines() if not line.strip().startswith("--hash=")) + "\n"
    results.append(("a lock line with no hash is refused", "`hatchling` has no hash" in lock_problems(unhashed)))
    uv_pin = read_toml(ROOT / "tools" / "xtask" / "Cargo.toml")["package"]["metadata"]["pins"]["uv"]
    results.append(("uv's lock holds uv at its pin, and nothing else", locked(uv_lock) == {"uv": uv_pin}))
    lock = set(locked(build_lock))
    allow = set(read_toml(POLICY)["licenses"]["allow"])
    stated = {"hatchling": "MIT", "packaging": "Apache-2.0 OR BSD-2-Clause", "pathspec": "MPL-2.0", "pluggy": "MIT", "tomlkit": "MIT", "trove-classifiers": "Apache-2.0"}
    results.append(("the build's tools, as they state their licences, are admitted", set(stated) == lock and build_licence_problems(stated, allow, release.exceptions, lock) == []))
    results.append(("a second MPL-2.0 package is refused", any("`tomlkit` is MPL-2.0" in p for p in build_licence_problems({**stated, "tomlkit": "MPL-2.0"}, allow, release.exceptions, lock))))
    results.append(("pathspec under another licence is refused", any("`pathspec` is GPL-3.0-only" in p for p in build_licence_problems({**stated, "pathspec": "GPL-3.0-only"}, allow, release.exceptions, lock))))
    wide = [{"package": "*", "licence": "MPL-2.0"}]
    results.append(("an exception for every package is refused", any("is not one package" in p for p in build_licence_problems(stated, allow, wide, lock))))
    results.append(("an exception for a package the build does not lock is refused", any("does not hold" in p for p in build_licence_problems(stated, allow, [{"package": "other", "licence": "MPL-2.0"}], lock))))
    results.append(("a tool installed and not locked is refused", any("not locked" in p for p in build_licence_problems({**stated, "extra": "MIT"}, allow, release.exceptions, lock))))
    results.append(("a tool whose licence cannot be read is refused", any("no licence" in p for p in build_licence_problems({**stated, "pluggy": None}, allow, release.exceptions, lock))))
    read = email.message_from_string("License-Expression: Apache-2.0 OR BSD-2-Clause\n\n")
    classified = email.message_from_string("Classifier: License :: OSI Approved :: Mozilla Public License 2.0 (MPL 2.0)\n\n")
    results.append(("a licence is read from an expression, a `License` id or a classifier", licences_of(read) == "Apache-2.0 OR BSD-2-Clause" and licences_of(email.message_from_string("License: MIT\n\n")) == "MIT" and licences_of(classified) == "MPL-2.0"))
    gpl = "(MIT OR Apache-2.0) AND GPL-3.0-only"
    results.append(("`(MIT OR Apache-2.0) AND GPL-3.0-only` is refused", any("which the policy does not admit" in p for p in build_licence_problems({**stated, "tomlkit": gpl}, allow, release.exceptions, lock))))
    results.append(("`MIT AND (Apache-2.0 OR GPL-3.0-only)` is admitted", build_licence_problems({**stated, "tomlkit": "MIT AND (Apache-2.0 OR GPL-3.0-only)"}, allow, release.exceptions, lock) == []))
    unread = ["MIT OR", "MIT XOR Apache-2.0", "(MIT", "MIT)", "MIT WITH", "MIT, Apache-2.0"]
    results.append(("an expression that cannot be read is refused", all(any("cannot be read as an SPDX expression" in p for p in build_licence_problems({**stated, "tomlkit": e}, allow, release.exceptions, lock)) for e in unread)))
    results.append(("an exception taken with another licence is not admitted: `MPL-2.0 WITH x`", any("which the policy does not admit" in p for p in build_licence_problems({**stated, "pathspec": "MPL-2.0 WITH Classpath-exception-2.0"}, allow, release.exceptions, lock))))
    second = [*release.exceptions, {"package": "tomlkit", "licence": "GPL-3.0-only"}]
    results.append(("a second exception is refused", any("admits one at most" in p for p in build_licence_problems({**stated, "tomlkit": "GPL-3.0-only"}, allow, second, lock))))
    def meets(platform: dict, binary: bytes) -> str:
        try:
            meets_tags(platform, binary)
        except SystemExit as stop:
            return str(stop.code)
        return ""

    results.append(("every platform of `release.toml` meets a stand-in binary of its target", all(meets(p, stand_in_binary(p["target"])) == "" for p in release.platforms)))
    by_target = {p["target"]: p for p in release.platforms}
    linux = by_target.get("x86_64-unknown-linux-musl", release.platforms[-1])
    lying = {**linux, "wheel": [tag.replace("x86_64", "aarch64") for tag in linux["wheel"]]}
    results.append(("an x86_64 binary's wheel tagged aarch64 is refused", "is for `aarch64`" in meets(lying, stand_in_binary(linux["target"]))))
    mac = by_target.get("aarch64-apple-darwin", release.platforms[0])
    results.append(("an arm64 macOS wheel tagged macosx_10_9 is refused", "promises 10.9" in meets({**mac, "wheel": ["macosx_10_9_arm64"]}, stand_in_binary(mac["target"]))))
    results.append(("a binary for another processor is refused", "is for `x86_64`" in meets(mac, stand_in_binary("x86_64-apple-darwin"))))
    results.append(("a Linux binary that loads a C library is refused", "loads a C library" in meets(linux, stand_in_binary(linux["target"], interpreter=True))))
    results.append(("a pre-release is published under its word's dist-tag and a release under `latest`", [npm_tag(v) for v in ("2.0.0-alpha.3", "1.0.0-beta.2", "1.0.0-rc.1", "1.0.0")] == ["alpha", "beta", "rc", "latest"]))
    try:
        npm_tag("1.0.0+build.1")
        results.append(("a version in no form of a release has no dist-tag", False))
    except SystemExit:
        results.append(("a version in no form of a release has no dist-tag", True))
    results.append(("npm 11.5.1 and later publish by trusted publishing; 11.5.0 and a version that cannot be read do not", npm_can_publish("11.5.1") and npm_can_publish("12.0.0") and not npm_can_publish("11.5.0") and not npm_can_publish("eleven")))
    def docker(digest: str, pulls: bool = True):
        def answer(args, **_):
            if args[1] == "pull":
                return subprocess.CompletedProcess(args, 0 if pulls else 1, "", "" if pulls else "manifest unknown")
            return subprocess.CompletedProcess(args, 0, json.dumps([f"ghcr.io/x/action@{digest}"]), "")
        return answer

    image = "ghcr.io/x/action:abc"
    results.append(("the action's image at the recorded digest passes", image_problem(image, "sha256:aa", docker("sha256:aa")) is None))
    results.append(("the action's image at another digest is refused", "the record holds sha256:aa" in (image_problem(image, "sha256:aa", docker("sha256:bb")) or "")))
    results.append(("an image that cannot be pulled is refused", "failed" in (image_problem(image, "sha256:aa", docker("sha256:aa", pulls=False)) or "")))
    one = json.dumps({"bomFormat": "CycloneDX", "serialNumber": "urn:uuid:aaaa", "metadata": {"timestamp": "2026-11-20T12:00:00.1Z"}, "components": [{"name": "serde"}]})
    two = json.dumps({"bomFormat": "CycloneDX", "serialNumber": "urn:uuid:bbbb", "metadata": {"timestamp": "2026-11-20T13:00:00.9Z"}, "components": [{"name": "serde"}]})
    other = one.replace('"serde"', '"memchr"')
    results.append(("two bills of one content, written at two moments, are the same bytes", steady_bom(one, "1700000000") == steady_bom(two, "1700000000")))
    results.append(("a bill's time is the commit's and its serial comes from its content", json.loads(steady_bom(one, "1700000000"))["metadata"]["timestamp"] == "2023-11-14T22:13:20Z" and steady_bom(one, "1700000000") != steady_bom(other, "1700000000")))
    try:
        steady_bom(one, "")
        results.append(("a bill is not written without the commit's time", False))
    except SystemExit:
        results.append(("a bill is not written without the commit's time", True))
    order = npm_order(release)
    platforms = [release.npm_file(p["npm"]) for p in release.platforms]
    results.append(("npm receives every platform's package once, then the package that chooses, then the TypeScript client, last", order == [*platforms, release.npm_file(PROGRAM), release.npm_file(release.npm_client)]))
    project = tomllib.loads(wheel_project(release, platform))["project"]
    results.append(("PyPI and npm list the program under the release's words", "ai-agents" in release.keywords and [stated.get("keywords") for stated in (project, release.chooser_manifest())] == [release.keywords] * 2))
    beside = [stated["urls"] for stated in (project, tomllib.loads(client_project(release))["project"])]
    results.append(("PyPI shows the same four links beside the program and the client", beside[0] == beside[1] and list(beside[0]) == ["Repository", "Documentation", "Changelog", "Issues"]))
    manifests = [release.platform_manifest(p) for p in release.platforms] + [release.chooser_manifest(), client_npm_manifest(release)]
    template = (ROOT / "packaging" / "notices" / "notices.hbs").read_text(encoding="utf-8")
    results.append(("the notices' template keeps the standard library's and musl's own notices", "The Rust standard library (MIT OR Apache-2.0)" in template and "musl (MIT)" in template and "Copyright © 2005-2020 Rich Felker" in template))
    results.append(("the notices' template prints each licence's text as it is, unescaped", "{{{text}}}" in template and re.search(r"(?<!\{)\{\{text\}\}(?!\})", template) is None))
    with tempfile.TemporaryDirectory() as folder:
        packed = npm_package(release, platform["npm"], release.platform_manifest(platform), (f"bin/{PROGRAM}", program), Path(folder))
        archived = archive(release, platform["target"], program, Path(folder))
        with tarfile.open(packed) as tar:
            in_npm = f"package/{NOTICES}" in tar.getnames()
        with tarfile.open(archived) as tar:
            in_archive = any(name.endswith(f"/{NOTICES}") for name in tar.getnames())
    results.append(("an npm package and an archive each hold the notices", in_npm and in_archive))

    class Installed:
        def __init__(self, text: str) -> None:
            self.metadata = email.message_from_string(text)

    stand_ins = [Installed(f"Name: {name}\nLicense-Expression: {licence}\n\n") for name, licence in [("hatchling", "MIT"), ("packaging", "Apache-2.0 OR BSD-2-Clause"), ("pathspec", "MPL-2.0"), ("pluggy", "MIT"), ("tomlkit", "MIT"), ("trove-classifiers", "Apache-2.0")]]
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            build_licences(release, stand_ins, lambda e: e)
        clean = True
    except SystemExit:
        clean = False
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            build_licences(release, [*stand_ins[:4], Installed("Name: tomlkit\nLicense-Expression: GPL-3.0-only\n\n"), stand_ins[5]], lambda e: e)
        refused_gpl = False
    except SystemExit as stop:
        refused_gpl = "GPL-3.0-only" in str(stop.code)
    results.append(("the licence check's own path passes the build's tools and refuses one under the GPL", clean and refused_gpl))
    results.append(("no npm package runs a script when it is installed", not any("scripts" in m for m in manifests)))
    linked = linked_crates("munus v1.0.0 (/w)\nserde v1.0.0\nmemchr v2.7.0 (*)\n")
    results.append(("cargo tree's lines are read as the crates linked", linked == {"munus 1.0.0", "serde 1.0.0", "memchr 2.7.0"}))
    named = named_crates("- munus 1.0.0\n- serde 1.0.0\n- memchr 2.7.0\n")
    results.append(("notices that name exactly the crates linked pass", differ(named, linked) == ([], [])))
    results.append(("notices that leave a linked crate out are refused, naming it", differ(named - {"memchr 2.7.0"}, linked) == (["memchr 2.7.0"], [])))
    results.append(("notices that name a crate the program does not link are refused, naming it", differ(named | {"windows-sys 0.61.2"}, linked) == ([], ["windows-sys 0.61.2"])))
    wide = {
        "metadata": {"component": {"bom-ref": "munus", "name": "munus", "version": "1.0.0"}},
        "components": [
            {"type": "library", "bom-ref": "serde", "name": "serde", "version": "1.0.0"},
            {"type": "library", "bom-ref": "memchr", "name": "memchr", "version": "2.7.0"},
            {"type": "library", "bom-ref": "h2", "name": "h2", "version": "0.4.20"},
        ],
        "dependencies": [
            {"ref": "munus", "dependsOn": ["serde", "h2"]},
            {"ref": "serde", "dependsOn": ["memchr"]},
            {"ref": "h2", "dependsOn": ["memchr"]},
        ],
    }
    narrow = cut(json.loads(json.dumps(wide)), linked)
    results.append(("a program's bill is cut to the crates it links, each other's entry and mention taken out", bill_crates(narrow) == {"serde 1.0.0", "memchr 2.7.0"} and narrow["dependencies"] == [{"ref": "munus", "dependsOn": ["serde"]}, {"ref": "serde", "dependsOn": ["memchr"]}]))
    program = linked - {"munus 1.0.0"}
    results.append(("a program's bill that names exactly what it links, but itself, passes", differ(bill_crates(narrow), program) == ([], [])))
    results.append(("a program's bill that names a crate the program does not link is refused, naming it", differ(bill_crates(wide), program) == ([], ["h2 0.4.20"])))
    results.append(("a program's bill that leaves a linked crate out is refused, naming it", differ({"serde 1.0.0"}, program) == (["memchr 2.7.0"], [])))
    about = read_toml(ROOT / "packaging" / "notices" / "about.toml")
    results.append(("cargo-about accepts exactly the licences the policy admits", sorted(about["accepted"]) == sorted(allow)))
    results.append(("cargo-about reads exactly the release's targets, so the notices name what the released binaries link", sorted(about["targets"]) == sorted(p["target"] for p in release.platforms)))
    results.append(("every npm package of the program lists the notices among its files, and the TypeScript client, which holds nothing of another's, its own licence files", all(NOTICES in m["files"] for m in manifests[:-1]) and manifests[-1]["files"] == ["dist", "LICENSE", "NOTICE"]))
    unnoticed = Release()
    try:
        archive(unnoticed, platform["target"], program, Path(tempfile.gettempdir()) / "unnoticed")
        refused_pack = False
    except SystemExit as stop:
        refused_pack = "--notices" in str(stop.code)
    results.append(("nothing is packed without the notices", refused_pack))
    with tempfile.TemporaryDirectory() as folder:
        packed = tar_gz(Path(folder) / "a.tar.gz", "a", [("munus", b"munus", 0o755)]).read_bytes()
    tar = gzip.decompress(packed)
    level6 = zlib.compressobj(6, zlib.DEFLATED, -15)
    results.append(
        (
            "an archive's gzip is the one fixed header and level-6 deflate of its tar, whatever Python writes it",
            packed[:10] == bytes.fromhex("1f8b08000000000000ff") and packed[10:-8] == level6.compress(tar) + level6.flush(),
        )
    )
    results.extend(attestations(release))
    results.extend(client_cases(release))
    results.extend(client_npm_cases(release))
    results.extend(image_cases(release))
    results.extend(loading())
    for what, passed in results:
        print(("pass: " if passed else "FAIL: ") + what)
    if not all(passed for _, passed in results):
        sys.exit(1)


def attestations(release: Release) -> list[tuple[str, bool]]:
    """The cases of the checks of the kept bundles: a folder of exactly the
    release's bundles gives one check of each subject against each of its
    two; one bundle more, or one fewer, is refused, so nothing beside them is
    attached."""
    results = []
    with tempfile.TemporaryDirectory() as folder:
        bundles = Path(folder)
        names = [f"{bundle['name']}.{kind}.sigstore.json" for bundle in release.bundles() for kind in ("provenance", "sbom")]
        for name in names:
            (bundles / name).write_text("{}")
        checks = release.attestations(bundles, Path("artefacts"))
        subjects = sum(len(bundle["subjects"]) for bundle in release.bundles())
        results.append(("each subject is checked against both its bundles, by their predicates", len(checks) == 2 * subjects and all(line.split()[0] in ("https://slsa.dev/provenance/v1", "https://cyclonedx.org/bom") for line in checks)))
        one = release.bundles()[0]
        (bundles / "forged.sigstore.json").write_text("{}")
        try:
            release.attestations(bundles, Path("artefacts"))
            beyond = False
        except SystemExit as stop:
            beyond = "forged.sigstore.json" in str(stop.code)
        results.append(("a bundle beyond the release's is refused", beyond))
        (bundles / "forged.sigstore.json").unlink()
        (bundles / names[0]).unlink()
        try:
            release.attestations(bundles, Path("artefacts"))
            lacking = False
        except SystemExit as stop:
            lacking = names[0] in str(stop.code)
        results.append(("a folder that lacks a bundle of the release is refused", lacking))
    with tempfile.TemporaryDirectory() as folder:
        bundles = Path(folder)
        for kind in ("provenance", "sbom"):
            (bundles / f"{one['name']}.{kind}.sigstore.json").write_text("{}")
        named = release.attestations(bundles, Path("artefacts"), one["name"])
        results.append(("one bundle's name checks that bundle's subjects alone", len(named) == 2 * len(one["subjects"])))
    return results


def loading() -> list[tuple[str, bool]]:
    """The cases of the one way a script of the packaging loads a module:
    `own`, the same function in each script that loads one, from the
    script's own folder; a module of the same name planted in the working
    directory, or on `PYTHONPATH`, is not the one loaded."""
    packaging = ROOT / "packaging"
    owns = {}
    for script in sorted(packaging.glob("*.py")):
        tree = ast.parse(script.read_text(encoding="utf-8"))
        found = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == "own"]
        loads = "importlib" in script.read_text(encoding="utf-8")
        if found or loads:
            owns[script.name] = ast.unparse(found[0]) if found else None
    one = owns.get("package.py")
    results = [("every script of the packaging that loads a module loads it by the one `own`", one is not None and set(owns) >= {"package.py", "approval.py"} and all(own == one for own in owns.values()))]
    with tempfile.TemporaryDirectory() as folder:
        planted = Path(folder)
        (planted / "producer").mkdir()
        (planted / "producer" / "__init__.py").write_text("raise SystemExit('planted')\n")
        (planted / "approval_cases.py").write_text("print('pass: planted')\n")
        environment = {**os.environ, "PYTHONPATH": folder}
        files = subprocess.run([sys.executable, "-I", str(packaging / "package.py"), "files"], cwd=folder, env=environment, capture_output=True, text=True)
        cases = subprocess.run([sys.executable, "-I", str(packaging / "approval.py"), "check"], cwd=folder, env=environment, capture_output=True, text=True)
    results.append(("a module of the producer's name planted in the working directory, or on `PYTHONPATH`, is not the one `package.py` loads", files.returncode == 0 and "planted" not in files.stdout + files.stderr and release_file_count(files.stdout)))
    results.append(("a module of the approval's cases' name planted there is not the one `approval.py check` loads", cases.returncode == 0 and "planted" not in cases.stdout and cases.stdout.count("pass: ") > 1))
    return results


def release_file_count(printed: str) -> bool:
    """Whether `files` printed a release's files: at least one, each a name."""
    names = printed.split()
    return bool(names) and all("/" not in name for name in names)
