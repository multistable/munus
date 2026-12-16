# SPDX-License-Identifier: Apache-2.0
"""A program that knows A2A alone: A2A's official client, given an agent's URL and a bearer token,
and nothing of munus. `test_a2a.py` runs it in a process of its own, which imports no module of this
project.

Over each binding in turn it sends the agent a sum as a stream, and subscribes to the task it opened
beside it; it reads each stream to its end; and once its stream tells that the agent asks back, it
replies on the task through a client that does not stream, while the streams read on. It prints the
events of each stream as one line of JSON."""

from __future__ import annotations

import asyncio
import json
import sys
from collections.abc import AsyncIterator

import httpx
from a2a.client import A2ACardResolver, ClientConfig, ClientFactory
from a2a.types.a2a_pb2 import Message, Part, Role, SendMessageRequest, StreamResponse, SubscribeToTaskRequest
from google.protobuf.json_format import MessageToDict


async def read(events: AsyncIterator[StreamResponse]) -> list[dict[str, object]]:
    """Every event of a stream, to its end."""
    return [MessageToDict(event) async for event in events]


async def talk(url: str, token: str) -> dict[str, object]:
    """What the agent at `url` streams to a caller with `token`, by binding."""
    async with httpx.AsyncClient() as nobody:
        card = await A2ACardResolver(nobody, url).get_agent_card()
    given: dict[str, object] = {}
    headers = {"Authorization": f"Bearer {token}"}
    for n, binding in enumerate(("JSONRPC", "HTTP+JSON")):
        async with httpx.AsyncClient(headers=headers, timeout=60) as http:
            streams = ClientFactory(ClientConfig(httpx_client=http, supported_protocol_bindings=[binding])).create(card)
            plain = ClientFactory(
                ClientConfig(httpx_client=http, supported_protocol_bindings=[binding], streaming=False)
            ).create(card)
            sum_ = Message(message_id=f"s{n}", role=Role.ROLE_USER, parts=[Part(text=f"what is {n}+2?")])
            sent: list[dict[str, object]] = []
            subscribed: asyncio.Task[list[dict[str, object]]] | None = None
            async for response in streams.send_message(SendMessageRequest(message=sum_)):
                event = MessageToDict(response)
                sent.append(event)
                task = event.get("task")
                if subscribed is None and isinstance(task, dict):
                    (id, context) = (task["id"], task["contextId"])
                    subscribed = asyncio.create_task(read(streams.subscribe(SubscribeToTaskRequest(id=id))))
                update = event.get("statusUpdate", {})
                if update.get("status", {}).get("state") == "TASK_STATE_INPUT_REQUIRED":
                    ten = Message(message_id=f"t{n}", role=Role.ROLE_USER, parts=[Part(text="ten")], task_id=id, context_id=context)
                    reply = SendMessageRequest(message=ten)
                    reply.configuration.return_immediately = True
                    async for _ in plain.send_message(reply):
                        break
            given[binding] = {"sent": sent, "subscribed": await subscribed if subscribed else []}
    return given


if __name__ == "__main__":
    print(json.dumps(asyncio.run(talk(*sys.argv[1:3]))))
