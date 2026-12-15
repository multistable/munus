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

munus is an alpha, and any release may change how it works. The [README](https://github.com/multistable/munus#try-it) has a two-minute example, and the [install guide](https://github.com/multistable/munus/blob/main/docs/install.md) covers everything else.

*Munus* is Latin for a duty, and shares its root with *communicate*. Licensed under Apache 2.0.
