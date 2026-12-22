# SPDX-License-Identifier: Apache-2.0
"""What the registries and the runners ask: npm's order and the npm that publishes, the PyPI action's image, and what `munus describe` answers."""

import json
import re
import subprocess
import sys
from pathlib import Path

from producer.release import PROGRAM, Release


def answer(file: Path, command: str = "describe") -> None:
    """Refuses unless `file` holds one line of JSON, `ok` true, of `command`:
    `describe`, as `munus describe` prints it, or `client`, as
    `npm/client.mjs` does."""
    lines = file.read_text(encoding="utf-8").splitlines()
    said = json.loads(lines[0]) if len(lines) == 1 else None
    if not isinstance(said, dict) or said.get("ok") is not True or said.get("command") != command:
        sys.exit(f"package.py: `{file}` is not the one JSON line, `ok` true, of `{command}`: {lines!r}")
    print(f"{file}: one line, `ok` true, `command` `{command}`")



# The oldest npm that publishes by trusted publishing (`npm publish` with the
# run's identity, no token), as npm's own page on trusted publishers states it.
NPM_PUBLISHES = (11, 5, 1)


def npm_can_publish(version: str) -> bool:
    """Whether npm at `version` (`X.Y.Z`) can publish by trusted publishing."""
    found = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", version.strip())
    return found is not None and tuple(int(part) for part in found.groups()) >= NPM_PUBLISHES



def image_problem(image: str, wanted: str, run=subprocess.run) -> str | None:
    """Why the image `image` (a tag), pulled for the runner the PyPI action
    runs on, is not `wanted` by its digest; None when it is. A check made
    seconds before the action pulls the same tag: it narrows the window in
    which the tag could move to those seconds, and does not close it."""
    pulled = run(["docker", "pull", "--quiet", "--platform", "linux/amd64", image], capture_output=True, text=True)
    if pulled.returncode != 0:
        return f"`docker pull {image}` failed: {pulled.stderr.strip()}"
    inspected = run(["docker", "image", "inspect", "--format", "{{json .RepoDigests}}", image], capture_output=True, text=True)
    repository = image.rsplit(":", 1)[0]
    try:
        digests = [d.split("@", 1)[1] for d in json.loads(inspected.stdout or "null") or [] if d.startswith(f"{repository}@")]
    except (ValueError, IndexError):
        digests = []
    if wanted not in digests:
        return f"`{image}` is {', '.join(digests) or 'of no digest that can be read'}, and the record holds {wanted}"
    return None


def npm_order(release: Release) -> list[str]:
    """The order npm receives the packages in: every platform's first, in
    `release.toml`'s order, then the package that chooses, so that it never
    names a package npm does not hold yet; and the TypeScript client last,
    which depends on nothing and starts the program a person installs from
    the packages before it."""
    platforms = [release.npm_file(platform["npm"]) for platform in release.platforms]
    return [*platforms, release.npm_file(PROGRAM), release.npm_file(release.npm_client)]
