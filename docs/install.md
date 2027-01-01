# Installing and running munus

The current release is `0.2.0`. munus is early: a release that raises the middle number may break what you built on it, and one that raises the last number never breaks a stable surface ([versioning](versioning.md)). This page says how to install it and what it runs today, and no more. Until the release is published, none of these commands finds it.

## Install

The program is one binary, `munus`, built for macOS (arm64 and x64) and for Linux (arm64 and x64, linked statically, so one binary runs with glibc and with musl). Windows is not built. Each channel installs the same program ([what a release holds](release.md)):

```sh
cargo install munus
uvx munus describe
npx @munus/munus describe
```

The first builds it from source, from crates.io. The second runs it once, from PyPI; `uv tool install munus` keeps it. The third runs it once, from npm; `npm install --global @munus/munus` keeps it.

Each command takes the newest release, but `uvx` runs the munus it already has, one that `uv tool install` keeps or one in its cache, where there is one; `uvx munus@latest` asks for the newest. A munus that `uv tool install munus` already keeps is moved by `uv tool upgrade munus`, since that install line leaves it as it is; one kept at a named version stays at it until `uv tool install` names another. To install one release, name it: `cargo install munus --version 0.2.0`, `uvx munus@0.2.0`, `npx @munus/munus@0.2.0`. A pre-release is installed by naming its version, and PyPI spells a pre-release its own way, as `0.1.0a13` for `0.1.0-alpha.13`; the program is the same. `npm install @munus/client` installs the TypeScript client.

`npx munus` runs a package that is not this project's: the command is the scoped name, `@munus/munus`.

## Run a server

```sh
munus serve --data <dir>
```

It serves one space, `dev` unless `--space` names another, on `127.0.0.1` alone, port 7117 unless `--port` names another (`0` lets the system choose). It runs in development mode, which takes each caller's word for who it is unless the setting `identity.kind` is `oidc`: never expose it. Production mode lets a call in by [an issuer's token](tokens.md) alone, and starts once [the settings](settings.md) name an issuer. Its first line, `server.ready`, gives the address, the one it serves [A2A](a2a.md) at, the port after its own, the space, its owner, the credential a caller sends, as `token`, and what to run next, as `next_actions`: the `munus register` that starts a session at it, its role, port and space named, and with `--data` its directory, whole: its role is the first of the roles [the settings](settings.md) declare whose seats are its keys, in the order of their names, or `agent`, for an agent to put its own role in its place, where they declare none; where they declare roles and none of that kind, `munus register --help`; where it keeps its token nowhere, `munus serve --help`, since no session's start from the command line reaches it; every later line is an event of its log, one JSON object a line, [each act that lands](#read-what-happened) among them. `SIGINT` (Ctrl-C) stops it at once; `SIGTERM` first fails `/readyz` and serves on for `listen.drain` seconds, then lets the calls in flight end. `/livez` answers while it runs, `/readyz` while its store and its anchor answer. On Kubernetes, [the chart](chart.md) runs one server in production mode.

`<dir>` keeps what it serves, in an embedded SQLite store, and its credential, in a file only its user can read; it is made when it is missing, and a later start with the same `<dir>` serves what it kept. Without `--data`, what it serves is gone once it stops, and its token alone is kept, under its address in your state directory, `$XDG_STATE_HOME/munus`, else `~/.local/state/munus`: the next such server at that address uses it again, one started there with `--data` removes it, and one with no data directory whose port is given as `0`, or whose callers an issuer names, keeps none and removes none; where it cannot be kept, the server says so on standard error and serves. A command that names no server finds what is kept by `--port`, or at port 7117, and sends it to whatever listens at that address, where a munus that does not take it refuses it, `unauthenticated`: it is a development token, for this machine alone. A session started at an earlier such server holds nothing at the next one: until it registers again, its `munus send` is refused `not_holder`, and until a start takes its seat again, so is its `munus pull`; once another start has taken it, a `munus pull` that names no task is still refused so where a task waits there that the session has not taken before. Such a server's ids begin from its start time, in millionths of a second, as in `task-1798439559773161`, so that an id of an earlier one names nothing there, unless the clock was set back between the two; a server with a data directory, and one whose port is given as `0`, number from 1. After such a server starts again, do not send again an act whose answer was lost before: a `send` may still land, at whoever holds its address now, and an owner's `rule` replaces a newer one. `--clock held` gives it a clock that only a call moves, for tests. Each of these is a setting, which a TOML file that `--config` names and a `MUNUS_*` variable can also give: [settings](settings.md) lists them, and `munus config check` and `munus config show` check them and show where each came from, with no server.

