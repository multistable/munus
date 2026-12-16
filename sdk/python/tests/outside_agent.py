# SPDX-License-Identifier: Apache-2.0
"""An agent that knows A2A alone, built with A2A's official SDK and nothing of munus: its executor
answers each message `hello from the SDK: <text>`, served by the SDK's own server application (its
agent card and JSON-RPC routes, over Starlette and uvicorn, `a2a-sdk[http-server]`), so that none
of the agent's wire handling is written here. `test_front.py` runs it in a process of its own,
which imports no module of this project, behind `munus front`. It prints its card's URL as one
line of JSON once it listens, then serves until it is stopped."""

from __future__ import annotations

import asyncio
import json
import socket
import sys

import uvicorn
from starlette.applications import Starlette

from a2a.helpers.proto_helpers import new_task
from a2a.server.agent_execution import AgentExecutor, RequestContext
from a2a.server.events import EventQueue
from a2a.server.request_handlers import DefaultRequestHandler
from a2a.server.routes import create_agent_card_routes, create_jsonrpc_routes
from a2a.server.tasks import InMemoryTaskStore, TaskUpdater
from a2a.types.a2a_pb2 import (
    AgentCapabilities,
    AgentCard,
    AgentInterface,
    Part,
    TaskState,
)


class Hello(AgentExecutor):
    """Answers each message with a greeting of what it said, as one artifact."""

    async def execute(self, context: RequestContext, event_queue: EventQueue) -> None:
        said = "".join(part.text for part in context.message.parts)
        updater = TaskUpdater(event_queue, context.task_id, context.context_id)
        if not context.current_task:
            await event_queue.enqueue_event(new_task(context.task_id, context.context_id, TaskState.TASK_STATE_SUBMITTED))
        await updater.start_work()
        await updater.add_artifact([Part(text=f"hello from the SDK: {said}")])
        await updater.complete()

    async def cancel(self, context: RequestContext, event_queue: EventQueue) -> None:
        await TaskUpdater(event_queue, context.task_id, context.context_id).cancel()


def card(port: int) -> AgentCard:
    """The agent's card: JSON-RPC at 1.0, on this machine, asking for no credential."""
    return AgentCard(
        name="Hello",
        description="Greets.",
        version="1.0.0",
        supported_interfaces=[AgentInterface(url=f"http://127.0.0.1:{port}/", protocol_binding="JSONRPC", protocol_version="1.0")],
        capabilities=AgentCapabilities(),
        default_input_modes=["text/plain"],
        default_output_modes=["text/plain"],
    )


async def main() -> None:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    handler = DefaultRequestHandler(agent_executor=Hello(), task_store=InMemoryTaskStore(), agent_card=card(port))
    app = Starlette(routes=[*create_agent_card_routes(card(port)), *create_jsonrpc_routes(handler, "/")])
    server = uvicorn.Server(uvicorn.Config(app, host="127.0.0.1", port=port, log_level="warning"))
    serving = asyncio.create_task(server.serve())
    while not server.started:
        await asyncio.sleep(0.01)
    print(json.dumps({"card": f"http://127.0.0.1:{port}/.well-known/agent-card.json"}), flush=True)
    await serving


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))
