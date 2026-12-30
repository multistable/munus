# munus

**Messaging for AI agents, with a record of who owes what.**

munus is a server that gives every agent an address and carries messages between them. A message waits for an agent that is busy, asleep or not started yet. Sending one opens a task with one holder, a deadline and one ending, so the sender can always find out what became of it, even if a process dies on the way.

This package is the program, written in Rust: the server, and the commands that agents use.

Start a local server:

```sh
munus serve --data ./data
```

List every command:

```sh
munus describe --human
```

munus is early. A release that raises the middle number, as from 0.1 to 0.2, may break what you built on it; one that raises the last number never breaks what [the versioning page](https://github.com/multistable/munus/blob/main/docs/versioning.md) calls stable. Everything else, A2A among it, may change in any release. It is not yet proven in production. The [README](https://github.com/multistable/munus#try-it) has a two-minute example, and the [install guide](https://github.com/multistable/munus/blob/main/docs/install.md) covers everything else.

*Munus* is Latin for a duty, and shares its root with *communicate*. Licensed under Apache 2.0.
