# SPDX-License-Identifier: Apache-2.0
"""The producer's own cases of the Python client, which `package.py check` runs with the rest: the lists of what its wheel and its source distribution may hold refuse each fault planted in good ones, two builds that differ and a wheel the source distribution does not build are refused, and the client's own `pyproject.toml` is held to the release."""

import io
import tarfile
import tempfile
import warnings
from pathlib import Path

from producer.archives import tar_gz, write_zip
from producer.client import CLIENT, CLIENT_LICENCES, MARKER, client, client_fields, modules, sdist_problems, sources, wheel_problems
from producer.release import CLIENT_PACKAGE, EPOCH_SECONDS, ROOT, Release
from producer.wheels import record_line


def laid_out_wheel(release: Release) -> list[tuple[str, bytes, int]]:
    """The client's wheel laid out by hand, as hatchling lays it out, for the
    cases: the stage runs them with no hatchling installed."""
    info = f"{release.client_stem()}.dist-info"
    metadata = f"Metadata-Version: 2.4\nName: {release.client}\nVersion: {release.python_version}\nRequires-Python: {client_fields(release)['requires-python']}\n\n"
    files = [(name, data, 0o644) for name, data in modules()]
    files += [(f"{info}/METADATA", metadata.encode(), 0o644), (f"{info}/WHEEL", b"Wheel-Version: 1.0\nRoot-Is-Purelib: true\nTag: py3-none-any\n", 0o644)]
    files += [(f"{info}/licenses/{name}", (ROOT / name).read_bytes(), 0o644) for name in CLIENT_LICENCES]
    return recorded(files, info)


def recorded(files: list[tuple[str, bytes, int]], info: str) -> list[tuple[str, bytes, int]]:
    """`files` with a `RECORD` of each, last, as a wheel holds it."""
    kept = [file for file in files if file[0] != f"{info}/RECORD"]
    record = "".join(f"{record_line(n, d)}\n" for n, d, _ in kept) + f"{info}/RECORD,,\n"
    return [*kept, (f"{info}/RECORD", record.encode(), 0o644)]


def laid_out_sdist(release: Release) -> list[tuple[str, bytes, int]]:
    """The client's source distribution laid out by hand, as hatchling lays
    it out."""
    pkg_info = f"Metadata-Version: 2.4\nName: {release.client}\nVersion: {release.python_version}\nRequires-Python: {client_fields(release)['requires-python']}\n\n"
    return [(name, data, 0o644) for name, data in sources(release).items()] + [("PKG-INFO", pkg_info.encode(), 0o644)]


def changed(files: list[tuple[str, bytes, int]], ending: str, change) -> list[tuple[str, bytes, int]]:
    """`files` with the bytes of each that ends with `ending` changed."""
    return [(n, change(d), m) if n.endswith(ending) else (n, d, m) for n, d, m in files]


