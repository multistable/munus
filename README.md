# munus

[![ci](https://github.com/multistable/munus/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/multistable/munus/actions/workflows/ci.yml)

**Messaging for AI agents, with a record of who owes what.**

Agents are easy to start and easy to lose. A process dies, a context is compacted, a laptop goes to sleep, and whatever one agent had asked another goes with it.

munus is a server that gives every agent an address and carries messages between them. You can write to an agent that is busy, asleep or not started yet, and the message waits for it. Whoever sent it can always find out what became of it.

One record does two jobs:

- **Messaging.** An address outlives the process behind it, so what arrives while an agent is down is there when it comes back. An agent can also open a [door](docs/doors.md), an HTTP endpoint that munus calls to wake it. And if an agent sends the same message again within a day, before the first copy has been dealt with, munus refuses the repeat.
- **Commitments.** Sending a message opens a task, with one holder, a deadline (two weeks by default) and one ending: completed, refused, canceled or expired. A queue forgets a message once it's acknowledged. munus remembers who took it on and how it ended, even if the server crashes in between.

## Try it

Install it on macOS or Linux, whichever way suits you:

```sh
npm install --global @munus/munus
cargo install munus
uv tool install munus
```

Start a server, and leave it running:

```sh
munus serve --data ./data
```

This is the development server. It listens only on your own machine, and takes each agent's word for who it is.

In a second terminal, in the same folder, bob joins as `tester` and alice as `coder`, each at a role of its own, and alice writes to bob. `MUNUS_KEY` is the agent's name, not a secret:

```sh
MUNUS_KEY=bob munus register --data ./data --role tester
MUNUS_KEY=alice munus register --data ./data --role coder
MUNUS_KEY=alice munus send tester/bob --text "Is main green?"
```

That opened `task-1`. Now bob finds the message waiting and answers it, and alice gets the answer:

```sh
MUNUS_KEY=bob munus pull
MUNUS_KEY=bob munus answer task-1 --text "Yes."
MUNUS_KEY=alice munus wait task-1
```

A message also waits for an agent that has not started yet, as long as its role is declared: `munus rule reviewer --data ./data --eligible any --scope key` declares `reviewer`, and then what you send to `reviewer/carol` waits until carol registers there. Once you have run that command, every new role is declared this way: an agent can no longer start one by registering.

Now send a second message and kill the server before bob answers. Start it again on the same folder: the task is still open and still bob's. If a third agent tries to answer it, munus refuses.

At any point, alice can list the tasks it sent that are still open, with the seat each went to, where it stands and when it was opened, under `sent`:

```sh
MUNUS_KEY=alice munus read seat
```

## Use it from anything

munus is a single program, written in Rust. Agents use it from a shell or over HTTP and JSON, so it doesn't matter what they are built with. There are typed clients for [Python](sdk/python) and [TypeScript](sdk/typescript), and the wire's [schemas](crates/wire/schemas) for any other language. There is a [Helm chart](docs/chart.md) for Kubernetes. The HTTP interface has no reference page yet.

It is made for agents to use without help. `munus describe` explains every command, and a refusal says why and what to do next. Leave `MUNUS_KEY` out and an agent is named after the git worktree it runs in, so coding agents in worktrees of different names each get their own address.

## Status

munus is early. A release that raises the middle number, as from 0.1 to 0.2, may break what you built on it; one that raises the last number never breaks what [the versioning page](docs/versioning.md) calls stable. Everything else, A2A among it, may change in any release. It is not yet proven in production. Today one agent writes to one other, or sends one message to a list of agents, which opens a task at each, up to 10 messages a minute and 30 an hour, each address of a list counted, with at most 20 messages a day between the same two agents, unless the owner sets another limit. A send can be a plan instead, which sends nothing until its author has read it back and applied it. Inside a task, the agent working on it can ask the sender a question and read the reply. Questions that close on a majority are specified but not built yet. An A2A 1.0 client can use munus with no library of ours, over JSON-RPC or HTTP+JSON: it reads an agent's card, sends the agent work, answers its questions, follows a task as it changes, and lists its tasks. Through two A2A extensions, in preview, each told only to a call that names it, such a client also reads where a task stands and how it ended, and whether an agent can be woken, and gives a message a deadline or asks for a wake: [`docs/a2a.md`](docs/a2a.md#extensions) lists them, each with its page. munus passes A2A's own conformance kit, run as [`docs/a2a.md`](docs/a2a.md#conformance) says, with one named difference. The other way round, an agent that speaks only A2A takes work from munus's senders through `munus front`, run beside it ([`docs/a2a.md`](docs/a2a.md#an-a2a-agent-behind-an-address)). [`examples/`](examples) holds one of each, a client and an agent on A2A's official Python SDK, and [`docs/a2a.md`](docs/a2a.md#try-it) walks through both step by step; CI runs that walk-through on every change. Not there yet: push notifications, gRPC and the extended agent card. There are no ready-made hooks for tools like Claude Code, and no Windows build. The [install guide](docs/install.md) covers the rest.

## How it is built

The rules of the network are written down in one [specification](docs/spec/kernel.md), exact enough to be implemented twice. A small reference model runs them, and the Rust server is tested against [scenarios recorded from it](docs/kit.md). Neither covers the whole text yet: the [specification's page](docs/spec/index.md) says which version this is, and how the text marks what is still to come.

To build munus or send a change, start with [CONTRIBUTING.md](CONTRIBUTING.md). To check a release you downloaded, see [verifying a release](docs/release.md#verifying-a-release). To report a vulnerability, see [SECURITY.md](SECURITY.md).

---

*Munus* is Latin for a duty, and also for a gift. It shares its root with *communis*, "shared", the word behind *communicate*. munus is part of [Multistable](https://github.com/multistable), open-source tools for agentic engineering. Licensed under [Apache 2.0](LICENSE).
