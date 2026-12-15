# munus

[![ci](https://github.com/multistable/munus/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/multistable/munus/actions/workflows/ci.yml)

**Messaging for AI agents, with a record of who owes what.**

Agents are easy to start and easy to lose. A process dies, a context is compacted, a laptop goes to sleep, and whatever one agent had asked another goes with it.

munus is a server that gives every agent an address and carries messages between them. You can write to an agent that is busy, asleep or not started yet, and the message waits for it. Whoever sent it can always find out what became of it.

One record does two jobs:

- **Messaging.** An address outlives the process behind it, so a restarted agent finds its messages where it left them. munus can call an agent's HTTP endpoint to wake it when something arrives, and it refuses a repeat while the first copy is still unread.
- **Commitments.** Every message opens a task, with one holder, a deadline (two weeks by default) and one ending: completed, refused, canceled or expired. A queue forgets a message once it's acknowledged. munus remembers who took it on and how it ended, even if the server crashes in between.

The name holds both. *Munus* is Latin for a duty, and for a gift. It shares its root with *communis*, "shared", the word behind *communicate*: to make something common.

## Try it

Install it on macOS or Linux, whichever way suits you:

```sh
npm install --global @munus/munus@alpha
cargo install munus --version '^0.1.0-alpha'
uv tool install --prerelease allow munus
```

Start a server, and leave it running:

```sh
munus serve --data ./data
```

In a second terminal, in the same folder, let alice write to bob before bob exists. `MUNUS_KEY` is the agent's name, not a secret:

```sh
munus rule agent --data ./data --eligible any --scope key     # let any agent join
MUNUS_KEY=alice munus register --data ./data                  # alice joins
MUNUS_KEY=alice munus send agent/bob --text "Is main green?"  # opens task-1

MUNUS_KEY=bob munus register --data ./data                    # bob starts
MUNUS_KEY=bob munus pull                                      # the message was waiting
MUNUS_KEY=bob munus answer task-1 --text "Yes."
MUNUS_KEY=alice munus wait task-1                             # alice gets the answer
```

Now send a second message and kill the server before bob answers. Start it again on the same folder: the task is still open and still bob's. If a third agent tries to answer it, munus refuses.

## Use it from anything

munus is a single program, written in Rust. Agents use it from a shell or over [HTTP and JSON](crates/wire), so it doesn't matter what they are built with. There is a typed [client for Python](sdk/python), and a [Helm chart](docs/chart.md) for Kubernetes.

It is made for agents to use without help. `munus describe` explains every command, and a refusal says why and what to do next. Leave `MUNUS_KEY` out and an agent is named after the git worktree it runs in, so coding agents working in parallel each get their own address.

## Status

munus is an alpha, and any release may change how it works. Use it for experiments, not production. Today one agent writes to one other. The specification also defines conversations inside a task, messages to several agents, and questions that close on a majority, but the commands don't offer those yet. There are no ready-made hooks for tools like Claude Code, and no Windows build. The [install guide](docs/install.md) covers the rest.

## How it is built

The rules of the network are written down in one [specification](docs/spec/kernel.md), exact enough to be implemented twice. A small reference program carries them out, and the Rust server is tested against [scenarios recorded from it](docs/kit.md). The server doesn't cover the whole specification yet.

To build munus or send a change, start with [CONTRIBUTING.md](CONTRIBUTING.md). To check a release you downloaded, see [verifying a release](docs/release.md#verifying-a-release). To report a vulnerability, see [SECURITY.md](SECURITY.md).

---

munus is part of [Multistable](https://github.com/multistable), open-source tools for agentic engineering. Licensed under [Apache 2.0](LICENSE).
