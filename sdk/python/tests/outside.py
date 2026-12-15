# SPDX-License-Identifier: Apache-2.0
"""A program that knows A2A alone: A2A's official client, given an agent's URL and a bearer token,
and nothing of munus. `test_a2a.py` runs it in a process of its own, which imports no module of this
project.

It reads the agent's card with no credential, then, over each binding in turn, the task it is given
and one that never was, and prints what it was given as one line of JSON."""

from __future__ import annotations

import asyncio
import json
import sys

import httpx
from a2a.client import A2ACardResolver, ClientConfig, ClientFactory
from a2a.types.a2a_pb2 import GetTaskRequest
from google.protobuf.json_format import MessageToDict


async def read(url: str, token: str, task: str) -> dict[str, object]:
    """What the agent at `url` gives a caller with `token`: its card; and, by binding, the task
    `task` and the name of the error the client raises for one that never was."""
    async with httpx.AsyncClient() as nobody:
        card = await A2ACardResolver(nobody, url).get_agent_card()
    given: dict[str, object] = {"card": MessageToDict(card)}
    headers = {"Authorization": f"Bearer {token}"}
    for binding in ("JSONRPC", "HTTP+JSON"):
        async with httpx.AsyncClient(headers=headers) as http:
            config = ClientConfig(httpx_client=http, supported_protocol_bindings=[binding])
            client = ClientFactory(config).create(card)
            found = await client.get_task(GetTaskRequest(id=task, history_length=3))
            try:
                await client.get_task(GetTaskRequest(id="task-none"))
                missing = "nothing raised"
            except Exception as error:  # noqa: BLE001 - its type is what is asked of it
                missing = type(error).__name__
            given[binding] = {"task": MessageToDict(found), "missing": missing}
    return given


if __name__ == "__main__":
    print(json.dumps(asyncio.run(read(*sys.argv[1:4]))))
