# SPDX-License-Identifier: Apache-2.0
"""The container image: its build context, made from the release's own
archives; the OCI layout that `docker buildx` writes, checked to hold those
archives' programs and packed the same bytes on any machine; and the digest a
registry holds, checked against the image index the sums name."""

import gzip
import hashlib
import io
import json
import shutil
import sys
import tarfile
from pathlib import Path

from producer.archives import write_bytes
from producer.release import EPOCH_SECONDS, PROGRAM, ROOT, Release

CONTAINERFILE = ROOT / "packaging" / "image" / "Containerfile"
# The Linux targets the image is built for, by the architecture an OCI
# platform names: the archives of the static musl builds alone.
ARCHITECTURES = {"x86_64-unknown-linux-musl": "amd64", "aarch64-unknown-linux-musl": "arm64"}
INDEX = "application/vnd.oci.image.index.v1+json"
MANIFEST = "application/vnd.oci.image.manifest.v1+json"
# Who the program runs as, and how it starts.
USER = "65532:65532"
ENTRYPOINT = [f"/{PROGRAM}"]


def refuse(why: str) -> None:
    sys.exit(f"package.py: {why}.")


def blob(layout: Path, descriptor: dict) -> bytes:
    """The blob that `descriptor` names in `layout`, refused unless its bytes
    are the digest and the size it states."""
    algorithm, _, digest = descriptor["digest"].partition(":")
    data = (layout / "blobs" / algorithm / digest).read_bytes()
    if algorithm != "sha256" or hashlib.sha256(data).hexdigest() != digest or len(data) != descriptor["size"]:
        refuse(f"the blob `{descriptor['digest']}` of `{layout}` is not the digest and size its descriptor states")
    return data


def program_of(release: Release, archives: Path, target: str) -> bytes:
    """The program that the archive of `target` in `archives` holds, byte for
    byte; or, where `archives` holds no archive but `<target>/munus`, as a
    build of `main` gives it, that program."""
    name = release.archive_name(target)
    path = archives / name
    built = archives / target / PROGRAM
    if not path.is_file() and built.is_file():
        return built.read_bytes()
    if not path.is_file():
        refuse(f"`{path}` is missing, and the image holds the program of each Linux archive")
    member = f"{name.removesuffix('.tar.gz')}/{PROGRAM}"
    with tarfile.open(path, "r:gz") as tar:
        try:
            found = tar.extractfile(member)
        except KeyError:
            found = None
        if found is None:
            refuse(f"`{path}` holds no `{member}`")
        return found.read()


def context(release: Release, archives: Path, out: Path) -> list[Path]:
    """Writes the build context into `out`: the Containerfile, and the program
    of each Linux archive in `archives` as `munus-<architecture>`, the bytes
    the archive holds, so that the image holds what the sums name (or each
    `<target>/munus` there, for an image of `main`)."""
    if out.exists():
        shutil.rmtree(out)
    written = [out / "Containerfile"]
    write_bytes(written[0], CONTAINERFILE.read_bytes())
    for target, architecture in ARCHITECTURES.items():
        release.platform(target)
        path = out / f"{PROGRAM}-{architecture}"
        write_bytes(path, program_of(release, archives, target), 0o555)
        written.append(path)
    return written


def holds_program(layer: bytes) -> bytes | None:
    """The program at the root of a layer, gzipped or not, where it holds
    one."""
    data = gzip.decompress(layer) if layer[:2] == b"\x1f\x8b" else layer
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:") as tar:
        for member in tar.getmembers():
            if member.name.lstrip("./") == PROGRAM and member.isfile():
                found = tar.extractfile(member)
                return found.read() if found else None
    return None


def image_index(layout: Path) -> tuple[dict, bytes]:
    """The one image index that the layout's `index.json` names, and its
    bytes."""
    top = json.loads((layout / "index.json").read_bytes())
    named = top.get("manifests", [])
    if len(named) != 1 or named[0].get("mediaType") != INDEX:
        refuse(f"`{layout}/index.json` names {len(named)} manifests, and it names one image index")
    data = blob(layout, named[0])
    return json.loads(data), data


def checked(release: Release, layout: Path, archives: Path) -> bytes:
    """Holds the layout to the image the release states: one index of
    `linux/amd64` and `linux/arm64` alone, each manifest's config running the
    program as the user and entrypoint stated, and one of its layers holding
    at `/munus` the program of that platform's archive in `archives`, byte for
    byte. Returns the index's bytes."""
    index, data = image_index(layout)
    platforms = {}
    for descriptor in index.get("manifests", []):
        platform = descriptor.get("platform", {})
        if descriptor.get("mediaType") != MANIFEST or platform.get("os") != "linux":
            refuse(f"the image index names `{descriptor.get('digest')}`, which is no Linux image")
        platforms[platform.get("architecture")] = json.loads(blob(layout, descriptor))
    if sorted(platforms) != sorted(ARCHITECTURES.values()):
        refuse(f"the image index holds the platforms {sorted(platforms)}, and it holds linux/amd64 and linux/arm64 alone")
    for target, architecture in ARCHITECTURES.items():
        manifest = platforms[architecture]
        config = json.loads(blob(layout, manifest["config"])).get("config", {})
        if config.get("User") != USER or config.get("Entrypoint") != ENTRYPOINT:
            refuse(f"the {architecture} image runs as `{config.get('User')}` from `{config.get('Entrypoint')}`, and it runs as `{USER}` from `{ENTRYPOINT}`")
        held = [found for layer in manifest["layers"] if (found := holds_program(blob(layout, layer))) is not None]
        if held != [program_of(release, archives, target)]:
            refuse(f"the {architecture} image does not hold the program of `{release.archive_name(target)}` at `/{PROGRAM}`, once")
    return data


def pack(release: Release, layout: Path, archives: Path, out: Path) -> list[Path]:
    """Checks the layout `layout` (`checked`), then writes it as
    `munus-<version>-image.oci.tar`, its entries sorted, each with a fixed
    time and no owner, and the image index's own bytes as
    `munus-<version>-image-index.json`, whose SHA-256 is the image's digest."""
    index = checked(release, layout, archives)
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for path in sorted(layout.rglob("*")):
            name = path.relative_to(layout).as_posix()
            info = tarfile.TarInfo(name)
            info.mtime, info.uname, info.gname = EPOCH_SECONDS, "", ""
            if path.is_dir():
                info.type, info.mode = tarfile.DIRTYPE, 0o755
                tar.addfile(info)
            else:
                data = path.read_bytes()
                info.size, info.mode = len(data), 0o644
                tar.addfile(info, io.BytesIO(data))
    archive = out / release.image_archive()
    write_bytes(archive, buffer.getvalue())
    named = out / release.image_index()
    write_bytes(named, index)
    return [archive, named]


def pushed(index: Path, held: bytes) -> str:
    """The digest of the image index at `index`, refused unless `held`, what
    the registry gives back for the image pushed, is those same bytes."""
    data = index.read_bytes()
    wanted = f"sha256:{hashlib.sha256(data).hexdigest()}"
    found = f"sha256:{hashlib.sha256(held).hexdigest()}"
    if found != wanted:
        refuse(f"the registry holds `{found}` for the image pushed, and the sums name `{wanted}`")
    return wanted
