# SPDX-License-Identifier: Apache-2.0
"""An act's digest, to which its id is bound (§9, clause 3), as the wire computes it: the SHA-256 of
the act's hashed form, `{"act": …}` holding every field of the act but its id and whether a send
asks for a wake, as the reference model's send digest leaves it out, its content replaced by
`content_digest`, the SHA-256 of `{"content": …}`, each in the canonical JSON of RFC 8785. A
receipt names the digest of the act it records, so the client knows its own act's receipt by it."""

from __future__ import annotations

import hashlib
import json
from typing import Any


def canonical(value: Any) -> str:
    """`value` in the canonical JSON of RFC 8785: keys in the order of their UTF-16 code units, no
    space, a whole number in decimal."""
    if isinstance(value, dict):
        keys = sorted(value, key=lambda key: key.encode("utf-16-be"))
        return "{" + ",".join(f"{canonical(key)}:{canonical(value[key])}" for key in keys) + "}"
    if isinstance(value, list | tuple):
        return "[" + ",".join(canonical(item) for item in value) + "]"
    if isinstance(value, bool) or value is None:
        return json.dumps(value)
    if isinstance(value, float) and value.is_integer() and abs(value) < 1e21:
        return str(int(value))
    return json.dumps(value, ensure_ascii=False)


def sha256(text: str) -> str:
    """The digest of `text`, as the wire writes one: `sha256:` and 64 hexadecimal digits."""
    return "sha256:" + hashlib.sha256(text.encode()).hexdigest()


def of(act: dict[str, Any]) -> str:
    """The digest of `act`, an act as the wire spells it."""
    hashed = {key: value for key, value in act.items() if key not in ("id", "content", "wake")}
    if "content" in act:
        hashed["content_digest"] = sha256(canonical({"content": act["content"]}))
    return sha256(canonical({"act": hashed}))
