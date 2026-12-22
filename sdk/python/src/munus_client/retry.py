# SPDX-License-Identifier: Apache-2.0
"""An act's retry: the act's bytes as they were first sent, with the server, the space and the
principal they were sent to, its id and its digest, so that it is sent again byte for byte, under
its id, by this process or by a later one that reads it back (`to_json`, `from_json`). It holds the
act whole, the message's content among it, so it is as private as the message."""

from __future__ import annotations

import json
from dataclasses import dataclass


@dataclass(frozen=True)
class Retry:
    """An act to send again exactly as it was first sent."""

    #: The server's URL, as the client was made with it: `https://<host>[:<port>]` or `http://<host>[:<port>]`.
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
        """The retry as JSON, to keep until it is sent again."""
        return json.dumps(
            {
                "server": self.server,
                "space": self.space,
                "principal": self.principal,
                "id": self.id,
                "digest": self.digest,
                "body": self.body.decode(),
            }
        )

    @classmethod
    def from_json(cls, text: str) -> Retry:
        """The retry `to_json` wrote."""
        kept = json.loads(text)
        return cls(
            kept["server"],
            kept["space"],
            kept["principal"],
            kept["id"],
            kept["digest"],
            kept["body"].encode(),
        )
