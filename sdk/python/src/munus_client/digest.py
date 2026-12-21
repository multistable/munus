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
hold. Of several, it names the one the reader names, judging them in the reader's order: the act
in the order `json` writes it, a number the parser refuses where it is met, the content's whole
numbers once the content is read, and those of what the act states once the whole act is read.
Nothing was sent, so the refusal has no status; its page is its reason's."""

from __future__ import annotations

import hashlib
import json
import math
from collections.abc import Iterator
from typing import Any

from .reasons import REASONS, Malformed

#: The largest whole number that a free value holds as a JSON number: 2^53 − 1, the last that a
#: double holds with every whole number below it.
LARGEST = 2**53 - 1

#: The whole numbers that the wire's reader reads as whole numbers, those of 64 bits, signed or
#: not; it reads one past them as the nearest double.
WHOLE = range(-(2**63), 2**64)

#: The base of each reason's permanent address, as the wire's problem names it: here, then its
#: name, and nothing after.
PAGES = "https://w3id.org/munus/reasons/"


def canonical(value: Any) -> str:
    """`value` in the canonical JSON of RFC 8785: keys in the order of their UTF-16 code units, no
    space, a number as `number` writes it. Raises `Malformed` for a number that the wire's reader
    refuses, the one it names of `value` read alone, as a content is (`judge`)."""
    judge(value)
    return written(value)


def written(value: Any) -> str:
    """`value` in the canonical JSON of RFC 8785, as `canonical` writes it. Raises `Malformed` for a
    number that the wire's reader refuses, the first it meets in that order."""
    if isinstance(value, dict):
        keys = sorted(value, key=lambda key: key.encode("utf-16-be"))
        return "{" + ",".join(f"{written(key)}:{written(value[key])}" for key in keys) + "}"
    if isinstance(value, list | tuple):
        return "[" + ",".join(written(item) for item in value) + "]"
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


def judged(act: dict[str, Any]) -> None:
    """Raises the refusal the wire gives `act`, where its reader refuses a number of it, naming the
    one the reader names: it reads the act in the order `json` writes it, refusing a number the
    parser refuses where it meets it, and judges the whole numbers of the content once it has read
    the content, and those of what the act states once it has read the whole act."""
    for key, value in act.items():
        parsed(value)
        if key == "content":
            limited(value)
    limited(act.get("declared", []))


def judge(value: Any) -> None:
    """Raises the refusal the wire gives `value`, read alone as a content is, where its reader
    refuses a number of it: the first the parser refuses, in the order `json` writes it, else the
    first whole number of 64 bits past ±9007199254740991."""
    parsed(value)
    limited(value)


def parsed(value: Any) -> None:
    """Raises what the wire's reader says of the first number of `value`, in the order `json` writes
    it, that its parser refuses: a float that JSON cannot hold, or a whole number past a double."""
    for held in numbers(value):
        if not (isinstance(held, int) and held in WHOLE):
            written(held)


def limited(value: Any) -> None:
    """Raises what the wire's reader says of the first whole number of 64 bits of `value`, in the
    order `json` writes it, past ±9007199254740991."""
    for held in numbers(value):
        if isinstance(held, int) and held in WHOLE:
            whole(held)


def numbers(value: Any) -> Iterator[int | float]:
    """Each number `value` holds, in the order `json` writes it: an object's values in the order of
    its keys, and a list's items in theirs."""
    if isinstance(value, dict):
        for item in value.values():
            yield from numbers(item)
    elif isinstance(value, list | tuple):
        for item in value:
            yield from numbers(item)
    elif isinstance(value, int | float) and not isinstance(value, bool):
        yield value


def refused(said: str) -> Malformed:
    """The refusal the wire gives an act whose reader says `said` of it, without the place in the
    line: `malformed`, as `problem` says it."""
    return Malformed(problem("malformed", {"said": said}))


def problem(name: str, details: dict[str, Any]) -> dict[str, Any]:
    """The problem of a refusal of the reason `name` that the client gives before anything is sent,
    as the wire gives it: the registry's code, message and fix, `details`, and its reason's page,
    with no status."""
    reason = REASONS[name]
    return {
        "type": PAGES + reason.name,
        "title": reason.message,
        "code": reason.code,
        "reason": reason.name,
        "details": details,
        "fix": reason.fix,
    }


def sha256(text: str) -> str:
    """The digest of `text`, as the wire writes one: `sha256:` and 64 hexadecimal digits."""
    return "sha256:" + hashlib.sha256(text.encode()).hexdigest()


def of(act: dict[str, Any]) -> str:
    """The digest of `act`, an act as the wire spells it. Raises `Malformed` where the act holds a
    number that the wire's reader refuses, the one it names (`judged`)."""
    judged(act)
    hashed = {key: value for key, value in act.items() if key not in ("id", "content", "wake", "under")}
    if "content" in act:
        hashed["content_digest"] = sha256(canonical({"content": act["content"]}))
    return sha256(canonical({"act": hashed}))


def plan(form: Any) -> str:
    """The digest of a plan whose form is `form`, as a read of its gated act shows it (§5): the
    digest an `apply` of that plan names."""
    return sha256(canonical({"plan": form}))
