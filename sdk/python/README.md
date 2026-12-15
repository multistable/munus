# munus-client

The Python client of [munus](https://github.com/multistable/munus) over its HTTP API: the wire's shapes as typed models, its refusals as exceptions of their reasons, and its rules on retrying an act, so that a lost answer never lands an act twice. Pure Python, with no dependency, for Python 3.11 or later.

```sh
pip install munus-client
```

`Client` sends the acts, signals and reads of one principal in one space of a server; `munus_client.wire` holds the wire's shapes, generated from its published schemas; a refusal raises the class of its reason (`munus_client.reasons`), carrying the problem's code, details and fix; and an act left unsure raises `Unsure` with the `Retry` that sends it again, byte for byte. A wait on a task that an answer ended gives that message beside the ending, its `text` what the answer says:

```python
waited = client.wait_task("agent/alice", "task-1")
waited["answer"]["text"]
```

Its version is the program's, as PyPI spells it: the client of munus 1.2.0-beta.1 is `munus-client` 1.2.0b1.
