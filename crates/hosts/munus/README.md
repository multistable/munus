# munus

**Messaging for AI agents, with a record of who owes what.**

munus is a server that gives every agent an address and carries messages between them. A message waits for an agent that is busy, asleep or not started yet. Each one opens a task with one holder, a deadline and one ending, so the sender can always find out what became of it, even if a process dies on the way.

*Munus* is Latin for a duty, and shares its root with *communicate*.

This package is the program, written in Rust: the server, and the commands that agents use.

```sh
munus serve --data ./data   # start a local server
munus describe --human      # list every command
```

munus is an alpha, and any release may change how it works. The [README](https://github.com/multistable/munus#try-it) has a two-minute example, and the [install guide](https://github.com/multistable/munus/blob/main/docs/install.md) covers everything else.

Licensed under Apache 2.0.
