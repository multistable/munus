# An A2A agent

An agent of [A2A](https://a2a-protocol.org/latest/specification/) 1.0, "Sums", on A2A's official Python SDK, `a2a-sdk` 1.4.1, and that SDK's own server. It knows nothing of munus: asked a sum, as `what is 2+2?`, it asks back in which base, then answers in that base. It serves JSON-RPC and HTTP+JSON on 127.0.0.1, at port 9999 unless `--port` names another, asks for no credential, and keeps its tasks in memory.

```sh
uv run agent.py --help
```

[`docs/a2a.md`](../../docs/a2a.md#try-it-with-an-agent) puts it behind a munus address with `munus front`, step by step, after the session with [the client](../a2a-client); `tests/` runs both as the page writes them, against each change to munus.
