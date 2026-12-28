# SPDX-License-Identifier: Apache-2.0
"""The skill `building-on-munus`, which the program carries: the test it prints is one that passes."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import stamped

#: The client's sources, which the suite reads the package from.
SOURCES = Path(stamped.__file__).resolve().parents[1] / "src"


def test_the_skill_s_test_runs_as_the_program_prints_it(munus: Path, tmp_path: Path) -> None:
    """The one block of Python in the skill `building-on-munus` is a test that passes as printed.

    Scenario: the skill's text, as `munus describe skill building-on-munus` prints it; its one block
    of Python, in a file of its own, run by pytest with `MUNUS_BIN` naming munus, and the client's
    package on the path at the program's version.

    Expected behavior:
    - the text holds one block of Python;
    - pytest passes its one test.
    """
    said = subprocess.run([munus, "describe", "skill", "building-on-munus"], capture_output=True, text=True)
    assert said.returncode == 0, said.stdout
    text = json.loads(said.stdout)["result"]["skill"]["text"]
    [block] = [part.split("```", 1)[0] for part in text.split("```python\n")[1:]]
    (tmp_path / "test_printed.py").write_text(block)
    site = tmp_path / "site"
    site.mkdir()
    stamped.lay(site, stamped.versions()[1])

    ran = subprocess.run(
        [sys.executable, "-B", "-m", "pytest", "-q", "-p", "no:cacheprovider"],
        cwd=tmp_path,
        env={"PATH": os.environ["PATH"], "MUNUS_BIN": str(munus), "PYTHONPATH": f"{site}{os.pathsep}{SOURCES}"},
        capture_output=True,
        text=True,
        timeout=60,
    )

    assert ran.returncode == 0 and "1 passed" in ran.stdout, ran.stdout + ran.stderr
