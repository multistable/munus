# SPDX-License-Identifier: Apache-2.0
"""The client's version, which its suite lays as a release does: the release stamps the program's
version, as PyPI spells it, in the metadata that an install keeps, and the suite reads the package
from `src/`, which has none."""

from __future__ import annotations

import functools
import json
import subprocess
import sys
import tempfile
from pathlib import Path

#: The repository's root.
ROOT = Path(__file__).resolve().parents[3]

#: The folder that holds the metadata, removed as the run ends.
_LAID = tempfile.TemporaryDirectory()


def lay(folder: Path, version: str) -> None:
    """Lays in `folder` the metadata an install of `munus-client` at `version` keeps, which
    `importlib.metadata` finds once `folder` is on the path."""
    info = folder / f"munus_client-{version}.dist-info"
    info.mkdir()
    (info / "METADATA").write_text(f"Metadata-Version: 2.4\nName: munus-client\nVersion: {version}\n")


@functools.cache
def versions() -> tuple[str, str]:
    """The program's version and PyPI's spelling of it, as the release's own tool prints them, the
    second laid on this run's path the first time it is asked."""
    said = subprocess.run(
        [sys.executable, "-I", str(ROOT / "packaging" / "package.py"), "version"],
        capture_output=True,
        text=True,
        check=True,
    )
    named = json.loads(said.stdout)
    lay(Path(_LAID.name), named["python"])
    sys.path.insert(0, _LAID.name)
    return named["version"], named["python"]