def client_cases(release: Release) -> list[tuple[str, bool]]:
    """Each case of the client, as `(what, passed)`."""
    results: list[tuple[str, bool]] = []
    info = f"{release.client_stem()}.dist-info"
    wheel_files, sdist_files = laid_out_wheel(release), laid_out_sdist(release)
    module = modules()[0][0]
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        good_wheel = write_zip(root / "good" / release.client_wheel(), wheel_files)
        good_sdist = tar_gz(root / "good" / release.client_sdist(), release.client_stem(), sdist_files)
        results.append(("the client's wheel holds what its list gives", wheel_problems(good_wheel, release) == []))
        results.append(("the client's source distribution holds what its list gives", sdist_problems(good_sdist, release) == []))

        def wheel_planted(name: str, files, words: str) -> None:
            with warnings.catch_warnings():
                # zipfile warns of a planted duplicate, which is the point.
                warnings.simplefilter("ignore", UserWarning)
                path = write_zip(root / name / release.client_wheel(), files)
            found = wheel_problems(path, release)
            results.append((f"a client's wheel that {name.replace('-', ' ')} is refused", any(words in p for p in found)))

        wheel_planted("holds-one-more-file", recorded([*wheel_files, ("munus_client/extra.py", b"", 0o644)], info), "which no file of the client may hold")
        wheel_planted("lacks-a-module", recorded(wheel_files[1:], info), f"lacks `{module}`")
        wheel_planted("lacks-its-typed-marker", recorded([f for f in wheel_files if not f[0].endswith(f"/{MARKER}")], info), f"lacks `{CLIENT_PACKAGE}/{MARKER}`")
        wheel_planted("holds-a-module-twice", [wheel_files[0], *wheel_files], "twice")
        wheel_planted("holds-a-module-unlike-the-tree", recorded(changed(wheel_files, module, lambda d: d + b"\n"), info), "not the tree's")
        wheel_planted("holds-a-module-executable", recorded([(wheel_files[0][0], wheel_files[0][1], 0o755), *wheel_files[1:]], info), "has mode 0o755")
        wheel_planted("holds-another-module-than-its-record", changed(wheel_files, module, lambda d: d + b"\n"), "`RECORD`")
        wheel_planted("gives-a-platform-tag", recorded(changed(wheel_files, "/WHEEL", lambda d: d.replace(b"py3-none-any", b"py3-none-linux_x86_64")), info), "`py3-none-any`")
        wheel_planted("is-not-pure", recorded(changed(wheel_files, "/WHEEL", lambda d: d.replace(b"true", b"false")), info), "`Root-Is-Purelib: true`")
        wheel_planted("names-a-dependency", recorded(changed(wheel_files, "/METADATA", lambda d: d.replace(b"\n\n", b"\nRequires-Dist: pathspec\n\n")), info), "names a dependency")
        wheel_planted("names-another-version", recorded(changed(wheel_files, "/METADATA", lambda d: d.replace(f"Version: {release.python_version}".encode(), b"Version: 0.0.0")), info), "does not name")

        def sdist_planted(name: str, files, words: str, path: Path | None = None) -> None:
            path = path or tar_gz(root / name / release.client_sdist(), release.client_stem(), files)
            found = sdist_problems(path, release)
            results.append((f"a client's source distribution that {name.replace('-', ' ')} is refused", any(words in p for p in found)))

        sdist_planted("holds-one-more-file", [*sdist_files, (".gitignore", b"", 0o644)], "which no file of the client may hold")
        sdist_planted("lacks-its-metadata", sdist_files[:-1], "lacks `")
        sdist_planted("lacks-its-typed-marker", [f for f in sdist_files if not f[0].endswith(f"/{MARKER}")], f"lacks `{release.client_stem()}/src/{CLIENT_PACKAGE}/{MARKER}`")
        sdist_planted("holds-an-unstamped-project", changed(sdist_files, "pyproject.toml", lambda d: d.replace(release.python_version.encode(), b"0.0.0")), "not the tree's")
        sdist_planted("names-a-dependency", changed(sdist_files, "PKG-INFO", lambda d: d.replace(b"\n\n", b"\nRequires-Dist: pathspec\n\n")), "names a dependency")
        linked = root / "linked" / release.client_sdist()
        linked.parent.mkdir()
        buffer = io.BytesIO()
        with tarfile.open(fileobj=buffer, mode="w:gz") as tar:
            for name, data, _ in sdist_files:
                entry = tarfile.TarInfo(f"{release.client_stem()}/{name}")
                if name == "README.md":
                    entry.type, entry.linkname = tarfile.SYMTYPE, "/etc/passwd"
                    tar.addfile(entry)
                    continue
                entry.size = len(data)
                tar.addfile(entry, io.BytesIO(data))
        linked.write_bytes(buffer.getvalue())
        sdist_planted("holds-a-link", [], "is not a plain file", linked)

        def stand_in(differ: str = "", again: bytes | None = None):
            """A builder that writes the laid-out files, its second build one
            byte off the first in the file `differ` names, and the wheel
            built from the source distribution `again`, or the wheel."""
            builds = []

            def build(release, out):
                builds.append(out)
                off = (lambda d: d + b"\n") if len(builds) == 2 else (lambda d: d)
                wheel = write_zip(out / release.client_wheel(), recorded(changed(wheel_files, "/METADATA", off), info) if differ == "wheel" else wheel_files)
                sdist = tar_gz(out / release.client_sdist(), release.client_stem(), changed(sdist_files, "PKG-INFO", off) if differ == "sdist" else sdist_files)
                return wheel, sdist, wheel.read_bytes() if again is None else again

            return build

        written = client(release, root / "twice", stand_in(), str(EPOCH_SECONDS))
        results.append(("the client's two builds that are the same bytes are written, with its bill", [p.name for p in written] == [release.client_wheel(), release.client_sdist(), release.client_bom()]))
        for differ, words in (("wheel", f"two builds of `{release.client_wheel()}`"), ("sdist", f"two builds of `{release.client_sdist()}`"), ("", "the wheel built from")):
            try:
                client(release, root / f"apart-{differ}", stand_in(differ, b"other" if not differ else None), str(EPOCH_SECONDS))
                refused = False
            except SystemExit as stop:
                refused = words in str(stop.code)
            what = f"a client's {'wheel' if differ == 'wheel' else 'source distribution'} whose second build differs by one byte" if differ else "a client's wheel that its source distribution does not build"
            results.append((f"{what} is refused", refused))
    tree = (CLIENT / "pyproject.toml").read_text(encoding="utf-8")
    for what, text, words in (
        ("names another project", tree.replace(f'name = "{release.client}"', 'name = "another"'), "names the project `another`"),
        ("states a version", tree.replace('version = "0.0.0"', 'version = "1.0.0"'), "states the version `1.0.0`"),
        ("names a dependency", tree.replace("dependencies = []", 'dependencies = ["pathspec"]'), "names a dependency"),
    ):
        try:
            client_fields(release, text)
            refused = False
        except SystemExit as stop:
            refused = words in str(stop.code) and text != tree
        results.append((f"a client's `pyproject.toml` that {what} is refused", refused))
    return results
