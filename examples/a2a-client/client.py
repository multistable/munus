# SPDX-License-Identifier: Apache-2.0
"""A client of any A2A 1.0 agent, on A2A's official Python SDK, which knows nothing of munus.

Give it an agent's URL, and a file that holds a bearer token where the agent asks for one:

    client.py agent-card URL
    client.py send-message URL TEXT [--task ID] [--context ID] [--id ID] [--at-once] [--stream]
    client.py get-task URL ID [--history N]
    client.py list-tasks URL [--state STATE] [--page-size N]
    client.py cancel-task URL ID

Each also takes `--token-file FILE`, and `--binding HTTP+JSON` to call by HTTP+JSON in place of
JSON-RPC, where the card lists both. Each prints what the agent answered as one line of
JSON, as A2A's protobuf writes it, and a stream one line for each of its events. An error is one
line, `{"error": <the SDK's name for it>, "message": ...}`, and exit 1.

A message is held until its task ends or asks the sender something, unless `--at-once` asks to be
answered as the task stands; so a held call has no limit on how long it reads."""

from __future__ import annotations

import argparse
import asyncio
import json
import sys
import uuid
from pathlib import Path

import httpx
from a2a.client import A2ACardResolver, ClientConfig, ClientFactory
from a2a.types.a2a_pb2 import (
    AgentCard,
    CancelTaskRequest,
    GetTaskRequest,
    ListTasksRequest,
    Message,
    Part,
    Role,
    SendMessageRequest,
    TaskState,
)
from google.protobuf.json_format import MessageToDict
from google.protobuf.message import Message as Proto

#: How long the client waits to connect; a held call reads with no limit.
CONNECT = 10.0


def printed(answer: Proto) -> None:
    """Prints `answer` as one line of JSON, as A2A's protobuf writes it."""
    print(json.dumps(MessageToDict(answer), separators=(",", ":")), flush=True)


def arguments(argv: list[str]) -> argparse.Namespace:
    """The command line, read."""
    parser = argparse.ArgumentParser(prog="client.py", description=__doc__.splitlines()[0])
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("url", help="the agent's URL, which its card is under")
    common.add_argument("--token-file", type=Path, help="a file that holds the bearer token")
    common.add_argument("--binding", choices=["JSONRPC", "HTTP+JSON"], default="JSONRPC", help="the binding to call by")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("agent-card", parents=[common], help="read the agent's card")
    send = commands.add_parser("send-message", parents=[common], help="send a message")
    send.add_argument("text")
    send.add_argument("--task", default="", help="join this task: a reply")
    send.add_argument("--context", default="", help="the conversation to open the task in")
    send.add_argument("--id", default="", help="the message's id; one of its own where not given")
    send.add_argument("--at-once", action="store_true", help="be answered at once, as the task stands")
    send.add_argument("--stream", action="store_true", help="follow the task as a stream to its end")
    get = commands.add_parser("get-task", parents=[common], help="read a task")
    get.add_argument("id")
    get.add_argument("--history", type=int, help="the newest messages of its history to give")
    listed = commands.add_parser("list-tasks", parents=[common], help="list the caller's tasks")
    listed.add_argument("--state", help="only tasks in this state, as TASK_STATE_COMPLETED")
    listed.add_argument("--page-size", type=int, help="how many tasks a page gives")
    cancel = commands.add_parser("cancel-task", parents=[common], help="cancel a task")
    cancel.add_argument("id")
    return parser.parse_args(argv)


async def called(args: argparse.Namespace) -> None:
    """Reads the agent's card, then makes the call the command line asks for, printing each
    answer."""
    token = args.token_file.read_text().strip() if args.token_file else ""
    headers = {"Authorization": f"Bearer {token}"} if token else {}
    timeout = httpx.Timeout(CONNECT, read=None)
    async with httpx.AsyncClient(headers=headers, timeout=timeout) as http:
        card: AgentCard = await A2ACardResolver(http, args.url).get_agent_card()
        if args.command == "agent-card":
            printed(card)
            return
        config = ClientConfig(
            httpx_client=http,
            supported_protocol_bindings=[args.binding],
            streaming=args.command == "send-message" and args.stream,
        )
        client = ClientFactory(config).create(card)
        if args.command == "send-message":
            message = Message(
                message_id=args.id or uuid.uuid4().hex,
                role=Role.ROLE_USER,
                parts=[Part(text=args.text)],
                task_id=args.task,
                context_id=args.context,
            )
            request = SendMessageRequest(message=message)
            request.configuration.return_immediately = args.at_once
            async for event in client.send_message(request):
                printed(event)
        elif args.command == "get-task":
            printed(await client.get_task(GetTaskRequest(id=args.id, history_length=args.history)))
        elif args.command == "list-tasks":
            state = TaskState.Value(args.state) if args.state else None
            printed(await client.list_tasks(ListTasksRequest(status=state, page_size=args.page_size)))
        elif args.command == "cancel-task":
            printed(await client.cancel_task(CancelTaskRequest(id=args.id)))


def main(argv: list[str]) -> int:
    """Runs the command line `argv`; 1 where the agent or the SDK refused it."""
    args = arguments(argv)
    try:
        asyncio.run(called(args))
    except Exception as error:  # noqa: BLE001 - any refusal is printed by its SDK name
        print(json.dumps({"error": type(error).__name__, "message": str(error)}, separators=(",", ":")), flush=True)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
