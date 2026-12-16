# SPDX-License-Identifier: Apache-2.0
"""A program that knows A2A alone: A2A's official client, given an agent's URL and a bearer token,
and nothing of munus. `test_a2a.py` runs it in a process of its own, which imports no module of this
project.

Over each binding in turn, and with no stream, it asks the agent a sum and is held until the agent asks back; answers
the question on the task, and is held until the task is answered; sends the first message again,
under its own id; opens a second task in the same conversation, answered at once, and cancels it;
and tries to cancel the first. It prints what it was given as one line of JSON."""

from __future__ import annotations

import asyncio
import json
import sys

import httpx
from a2a.client import A2ACardResolver, ClientConfig, ClientFactory
from a2a.types.a2a_pb2 import CancelTaskRequest, Message, Part, Role, SendMessageRequest
from google.protobuf.json_format import MessageToDict


async def talk(url: str, token: str) -> dict[str, object]:
    """What the agent at `url` gives a caller with `token`, by binding."""
    async with httpx.AsyncClient() as nobody:
        card = await A2ACardResolver(nobody, url).get_agent_card()
    given: dict[str, object] = {}
    headers = {"Authorization": f"Bearer {token}"}
    for n, binding in enumerate(("JSONRPC", "HTTP+JSON")):
        async with httpx.AsyncClient(headers=headers, timeout=60) as http:
            config = ClientConfig(httpx_client=http, supported_protocol_bindings=[binding], streaming=False)
            client = ClientFactory(config).create(card)

            async def send(message: Message, *, at_once: bool = False) -> dict[str, object]:
                request = SendMessageRequest(message=message)
                request.configuration.return_immediately = at_once
                async for response in client.send_message(request):
                    return MessageToDict(response.task)
                raise AssertionError("no answer")

            def said(id: str, text: str, **more: str) -> Message:
                return Message(message_id=id, role=Role.ROLE_USER, parts=[Part(text=text)], **more)

            asked = await send(said(f"q{n}", f"what is {n}+2?"))
            answered = await send(said(f"r{n}", "ten", task_id=asked["id"], context_id=asked["contextId"]))
            again = await send(said(f"q{n}", f"what is {n}+2?"))
            other = await send(said(f"o{n}", f"and {n}+3?", context_id=asked["contextId"]), at_once=True)
            canceled = MessageToDict(await client.cancel_task(CancelTaskRequest(id=other["id"])))
            try:
                await client.cancel_task(CancelTaskRequest(id=asked["id"]))
                refused = "nothing raised"
            except Exception as error:  # noqa: BLE001 - its type is what is asked of it
                refused = type(error).__name__
            given[binding] = {
                "asked": asked,
                "answered": answered,
                "again": again,
                "other": other,
                "canceled": canceled,
                "refused": refused,
            }
    return given


if __name__ == "__main__":
    print(json.dumps(asyncio.run(talk(*sys.argv[1:3]))))
