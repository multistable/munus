# SPDX-License-Identifier: Apache-2.0
"""The producer's own cases of the TypeScript client's npm package, which `package.py check` runs with the rest: a package from a stand-in `dist/` is written twice the same bytes, with its bill; each fault planted in a good package, in `dist/` or in the tree's `package.json` is refused; and two packings that differ are refused."""

import contextlib
import io
import json
import tarfile
import tempfile
from pathlib import Path

from producer.archives import tar_gz
from producer.client_npm import FILES, TYPESCRIPT, client_npm, client_npm_manifest, package_files, package_problems
from producer.registries import answer
from producer.release import EPOCH_SECONDS, Release

# A stand-in for what the client's build compiles: each entry, its
# declarations, and one module beside them.
STAND_IN = ("index.js", "index.d.ts", "serve.js", "serve.d.ts", "attempt.js")


def refused(call, words: str) -> bool:
    """Whether `call` exits with a message that holds `words`."""
    try:
        call()
    except SystemExit as stop:
        return words in str(stop.code)
    return False


def with_manifest(files: list[tuple[str, bytes, int]], change) -> list[tuple[str, bytes, int]]:
    """`files` with the manifest's fields changed by `change`."""
    edited = []
    for name, data, mode in files:
        if name == "package.json":
            data = (json.dumps(change(json.loads(data)), indent=2) + "\n").encode()
        edited.append((name, data, mode))
    return edited


def stand_in_dist(root: Path, names=STAND_IN) -> Path:
    """A `dist/` under `root` holding `names`, each one line."""
    dist = root / "dist"
    dist.mkdir(parents=True)
    for name in names:
        (dist / name).write_text(f"// {name}\n", encoding="utf-8")
    return dist


