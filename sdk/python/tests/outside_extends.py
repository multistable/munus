# SPDX-License-Identifier: Apache-2.0
"""A program that knows A2A alone: A2A's official client, given an agent's URL, a bearer token and a
deadline, and nothing of munus. `test_a2a.py` runs it in a process of its own, which imports no
module of this project.

Over each binding in turn, it sends a message at once naming munus's two extensions, custody and
send, the way the client offers (`with_a2a_extensions`), with the deadline and a wake in the
request's metadata under send's address, and reads the task back naming both; then does the same
naming none. Each message says other words, as munus refuses one that repeats a message still
unattended at the same address. The client shows its caller no header of an answer, so each answer's `A2A-Extensions`
and its content type, which tells the two bindings apart, are read from the HTTP client the program gives it. It prints
what it was given as one line of JSON."""

from __future__ import annotations

import asyncio
import json
import sys

import httpx
from a2a.client import A2ACardResolver, ClientCallContext, ClientConfig, ClientFactory
from a2a.client.service_parameters import ServiceParametersFactory, with_a2a_extensions
from a2a.types.a2a_pb2 import GetTaskRequest, Message, Part, Role, SendMessageRequest
from google.protobuf.json_format import MessageToDict

#: The addresses of munus's two extensions.
NAMED = ["https://w3id.org/munus/a2a/custody/v1", "https://w3id.org/munus/a2a/send/v1"]


async def extend(url: str, token: str, deadline: str) -> dict[str, object]:
    """What the agent at `url` gives a caller with `token`, by binding, named and unnamed."""
    async with httpx.AsyncClient() as nobody:
        card = await A2ACardResolver(nobody, url).get_agent_card()
    given: dict[str, object] = {}
    for n, binding in enumerate(("JSONRPC", "HTTP+JSON")):
        echoed: list[str | None] = []
        typed: list[str | None] = []

        async def heard(response: httpx.Response) -> None:
            echoed.append(response.headers.get("a2a-extensions"))
            typed.append(response.headers.get("content-type"))

        hooks = {"response": [heard]}
        async with httpx.AsyncClient(headers={"Authorization": f"Bearer {token}"}, event_hooks=hooks) as http:
            config = ClientConfig(httpx_client=http, supported_protocol_bindings=[binding], streaming=False)
            client = ClientFactory(config).create(card)
            told: dict[str, object] = {}
            for way, extensions in (("named", NAMED), ("unnamed", [])):
                parameters = ServiceParametersFactory.create([with_a2a_extensions(extensions)])
                context = ClientCallContext(service_parameters=parameters)
                text = Part(text=f"call me back, {way} {n}")
                request = SendMessageRequest(message=Message(message_id=f"{way}-{n}", role=Role.ROLE_USER, parts=[text]))
                request.configuration.return_immediately = True
                request.metadata.update({NAMED[1]: {"deadline": deadline, "wake": True}})
                echoed.clear()
                typed.clear()
                sent = [MessageToDict(response.task) async for response in client.send_message(request, context=context)]
                read = await client.get_task(GetTaskRequest(id=sent[0]["id"]), context=context)
                told[way] = {"sent": sent[0], "read": MessageToDict(read), "echoed": list(echoed), "typed": list(typed)}
            given[binding] = told
    return given


if __name__ == "__main__":
    print(json.dumps(asyncio.run(extend(*sys.argv[1:4]))))
