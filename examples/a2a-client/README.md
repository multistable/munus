# An A2A client

A client of any [A2A](https://a2a-protocol.org/latest/specification/) 1.0 agent, on A2A's official Python SDK, `a2a-sdk` 1.4.1. It knows nothing of munus: give it an agent's URL, and a file that holds a bearer token where the agent asks for one. It reads the agent's card, sends messages, follows a task as a stream, and reads, lists and cancels tasks, each answer printed as one line of JSON.

```sh
uv run client.py --help
```

[`docs/a2a.md`](../../docs/a2a.md#try-it) runs it against an agent of munus, step by step; `tests/` runs that page as it is written, against each change to munus.
