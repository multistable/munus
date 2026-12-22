# SPDX-License-Identifier: Apache-2.0
"""An act's retry: the act's bytes as they were first sent, with the server, the space and the
principal they were sent to, its id and its digest, so that it is sent again byte for byte, under
its id, by this process or by a later one that reads it back (`to_json`, `from_json`), of this
client or another. It holds the act whole, the message's content among it, so it is as private as
the message.

It is kept in the wire's one shape for a retry (`crates/wire/schemas/retry.v1.json`), which every
client writes and reads: `server`, its URL in the one written form; `principal`, left out where
none is stated; `space`; `id`; and `body`, as the JSON library writes it, with no space and every
character past ASCII as itself. The digest is not kept: the body gives it again. A retry this
client of an earlier release kept, with its `digest` and `principal` `null`, is read too; one this
release keeps is not read by a client of an earlier release, which asks for the `digest`."""

from __future__ import annotations

import json
from dataclasses import dataclass
from typing import Any

from . import digest
from .server import written
from .wire.act import Act

#: The fields every act holds, read off the wire's `Act`: a body without one of them is no act. Only
#: that each is present is checked, not what it holds; the server reads the rest.
ACT = sorted(Act.__required_keys__)

#: The fields a retry is kept with, in their order: each a text that is not empty, but `principal`,
#: which is left out where none is stated.
FIELDS = ("server", "principal", "space", "id", "body")


@dataclass(frozen=True)
class Retry:
    """An act to send again exactly as it was first sent."""

    #: The server's URL in its one written form, `<scheme>://<host>:<port>` (`server.written`).
    server: str
    #: The space it was sent in.
    space: str
    #: The principal it was made by, where the client states one.
    principal: str | None
    #: The act's id, which its author made before it was first sent.
    id: str
    #: The act's digest, which its receipt names.
    digest: str
    #: The act's bytes, as they were first sent.
    body: bytes

    def to_json(self) -> str:
        """The retry as JSON, in the wire's one shape, to keep until it is sent again."""
        kept = {
            "server": self.server,
            "principal": self.principal,
            "space": self.space,
            "id": self.id,
            "body": self.body.decode(),
        }
        return json.dumps({name: value for name, value in kept.items() if value is not None}, separators=(",", ":"), ensure_ascii=False)

    @classmethod
    def from_json(cls, text: str) -> Retry:
        """The retry that `text` holds, as any client keeps it, or as this client of an earlier
        release kept it: a field it does not know is ignored, the `digest` of an earlier release
        among them, which the body gives again. Raises `ValueError` for text that is no JSON, and
        for JSON that is no retry, naming the field: one missing or not a text, an empty text, a
        server that is no server's URL (saying nothing of the text), or a body that is not the act
        of its id, or lacks one of the four fields every act holds (`ACT`; present, whatever it holds); and `Malformed`, as the act's digest does, for a body that holds a number the
        wire's reader refuses, which no client sends."""
        kept = json.loads(text)
        if not isinstance(kept, dict):
            raise ValueError("a retry is a JSON object of its fields: " + ", ".join(f"`{name}`" for name in FIELDS))
        server, space, id_, body = (_text(kept, name) for name in ("server", "space", "id", "body"))
        principal = None if kept.get("principal") is None else _text(kept, "principal")
        try:
            server = written(server)
        except ValueError as error:
            raise ValueError(f"a retry's `server` is no server's URL: {error}") from None
        return cls(server, space, principal, id_, digest.of(_act(body, id_)), body.encode())


def _text(kept: dict[str, Any], name: str) -> str:
    """The text that the retry `kept` holds as `name`. Raises `ValueError`, naming the field, where
    it is missing, no text, or empty."""
    value = kept.get(name)
    if not isinstance(value, str) or not value:
        raise ValueError(f"a retry's `{name}` is a text that is not empty")
    return value


def _act(body: str, id_: str) -> dict[str, Any]:
    """The act that the retry's `body` is, read as JSON. Raises `ValueError` where it is no JSON
    object, one that lacks one of the four fields every act holds (`ACT`), whatever each holds where
    it is present, or an act of another id than `id_`."""
    try:
        act = json.loads(body)
    except ValueError:
        raise ValueError("the retry's `body` is not an act: it is no JSON") from None
    if not isinstance(act, dict):
        raise ValueError("the retry's `body` is not an act: it is no JSON object")
    lacking = [name for name in ACT if name not in act]
    if lacking:
        raise ValueError(f"the retry's `body` is not an act: it lacks `{lacking[0]}`, which every act holds")
    if act.get("id") != id_:
        raise ValueError(f"the retry's `body` is the act {json.dumps(act.get('id'))}, and its `id` is {json.dumps(id_)}")
    return act
