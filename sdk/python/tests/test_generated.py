# SPDX-License-Identifier: Apache-2.0
"""The client's typed models and its reasons are what `gen.py` writes from the wire's published
schemas and registry, never edited by hand: a schema or the registry that changed, or a model
edited, is found here."""

from __future__ import annotations

import gen


def test_the_models_and_the_reasons_are_what_the_generator_writes_from_the_wire():
    """Every generated file is what the generator writes now, and none is left over.

    Scenario: the files `gen.py` writes from `crates/wire/schemas/` and `crates/wire/registry.v1.json`,
    against those in `src/munus_client/`.

    Expected behavior:
    - no file is stale, missing, or left in `wire/` that the generator would not write.
    """
    assert gen.stale() == []