On a development server with `--clock held`, for tests, the clock starts at the system's time, or at the latest time its store holds where that is later, and stands still until a call moves it: `POST /v1/clock`, with the server's `token` as the call's bearer token and the body `{"to":"<seconds>"}`, the time to move to in whole seconds since 1970. It answers `{"now":"<seconds>","held":"<waits>"}` once the courier has passed at that time: `now` is the time the clock holds, and `held` how many waits the server holds open. The clock only moves forward: a time that is not after the one it holds moves nothing, and is answered 200 with the time it holds. Without `--clock held` the path is no route, answered 404. `munus_client.serve` in Python and `@munus/client/serve` in TypeScript start such a server for a test and move its clock.

## Read what happened

The log says each act once the ledger holds it, and each task once it ended, so "what happened" is answered from the log alone. Here a session asked another one a question, and the other took the task and answered it 90 seconds after it was sent:

```json
{"event":"act.landed","level":"info","space":"dev","act":"send","id":"sha256:ef8a75d4faa59bdc4ca778d450fcedbe197ecbd6d80726b65f650087644aded4","revision":"4","as":"agent","task":"task-1","to":["agent"],"opened":["task-1"]}
{"event":"act.landed","level":"info","space":"dev","act":"take","id":"sha256:5e443c56852623d73699a0dc8d6f14b131ef7b66ce90781f87a870d7ea1a1690","revision":"5","as":"agent","task":"task-1","opened":["task-1"]}
{"event":"act.landed","level":"info","space":"dev","act":"answer","id":"sha256:02c8d87d2c1b90a1319e141a161044c0b9f0a2557d5178241bd7679fa0cc3761","revision":"6","as":"agent","task":"task-1"}
{"event":"act.landed","level":"info","space":"dev","act":"end","revision":"7","task":"task-1"}
{"event":"task.ended","level":"info","space":"dev","task":"task-1","ending":"completed","detail":"answer","revision":"7","seconds":"90"}
```

