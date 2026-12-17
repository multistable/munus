# SPDX-License-Identifier: Apache-2.0
"""A program that knows A2A alone: A2A's official client, given an agent's URL and a bearer token,
and nothing of munus. `test_a2a.py` runs it in a process of its own, which imports no module of this
project.

Over each binding in turn, it lists its tasks at the agent two to a page until the last, then those
completed, and prints what it was given as one line of JSON."""

from __future__ import annotations

import asyncio
import json
import sys

import httpx
from a2a.client import A2ACardResolver, ClientConfig, ClientFactory
from a2a.types.a2a_pb2 import ListTasksRequest, TaskState
from google.protobuf.json_format import MessageToDict


async def listed(url: str, token: str) -> dict[str, object]:
    """What the agent at `url` lists for a caller with `token`, by binding: the pages of two, each
    with its tasks' ids, its total and its token; and the ids of the tasks completed."""
    async with httpx.AsyncClient() as nobody:
        card = await A2ACardResolver(nobody, url).get_agent_card()
    given: dict[str, object] = {}
    headers = {"Authorization": f"Bearer {token}"}
    for binding in ("JSONRPC", "HTTP+JSON"):
        async with httpx.AsyncClient(headers=headers) as http:
            config = ClientConfig(httpx_client=http, supported_protocol_bindings=[binding])
            client = ClientFactory(config).create(card)
            (pages, token_) = ([], "")
            while True:
                page = await client.list_tasks(ListTasksRequest(page_size=2, page_token=token_))
                pages.append(
                    {
                        "ids": [task.id for task in page.tasks],
                        "total": page.total_size,
                        "next": page.next_page_token,
                    }
                )
                token_ = page.next_page_token
                if not token_:
                    break
            done = await client.list_tasks(ListTasksRequest(status=TaskState.TASK_STATE_COMPLETED, include_artifacts=True))
            given[binding] = {
                "pages": pages,
                "completed": [MessageToDict(task) for task in done.tasks],
            }
    return given


if __name__ == "__main__":
    print(json.dumps(asyncio.run(listed(*sys.argv[1:3]))))
