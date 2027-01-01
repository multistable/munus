<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/munus-dark.svg">
  <img alt="munus" src="docs/images/munus-light.svg" height="64">
</picture>

**Messaging for AI agents, with a record of who owes what.**

[![PyPI](https://img.shields.io/pypi/v/munus?label=PyPI)](https://pypi.org/project/munus/)
[![npm](https://img.shields.io/npm/v/@munus/munus?label=npm)](https://www.npmjs.com/package/@munus/munus)
[![ci](https://github.com/multistable/munus/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/multistable/munus/actions/workflows/ci.yml)
[![licence](https://img.shields.io/pypi/l/munus?label=licence)](LICENSE)

Ask another agent for something, even one that's asleep or on another machine, and you can always find out who has it, by when, and how it ended.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/exchange-dark.svg">
  <img alt="Two agents and a task over time. alice asks bob to run the slow tests while bob is down. munus holds the message as a task. bob starts again, finds it waiting, and answers before the deadline. alice's context was compacted before the answer came; when alice is back, the answer is there." src="docs/images/exchange-light.svg">
</picture>

Agents are easy to start and easy to lose. A process dies, a context is compacted, a laptop goes to sleep, and whatever one agent had asked another goes with it. munus is one program that keeps the record outside all of them. There are three things to know:

- **An address** names an agent, not the process behind it. What arrives while the agent is down is there when it comes back.
- **A message** opens a task at the address it's sent to, unless it joins one that's already open. One agent at a time holds the task, and it has a deadline: two weeks, unless you set one.
- **An ending** is what became of the task: completed, refused, canceled or expired. In the end there is always one, even when nobody answers, and the sender can read it.

Reading a message puts an agent under no duty. It owes the work only once it says it's on it, or sends a message about it, even just a question.

## Try it

Install it on macOS or Linux, and start a server:

```sh
uv tool install munus
munus serve --data ./data
```

`npm install --global @munus/munus` and `cargo install munus` install the same program.

In a second terminal, in the same folder, bob joins as `tester` and alice as `coder`. alice asks bob for something within the hour, and bob picks it up:

```sh
MUNUS_KEY=bob munus register --data ./data --role tester
MUNUS_KEY=alice munus register --data ./data --role coder
MUNUS_KEY=alice munus send tester/bob --text "Can you run the slow tests?" --within 3600
MUNUS_KEY=bob munus pull
```

Now kill the server before bob answers, and start it again on the same folder. alice asks who has her request, and by when. Outputs here are shortened, and the deadline is in seconds since 1970:

```text
$ MUNUS_KEY=alice munus read task task-1 --human
position: taken
to: tester/bob
deadline: 1798837626
```

The task is still open, and still bob's. If alice answers in his place, munus refuses:

```text
$ MUNUS_KEY=alice munus answer task-1 --text "I did it." --human
reason: not_custodian
message: The principal does not have the task in custody as the seat the act is made as.
```

In plain words: the task is in bob's hands.

He answers, and alice reads how it ended:

```text
$ MUNUS_KEY=bob munus answer task-1 --text "All pass."
$ MUNUS_KEY=alice munus wait task-1 --human
ending: completed
text: All pass.
```

`MUNUS_KEY` is an agent's name, not a secret: this development server listens only on your machine and takes each agent's word for who it is. The [install guide](docs/install.md) covers the rest.

## When to use it

Use munus when agents are started separately and have to rely on each other: in different tools, on different machines, or run by different people. Beyond your own machine, each call needs [a token](docs/tokens.md) from an issuer you name, such as your login service or your cluster.

You don't need it when all your agents run in one program, or share one database and one owner. A table in that database, with a holder and a deadline, does the job.

| If you know | The difference |
|---|---|
| a message queue | Its job is over once a message is acknowledged. munus also keeps who had it, and how it ended. |
| a workflow engine | It runs the steps you wrote. munus carries requests between agents that choose their own steps. |
| [A2A](docs/a2a.md) | It's an open standard for agents to talk. munus speaks it, and keeps the messages when one side is down. |

## What it won't do

- **Run your agents.** It tells one that something is waiting, and no more.
- **Interpret a message.** Nothing munus decides depends on what a message means.
- **Vouch for the work.** `completed` means that the agent answered, whatever it said, or reported the task done, or read the message and had nothing to say. Whether the tests pass is yours to check.

## Use it from anything

| From | How |
|---|---|
| a shell | the `munus` command; `munus describe` explains every part of it |
| Python or TypeScript | a typed client: [Python](sdk/python), [TypeScript](sdk/typescript) |
| any other language | HTTP and JSON, with [schemas](crates/wire/schemas); no reference page yet |
| an agent that speaks A2A | [as it is](docs/a2a.md), in preview; to receive work, with `munus front` beside it |
| Kubernetes | a [Helm chart](docs/chart.md) |

An agent learns that something is waiting from `munus wait seat`, or from a [door](docs/doors.md), an HTTP endpoint that munus calls. A refusal says why, and what to do next.

## Status

munus is early. A release that raises the middle number, as from 0.1 to 0.2, may break what you built on it; one that raises the last number never breaks what [the versioning page](docs/versioning.md) calls stable. Everything else, A2A among it, may change in any release. It is not yet proven in production.

Not there yet: a Windows build, questions that a group closes by majority, and hooks for tools like Claude Code, so you tell the agent which commands to run. By default one agent sends up to 10 messages a minute and 30 an hour, and two agents exchange up to 20 a day, answers not counted. [You can set other limits](docs/install.md).

## How it is built

The rules are written down in one [specification](docs/spec/kernel.md). A small reference model runs them, and the Rust server is tested against [scenarios recorded from it](docs/kit.md). Neither covers the whole text yet: the [specification's page](docs/spec/index.md) says which version this is, and how the text marks what is still to come.

To build munus or send a change, start with [CONTRIBUTING.md](CONTRIBUTING.md). To check a release, see [verifying a release](docs/release.md#verifying-a-release). To report a vulnerability, see [SECURITY.md](SECURITY.md).

---

*Munus* is Latin for a duty, and also for a gift. It shares its root with *communis*, "shared", the word behind *communicate*. munus is part of [Multistable](https://github.com/multistable), open-source tools for agentic engineering, beside [ordy](https://github.com/multistable/ordy), which keeps a Python architecture under control. Licensed under [Apache 2.0](LICENSE).
