# SPDX-License-Identifier: Apache-2.0
"""An agent that knows A2A alone, built with A2A's official SDK and nothing of munus: its executor
answers each message `hello from the SDK: <text>`, through the SDK's own request handler, task store
and event queue. `test_front.py` runs it in a process of its own, which imports no module of this
project, behind `munus front`.

The SDK serves HTTP through Starlette, which this project does not install, so a few lines of
asyncio carry each request to the SDK's handler as its own JSON-RPC dispatcher does: the request's
params read into the SDK's types, its answer written back from them. It prints its card's URL as
one line of JSON, then serves until it is stopped."""

from __future__ import annotations

import asyncio
import json
import sys

from a2a.helpers.proto_helpers import new_task
from a2a.server.agent_execution import AgentExecutor, RequestContext
from a2a.server.events import EventQueue
from a2a.server.request_handlers import DefaultRequestHandler
from a2a.server.context import ServerCallContext
from a2a.server.tasks import InMemoryTaskStore, TaskUpdater
from a2a.types.a2a_pb2 import (
    AgentCapabilities,
    AgentCard,
    AgentInterface,
    CancelTaskRequest,
    GetTaskRequest,
    Part,
    SendMessageRequest,
    SendMessageResponse,
    Task,
    TaskState,
)
from google.protobuf.json_format import MessageToDict, ParseDict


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


async def answered(handler: DefaultRequestHandler, body: dict) -> dict:
    """The JSON-RPC answer to `body`, made by the SDK's handler."""
    context = ServerCallContext()
    method, params = body.get("method"), body.get("params", {})
    if method == "SendMessage":
        sent = await handler.on_message_send(ParseDict(params, SendMessageRequest()), context)
        response = SendMessageResponse(task=sent) if isinstance(sent, Task) else SendMessageResponse(message=sent)
        result = MessageToDict(response)
    elif method == "GetTask":
        result = MessageToDict(await handler.on_get_task(ParseDict(params, GetTaskRequest()), context))
    elif method == "CancelTask":
        result = MessageToDict(await handler.on_cancel_task(ParseDict(params, CancelTaskRequest()), context))
    else:
        return {"jsonrpc": "2.0", "id": body.get("id"), "error": {"code": -32601, "message": "Method not found"}}
    return {"jsonrpc": "2.0", "id": body.get("id"), "result": result}


async def main() -> None:
    server: asyncio.Server | None = None
    handler: DefaultRequestHandler | None = None

    async def serve(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        head = (await reader.readuntil(b"\r\n\r\n")).decode()
        line = head.split("\r\n", 1)[0]
        length = next((int(h.split(":", 1)[1]) for h in head.split("\r\n") if h.lower().startswith("content-length:")), 0)
        body = await reader.readexactly(length) if length else b""
        if line.startswith("GET"):
            answer = MessageToDict(card(port))
        else:
            answer = await answered(handler, json.loads(body))
        data = json.dumps(answer).encode()
        writer.write(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: %d\r\nconnection: close\r\n\r\n" % len(data) + data)
        await writer.drain()
        writer.close()

    server = await asyncio.start_server(serve, "127.0.0.1", 0)
    port = server.sockets[0].getsockname()[1]
    handler = DefaultRequestHandler(agent_executor=Hello(), task_store=InMemoryTaskStore(), agent_card=card(port))
    print(json.dumps({"card": f"http://127.0.0.1:{port}/.well-known/agent-card.json"}), flush=True)
    async with server:
        await server.serve_forever()


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))
