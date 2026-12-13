# SPDX-License-Identifier: Apache-2.0
"""The image's own cases, which `package.py check` runs among the producer's:
the context holds each Linux archive's program; a layout that holds those
programs is packed the same bytes twice; one that holds other bytes, or one
platform alone, is refused; and the index a registry gives back passes only
as the same bytes."""

import hashlib
import io
import json
import tarfile
import tempfile
from pathlib import Path

from producer.archives import gzip_bytes, tar_gz
from producer.image import ARCHITECTURES, ENTRYPOINT, INDEX, MANIFEST, USER, context, pack, pushed
from producer.release import PROGRAM, Release


def layer(files: list[tuple[str, bytes]]) -> bytes:
    """A gzipped layer of `files`, as a build writes one."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, data in files:
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(data), 0o555
            tar.addfile(info, io.BytesIO(data))
    return gzip_bytes(buffer.getvalue())


def stored(layout: Path, data: bytes, media: str, platform: dict | None = None) -> dict:
    """Writes `data` as a blob of `layout`, and returns its descriptor."""
    digest = hashlib.sha256(data).hexdigest()
    path = layout / "blobs" / "sha256" / digest
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    descriptor = {"mediaType": media, "digest": f"sha256:{digest}", "size": len(data)}
    if platform:
        descriptor["platform"] = platform
    return descriptor


def laid_out(layout: Path, programs: dict[str, bytes]) -> None:
    """An OCI layout as `docker buildx` writes one, by hand: an index of one
    manifest for each architecture of `programs`, each on a base layer and a
    layer holding its program at `/munus`."""
    base = stored(layout, layer([("etc/passwd", b"nonroot:x:65532:65532::/home/nonroot:/sbin/nologin\n")]), "application/vnd.oci.image.layer.v1.tar+gzip")
    manifests = []
    for architecture, program in programs.items():
        config = {"architecture": architecture, "os": "linux", "config": {"User": USER, "Entrypoint": ENTRYPOINT}}
        written = stored(layout, json.dumps(config).encode(), "application/vnd.oci.image.config.v1+json")
        own = stored(layout, layer([(PROGRAM, program)]), "application/vnd.oci.image.layer.v1.tar+gzip")
        manifest = {"schemaVersion": 2, "mediaType": MANIFEST, "config": written, "layers": [base, own]}
        manifests.append(stored(layout, json.dumps(manifest).encode(), MANIFEST, {"architecture": architecture, "os": "linux"}))
    index = stored(layout, json.dumps({"schemaVersion": 2, "mediaType": INDEX, "manifests": manifests}).encode(), INDEX)
    (layout / "index.json").write_text(json.dumps({"schemaVersion": 2, "manifests": [index]}))
    (layout / "oci-layout").write_text('{"imageLayoutVersion":"1.0.0"}')


def refused(run, words: str) -> bool:
    """Whether `run` exits with a refusal that holds `words`."""
    try:
        run()
    except SystemExit as stop:
        return words in str(stop.code)
    return False


def image_cases(release: Release) -> list[tuple[str, bool]]:
    """The image's cases, each a name and whether it passed."""
    results: list[tuple[str, bool]] = []
    programs = {architecture: f"\x7fELF {architecture}".encode() for architecture in ARCHITECTURES.values()}
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        archives = root / "archives"
        for target, architecture in ARCHITECTURES.items():
            stem = release.archive_name(target).removesuffix(".tar.gz")
            tar_gz(archives / release.archive_name(target), stem, [(PROGRAM, programs[architecture], 0o755)])
        written = context(release, archives, root / "context")
        held = {path.name: path.read_bytes() for path in written}
        results.append(("the image's context holds each Linux archive's program, byte for byte", all(held[f"{PROGRAM}-{a}"] == p for a, p in programs.items())))
        laid_out(root / "good", programs)
        first, second = (pack(release, root / "good", archives, root / f"packed-{n}") for n in (1, 2))
        results.append(("a layout that holds each archive's program is packed the same bytes twice", [p.read_bytes() for p in first] == [p.read_bytes() for p in second]))
        index = first[1].read_bytes()
        results.append(("the image's index is the blob its layout names, whose SHA-256 is the image's digest", hashlib.sha256(index).hexdigest() in {p.name for p in (root / "good" / "blobs" / "sha256").iterdir()}))
        laid_out(root / "other", {**programs, "amd64": b"\x7fELF built elsewhere"})
        results.append(("a layout whose program is not its archive's is refused", refused(lambda: pack(release, root / "other", archives, root / "o"), "does not hold the program")))
        laid_out(root / "one", {"amd64": programs["amd64"]})
        results.append(("a layout of one platform alone is refused", refused(lambda: pack(release, root / "one", archives, root / "n"), "linux/amd64 and linux/arm64 alone")))
        results.append(("the index a registry gives back passes as the same bytes", pushed(first[1], index) == f"sha256:{hashlib.sha256(index).hexdigest()}"))
        results.append(("an index a registry gives back of other bytes is refused", refused(lambda: pushed(first[1], index + b"\n"), "the registry holds")))
    return results
