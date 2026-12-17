# SPDX-License-Identifier: Apache-2.0
"""An agent of A2A 1.0, "Sums", on A2A's official Python SDK, which knows nothing of munus.

It runs on that SDK's own server. Asked a sum, as `what is 2+2?`, it asks back `in which base?`;
told `two`, `ten` or `sixteen`, or 2, 10 or 16, it answers the sum written in that base, as the
task's one artifact. A message that asks no sum it rejects, saying how to ask.

    agent.py [--port PORT]

It serves its card at `/.well-known/agent-card.json`, JSON-RPC at `/` and HTTP+JSON under `/`, on
127.0.0.1 at port 9999, or the one `--port` names (0 for one the system chooses), and asks for no
credential. Once it listens it prints its card's URL, `{"card": ...}`, as one line of JSON. Its
tasks are kept in memory: stopped, it forgets them."""

from __future__ import annotations

import argparse
import asyncio
import json
import re
import socket
import sys

import uvicorn
from a2a.helpers.proto_helpers import new_task
from a2a.server.agent_execution import AgentExecutor, RequestContext
from a2a.server.events import EventQueue
from a2a.server.request_handlers import DefaultRequestHandler
from a2a.server.routes import create_agent_card_routes, create_jsonrpc_routes, create_rest_routes
from a2a.server.tasks import InMemoryTaskStore, TaskUpdater
from a2a.types.a2a_pb2 import (
    AgentCapabilities,
    AgentCard,
    AgentInterface,
    AgentSkill,
    Message,
    Part,
    TaskState,
)
from starlette.applications import Starlette

#: The port a person's agent listens at: A2A's own samples'.
PORT = 9999

#: A sum, as it is asked.
SUM = re.compile(r"\s*what is (\d+)\s*\+\s*(\d+)\s*\??\s*", re.IGNORECASE)

#: The bases a reply may name, by word or by number, and how a sum is written in each.
BASES = {"two": 2, "2": 2, "ten": 10, "10": 10, "sixteen": 16, "16": 16}


def said(message: Message) -> str:
    """What `message` says: its parts' text, joined."""
    return "".join(part.text for part in message.parts)


def written(number: int, base: int) -> str:
    """`number` written in `base`, 2, 10 or 16."""
    return {2: format(number, "b"), 10: str(number), 16: format(number, "x")}[base]


class Sums(AgentExecutor):
    """Asks in which base a sum is wanted, then answers it."""

    async def execute(self, context: RequestContext, event_queue: EventQueue) -> None:
        updater = TaskUpdater(event_queue, context.task_id, context.context_id)
        task = context.current_task
        if task is None:
            submitted = TaskState.TASK_STATE_SUBMITTED
            task = new_task(context.task_id, context.context_id, submitted, history=[context.message])
            await event_queue.enqueue_event(task)
        asked = SUM.fullmatch(said(task.history[0]))
        if asked is None:
            await updater.reject(updater.new_agent_message([Part(text="Ask me a sum, as `what is 2+2?`.")]))
            return
        base = BASES.get(said(context.message).strip().lower()) if context.current_task else None
        if base is None:
            await updater.requires_input(updater.new_agent_message([Part(text="in which base?")]))
            return
        await updater.add_artifact([Part(text=written(int(asked[1]) + int(asked[2]), base))])
        await updater.complete()

    async def cancel(self, context: RequestContext, event_queue: EventQueue) -> None:
        await TaskUpdater(event_queue, context.task_id, context.context_id).cancel()


def card(port: int) -> AgentCard:
    """The agent's card: JSON-RPC, then HTTP+JSON, at A2A 1.0, on this machine, asking for no
    credential."""
    url = f"http://127.0.0.1:{port}/"
    return AgentCard(
        name="Sums",
        description="Adds two numbers, in the base you name.",
        version="1.0.0",
        supported_interfaces=[
            AgentInterface(url=url, protocol_binding="JSONRPC", protocol_version="1.0"),
            AgentInterface(url=url, protocol_binding="HTTP+JSON", protocol_version="1.0"),
        ],
        capabilities=AgentCapabilities(),
        default_input_modes=["text/plain"],
        default_output_modes=["text/plain"],
        skills=[
            AgentSkill(
                id="sum",
                name="Sum",
                description="Asked `what is A+B?`, asks in which base, then answers the sum in it.",
                tags=["arithmetic"],
                examples=["what is 2+2?"],
            )
        ],
    )


async def served(port: int) -> None:
    """Serves the agent at `port` until it is stopped, printing its card's URL once it listens."""
    listening = socket.create_server(("127.0.0.1", port))
    port = listening.getsockname()[1]
    handler = DefaultRequestHandler(agent_executor=Sums(), task_store=InMemoryTaskStore(), agent_card=card(port))
    routes = [
        *create_agent_card_routes(card(port)),
        *create_jsonrpc_routes(handler, "/"),
        *create_rest_routes(handler),
    ]
    server = uvicorn.Server(uvicorn.Config(Starlette(routes=routes), log_level="warning"))
    serving = asyncio.create_task(server.serve(sockets=[listening]))
    while not server.started:
        await asyncio.sleep(0.01)
    url = f"http://127.0.0.1:{port}/.well-known/agent-card.json"
    print(json.dumps({"card": url}, separators=(",", ":")), flush=True)
    await serving


def main(argv: list[str]) -> int:
    """Runs the agent as `argv` asks."""
    parser = argparse.ArgumentParser(prog="agent.py", description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, default=PORT, help="the port to listen at; 0 for one the system chooses")
    asyncio.run(served(parser.parse_args(argv).port))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
