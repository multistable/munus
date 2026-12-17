# SPDX-License-Identifier: Apache-2.0
"""An act's digest, to which its id is bound (§9, clause 3), as the wire computes it: the SHA-256 of
the act's hashed form, `{"act": …}` holding every field of the act but its id and whether a send
asks for a wake, as the reference model's send digest leaves it out, its content replaced by
`content_digest`, the SHA-256 of `{"content": …}`, each in the canonical JSON of RFC 8785. A
receipt names the digest of the act it records, so the client knows its own act's receipt by it.

A number is hashed as the wire's reader reads it in the JSON the client sends, then written as
ECMAScript writes a double: a whole number within ±9007199254740991 as itself; a float, and a whole
number past 64 bits, as their double. One the reader refuses has no digest, and raises the refusal
the wire gives the act, `Malformed`: a whole number of 64 bits past ±9007199254740991, which a
double cannot tell from its neighbours, one past what a double holds, and a float that JSON cannot
hold. Nothing was sent, so the refusal has no status."""

from __future__ import annotations

import hashlib
import json
import math
from typing import Any

from .reasons import REASONS, Malformed

#: The largest whole number that a free value holds as a JSON number: 2^53 − 1, the last that a
#: double holds with every whole number below it.
LARGEST = 2**53 - 1

#: The whole numbers that the wire's reader reads as whole numbers, those of 64 bits, signed or
#: not; it reads one past them as the nearest double.
WHOLE = range(-(2**63), 2**64)


def canonical(value: Any) -> str:
    """`value` in the canonical JSON of RFC 8785: keys in the order of their UTF-16 code units, no
    space, a number as `number` writes it. Raises `Malformed` for a number that the wire's reader
    refuses."""
    if isinstance(value, dict):
        keys = sorted(value, key=lambda key: key.encode("utf-16-be"))
        return "{" + ",".join(f"{canonical(key)}:{canonical(value[key])}" for key in keys) + "}"
    if isinstance(value, list | tuple):
        return "[" + ",".join(canonical(item) for item in value) + "]"
    if isinstance(value, bool) or value is None:
        return json.dumps(value)
    if isinstance(value, int):
        return whole(int(value))
    if isinstance(value, float):
        if not math.isfinite(value):
            # What the reader says of `NaN`, `Infinity` and `-Infinity`, as `json` writes them.
            raise refused("invalid number" if value < 0 else "expected value")
        return number(value)
    return json.dumps(value, ensure_ascii=False)


def whole(value: int) -> str:
    """The whole number `value` as the wire's reader reads it and the hashed form writes it: itself
    within ±9007199254740991, and past 64 bits the nearest double. Raises `Malformed` for one of
    64 bits past ±9007199254740991, and for one past what a double holds."""
    if -LARGEST <= value <= LARGEST:
        return str(value)
    if value in WHOLE:
        past = f"the number `{value}` is a whole number past ±9007199254740991"
        raise refused(past + ", which travels as a string")
    try:
        return number(float(value))
    except OverflowError:
        raise refused("number out of range") from None


def number(value: float) -> str:
    """The finite double `value` as ECMAScript writes it (RFC 8785, §3.2.2.3): its shortest digits
    that read back as it, as Python's `repr` finds them; in decimal from 10^-6 to below 10^21, and
    with an exponent outside; minus zero as `0`."""
    if value == 0:
        return "0"
    sign = "-" if value < 0 else ""
    mantissa, _, power = repr(abs(value)).partition("e")
    before, _, after = mantissa.partition(".")
    spelt = before + after
    digits = spelt.lstrip("0")
    # The value is 0.<digits> × 10^point.
    point = len(before) + int(power or 0) - (len(spelt) - len(digits))
    digits = digits.rstrip("0")
    if len(digits) <= point <= 21:
        return sign + digits + "0" * (point - len(digits))
    if 0 < point <= 21:
        return sign + digits[:point] + "." + digits[point:]
    if -6 < point <= 0:
        return sign + "0." + "0" * -point + digits
    exponent = f"e{point - 1:+d}"
    if len(digits) == 1:
        return sign + digits + exponent
    return sign + digits[0] + "." + digits[1:] + exponent


def refused(said: str) -> Malformed:
    """The refusal the wire gives an act whose reader says `said` of it, without the place in the
    line: `malformed`, with the registry's code, message and fix."""
    reason = REASONS["malformed"]
    problem = {
        "title": reason.message,
        "code": reason.code,
        "reason": reason.name,
        "details": {"said": said},
        "fix": reason.fix,
    }
    return Malformed(problem)


def sha256(text: str) -> str:
    """The digest of `text`, as the wire writes one: `sha256:` and 64 hexadecimal digits."""
    return "sha256:" + hashlib.sha256(text.encode()).hexdigest()


def of(act: dict[str, Any]) -> str:
    """The digest of `act`, an act as the wire spells it. Raises `Malformed` where the act holds a
    number that the wire's reader refuses."""
    hashed = {key: value for key, value in act.items() if key not in ("id", "content", "wake")}
    if "content" in act:
        hashed["content_digest"] = sha256(canonical({"content": act["content"]}))
    return sha256(canonical({"act": hashed}))
