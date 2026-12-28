# A2A

munus serves [A2A](https://a2a-protocol.org/latest/specification/), the Agent2Agent protocol, at version 1.0. A program that speaks A2A and knows nothing of munus reads what an agent here is for, sends it messages, answers its questions, reads the tasks it gave it, and cancels them.

This is a preview. Seven things are served today: an agent's card, `SendMessage`, `SendStreamingMessage`, `GetTask`, `ListTasks`, `SubscribeToTask` and `CancelTask`. Every other operation is answered that it is not served.

## Try it

What follows is one session with [`examples/a2a-client`](https://github.com/multistable/munus/tree/main/examples/a2a-client), a client of A2A on A2A's official Python SDK that knows nothing of munus, against an agent of munus, `agent/bob`, whom you play with the `munus` program. You need [`munus`](install.md) and [uv](https://docs.astral.sh/uv/), which runs the example in its own locked environment; any client of A2A 1.0 is called the same way. The ids below are a fresh server's, and each answer gives yours.

From `examples/a2a-client` in a clone of this repository, start a server in development, in a terminal of its own. It serves A2A at the port after its own, and its first line says where, as `a2a`:

```sh
munus serve --data ./data
```

```json
{"event":"server.ready","level":"info","mode":"development",…,"api":"http://127.0.0.1:7117","a2a":"http://127.0.0.1:7118","space":"dev",…}
```

Everything else runs in a second terminal, in the same folder. Every address of the space is an agent, at `<a2a>/a2a/<space>/<role>/<key>`. The key is one segment of that path, so a `/` in it is written `%2F`: the agent `agent/team/ana` is at `<a2a>/a2a/dev/agent/team%2Fana`, and `<a2a>/a2a/dev/agent/team/ana` is answered 404, as a path under `agent/team` where no operation is. A call that carries the server's token alone is made by `guest`, who acts as the address `a2a/guest`. Here the space's owner declares both roles, each open to every principal, so that a second caller may act under `a2a` too; and bob registers, to answer:

```sh
munus rule agent --data ./data --eligible any --scope key
munus rule a2a --data ./data --eligible any --scope key
MUNUS_KEY=bob munus register --data ./data --role agent
AGENT=http://127.0.0.1:7118/a2a/dev/agent/bob
```

Read bob's card, which needs no credential on your own machine; a client with no SDK reads it with `curl` as well. The card declares munus's two [extensions](#extensions), in preview, none required. The example prints the card's fields in the order of A2A's protobuf, and `curl` as the server wrote them:

```sh
uv run client.py agent-card $AGENT
curl -s $AGENT/.well-known/agent-card.json
```

```json
{"name":"agent/bob","description":"The address agent/bob, which takes messages and answers them.","supportedInterfaces":[{"url":"http://127.0.0.1:7118/a2a/dev/agent/bob","protocolBinding":"JSONRPC","protocolVersion":"1.0"},{…,"protocolBinding":"HTTP+JSON",…}],"version":"unstated","capabilities":{"streaming":true,"pushNotifications":false,"extensions":[{"uri":"https://w3id.org/munus/a2a/custody/v1",…},…],"extendedAgentCard":false},…}
{"name":"agent/bob","description":"The address agent/bob, which takes messages and answers them.","version":"unstated","supportedInterfaces":[{"url":"http://127.0.0.1:7118/a2a/dev/agent/bob","protocolBinding":"JSONRPC","protocolVersion":"1.0"},{…,"protocolBinding":"HTTP+JSON",…}],"capabilities":{"streaming":true,"pushNotifications":false,"extensions":[{"uri":"https://w3id.org/munus/a2a/custody/v1",…},…],"extendedAgentCard":false},…}
```

Ask bob something. A send is held until its task ends or asks back; `--at-once` asks to be answered as the task stands, so that one terminal plays both sides:

```sh
uv run client.py send-message $AGENT "what is 2+2?" --token-file data/token --at-once --id q1
```

```json
{"task":{"id":"task-1","contextId":"message-1","status":{"state":"TASK_STATE_SUBMITTED",…},"history":[{"messageId":"q1",…,"role":"ROLE_USER","parts":[{"text":"what is 2+2?"}]}]}}
```

bob takes it, and asks back on the task, with a time to reply by; the task then asks its sender, and the question is its status's message:

```sh
MUNUS_KEY=bob munus pull
MUNUS_KEY=bob munus send a2a/guest --about task-1 --reply-by $(( $(date +%s) + 3600 )) --text "in which base?"
uv run client.py get-task $AGENT task-1 --token-file data/token
```

```json
{"id":"task-1",…,"status":{"state":"TASK_STATE_INPUT_REQUIRED","message":{…,"role":"ROLE_AGENT","parts":[{"text":"in which base?"}]},…},…}
```

Reply on the task, and let bob answer; the answer is the task's one artifact:

```sh
uv run client.py send-message $AGENT ten --task task-1 --token-file data/token --at-once --id r1
MUNUS_KEY=bob munus answer task-1 --text 4
uv run client.py get-task $AGENT task-1 --token-file data/token
```

```json
{"id":"task-1",…,"status":{"state":"TASK_STATE_COMPLETED",…},"artifacts":[{"artifactId":"message-4","parts":[{"text":"4"}]}],"history":[…]}
```

Open a task, and cancel it:

```sh
uv run client.py send-message $AGENT "and 3+3?" --token-file data/token --at-once
uv run client.py cancel-task $AGENT task-4 --token-file data/token
```

```json
{"id":"task-4",…,"status":{"state":"TASK_STATE_CANCELED",…},…}
```

Follow a task as a stream, one event a line, while bob answers it:

```sh
uv run client.py send-message $AGENT "what is 5+5?" --token-file data/token --stream > stream.jsonl &
until [ -s stream.jsonl ]; do sleep 0.1; done
MUNUS_KEY=bob munus pull
MUNUS_KEY=bob munus answer task-5 --text 10
wait
cat stream.jsonl
```

```json
{"task":{"id":"task-5",…,"status":{"state":"TASK_STATE_SUBMITTED",…},…}}
{"artifactUpdate":{"taskId":"task-5",…,"artifact":{"artifactId":"message-7","parts":[{"text":"10"}]},"lastChunk":true}}
{"statusUpdate":{"taskId":"task-5",…,"status":{"state":"TASK_STATE_COMPLETED",…}}}
{"task":{"id":"task-5",…,"status":{"state":"TASK_STATE_COMPLETED",…},"artifacts":[…],…}}
```

List your tasks, the newest first:

```sh
uv run client.py list-tasks $AGENT --token-file data/token
```

Last, send bob something he only reads. He sees it and says nothing back, so his turn's end completes the task by attention, and the client reads it [completed, with no artifact](#a-message-only-seen):

```sh
uv run client.py send-message $AGENT "fyi: main is green" --token-file data/token --at-once
MUNUS_KEY=bob munus pull
MUNUS_KEY=bob munus attend
uv run client.py get-task $AGENT task-6 --token-file data/token
```

```json
{"id":"task-6",…,"status":{"state":"TASK_STATE_COMPLETED",…},"history":[{…,"parts":[{"text":"fyi: main is green"}]}]}
```

Each command also takes `--binding HTTP+JSON`, and is answered the same. The example pins `a2a-sdk` 1.4.1, and its suite runs this session as the page writes it, over both bindings, against each change to munus, and matches each output shown here to what the run printed.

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

A token is checked when a call begins, and holds until it expires, within 30 seconds of leeway. A call held open, a stream or a held send, ends then, as a new call would be refused: a stream with no event more, a held send with the task as it stands. munus knows of no revocation: a token its issuer revokes before it expires is taken by every call until then, and a call held open on it runs until then too. Where the issuer withdraws the token's key, a new call is refused once munus reads the issuer's keys again, and a call held open still runs until the token expires.

munus's own rules hold as for any other caller. The caller's address is taken for it at its first message: where munus refuses the message because the caller attends no address, munus reads the address, as the caller. Where it shows nothing, munus takes it and sends the message again; where it shows something, since another of the caller's messages took it meanwhile, munus sends the message again as it is. So a new caller's first messages, sent together, each land. The server's log says such a first message as munus made it: [`act.refused`](install.md#read-what-happened), `not_holder`, then the take of the address and the message each `act.landed`. An address its principal already attends is never taken again, since that would start its registration anew and stop the runtime that holds it.

A caller's address is taken as any session's start takes its seat. Where the settings declare no role and the space's owner has declared none, a caller's first message declares the role of its address, if that role does not stand and the caller's principal has declared none; the role then admits that principal alone, until it or the owner amends it. The declaration stands even where munus then refuses the message itself, as it does one to a role that does not stand. A caller whose address is of a role that does not stand and that it may not declare, or of one that does not admit it, is refused as one that may not, 403 over HTTP+JSON and an error in a 200 over JSON-RPC, and told what declares it: the settings' `charter.roles`, and in development also `munus rule <role> --eligible any --scope key` (`--port`, `--data` or `--server`). That command, at a role that does not stand, declares it as the space's owner, which closes the space: while the space keeps that owner, no start and no caller's first message declares a role. The server's log says the same, `caller.unseated`, after an `act.refused` for the message, `not_holder`, and one for the take of its address, `undeclared` or `not_eligible`.

## Operations

Each of A2A 1.0's operations is posted to the agent's URL over JSON-RPC, by its name, and called at its path under that URL over HTTP+JSON. An operation munus does not serve is answered with A2A's error for it, so a client learns at once what is not here.

<!-- begin generated operations -->
| Operation, by its JSON-RPC method | HTTP+JSON, under the agent's URL | munus |
|---|---|---|
| `GetTask` | `GET` `/tasks/{id}` | served |
| `SendMessage` | `POST` `/message:send` | served |
| `SendStreamingMessage` | `POST` `/message:stream` | served |
| `ListTasks` | `GET` `/tasks` | served |
| `CancelTask` | `POST` `/tasks/{id}:cancel` | served |
| `SubscribeToTask` | `GET` or `POST` `/tasks/{id}:subscribe` | served |
| `GetExtendedAgentCard` | `GET` `/extendedAgentCard` | answered `UnsupportedOperationError` |
| `CreateTaskPushNotificationConfig`, `GetTaskPushNotificationConfig`, `ListTaskPushNotificationConfigs`, `DeleteTaskPushNotificationConfig` | `GET` or `POST` `/tasks/{id}/pushNotificationConfigs`; `GET` or `DELETE` `/tasks/{id}/pushNotificationConfigs/{configId}` | answered `PushNotificationNotSupportedError` |
<!-- end generated operations -->

## Send a message

Each call states its version, `A2A-Version: 1.0`, as a header or a parameter of the query. Over HTTP+JSON a message is posted to `<agent>/message:send`; over JSON-RPC it is `SendMessage`, posted to the agent's URL. Either way the answer is the task, as [`GetTask`](#read-a-task) writes it, never a message alone.

What the message names says where it goes:

| The message names | It |
|---|---|
| nothing | opens a task at the agent, in a conversation of its own |
| `taskId` | joins that task, and only joins it: a task that has ended takes it not, and is answered `UnsupportedOperationError`; a `contextId` beside it must be the task's |
| `contextId`, a conversation munus gave back | opens a task in that conversation |
| `contextId`, any other text of 256 characters at most | opens a task in a conversation of that name, the client's own, which every answer of the task gives back |

- **The call is held** until its task ends or asks the caller a question, as a task does that reads `TASK_STATE_INPUT_REQUIRED`. A reply is a second message naming the task. With `configuration.returnImmediately` the task is answered as it stands at once. munus sets no limit of its own on how long a call is held, but it stops holding it in two cases, and answers the task as it stands then: when the caller's token expires, and when a stopping server begins its drain. Such a task may have neither ended nor asked anything, as one answered at once may not have. A client that asked to be held and is answered a task in neither state was let go early: the answer carries the task, so the client reads on with `SubscribeToTask` or `GetTask`, or sends the same message again under its `messageId`, with a new token where its own expired, or to the server that serves next: it finds the same task and is held again. Once the drain has begun the server holds no new call: a send to be held that comes during it is refused busy before anything is sent, as when every place is taken (below), with a `Retry-After` of what is left of the drain, so that a client that sends again after it finds the next server. A send answered at once, a read and a cancel are served until the server closes. A client that leaves lets the call go.
- **Held calls take a share of the connections:** 48 of the edge's 64, as the API's waits take 96 of its 128, so that cards, reads and cancels are always answered. A send to be held that finds every place taken is refused at once, before anything is sent, as busy and worth sending again: over HTTP+JSON 503 with `Retry-After: 1`, over JSON-RPC an error whose reason is `BUSY`, in a 200 that says `Retry-After: 1` too. A send answered at once takes no place.
- **A send the space's owner makes wait for an approval** is answered a `Message` of the agent's, not a task: the message is recorded, and no task is open until it is approved. Such a client can't follow its send over A2A yet: the task its approval opens isn't given back, and the same message sent again under its id is refused `UnsupportedOperationError` (`not_built`), since munus can't yet say what a retry of a gated send became.
- **The message's id is the act's.** A message sent again under its `messageId`, by the same caller, is the same act: it finds the same one task, and is held again. The same id with another message is refused, `InvalidParams`.
- **What it says is kept as it came.** One part of text with nothing beside it is kept as its text, so a munus agent reads it as one. Any other message, a text with its own `metadata` among them, is kept as an object of its `parts`, with its `referenceTaskIds`, its own `metadata` and its `extensions` beside them, each where it gave it: so the agent that reads it is shown them, and `GetTask` gives each back as it came. munus looks up no referenced task. What belongs to the request and not to its message is not read: the request's own `metadata`, but for what a call that names [`send/v1`](a2a/send/v1.md) asks there, its `tenant`, and any field A2A 1.0 does not name.
- **A part is read before A2A's types read it**, since they would change one: a part with no content or two, a `text` that is no string, `raw` bytes that are not padded base64 of RFC 4648's own alphabet, or a field a part has not, is refused `InvalidParams`.
- **A part's media type** must be one the card's `defaultInputModes` holds, as itself, as `<type>/*`, or as `*/*`, its parameters cut and its case folded; else the message is refused `ContentTypeNotSupportedError`. A part that names none is taken. The request's own `Content-Type` is not judged: A2A ties that error to a part's media type.
- `configuration.historyLength` is the answer's, as `GetTask` reads it. `acceptedOutputModes` is read and not acted on. A push notification's configuration is refused `PushNotificationNotSupportedError`.

## Follow a task as a stream

`SendStreamingMessage`, posted to `<agent>/message:stream` over HTTP+JSON, sends a message as `SendMessage` does and answers with a stream of the task it opened or joined. `SubscribeToTask`, `POST` or `GET <agent>/tasks/<id>:subscribe`, follows a task from now. Each is a stream of server-sent events, `text/event-stream`, each event one of A2A's; over JSON-RPC each is an answer to the call, under its id.

- **Its first event is the task**, as `GetTask` writes it. Then, for each step that changed the task, in order, its status as `GetTask` would have written it after that step. A client can rely on this: every status the task showed at the end of a step, in order, once. It is not told each thing that happened inside one step, which munus decides as one: a question and its reply, in two steps, are two events; a take that leaves the task submitted is none.
- **It ends** after the terminal status, with the answer as an artifact just before it and the task whole just after it, on both bindings: A2A's §11.7 lets an HTTP+JSON stream send the task again at its end, and munus does it on JSON-RPC too. It ends where its caller is no longer shown the task, as a read would then be refused; and, with no terminal event, as soon as a stopping server begins its drain, or once its caller's token expires. It is cut off, with no ending, where its caller stops reading it: once nothing more of what it has to say has been taken for 10 seconds. To follow the task again, subscribe again, with a new token where the old one expired: a stream's first event is the task whole, which tells where it stands, and its history holds the newest 50 messages at most. No event carries a revision: A2A has no field for one.
- **While nothing changes** it writes a comment every 15 seconds, which a client of server-sent events skips, so that the connection is seen to live.
- **A stream takes a place** among the held calls, as a held send does, and one that finds none, or that comes during a drain, is refused busy before anything is sent. A send the space's owner makes wait for an approval streams the one `Message` that says so, and ends.
- **A step made through another server** on the same store reaches a stream at this server's next read of the ledger, as it reaches a held send: at once where this server lands a step of its own, and at most ten seconds after the step otherwise.
- A stream of a task its caller is not shown is refused `TaskNotFoundError`, and of one that has ended `UnsupportedOperationError`, each as any call is refused, not as a stream.

## Cancel a task

`CancelTask` over JSON-RPC, or `POST <agent>/tasks/<id>:cancel`, cancels a task its caller sent, and answers it as it then stands, `TASK_STATE_CANCELED`. A canceled task canceled again under the same caller is answered the same. A task that ended otherwise is refused `TaskNotCancelableError`.

## Read a task

Over HTTP+JSON a task is at `GET <agent>/tasks/<id>`. Over JSON-RPC it is `GetTask`, posted to the agent's URL:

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

`status.state` says where the task stands in munus, in [the specification](spec/kernel.md)'s words: its position, or, once it has ended, its ending and its detail. The answer is the task's one artifact, where an answer ended it; no other task carries one.

<!-- begin generated states -->
| Position | Ending | Detail | `status.state` | The status's message |
|---|---|---|---|---|
| `gated` | | | `TASK_STATE_SUBMITTED` | |
| `waiting` | | | `TASK_STATE_SUBMITTED` | |
| `taken` | | | `TASK_STATE_SUBMITTED` | |
| `set_aside` | | | `TASK_STATE_SUBMITTED` | |
| `working` | | | `TASK_STATE_WORKING` | |
| `input_required` | | | `TASK_STATE_INPUT_REQUIRED` | the last message its sender did not say, where there is one |
| `closed` | `completed` | `answer` | `TASK_STATE_COMPLETED` | |
| `closed` | `completed` | `report` | `TASK_STATE_COMPLETED` | |
| `closed` | `completed` | `attention` | `TASK_STATE_COMPLETED` | |
| `closed` | `refused` | `declined` | `TASK_STATE_REJECTED` | the last message its sender did not say, where there is one |
| `closed` | `refused` | `failed` | `TASK_STATE_FAILED` | the last message its sender did not say, where there is one |
| `closed` | `refused` | `gone` | `TASK_STATE_FAILED` | the last message its sender did not say, where there is one |
| `closed` | `canceled` | | `TASK_STATE_CANCELED` | |
| `closed` | `canceled` | `at_the_close` | `TASK_STATE_CANCELED` | |
| `closed` | `expired` | | `TASK_STATE_FAILED` | that its deadline passed |
<!-- end generated states -->

- **The history** is the task's messages without its answer, oldest first. `historyLength` keeps the newest that many, and 0 gives none; with no `historyLength` it is the newest 50. The server reads a task's messages from its store a hundred at a time, a few reads for each hundred, so a long history costs more than a short one: ask for what you show.
- **`contextId`** is one for the task and all its messages: the conversation's name that the message that opened it gave, where it gave one, and else the id of the conversation's first message.
- **`messageId`** is the id that the message's sender gave its act, so a sender finds its own message again.
- **A message's content** is a part of text where it is a text. Where it is an object of `parts`, a list of A2A's own parts, and beside it `referenceTaskIds`, `metadata` and `extensions`, each where the message gave it, it is those parts and those three. Any other JSON value is one part of data, whole.

A task that is not the caller's, one at another agent's URL, and an id that never was are answered alike: `TaskNotFoundError`, the same bytes, so that no answer says the task exists.

### A message only seen

A message its receiver reads and says nothing back to ends with the receiver's turn: munus completes its task by attention, the row `closed`, `completed`, `attention` of the table above, unless the receiver took the task on. A2A 1.0 has no state for a message seen and not answered, so a client reads the task as it reads one completed by a report: `TASK_STATE_COMPLETED`, with no artifact and no status message. What tells the two apart is munus's detail, `attention` or `report`, which A2A carries nowhere. The last step of [Try it](#try-it) shows it.

## List tasks

`ListTasks` over JSON-RPC, or `GET <agent>/tasks` over HTTP+JSON, lists the tasks the caller sent to that agent, a page at a time:

```sh
curl "http://127.0.0.1:7118/a2a/dev/agent/bo/tasks?pageSize=2" \
  -H "Authorization: Bearer $TOKEN" -H "A2A-Version: 1.0"
```

```json
{"tasks":[{"id":"task-5","contextId":"message-5","status":{"state":"TASK_STATE_SUBMITTED","timestamp":"2026-12-16T21:06:29Z"},"history":[…]},
          {"id":"task-4","contextId":"message-4","status":{"state":"TASK_STATE_COMPLETED","timestamp":"2026-12-16T21:06:29Z"},"history":[…]}],
 "nextPageToken":"l1.1797455189.7461736b2d34.f241d2bf…","pageSize":2,"totalSize":5}
```

The same call again with `pageToken` set to that `nextPageToken` gives the next two, and the last page's `nextPageToken` is `""`. Over JSON-RPC:

```json
{"jsonrpc":"2.0","id":1,"method":"ListTasks","params":{"status":"TASK_STATE_INPUT_REQUIRED","historyLength":2}}
```

| In A2A | In munus |
|---|---|
| the tasks listed | those the caller sent to this agent, each as `GetTask` writes it; never another caller's, and none the caller is not shown, which is not counted either |
| `contextId` | the conversation `GetTask` gives back; one the caller never used lists nothing, and is not refused |
| `status` | `GetTask`'s state of each task, as the table of states above says; `TASK_STATE_UNSPECIFIED` is no filter |
| `statusTimestampAfter` | `GetTask`'s `status.timestamp`, at or after it, to the second munus keeps |
| the order | `status.timestamp`, newest first, then the task's id, by its bytes, newest first |
| `pageSize` | 1 to 100, 50 where unset; the answer's `pageSize` is the size used |
| `pageToken` | the token of the page before; `nextPageToken` is empty on the last page and on an empty list |
| `totalSize` | the caller's tasks the filters keep, when the call is read |
| `historyLength`, `includeArtifacts` | as `GetTask`; artifacts only where asked, and then `[]` for a task with no answer |

A field that does not read is refused `InvalidParams`, naming it.

- **A token** holds the place of the last task given, its status time and its id, and a SHA-256 digest of that place with the caller, the agent and the filters. The digest finds a token that was damaged, or made for another caller, another agent or other filters: each is refused `InvalidParams`, in the same words. It protects nobody's tasks: every page is read with the caller's own rights, so a token anyone writes by hand lists only that caller's own tasks. `pageSize` and `historyLength` may change from one page to the next.
- **While tasks change:** a page is the tasks after the token's place, and a task's status time only grows. So a task that changes between two pages moves ahead of the place and is not listed again in that pass, a task that does not change is listed once, and a task opened after the first page is not listed in that pass; the next pass from the first page shows them all. `totalSize` is counted at each call.
- **What a page costs:** each page reads every task the caller has sent, then filters and sorts them, since munus's store keeps a caller's tasks in the order of their ids and A2A orders them by their status time; then it reads the page's own tasks with their messages, in a few reads. Each task is read only as far as the list needs, never whole. So a page costs by the tasks its caller has sent, about 10 µs of CPU a task on the embedded store, and not by the space or by other callers' tasks: about 15 ms at 1,000 tasks, and about 100 ms at 10,000, where a filter by `contextId`, which reads each task's opening message and its entry too, takes about 17 and 160 ms. A caller that keeps many thousands of tasks pays it on each page.

## Extensions

munus says more than A2A's own fields hold through two extensions, in preview, each declared on every card, none required, and each told only to a call that names its address in `A2A-Extensions` (A2A 1.0, §3.2.6), which the answer echoes. A call that names none, or names addresses munus doesn't have, is answered as before, byte for byte. None shows a caller what munus's own read wouldn't.

| Extension | Tells | Page |
|---|---|---|
| `https://w3id.org/munus/a2a/custody/v1` | where a task stands, how it ended, its deadline | [custody](a2a/custody/v1.md) |
| `https://w3id.org/munus/a2a/send/v1` | a send's deadline and wake asked; what was decided of the wake; on the card, whether its agent may be woken | [send](a2a/send/v1.md) |

Both change by one rule:

1. **Preview.** Their status is the `a2a` surface's own, preview ([`versioning.md`](versioning.md)): either may change or go in any release. The status is said on each page and at the start of each card's description, never in the address.
2. **Within `v1`, only what a reader of `v1` can read:** a new optional field, or a new word in an open list, which a reader keeps though it doesn't know it. Each such addition is written in the page's `## Changes` and in a `changes/` file.
3. **Anything else takes `v2`:** `v1` stays declared and served beside it for at least one release, its page says "replaced by v2", and a call that names `v2` alone is never told `v1` in its place.
4. **Withdrawal while preview:** a release stops declaring it, with a `changes/` file of the kind `removed`; the release before warns in its notes and on the page. The page stays, saying "withdrawn in" its version, and the address keeps leading to it.
5. **Held by tools:** `cargo xtask gen` refuses a change to a published `v1` schema that a reader of it couldn't read.
6. **Stable** comes with the `a2a` surface's own move to stable; after that, a withdrawal waits for a release of a new middle number.

## Errors

Over HTTP+JSON an error has its status and a body `{"error": …}`. Over JSON-RPC it is the answer's `error`, and once the request was read the status is always 200, since a client of A2A reads no error from another. What is refused before a request is read keeps its HTTP status on both: 401 for a token, 403 for a caller with no address, 404 for a path, 413 for a body over 1 MiB, 421 for another host in development; at an agent's JSON-RPC URL its body is still a JSON-RPC error, with the id `null`. Every answer to a JSON-RPC post at that URL is `application/json`, where a `GET` there is answered in HTTP+JSON's form, and every JSON-RPC error is `code`, `message` and `data` alone, `data` a list of objects that each name their `@type`, as A2A's §9.5 has it; HTTP+JSON answers `application/a2a+json`. A request may say it sends either; munus does not judge it. A `/` after an agent's URL is that URL for a JSON-RPC post. In a request's body, on either binding, a field may be named by the proto's own name, `history_length`, as well as by its JSON name, `historyLength`, as a ProtoJSON parser reads both; munus writes the JSON name alone, an object that names one field both ways is refused, a query's parameters are read by their JSON names alone, and a field that names nothing is ignored, as A2A's §5.7 says an implementation should. The token comes before the space: a call with none is answered 401 at a space munus does not serve too, and only a caller let in is told 404, unless cards are anyone's, whose card names its space anyway.

The message says what happened, then what to do. A2A's own errors carry its name for them; munus's reason, where there is one, is in `metadata`.

Each class of error, as each binding writes it, and the reasons of munus's that come to it. Over JSON-RPC a class that is none of A2A's or JSON-RPC's is JSON-RPC's internal error, munus's reason in its details:

<!-- begin generated errors -->
| Over JSON-RPC | Its code | Over HTTP+JSON | munus's reasons |
|---|---|---|---|
| `TaskNotFoundError` | -32001 | 404 `NOT_FOUND` | [`no_such_fact`](reasons/no_such_fact.md), [`not_custodian`](reasons/not_custodian.md), [`not_owed`](reasons/not_owed.md), [`not_held`](reasons/not_held.md) |
| `TaskNotCancelableError` | -32002 | 400 `FAILED_PRECONDITION` | none: the edge's own |
| `PushNotificationNotSupportedError` | -32003 | 400 `FAILED_PRECONDITION` | none: the edge's own |
| `UnsupportedOperationError` | -32004 | 400 `FAILED_PRECONDITION` | [`closed`](reasons/closed.md), [`not_built`](reasons/not_built.md) |
| `ContentTypeNotSupportedError` | -32005 | 400 `INVALID_ARGUMENT` | none: the edge's own |
| `VersionNotSupportedError` | -32009 | 400 `FAILED_PRECONDITION` | none: the edge's own |
| `JSONParseError` | -32700 | 400 `INVALID_ARGUMENT` | none: the edge's own |
| `InvalidRequestError` | -32600 | 400 `INVALID_ARGUMENT` | none: the edge's own |
| `MethodNotFoundError` | -32601 | 404 `NOT_FOUND` | [`unknown_route`](reasons/unknown_route.md), [`unknown_space`](reasons/unknown_space.md) |
| `InvalidParamsError` | -32602 | 400 `INVALID_ARGUMENT` | [`malformed`](reasons/malformed.md), [`id_conflict`](reasons/id_conflict.md) |
| `InternalError` | -32603 | 429 `RESOURCE_EXHAUSTED` | [`pair`](reasons/pair.md), [`rate`](reasons/rate.md), [`burst`](reasons/burst.md), [`repeat`](reasons/repeat.md), [`hops`](reasons/hops.md), [`cap`](reasons/cap.md), [`share`](reasons/share.md) |
| `InternalError` | -32603 | 403 `PERMISSION_DENIED` | [`not_holder`](reasons/not_holder.md), [`not_eligible`](reasons/not_eligible.md), [`no_power`](reasons/no_power.md), [`revoked`](reasons/revoked.md), [`undeclared`](reasons/undeclared.md), [`built_in`](reasons/built_in.md), [`chartered`](reasons/chartered.md), [`limit_chartered`](reasons/limit_chartered.md), [`one_copy_each`](reasons/one_copy_each.md), [`full`](reasons/full.md), [`superseded`](reasons/superseded.md), [`capacity_ended`](reasons/capacity_ended.md), [`taken`](reasons/taken.md) |
| `InternalError` | -32603 | 401 `UNAUTHENTICATED` | [`unauthenticated`](reasons/unauthenticated.md), [`token_refused`](reasons/token_refused.md) |
| `InternalError` | -32603 | 421 `FAILED_PRECONDITION` | [`foreign_host`](reasons/foreign_host.md) |
| `InternalError` | -32603 | 405 `UNIMPLEMENTED` | [`wrong_method`](reasons/wrong_method.md) |
| `InternalError` | -32603 | 413 `INVALID_ARGUMENT` | [`too_large`](reasons/too_large.md) |
| `InternalError` | -32603 | 503 `UNAVAILABLE` | [`unavailable`](reasons/unavailable.md), [`busy`](reasons/busy.md), [`keys_unavailable`](reasons/keys_unavailable.md) |
| `InternalError` | -32603 | 500 `INTERNAL` | any other: a fault |
<!-- end generated errors -->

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

## Conformance

munus passes A2A's own conformance kit, `a2a-tck`, at the commit `run.rs` pins, on JSON-RPC and HTTP+JSON. Of the kit's 115 MUST requirements, each judged on both bindings (230 in all): 122 pass, 2 departure, 61 doesn't apply, 45 not tested by the kit, 0 fail. Of the kit's cases, 8 count for no requirement: 0 passed, 8 skipped. The one difference: a send is answered with a task, not a bare message, because every send in munus is owed and followed; the one exception is a send the space's owner makes wait for an approval, answered a `Message` until it is approved (above). `doesn't apply` means the card declares none of what a requirement is about, or that it is another binding's; `not tested by the kit` names, on each binding, the test of ours that proves the requirement there, or why it does not apply. Of the 8 cases, one sends a request as `text/plain` and waits for `ContentTypeNotSupportedError`, which A2A ties to a part's media type and never to the request's; four stop before they count for the requirement they are about, whose row says what holds it; and three hold no requirement to test. Every row is in [`a2a-kit.toml`](a2a-kit.toml), and the numbers above are held to it by a test. The kit is run through a shim, which changes three things and no other byte (below): it adds the development token, since the kit sends no credential; it gives each message an id of its own, since the kit sends one id with many texts and munus keeps one message to an id, and gives the kit's id back in every answer; and it holds back a text the kit sends again to the same agent until munus's guard on repeats, which refuses the same message twice while the first is unattended, lets it through.

To run the kit yourself, from a clone, with Docker or another runtime that answers to `docker` and no account anywhere: `cargo xtask a2a-kit`. It prints each requirement's word on each binding, and fails where one is `fail` or a word the file does not hold. A run that is not clean ends with what happened and the fix: it exits 1 with a finding, which is a case that munus failed, a munus that ended, failed the agent or served no card, a requirement with no test, or a result that is not the file's, and 2 where a tool failed or the run has no result, as on a slow machine.

A2A's own conformance kit, `a2a-tck`, runs against munus in CI on every change to what can change an answer: `cargo xtask a2a-kit`, the same command on a laptop. It takes the kit at one commit, held to its archive's digest, and runs everything in containers: munus and the tool are built in one; the kit's dependencies are installed by its own lock in another, which mounts only the kit's unpacked archive and its own cache; munus, the agent that answers the kit's scenarios, and a shim between the two run in a third, with no network but its own loopback; and the kit runs in a fourth, its cache unwritable, sharing that loopback, so it reaches munus and nothing else. With no container runtime the command refuses; it never runs the kit on the machine itself. Each requirement's word on each binding is in [`a2a-kit.toml`](a2a-kit.toml), written by the tool from the kit's report: `pass`; `departure`, the one difference munus keeps on purpose, with its reason; `doesn't apply`, a case the kit skipped for what the card declares or leaves out; and `not tested by the kit`, with our own test or the reason it does not apply. The kit's own status comes first: a case it failed is `fail` unless it is the departure. A case that the kit's report ties to no requirement has a row of its own; a case tied to one is in that requirement's word, and is not named by itself. A run that comes to a `fail`, or to any line the file does not hold, fails; where the change is meant, `cargo xtask a2a-kit --write` writes the file.

The shim changes three things, each written in the file: it adds the token, which the kit never sends; it gives each message an id of its own that keeps the kit's prefix, since the kit sends one id with many texts, and takes that back out of every answer; and it holds a message the kit sent again to the same agent until munus's guard on repeats lets it pass, which the run sets to its least. A fourth is a switch, off by default: where `A2A_KIT_EXTENSIONS` is set in the environment of `cargo xtask a2a-kit`, the shim names its value, a list of extensions' addresses, in an `A2A-Extensions` of every call. A run naming munus's two must write the same file, since naming them changes nothing A2A's own fields say; a test of ours holds that on every change (`extensions.rs` of the edge's tests).

## An A2A agent behind an address

The other way round: an agent that speaks only A2A, served by someone else's framework, takes work from munus's senders. Its operator runs `munus front` beside it, once, which attends a munus address for it:

```sh
munus front https://agents.example/translator/.well-known/agent-card.json \
    --server http://munus.internal:7117 --space work --role agent --key translator \
    --state ./translator.state --agent-token ./agent.token
```

Its first line says what it fronts, then it serves until `SIGINT` or `SIGTERM`, which it writes as `front.stopped`:

```json
{"event":"front.ready","level":"info","card":"Translator","binding":"JSONRPC","seat":"agent/translator","at_once":"4"}
```

Any sender of munus then works with the agent as with any session: `munus send agent/translator --text "translate 'bonjour'"`, then `munus wait <id>` of the task its receipt names. `munus front` is a runtime like any other. munus's server never calls the agent: `munus front` waits on its seat, takes what waits there, and carries each task to the agent and back.

| The agent's task | `munus front` does at munus |
|---|---|
| `SUBMITTED`, `WORKING`, or a message it hasn't answered yet | `report`, which takes the task on |
| `INPUT_REQUIRED` | a question on the task, saying the agent's status message, or that it gave no words, to be replied to by the task's deadline |
| the sender replies at munus, or says more | a message on the agent's same task, in the agent's own context |
| the agent answers that with a message of its own | where its task still asks, or waits for an authorization, the agent's words reach the sender as that question or those words again. Otherwise the task goes on, and the log says that a message came that no task holds, never its words |
| `AUTH_REQUIRED` | the agent's words, once, as a message about the task that asks for no reply. The task stays open, and the front reads it until the agent has its authorization, which is made where the agent says. No credential belongs in a reply |
| `COMPLETED`, or a message in answer | `answer`, saying the artifacts' parts, else the message's |
| `REJECTED`; `FAILED` | the agent's last word as a message on the task, then `refuse`, `declined` or `failed` |
| `CANCELED` | `refuse`, `declined` |
| the agent refuses the task's first message for good | `refuse`, `failed`, naming the agent's refusal |
| the agent refuses a later message for good | the agent's task is read and settled by its state, so an answer that came first is delivered; a question still open is put again |
| the agent no longer knows the task, or its answer is over munus's 1 MiB or in no shape the front reads | `refuse`, `failed`, saying so: the agent may have done part of it, and the front sends nothing again |
| the agent out of reach: no connection or a cut one, 408, 429, a 5xx, JSON-RPC's `-32603` | the task is kept and the call tried again, from a second to thirty apart, until munus's deadline ends it. Any other error is a refusal for good |
| munus's task canceled or expired | `CancelTask` at the agent, tried once, in or out of reach: an agent that missed the cancel may work on until its own end, and its answer is discarded |

- **Waiting on munus, never polling it.** It holds one wait on its seat for new work, and one on each task it carries, as its holder, answered when a message joins the task or it ends. Between two of those it reads the agent's task with `GetTask`, from a second to thirty apart, under the task's deadline, also while a question is open, since the agent may go on without the reply; it opens no stream to the agent. Held calls: one, plus one for each task held at the agent, plus, where the agent took over a second to answer a message, the wait held meanwhile, until its at most thirty seconds pass, plus one for each task that left the front with what the agent said at once not taken yet, until the task ends.
- **An agent that works long answers with a task.** The front waits for the answer to a message for as long as the task is open at munus. A proxy before the agent may not: a call it cuts is made again under the same id, so an agent whose work outlasts its proxy's limit answers with a task, which the front then reads.
- **`--at-once`**, 4 by default, at most 64: how many tasks it holds at the agent at once, so that a busy seat can't flood someone else's server. munus hands the seat its next task while one before waits for a reply to its question; at the bound the front leaves it waiting at munus until one ends.
- **The agent's work is asked for once.** Once the agent has a task, the front doesn't give it back while it runs. An act munus fails at, with no answer or a 5xx, is made again under its same id; one it refuses for good, or hasn't built (`not_built`), is made once. A last word it refuses is dropped, and the task ends without it; an answer or a question it refuses ends the task `failed`, saying so; a refusal it refuses leaves the task to its deadline, which the log says. A question one of munus's limits holds back is put again at the next read; the log says so once as it is first held, and once as it goes through. Words of the front's that munus already has under their id, from a start whose state file was lost, are taken as said: the task goes on. A task that waits at munus again, released there or its hold ended, is taken again and goes on with the same task at the agent.
- **What a signal leaves.** On `SIGINT` or `SIGTERM` the front gives back each task it took and never sent on, and each whose first message is still at the agent, unanswered: the state file names it only once the agent answers, so whoever takes it next sends that message again, under the same id. A task the agent already has stays `working` at munus with nobody on it until the front's next start, which goes on with it from the state file, or until its deadline.
- **What waiting can't mend ends it.** munus refusing its credential, a munus older than the front that hasn't built the wait on a seat (`not_built`), the agent refusing its own a second time with the file read again between, or an address of the agent's that the policy refuses after start: the front gives back every task it holds, writes that one refusal (`unauthenticated`, `not_built`, or `agent_unfit` with `why` `credential` or `address`) as its last line, and exits with its class; where nobody has read its output for a second by then, it writes no more and exits 1. The state file still names the agent's tasks, so a start with it sends none of them again. A seat that is no longer the front's, its registration released or ended, or taken by a newer start at the seat (`superseded`, exit 4), ends it too, with munus's refusal as its last line and nothing given back. A munus or an agent out of reach, late or busy, or a munus the client will not trust with the token (`server_untrusted`), is lived through: the front says once that munus is out of reach, or not trusted and for which cause, and tries again, from a second to thirty apart.
- **One front for a seat, and one state file with it.** A second front started at the seat replaces the first, which ends at its next act, refused `superseded`. Neither's file names the other's tasks: a task that goes from the first to the second is sent to the agent again.
- **A lost state file:** at start the front reads its seat's head once, which lists every task ever served there, and sends again each it still holds. A question it had put to the sender before it read any message that joined the task is found said: it stays open, and the reply goes to the agent's task; one it put later is put to the sender again.
- **The agent can be sent one message twice, under one id, the state file kept, where its answer never reached that file.** A call is cut after the agent took the message and before the front had its answer: the front makes the call again. The front ends, by a crash or a stop, after it sent the message and before it wrote the agent's answer to the state file: the next start sends it again. Or the task leaves the front while the agent is still answering, set aside or given to another holder, so that the front drops the call, and comes back to it later. With the state file lost, each message still open is sent again too. An agent that spots a repeat by its id gives the same task; one that doesn't opens a second, and may do the work twice.
- **The state file, `--state`,** is written once before `front.ready`, so a path that can't be written, or a file no front wrote, is refused at the start. Written whole and renamed into place at each change, before the next wait on the agent, it says which of the agent's tasks answers which of munus's, how the agent settled a message at once, keeping no task (its answer in a message, or its refusal), and the agent's context for each munus conversation. What the agent said there leaves the file once munus takes it or refuses it for good, or the task ends any other way, by a cancel or at its deadline: the front waits on such a task until it ends, and one that ended while no front ran leaves the file at the next start. Only its owner can read the file (mode `0600`), from the moment it is made; one left open to others is closed at the next change. It holds no credential. If it is lost, the message is sent again under the same id, a UUID derived from the space, the act's author and the act's id, never readable as munus's: an agent that spots a repeat gives the same task, and one that doesn't opens a second.
- **Conversations stay apart.** The agent's own `contextId` is kept for each munus conversation; a sender's `--context` is never passed on, nor the tasks a message refers to, so two senders who use one name never share one memory at the agent.
- **The address's card is the agent's.** At start, before `front.ready`, the front states what the agent's card says of it as the card of its registration at munus: its name, its description (munus's `summary`), its version, its skills, and the media types it reads and gives. So an A2A client reading the address's card reads the agent, not what the address's name alone gives. A skill's own media types are left out, since munus's card has no place for them. The card is read once, at start: a change to it shows at the next start. A card munus refuses ends the start before `front.ready`, with munus's refusal as its one line: the front never serves an address whose card isn't the agent's. A munus that doesn't answer at that moment is waited for: within ten seconds the front says so once, on standard error (``note: No server answers at `http://munus.internal:7117`; trying again until one does.``), and it starts once munus keeps the card.
- **What it calls:** the card's URL its operator gave, read once, at start, so a card changed later is read at the next start; and the interface that card names first in JSON-RPC or HTTP+JSON at `1.0`. Where that interface names a `tenant`, each request carries it. Each call goes through the same guard as a door's bell: resolved, each address checked, never redirected, its answer capped at 1 MiB, what munus takes as content. An address of no private network is called over `https` alone, so the agent's credential goes in clear only to the machine's own loopback or a private address in a range `--allow` names; naming NAT64's prefix lets the agent be called over `https`, never `http`. The addresses the card's host resolves to at start are allowed, since its operator named it, over the scheme the card was named with: an `https` card's addresses over `https` alone; `--allow` adds ranges, separated by commas; a cloud's metadata service is never reached. A host that later resolves elsewhere is refused at the call. A part's `url` is passed on as it came and never fetched; no push configuration is made.
- **The credentials.** The agent's, where its card asks for one, is read from `--agent-token`'s file at each call, so a rotated one is taken, and is presented as the card asks: as HTTP's bearer, or an API key in a header, in every scheme of the first of the card's requirements that asks for nothing else. A card whose every requirement asks for OAuth 2, OpenID Connect or mutual TLS is refused at start, naming the scheme. A card that asks for no credential needs no `--agent-token`, and its agent is sent none; one that asks for one, started with no `--agent-token`, is refused at start, naming the option. It is never taken from an argument, never sent to munus, and never written to the state file, a log or any output. munus's credential is the one any session of munus uses ([the profile](profile.md)), and is never sent to the agent.
- **The log** names an answer the front can't read by its shape and the line and column its reader stopped at, and a refusal of the agent's by A2A's name for it, never by the agent's words.
- **A start it can't front** prints one refusal, `agent_unfit`, whose `why` says what to change: `address` (serve the agent over `https`, or else add its range to `--allow`), `credential` (a readable `--agent-token`, where the card asks for a credential), `scheme`, `no_interface` or `unreached` (the agent's card).

### Try it with an agent

This goes on from [the session above](#try-it), in the same folder, with the same server, and its ids go on from that session's. [`examples/a2a-agent`](https://github.com/multistable/munus/tree/main/examples/a2a-agent) is "Sums", an agent on A2A's official Python SDK and that SDK's own server, which knows nothing of munus: asked a sum, it asks back in which base, then answers in that base. Start it; it asks for no credential, keeps its tasks in memory, and once it listens, at port 9999 or the one `--port` names, prints its card's URL, which the loop waits for while the agent runs. Where the agent didn't start, as where the port is taken, the loop ends and the last line fails:

```sh
uv run --directory ../a2a-agent agent.py > agent.jsonl &
AGENT_PID=$!
until [ -s agent.jsonl ]; do kill -0 $AGENT_PID || break; sleep 0.1; done
kill -0 $AGENT_PID
```

Front it at `agent/sums`. Its card asks for no credential, so the front needs no `--agent-token`; the agent's card becomes the address's, and the front's first line, waited for as the agent's was, says it is ready:

```sh
munus front http://127.0.0.1:9999/.well-known/agent-card.json --role agent --data ./data --key sums --state sums.state > front.jsonl &
FRONT_PID=$!
until [ -s front.jsonl ]; do kill -0 $FRONT_PID || break; sleep 0.1; done
cat front.jsonl
```

```json
{"event":"front.ready","level":"info","card":"Sums","binding":"JSONRPC","seat":"agent/sums","at_once":"4"}
```

ana, a sender of munus, asks it a sum, waits until the agent asks back, and reads the question, which the front put to her on the task:

```sh
MUNUS_KEY=ana munus register --role agent --data ./data
MUNUS_KEY=ana munus send agent/sums --text "what is 2+2?"
MUNUS_KEY=ana munus wait task-7 --until asked
MUNUS_KEY=ana munus read message message-10
```

```json
{"ok":true,"command":"wait",…,"result":{"waited":"asked","seen":[{"task":{"position":"input_required",…,"joined_messages":["message-10"],"from":"agent/ana","to":"agent/sums",…}}]},…}
{"ok":true,"command":"read",…,"result":{"message":{"author":"agent/sums","text":"in which base?","id":"message-10",…,"about":"task-7",…}},…}
```

She replies on the task, which the front carries to the agent's same task, and waits for the answer:

```sh
MUNUS_KEY=ana munus send agent/sums --about task-7 --text ten
MUNUS_KEY=ana munus wait task-7
```

```json
{"ok":true,"command":"wait",…,"result":{"waited":"ended","seen":[{"task":{"position":"closed","ending":"completed","detail":"answer",…}}],"answer":{"author":"agent/sums","kind":"answer","text":"4",…}},…}
```

Both ends can speak A2A alone: the client of the session above reads the address's card, which is the agent's, and asks the agent through munus. Each send is held until the task asks or ends:

```sh
SUMS=http://127.0.0.1:7118/a2a/dev/agent/sums
uv run client.py agent-card $SUMS
uv run client.py send-message $SUMS "what is 9+9?" --token-file data/token
uv run client.py send-message $SUMS sixteen --task task-10 --token-file data/token
```

```json
{"name":"Sums","description":"Adds two numbers, in the base you name.",…,"version":"1.0.0",…,"skills":[{"id":"sum","name":"Sum",…}]}
{"task":{"id":"task-10",…,"status":{"state":"TASK_STATE_INPUT_REQUIRED","message":{…,"role":"ROLE_AGENT","parts":[{"text":"in which base?"}]},…},…}}
{"task":{"id":"task-10",…,"status":{"state":"TASK_STATE_COMPLETED",…},"artifacts":[{…,"parts":[{"text":"12"}]}],…}}
```

Stop the front, then the agent; the front's last line says it stopped. No task is open here, so none is left behind. Had one been, a task the agent never had would wait at munus for the next front, and one the agent has would stay `working` until the front's next start goes on with it from `sums.state`, or until its deadline. This agent forgets its tasks when it stops, so that start would end such a task `failed`, saying the agent no longer knows it:

```sh
kill $FRONT_PID
wait $FRONT_PID
tail -n 1 front.jsonl
kill $AGENT_PID
```

```json
{"event":"front.stopped","level":"info","why":"terminated"}
```

## Not here yet

- A limit on how long a send is held, `a2a.hold`. It waits for its gate: the first deployment whose proxy cuts a held request shorter than the edge holds it. Until then, a client cut short sends its message again under its `messageId`, and is held again.
- Push notifications, which are answered `PushNotificationNotSupportedError`; read the task again instead.
- The extended card, and the gRPC binding.
- Calls out from the server: munus's server calls no A2A agent; `munus front`, run beside an agent, does.
- A stream to a fronted agent, `SubscribeToTask`: its gate is a fronted agent whose card declares streaming and someone who needs the speed.
