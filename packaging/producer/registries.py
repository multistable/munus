# SPDX-License-Identifier: Apache-2.0
"""What the registries and the runners ask: npm's order and the npm that publishes, the release's Node, the PyPI action's image, and what `munus describe` answers."""

import json
import re
import subprocess
import sys
from pathlib import Path

from producer.release import PROGRAM, Release


def answer(file: Path) -> None:
    lines = file.read_text(encoding="utf-8").splitlines()
    said = json.loads(lines[0]) if len(lines) == 1 else None
    if not isinstance(said, dict) or said.get("ok") is not True or said.get("command") != "describe":
        sys.exit(f"package.py: `{file}` is not the one JSON line of `munus describe`: {lines!r}")
    print(f"{file}: one line, `ok` true, `command` `describe`")



# The oldest npm that publishes by trusted publishing (`npm publish` with the
# run's identity, no token), as npm's own page on trusted publishers states it.
NPM_PUBLISHES = (11, 5, 1)


def npm_can_publish(version: str) -> bool:
    """Whether npm at `version` (`X.Y.Z`) can publish by trusted publishing."""
    found = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", version.strip())
    return found is not None and tuple(int(part) for part in found.groups()) >= NPM_PUBLISHES


def in_range(version: str, admitted: str) -> bool:
    """Whether `version` (`X.Y.Z`) is inside `admitted`, a range of the form
    `>=A.B.C <D` that `engines` states."""
    found = re.fullmatch(r">=(\d+)\.(\d+)\.(\d+) <(\d+)", admitted.strip())
    numbers = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", version.strip())
    if not found or not numbers:
        return False
    low, below = tuple(int(part) for part in found.groups()[:3]), int(found.group(4))
    exact = tuple(int(part) for part in numbers.groups())
    return low <= exact and exact[0] < below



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
    `release.toml`'s order, and the package that chooses last, so that it
    never names a package npm does not hold yet."""
    return [release.npm_file(platform["npm"]) for platform in release.platforms] + [release.npm_file(PROGRAM)]