def client_npm_cases(release: Release) -> list[tuple[str, bool]]:
    """Each case of the TypeScript client's npm package, as `(what, passed)`."""
    results: list[tuple[str, bool]] = []
    epoch = str(EPOCH_SECONDS)
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        dist = stand_in_dist(root / "built")
        written = client_npm(release, dist, root / "good", epoch=epoch)
        package = release.npm_file(release.npm_client)
        results.append(("the TypeScript client's package, two packings the same bytes, is written with its bill", [p.name for p in written] == [package, f"{package}.cdx.json"]))
        results.append(("the TypeScript client's package holds what it may", package_problems(written[0], release) == []))
        with tarfile.open(written[0]) as tar:
            manifest = json.load(io.TextIOWrapper(tar.extractfile("package/package.json"), encoding="utf-8"))
        tree = json.loads((TYPESCRIPT / "package.json").read_text(encoding="utf-8"))
        carried = manifest["version"] == release.version and manifest["files"] == FILES and manifest["exports"] == tree["exports"]
        results.append(("the TypeScript client's manifest is the tree's at the program's version, with the licence files, and no script or tool", carried and "scripts" not in manifest and "devDependencies" not in manifest))
        bom = json.loads(written[1].read_text(encoding="utf-8"))
        purl = f"pkg:npm/{release.npm_name(release.npm_client).replace('@', '%40', 1)}@{release.version}"
        results.append(("the TypeScript client's bill names the package alone, at the version", bom["components"] == [] and bom["metadata"]["component"]["purl"] == purl))
        good = package_files(release, dist)

        def planted(name: str, files, words: str) -> None:
            path = tar_gz(root / name / package, "package", files)
            found = package_problems(path, release)
            results.append((f"a TypeScript client's package that {name.replace('-', ' ')} is refused", any(words in p for p in found)))

        planted("names-a-dependency", with_manifest(good, lambda m: {**m, "dependencies": {"left-pad": "1.3.0"}}), "names `dependencies`")
        planted("names-a-peer", with_manifest(good, lambda m: {**m, "peerDependencies": {"left-pad": "1.3.0"}}), "names `peerDependencies`")
        planted("names-a-program", with_manifest(good, lambda m: {**m, "bin": {"munus": "dist/index.js"}}), "names `bin`")
        planted("names-a-system", with_manifest(good, lambda m: {**m, "os": ["linux"]}), "names `os`")
        planted("runs-on-a-node-below-the-floor", with_manifest(good, lambda m: {**m, "engines": {"node": ">=20.0.0"}}), "`engines.node` is `>=20.0.0`")
        planted("is-at-the-tree-version", with_manifest(good, lambda m: {**m, "version": "0.0.0"}), "states the version `0.0.0`")
        planted("lacks-its-notice", [f for f in good if f[0] != "NOTICE"], "lacks `NOTICE`")
        planted("lacks-its-licence", [f for f in good if f[0] != "LICENSE"], "lacks `LICENSE`")
        planted("lacks-an-entry", [f for f in good if f[0] != "dist/serve.js"], "lacks `dist/serve.js`")
        planted("holds-a-file-executable", [(n, d, 0o755 if n == "dist/index.js" else m) for n, d, m in good], "has mode 0o755")
        linked = root / "linked" / package
        linked.parent.mkdir()
        with tarfile.open(linked, "w:gz") as tar:
            for name, data, _ in good:
                entry = tarfile.TarInfo(f"package/{name}")
                if name == "README.md":
                    entry.type, entry.linkname = tarfile.SYMTYPE, "/etc/passwd"
                    tar.addfile(entry)
                    continue
                entry.size, entry.mode = len(data), 0o644
                tar.addfile(entry, io.BytesIO(data))
        results.append(("a TypeScript client's package that holds a link is refused", any("is not a plain file" in p for p in package_problems(linked, release))))

        lacking = stand_in_dist(root / "lacking", STAND_IN[:2] + STAND_IN[3:])
        results.append(("a TypeScript client's `dist/` that lacks an entry is refused", refused(lambda: client_npm(release, lacking, root / "out-lacking", epoch=epoch), "lacks `serve.js`")))
        mapped = stand_in_dist(root / "mapped", (*STAND_IN, "index.js.map"))
        results.append(("a TypeScript client's `dist/` that holds a source map is refused", refused(lambda: client_npm(release, mapped, root / "out-mapped", epoch=epoch), "`index.js.map`, which is not the compiler's")))
        pointing = stand_in_dist(root / "pointing")
        (pointing / "other.js").symlink_to(pointing / "index.js")
        results.append(("a TypeScript client's `dist/` that holds a link is refused", refused(lambda: client_npm(release, pointing, root / "out-pointing", epoch=epoch), "`other.js`, which is not a plain file")))
        packings = []

        def apart(release, dist, out):
            packings.append(out)
            files = with_manifest(package_files(release, dist), lambda m: {**m, "description": "other"}) if len(packings) == 2 else package_files(release, dist)
            return tar_gz(out / package, "package", files)

        results.append(("a TypeScript client's package whose second packing differs is refused", refused(lambda: client_npm(release, dist, root / "apart", apart, epoch), "two packings of")))
    text = (TYPESCRIPT / "package.json").read_text(encoding="utf-8")
    fields = json.loads(text)
    for what, change, words in (
        ("names another package", {"name": "@other/client"}, "names the package `@other/client`"),
        ("states a version", {"version": "1.0.0"}, "states the version `1.0.0`"),
        ("names a dependency", {"dependencies": {"left-pad": "1.3.0"}}, "names `dependencies`"),
        ("names an optional peer", {"peerDependencies": {"@x/munus": "1.0.0"}, "peerDependenciesMeta": {"@x/munus": {"optional": True}}}, "names `peerDependencies`"),
        ("names a program", {"bin": {"munus": "dist/index.js"}}, "names `bin`"),
        ("runs on a Node below the floor", {"engines": {"node": ">=20.0.0"}}, "`engines.node` is `>=20.0.0`"),
        ("packs more than `dist`", {"files": ["dist", "src"]}, "its `files` are"),
        ("names a registry to publish to", {"publishConfig": {"access": "public", "registry": "https://registry.example.invalid/"}}, "its `publishConfig` is"),
        ("names a dist-tag to publish under", {"publishConfig": {"access": "public", "tag": "latest"}}, "its `publishConfig` is"),
        ("turns provenance off", {"publishConfig": {"access": "public", "provenance": False}}, "its `publishConfig` is"),
    ):
        edited = json.dumps({**fields, **change})
        results.append((f"a TypeScript client's `package.json` that {what} is refused", refused(lambda: client_npm_manifest(release, edited), words)))
    unpublished = json.dumps({key: value for key, value in fields.items() if key != "publishConfig"})
    results.append(("a TypeScript client's `package.json` that states no `publishConfig` is refused", refused(lambda: client_npm_manifest(release, unpublished), "its `publishConfig` is `null`")))
    with tempfile.TemporaryDirectory() as folder:
        said, failed = Path(folder) / "said.txt", Path(folder) / "failed.txt"
        said.write_text('{"ok": true, "command": "client", "answer": "all well"}\n', encoding="utf-8")
        failed.write_text('{"ok": false, "command": "client", "answer": null}\n', encoding="utf-8")
        with contextlib.redirect_stdout(io.StringIO()):
            taken = not refused(lambda: answer(said, "client"), "")
        results.append(("the TypeScript client's proof, one line `ok` true of `client`, is its answer, and no answer of `munus describe`", taken and refused(lambda: answer(said), "of `describe`")))
        results.append(("a TypeScript client's proof that says `ok` false is refused", refused(lambda: answer(failed, "client"), "of `client`")))
    return results
