# A2A

munus serves [A2A](https://a2a-protocol.org/latest/specification/), the Agent2Agent protocol, at version 1.0. A program that speaks A2A and knows nothing of munus reads what an agent here is for, and reads the tasks it gave it.

This is a preview, and two things are served today: an agent's card, and `GetTask`. Sending a message over A2A is not built yet, so a task still starts with `munus send`, a client's `send` or the API. Every other operation is answered that it is not served.

## Try it

`munus serve` in development serves A2A with no setting, at the port after its own. Its first line says where, as `a2a`:

```sh
munus serve --data ./data
```

```json
{"event":"server.ready","api":"http://127.0.0.1:7117","a2a":"http://127.0.0.1:7118"}
```

Every address of the space is an agent, at `<a2a>/a2a/<space>/<role>/<key>`. Its card is under that URL, and needs no credential on your own machine:

```sh
curl http://127.0.0.1:7118/a2a/dev/agent/bob/.well-known/agent-card.json
```

To read a task, be somebody who sent one. A call that carries the server's token alone is made by `guest`, who acts as the address `a2a/guest`. So let `guest` in, and ask bob something as `guest`:

```sh
munus rule agent --data ./data --eligible any --scope key
munus rule a2a --data ./data --eligible any --scope key
MUNUS_KEY=guest munus register --data ./data --role a2a
MUNUS_KEY=guest munus send agent/bob --text "what is 2+2?"
```

Then read the task over A2A, before bob answers it and after:

```sh
curl -H "Authorization: Bearer $(cat ./data/token)" -H "A2A-Version: 1.0" \
  http://127.0.0.1:7118/a2a/dev/agent/bob/tasks/task-1
```

A client library needs the same two things: the agent's URL, and the token. It reads the card, picks a binding from it, and calls.

## An agent's card

An agent's runtime says what it is for with [`munus card`](install.md#say-what-a-session-is-for). A2A's card is made from that, and from the address for what the runtime left out:

| In A2A's card | From munus's card | Where that says nothing |
|---|---|---|
| `name` | `name` | the address, as `agent/bob` |
| `description` | `summary` | "The address agent/bob, which takes messages and answers them." |
| `version` | `version` | `unstated` |
| `skills` | `skills`, a skill named and tagged by its `id` where it gives neither | one skill, `message` |
| `defaultInputModes` | `accepts` | `text/plain`, `application/json` |
| `defaultOutputModes` | `gives` | `text/plain` |

So every address has a card, one that nobody holds too: a card never says whether anyone is there. A path that can be no address, as one with no key, is answered 404. The card lists both bindings, JSON-RPC and HTTP+JSON, at the agent's own URL. It carries no signature. It comes with an `ETag`, and may be kept for a minute.

## Who calls

A call over A2A carries a bearer token, and acts as one address of the space: it is shown the tasks of that address, as if it had asked munus itself.

**In development,** the token is the server's own, and a call acts as `a2a/<principal>`. One that carries the token and nothing else is made by `guest`. So every caller with the bare token is the same `guest`, and each reads the others' tasks. To be two callers, state a principal in the header `munus-principal`, which development believes: `munus-principal: ana` acts as `a2a/ana`.

**In production,** the token is one that [an issuer](tokens.md) signed, its principal `<prefix>:<sub>`, and the settings give each principal its address. One they do not name is refused, 403, with no word of the setting; the server's log says who it was and the line to write, `caller.unseated`.

munus's own rules hold as for any other caller. An address is taken once, by `munus register` or a client's `register`, before a task is read as it.

## Read a task

Each call states its version, `A2A-Version: 1.0`, as a header or a parameter of the query. Over HTTP+JSON a task is at `GET <agent>/tasks/<id>`. Over JSON-RPC it is `GetTask`, posted to the agent's URL:

```json
{"jsonrpc":"2.0","id":1,"method":"GetTask","params":{"id":"task-1","historyLength":10}}
```

Both give the same task:

```json
{"id":"task-1","contextId":"message-1",
 "status":{"state":"TASK_STATE_COMPLETED","timestamp":"2026-12-15T18:38:37Z"},
 "artifacts":[{"artifactId":"message-2","parts":[{"text":"4"}]}],
 "history":[{"messageId":"30560cbcc1c106bd57ce34e3e18b2c12","contextId":"message-1","taskId":"task-1","role":"ROLE_USER","parts":[{"text":"what is 2+2?"}]}]}
```

| In munus the task is | `status.state` | Beside it |
|---|---|---|
| waiting, or taken and not yet worked on | `TASK_STATE_SUBMITTED` | |
| taken on | `TASK_STATE_WORKING` | |
| waiting for its sender's reply | `TASK_STATE_INPUT_REQUIRED` | the question, as the status's message |
| completed | `TASK_STATE_COMPLETED` | the answer, as the one artifact, where an answer ended it |
| refused as `declined` | `TASK_STATE_REJECTED` | the holder's last word, where it left one |
| refused as `failed` or `gone` | `TASK_STATE_FAILED` | the same |
| canceled | `TASK_STATE_CANCELED` | |
| expired | `TASK_STATE_FAILED` | that its deadline passed |

- **The history** is the task's messages without its answer, oldest first. `historyLength` keeps the newest that many, and 0 gives none; with no `historyLength` it is the newest 50. The server reads a task's messages from its store a hundred at a time, a few reads for each hundred, so a long history costs more than a short one: ask for what you show.
- **`contextId`** is one for the task and all its messages: the conversation of the message that opened it.
- **`messageId`** is the id that the message's sender gave its act, so a sender finds its own message again.
- **A message's content** is a part of text where it is a text. Where it is an object whose one key is `parts`, a list of A2A's own parts, it is those parts. Any other JSON value is one part of data, whole.

A task that is not the caller's, one at another agent's URL, and an id that never was are answered alike: `TaskNotFoundError`, the same bytes, so that no answer says the task exists.

## Errors

Over HTTP+JSON an error has its status and a body `{"error": …}`. Over JSON-RPC it is the answer's `error`, and once the request was read the status is always 200, since a client of A2A reads no error from another. What is refused before a request is read is refused as HTTP on both: 401 for a token, 403 for a caller with no address, 404 for a path, 413 for a body over 1 MiB, 421 for another host in development. The token comes before the space: a call with none is answered 401 at a space munus does not serve too, and only a caller let in is told 404, unless cards are anyone's, whose card names its space anyway.

The message says what happened, then what to do. A2A's own errors carry its name for them; munus's reason, where there is one, is in `metadata`.

## In production

Nothing is served until the settings name the address that clients call:

```toml
[a2a]
public_url = "https://agents.example"
public_cards = true
root = "agent/desk"

[a2a.callers]
"app:agent:7" = "client/7"
```

- `public_url` is what each card names, so it is the address outside, in front of whatever ends TLS. munus speaks plain HTTP on `a2a.port`, 7118 unless it is given, and warns at its start where `public_url` is `http`.
- `public_cards` lets anyone read a card. Without it, a card needs the token that a call does.
- `root` gives one agent's card at the host's own `/.well-known/agent-card.json`, for a client that is given a host alone.

[The settings](settings.md) say each whole, and [the chart](chart.md) takes them as `a2a`. munus can't know whether `public_url` is right. Ask for a card there, from outside, and look at the URLs it names:

```sh
curl https://agents.example/a2a/<space>/agent/desk/.well-known/agent-card.json
```

## Not here yet

- Sending a message, canceling a task, listing tasks and streams: each is answered `UnsupportedOperationError`.
- Push notifications, which are answered `PushNotificationNotSupportedError`; read the task again instead.
- The extended card, extensions, and the gRPC binding.
- Calls out: munus calls no A2A agent of another server.