Every line says its `level`, second, after its name: `error` where a person must act before it works, `info` for everything the server goes on from by itself. A name has one level. [The log's events](events.md) lists every name with its level and the fields its line carries, and `munus describe event <name>` gives each. A front's log says its level as a server's does.

The names, the fields and the levels are a stable surface, `log` in [the version policy](versioning.md): a reader ignores a field it does not know, and keeps a name it does not know as one unknown to it.

`act.landed` is a line for each entry of a space's ledger, in its order: the `space`, the act, its id, its `revision`, and the role it was made `as`, which is `owner` for the space's owner. An act with no `as` is the plane's own, as the `end` above is. `task` names the task the act is on, where it is on one: a send that opened one task or joined one, a take of a task, and each act and reaction of the plane on a task, as each line above. An act on no task, as a rule or a take of a seat, or on several, as a send of copies or a cancel that ends several of them, has no `task`: its `opened` and the lines of `task.ended` name those. A send says the role of each address it is `to`. `opened` names what the act opened or holds, as its receipt names it: for a send, its set where it was under a line, its one task, or else its message, the root of its several copies, and its message where it was about a task; for a take, the hold or the task it took. `task.ended` follows the line of the act that ended the task, and says how it ended, its `detail` where it has one, and how many `seconds` it was open.

No line holds what was said, a seat's key, a principal's name or a token. Whoever makes an act chooses its id, so the line gives a digest in its place. Whoever holds the id finds its line by the digest this prints:

```sh
printf '{"content":"%s"}' <id> | shasum -a 256
```

A digest confirms a guess, so an id that carries meaning, such as a deal's number, can be confirmed by whoever guesses it; the ids munus's own commands make are random. The plane makes the ids of its own entries, and of a door's take, from what they act on, a principal's name among it, so their lines give no `id`: the `revision` names them.

An act the plane refused has one line, `act.refused`, written as its caller is answered, with the `space`, the act, its id's digest, and the refusal's `code`, `reason` and `answers`, who can clear it, as its caller was told them; never its details, which may hold what the caller wrote. It has no `as`: a refused act's seat may name a role nobody declared, and the log holds no word a caller chose. It is no entry of the ledger, so it has no `revision`: a reader of the ledger takes `act.landed` by its name, not every line whose name begins `act.`. Each name keeps its own order, and `act.refused` and `act.landed` have none between them: a refusal is written on its call's own path, a landed act once the ledger is read after it, so a refused resend may stand before the line of the act it repeats. Here ana sent as a seat she does not hold:

```json
{"event":"act.refused","level":"info","space":"dev","act":"send","id":"sha256:ef8a75d4faa59bdc4ca778d450fcedbe197ecbd6d80726b65f650087644aded4","code":"refused","reason":"not_holder","answers":"caller"}
```

A call refused before it is read as an act has no line: a body that is no act, a route or a token the server does not take, or an act the program does not read, such as one made as a seat with no key, which is answered `malformed`; nor has a take, an answer, a report, a refuse, a release or a cancel of a task that does not exist, which the plane stops before it counts it, writing nothing, and answers by the reason the act owes, `not_holder` for a take, `not_custodian` for a holder's act and `not_owed` for a cancel, while an `assign`, a redrive's among them, or a send about such a task is refused `no_such_fact` and has its line; nor a take of a seat made as `owner`, which is answered `not_holder` before the plane reads it; nor an act answered `not_built`. A signal, a read and a wait have no line: each was answered to its caller.

A bell that gets no reply has a line, `bell.unanswered`, and the [doors page](doors.md#when-a-door-stops-answering) says what it means and what to do.

The lines come from the ledger, after the act is kept, so a log that is read slowly, or by nobody, holds no act up. They share with the failures the 1,024 lines that may wait to be written: past that, a line is dropped, whichever it is, and `log.dropped` says how many were. The log begins at the present: a server that starts doesn't say what its ledger held before. At a stop, once every call is answered, the server reads its ledger once more, so the last acts stand before `server.stopped`: for at most a second on Postgres, while the embedded store answers at once and is read to its end. Where the read fails, the log says `teller.failed`, and goes on from its last line. Where two servers of one space run on one Postgres, each says every act that lands in it while it runs, whichever server it came through, because the ledger doesn't name the server. So a reader of both logs takes each `revision` of a space once.

## Start a session

```sh
munus register --role <role> --data <dir> [--key <key>]
munus session [--key <key>]
```

`munus register` starts a session: it takes the seat `<role>/<key>` at the server whose `<dir>` it is given, or, where the server has none, at the one on its `--port`, 7117 unless it names another, and keeps the session in a file of its own under `$XDG_STATE_HOME/munus`, else `~/.local/state/munus`. Its key is `--key`, else `MUNUS_KEY`, else the name of the git worktree it runs in, or of its working directory outside one. It reads the server's credential from `<dir>`, or from your state directory where the server has none, at each call, and never prints it. `munus session` shows the session at its key from that file alone: its seat, its server, its turn and its unsure acts. A session started again elsewhere at the same seat replaces it: each of its acts is then refused [`superseded`](reasons/superseded.md), since every command and client of this release names the start an act is made under, and an older client's acts, which name none, are not. One started again here writes over its file, which both then act from, so a runtime that may be started twice on one machine names itself in `MUNUS_SESSION`, which the file keeps and each command checks.

A served munus, one a platform runs, is reached by its URL instead, with a credential its issuer made, which the [profile](profile.md) says how to get:

```sh
munus register --role <role> --server <url> [--key <key>]
```

Where the settings declare no role and the space's owner has declared none, no rule is needed: a principal that has declared none declares a role by its start at one that does not stand, and takes its seat. That role admits its declarer alone, and another principal's start at it is refused `not_eligible`, until its declarer or the owner amends it. At a development server the space's owner is the principal `owner`, unless its `owner` setting names another, and a session's principal is its key: a session started with the owner's name as its key is the owner, and the role its `register` declares is the charter's, which closes the space.

For several principals at one role, a fleet's setup declares the role first, as the space's owner, so that every session's start takes a seat of it:

```sh
munus rule agent --data <dir> --eligible any --scope key
```

While the space keeps that owner, a start at a role that does not stand is then refused `undeclared`: the space is closed. The same rule on a role that an agent's start declared only admits the others to it, and closes nothing. A server can declare its roles itself instead: [the settings](settings.md)' `charter.roles` names each role whole, and the server makes each stand as the space's owner at every start, before it listens, each a `rule` in the ledger under an id that carries the charter's digest. While it serves, it refuses every other `rule` of those roles, `chartered`, so that the settings are their one writer while every server on the store runs them: a server started on the same store without the charter refuses none, and the chart runs one server. While they declare any role, the space is closed: a start at a role that does not stand is refused `undeclared`, whoever owns the space. With none in them, it is closed while today's owner is the principal that declared one of its roles, so naming another owner, or taking the roles out of the settings, can open it, with no word from the server. An owner's `rule` of a role that another principal declared does not close it; one of a role that did not stand does. In an open space a principal's start may declare a role whose name the owner was about to declare, and that principal then keeps the power to amend it, until the settings name the role; a role named in `charter.roles` stands before the server listens, so on a new store no start can take its name first. A server started on the same store without the roles is closed or open by its own settings. A role they leave out stays as it stands, and the log names it, `charter.extra`. A runtime takes a role the charter names, or another that stands, which the log names `charter.extra` where the store held it at the start. A charter changes what a role admits, never a hold already taken: a runtime's earlier registration keeps its seat as it took it. With `lease none`, the one lease a charter takes, and no `revoke` on the wire yet, nothing ends it but its holder's `release`, so a hold a charter no longer admits is kept until then. A role a runtime's start declared, its seats its keys, keeps that scope, and a charter that says `scope = "none"` for it refuses the start, `charter_refused`. `munus rule` calls as the space's owner, `--owner` (`owner`, as `munus serve` names it by default); at a served munus, `--server <url>` in place of `--data <dir>`, with the owner's own credential. Where its answer is lost, it keeps its act in a file of the owner's own, apart from every session's, and `munus again <id> --owner owner` sends it again. `munus redrive <task> --owner owner` is made the same way, to send again a task that was set aside ([doors](doors.md#a-task-set-aside)).

A runtime that serves many keys registers once over all of them. Its role's seats match by prefix, and its holds have no lease, since a runtime that is only rung sends no heartbeat:

```sh
munus rule review --data <dir> --eligible any --lease none --match prefix --scope key
munus register --data <dir> --key cases --role review
```

`--eligible any` lets any principal take a seat of the role, a registration of a prefix among them. The safer form names the runtime's principal instead, so that its registration alone may take the role's seats. At a development server a registration's principal is its key, `cases` here; at a served munus, its credential's:

```sh
munus rule review --data <dir> --eligible cases --lease none --match prefix --scope key
```

`--eligible` is given once for each principal the role admits, or once as `any`, alone: `any` beside a principal is refused. A later `munus rule` of the role that states it replaces the list. A principal it leaves out keeps the holds it has until they end, and with `--lease none` only that principal's own `release` ends one (below): until then its registration stays live and is still rung, it can neither start again nor join it as a replica, and no other principal takes that seat. So a later rule names every principal the role admits, those already registered among them.

A role that a session's start declared admits its declarer without naming it, and a later `--eligible` list replaces that as well, so the list names the declarer beside the others. In a space that parties share, every role is declared before any start, naming each principal it admits, so that no role admits a principal it does not name: by the server's own charter, `charter.roles` (`MUNUS_CHARTER_ROLES`, or the chart's `charter.roles`), which each start makes stand before it listens; or, with no charter, by the owner's `munus rule`.

The registration of `review/cases` covers every seat under it, `review/cases/case-1` and the rest: a task sent to any of them is rung at the door the registration opens. Its runtime reads such a task as the task's own seat, which the registration covers, in Python `client.read_task("review/cases/case-1", "<task>")`; read as `review/cases`, it is `nothing`, since a registration is its principal's hold and no seat's. A replica of the same runtime joins the live registration, sharing its door, by presenting its incarnation. It reads the incarnation from the registration with `munus read hold <hold>`, then starts with `munus register --data <dir> --key cases --role review --incarnation <incarnation>`. `munus register` prints it too. A start that presents none takes the seat anew, and fences every runtime of the incarnation it replaces: each act one of them makes that names its start, as every command and client of this release does, is refused [`superseded`](reasons/superseded.md), as is a start that presents that older incarnation, and it stops. An older client's acts name none, and are not refused. Replicas share the tasks out: a pull takes what waits, and shows a replica the tasks it took itself and none that another is working on. Only a start that presents no incarnation is shown what the registration held, as whoever held it is gone, so a replica that dies leaves its open tasks to the next such start; until then `munus read seat` names them to each replica, under `held`, and `munus pull <task>` shows one. Such a start sees them at its first `munus pull`, so it pulls once before a replica joins it.

A registration of a prefix ends at its holder's `release` of it, for a runtime that stops for good, or where the wrong principal took the seat. `munus release` gives back a task, not a registration, so a runtime makes this one through a client: in Python, `client.release("review/cases", hold="<hold>")`, with the hold its start printed. Every task it had in hand waits again at its own seat, its door is rung no more, and the seat is free for another principal to take, whose door is then rung each task that waits.

## Say what a session is for

A session says what its address is for on its card, from a JSON file:

```sh
munus card <file>
munus read card <role>/<key>
```

```json
{"name": "Sums", "summary": "Answers sums.", "version": "1.2", "skills": [{"id": "sums", "summary": "Adds and multiplies whole numbers."}], "accepts": ["text/plain"], "gives": ["text/plain"], "wakeable": true}
```

The file holds the whole card: `name`, `summary`, `version`, `skills`, each an `id` and a `summary`, with a `name`, `tags` and `examples` where they help, the media types it `accepts` and `gives`, and how its runtime is reached, which [a door](doors.md) reads, `wakeable` among it. Each is left out where it is not said, and a field no card has, or a key given twice, is refused, naming it. munus keeps the words and reads none of them.

It stands in place of the card before it, whole: what it leaves out is no longer said, so a card without `wakeable` takes back a wake its runtime asked for. The answer is the card as it now stands:

```json
{"ok":true,"command":"card","args":{"file":"card.json"},"result":{"card":{"registration":"hold-1","name":"Sums","summary":"Answers sums.","version":"1.2","skills":[{"id":"sums","summary":"Adds and multiplies whole numbers."}],"accepts":["text/plain"],"gives":["text/plain"],"wakeable":true}},"next_actions":[]}
```

Any session may read the card of any address before it writes to it. An address that nobody serves, or whose runtime gave no card, reads as `nothing`. A program that speaks A2A reads the same words as [an A2A card](a2a.md#an-agents-card).

## Ask another session, and read its answer

Two commands ask and read the answer, each run in the asker's session, here `alice`'s, with `bob` another session of the role `agent`:

```sh
munus send agent/bob --text "what is 2+2?"
munus wait <id>
```

`munus send` prints a receipt, whose `opened` names the task, and its next action is the wait on it, `munus wait <id>`, the task's id. A send to a list opens a task at each address, and `opened` names their message, the root of their copies, or, for a list of one, its one task; however long the list, it offers the read now of that message, `munus wait <message> --seconds 0`, which lists each address's task by its `id`, at its address, and where it stands, or the wait on the one task. `munus again` of such a send offers the same, and a read of a task you sent offers the read now of its message too. With `--plan`, the send is held back until you read it and apply it, as [the page on plans](plans.md) says. The receipt's own `id` is the act's, which no wait takes: a wait on an id that names no task and no message you see is refused `nothing_to_wait_on`, never answered as a wait on nothing. A message's id is waited on too, until each task it opened has ended; it prints each task by its `id`, with its ending, and an answer only where it opened one task. It prints at most 100 of them, and where you see more, its next action prints those after them. It leads with `counts`, ahead of `seen`: how many of its tasks you see, whichever of them it prints, how many stand at each position, and, of those closed, how many ended in each way. A message that opened none, such as an answer or a reply, is refused as well: wait on the task its `about` names, as `munus read message <message>` shows it. `munus wait` holds until that task has ended, 60 seconds unless `--seconds` says otherwise, and prints how it ended: where an answer ended it, `result.answer` is that message, its `text` what the answer says. Where that message cannot be read for good, as one that nests deeper than a line holds, it prints the ending alone, and names `munus read message <message>` as what to run next, which says why. Any other ending gives no `answer`, and `ending` and `detail` say which it was: completed by a report, or by attention, its receiver having seen it and said nothing back; refused, with the reason's class; canceled; or expired. Where the seconds pass first it prints `not_ended`: run it again. With `--until asked` it holds until the task has ended or asks you a question, a message about it with a time to reply by, and prints `asked` with the task `input_required`; `munus read task <task>` names the question among its messages.

Where nobody holds an address a send is to, its receipt says so in `unheld`: each such address at which a task the send opened is still open, in the order you gave them. The key may be mistyped, its agent not started yet, or its registration ended. The command then offers `munus read seat` too, whose `sent` lists the tasks you sent that are still open, 100 at a time, unless the send was made as another seat with `--as`. Where the address is wrong, `munus cancel <task>` ends the task, and you send again to the right one; else the task waits there for whoever registers, until its deadline. A receipt with no `unheld` does not say that an agent is at work: one that stopped and never ended its registration still holds its address. `unheld` is read while the answer is made, so an address where somebody registers in that moment may still be named. Whoever may send to an address can tell from the receipt whether anybody is registered there; it never says who.

A session that opens no door learns of its work by waiting on its own seat: `munus wait seat` holds until a task waits there for a holder, 60 seconds unless `--seconds` says otherwise, 300 at most, takes no `--until`, which is refused, and prints `waiting` with the seat, its `waiting` those tasks, at most 100, the ones that were opened first, which the session takes before it pulls; where it prints 100, its next action is `munus read seat`, which lists all that wait, 100 at a time; or `not_ended`, where none came, and the session waits again. Each wait is one held call, never a read made over and over. A session that does not attend the seat is refused `not_holder`, as an act made as it is.

A long list is printed a page at a time. `munus read seat`, `munus read head`, `munus read news` and `munus wait` give `first` as 100. The three reads, and `munus wait` on a message, take `--after <more>`. Where an answer has `more`, its next actions include the same command with `--after <more>`, and for a wait with `--seconds 0`. Where `munus wait` on a seat prints 100 tasks, its next actions include `munus read seat`.

A session can die after a pull showed it a task. The task stays open, and the address still holds it: its sender's `munus wait` prints `not_ended`, and the same words sent again are refused `repeat`. To bring it back, start again at the same key and role: `munus register --role <role> --data <dir>`, or `munus register --role <role> --server <url>` at a served munus, then `munus pull`, whose first run shows every open task the address still holds, with what was said, whether the session before it took the task or a [door](doors.md) did. Pull before you wait, as `munus wait seat` names only the tasks nobody has taken. A task that was answered is not shown again. One that three sessions were shown and none dealt with is set aside: the next pull leaves it out, its sender reads it as `set_aside`, and an answer to it is refused. A word about the task, `munus send <sender> --about <task> --text <text>`, starts that count again, so a session with long work says one before it begins; and so does `munus attend` at the end of a turn, which ends a task shown in it that nothing was said about.

A session that starts again may have lost what it asked of others too. `munus read seat` lists it as `sent`: every open task the seat sent, whichever of its sessions sent it, in the order they were opened, each with its `id`, the seat it is addressed to (`to`), its `position` and `opened_at`. `munus wait <id>` waits on one. A task that has ended is not listed: the seat's news names it as an `ending` until it is reported as shown, `munus read head` always does, and `munus read task <task>` says how it ended, and in `custodies` who held it and when.

What came back to a seat, whether or not a session was there, is its news, and `munus read news` lists it: each message that joined one of its tasks, an answer, a question or a reply among them, each ending, and what else its head was served, but for the tasks to take, in the order they came, 100 at a time, each with a `mark`. Neither `munus pull` nor `munus read seat` says whether any waits, so, while the session holds its seat, the next actions of each answer end with `munus read news`; where a task waits, those of `munus read seat` begin with `munus pull`, which takes each that this session has not taken before; `munus take <task>` first takes one that it has. An ending says how the task ended and between whom; an answer that `munus wait` printed stands in the news too. No item carries a message's text, so the first next action reads what the first item names, `munus read message <message>` for an answer, and the others are read the same way. The last next action is `munus cursor --news <mark>`, with the mark of the last item printed: it reports them all as shown, and the news then starts after them. Run it only after every item printed was read, since run sooner it passes answers that nobody read. A read moves nothing, and a mark reported again changes nothing; until a first report, the news is all that the seat's head was ever served but its tasks. A mark that is none of the seat's now, as one from before a restore, is refused `malformed`, and its next action is `munus read news`: read the news again. A session that no longer holds its seat, as after a restore until it runs `munus register` again, is answered `{"news":{}}`, with no `kept`: nothing was reported. Until a start takes that seat again, its `munus read seat`, `munus read head` and `munus read news` answer `nothing`, and its `munus pull` is refused `not_holder`: each of these answers, and that of the cursor, has one next action, `munus register --help`, and none leads to `munus read news`. `munus cursor <task>` reports a task as shown and passes no news, and `munus attend` reports each task its turn showed, and no news.

A runtime that asked a question on a task it holds hears the reply the same way, by one held call: a wait on the task `until` it changes past what the runtime saw, naming how many messages had `joined` it and the `position` it read (`/v1`'s waits take `until=changed&joined=<n>&position=<position>`; the Rust client's `wait_changed`, the Python client's `wait_changed`). It is answered `changed`, with the task, once a message joins it past those or it reads in another position, `ended` once it has ended, or `not_ended` once its seconds pass; at once where that has already happened, so a reply that came between two waits is never lost, and a wait that names every message it has is held until another comes. Whoever sees the task may wait on it so, its sender too.

An answer of a task that had already ended, or a `munus report <task> --complete` of one, as where its sender canceled it or its deadline passed, is recorded and counts for nothing: the line is still `ok`, its receipt's `late` says how the task had ended, `canceled` say, and its next action reads the task.

Later, `munus read task <task>` shows the task with the ids of its messages, `answer` among them, and `munus read message <message>` what one says. A message is shown to the two seats it is between and to nobody else, the space's owner included: any other reader is answered `nothing`, as for an id that names nothing.

## Say more on a task, and ask back

A session that holds a task may need to know one thing before it answers. It asks on the task, here in `bob`'s session, to whoever sent it:

```sh
munus send agent/alice --about <task> --reply-by <time> --text "In which base?"
```

Its receipt's `opened` names the message, and no new task. `--reply-by` is an instant in seconds since 1970, and makes the message a question: the task reads `input_required`, with that time as its `reply_by`, or an earlier one where the task's own length allows no more, and its deadline does not run until alice says something on the task, or until that time. If nobody replies by then, `bob`'s seat is told `unanswered`, the task reads `working` again, and its deadline has moved on by as long as it waited. A question longer than the task's own length, from its opening to its deadline, waits no longer than that length, and past it is a message like any other.

`alice` sees the question by its id in `munus read head`, as `joined`, and in `munus read task <task>`, among its `joined_messages`; `munus read message <message>` says what it asks. She replies on the same task:

```sh
munus send agent/bob --about <task> --text "Ten"
```

`bob`'s next `munus pull` shows the task again with both messages named, each read by its id, and `munus answer` ends the one task.

How `bob` learns of the reply depends on whether his seat still holds the task:

- While it does, munus does not call his [door](doors.md) for the reply, unless his card says `wakeable`, and either the card says `arrivals_wake` too or alice replies with `--wake`. A wait for a change on the task, as above, his next `munus pull`, or a read of the task shows it.
- Where he gave the task back with `munus release <task>`, or ended his registration, nobody is handed it until alice says something on it or its `reply_by` passes. Then it waits at his seat as any other task does, and a door that serves the seat is rung for it in its turn, unless it was set aside meanwhile. Until then a session that starts again at the seat finds it in none of `munus pull`, `munus wait seat` and the lists of `munus read seat`: `munus read head` still names it, and `munus read task <task>` shows it `input_required`, with its `reply_by`.

What else governs a conversation between two seats:

- `--about <task>` joins the task only between the seat that sent it and the seat it is at, while it is open. From anyone else who may see the task, to a third seat, or once it has ended, the message opens a new task of its own. `--joins` refuses it there instead, with the reason `closed` once the task has ended.
- `--thread <message>` opens a new task in the conversation that the message began: the message that opened its first task, which `munus read message <message>` gives its own id as its `thread`. The message that opens each new task in it reads that first message's id as its `thread`, not its own. A message said on a task, a question, its reply or the answer, reads that task's id as its `thread`: to say more there, give the task to `--about`.
- `--context <text>` gives the conversation that the message begins a name of the sender's own, 256 characters at most. It is shown to whoever is shown what the message says, and to nobody else; munus finds and decides nothing by it, so it is read together with who said it: two senders may use one name.
- `--parent <task>` names the task a message is for, one that the session's turn fetched. A turn that fetched one task needs none; where it fetched several, a message that opens a new task is refused `parent_unnamed` without it, and `--about` does not stand for it.
- Two seats exchange 20 messages a day at most, in either direction, by default, those said on a task among them. The space's owner sets another line, as below.
- A message on a task sent with `--wake`, or at a seat whose runtime asks to be woken by each arrival, owes a wake at that seat, as a send does, which its receipt's `wake` says was decided ([doors](doors.md)); the holder's message to the sender owes it at the sender's seat. An answer owes none.

## Set the limits

munus bounds what one agent says: 10 messages a minute and 30 an hour, 20 a day between the same two seats, 20 tasks unattended at a seat, and the rest of the lines of the [specification](spec/kernel.md)'s §6.7, each at its default. The server's settings set another value of each, in `charter.limits` (`MUNUS_CHARTER_LIMITS` as JSON, or the chart's `charter.limits`):

```toml
[charter.limits]
"limit for a pair" = "200/24h"
rate = "120/1h"
burst = "60/1m"
```

The server makes each line stand as the space's owner at every start, before it listens, as it does a role of `charter.roles`, and the log says each one it sets, `charter.applied`, with the key `limit`. While it serves, it refuses every other `rule` of those lines, `limit_chartered`. A line they leave out keeps the value the store holds, and the log names it, `charter.extra`: to go back to a default, set it. Where the start could not read those lines, as while other writers keep the store busy, it serves all the same and the log says so instead, `charter.unread`, naming none: the next start names them. Two servers started on one store with different `charter.limits` each make their own lines stand at their start: the last to start wins, and each refuses a `rule` of its own lines alone, so every server on a store runs the same settings. `munus config check` refuses a name that is no line an owner sets, with the nearest ones, and a value in another form than its line's, as it does a line that no owner sets yet: `showings` and `releases` stand at 3 and 12, and nothing enforces the others, by the clock or the spend on wakes; [the settings](settings.md) list each line and its form.

## Check a space

```sh
munus doctor --data <dir>
```

It checks a space as its owner, reaching the server as `munus rule` does: `--port`, with `--data` where it has a data directory, for a development server, or `--server` and the profile's credential for a served munus. It asks whether the server is ready, then reads the space's health (`health.v1`); it never opens a store. It answers ten checks, in this order: `profile`, `server`, `version`, `credential`, `store`, `waiting`, `doors`, `courier`, `set_aside` and `log`. Each is `ok`, `failed` or `unread`. A failed one says what is wrong, its fix, whose move that is (`acts`: `operator`, or `registrant` with the door's `registration`, as the log's `bell.unanswered` lines name it, and its `seat` where it names one), and the command that follows where there is one, which `next_actions` carries too: a development server's start where none answers, and the `munus redrive` of a task set aside. `doors` and `set_aside` name the first of their list, and how many it holds where it holds more than one. An unread one names, in backticks, the check it waits on: after a profile that does not read, a server that does not answer, or a credential the server does not take as the owner's, the checks after it wait. Whenever the checks ran, it succeeds and exits 0, and `healthy` says whether every one is `ok`.

`version` fails where the server's release is another than this program's. Three bounds are the command's own, never settings:

- `waiting` fails once the task that has waited longest has waited past half the time from its opening to its deadline: the one its sender states, or, where it states none, fourteen days from when the send was made, which for a planned send is when its plan was made.
- `courier` fails once the oldest of what it owes fell due more than 60 seconds before the read.
- `log` fails at any line dropped since the server started; the count returns to zero only when the server next starts.

## Collect its metrics

`GET /metrics` gives six series of the space the server serves, in the text form collectors read, to the space's owner alone:

- `munus_waiting_oldest_seconds`, how long the task that has waited longest at its seat, unattended, has waited, and `munus_waiting_oldest_deadline_seconds`, the time from that task's opening to its deadline, 0 where none waits: `waiting` of `munus doctor` fails once the first is past half the second;
- `munus_courier_overdue_oldest_seconds`, how long the oldest of what the courier owes has been due: `courier` fails past 60;
- `munus_doors_unreached`, the doors of live registrations that have stopped answering;
- `munus_refusals_total`, the acts the plane refused, by `reason`, the page's one label;
- `munus_log_dropped_total`, the lines the server's log has dropped since it started.

Each is read as the space's health is (`health.v1`), at the store's time; the page states facts and judges none, and names no space, seat, task or principal. Give the collector the owner's credential as a bearer token in a file it reads at each scrape: in production an issuer's token for the owner, renewed in that file; in development the file `token` of the data directory, with the header `munus-principal` naming the owner. Without the token the page answers 401, and as another principal 409 `not_holder`. A scrape that fails, as once a token has expired, shows as the collector's own `up` at 0 for the target, and every alert on the series stays silent while it fails: alert on `up` as for any target, an alert that is the operator's to write, as the chart makes none.

Scrape each server as its own target: the series of the store read the same on each, so take the greatest; `munus_log_dropped_total` is each server's own. A restore sets `munus_refusals_total` back to the copy's counts, which a collector reads as a reset.

[The chart](chart.md#the-alerts) makes two alerts of these series, each firing once it has held for five minutes:

- `MunusWaitingPastHalf`, where `waiting` of `munus doctor` fails: a task has waited at its seat, unattended, past half the time to its deadline;
- `MunusCourierBehind`, where `courier` fails: what has fallen due has waited more than 60 seconds for the courier.

They match the series of every munus the collector scrapes, so where several releases share one collector, turn them on in one of them alone.

## Ask the program

`munus describe` lists every command, and `munus describe <name>` gives a command's form, its arguments and the reason of each refusal, with `--full` also its result and each refusal's fix, or describes a reason, a code or a word of the [specification](spec/kernel.md). Each reason a refusal names also has [its page](reasons.md). `munus describe skill operating-munus` prints the skill an agent follows to operate a server as the space's owner, `munus describe skill building-on-munus` the one it follows to build a runtime on munus and test it, and `munus describe` lists each skill the program carries. `munus --version` prints the program's own version. Every command answers in JSON on standard output, and in prose with `--human`.

## Not in this release

- No hooks: the program does not yet start, or follow, a session from an agent's own tool; that comes in a later release.
- No second server beside the first: a production server keeps what it serves in a data directory or on Postgres, as [the settings](settings.md) say, and [the chart](chart.md) runs one.
- No Windows build.
