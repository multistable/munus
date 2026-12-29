# A door over HTTP

A registration's door is how the plane reaches its runtime (the specification, §3.4 and §8.4). The specification settles what a bell names and leaves its transport open. This page states the transport munus uses until the specification's next version settles it. It is munus's own, outside what the specification's conformance covers.

## Opening a door

A runtime opens its registration's door with the signal `door`, sent as its registration's own principal:

```json
{"door": {"registration": "r1", "url": "http://door.example/bell", "wait": "30", "at_once": "1"}}
```

- `url` is where the plane rings it.
- `wait` is the seconds a hand waits for a reply. Without it, the card's wait applies, or else 30 seconds, never past 300.
- `at_once` is how many hands it has outstanding at once, one where it says none.

A registration whose role's seats match by prefix covers its seat and every seat under it, so one door serves them all: the registration of `review/cases` is rung a task sent to `review/cases/case-1`, and the bell's `address` says which. Its replicas share the door, each having joined the live incarnation; the [install guide](install.md) says how a runtime registers so.

A door opened again stands in place of the one before. The answer says the door as it stands, and how many tasks already waiting under the registration it made due to be handed, which are rung at once. The signal `card` says what the runtime says of itself: its wait, whether a hand repeated is safe, whether its runtimes share state, and its two declarations of waking (§8.4, rule 7): `wakeable`, that what runs at its door may be woken, and `arrivals_wake`, that each arrival at its seat wakes it. A card that declares neither is never woken. One that says arrivals wake it must also say it is `wakeable`: munus does not build a card that says arrivals wake a runtime that may not be woken.

A card also says what its address is for, in words munus keeps and never reads: its `name`, a `summary`, its runtime's `version`, its `skills`, and the media types it `accepts` and `gives`. A card sent again stands in place of the one before, whole, so one that leaves out `wakeable` takes it back. So a card is answered as it now stands, with its registration, and a runtime that is woken says `wakeable` in every card it sends:

```json
{"card": {"registration": "r1", "wakeable": true, "name": "Sums", "summary": "Answers sums.", "skills": [{"id": "sums", "summary": "Adds and multiplies whole numbers."}]}}
```

A server of `0.1.0-alpha.4` or earlier keeps such a card without its words and answers it with the registration alone, so the answer is the way to tell; it refuses a read of a card, `not_built`.

The card of an address is read by its seat, `{"card": "review/c7"}`, by whoever the server lets in, whatever the read is made as. It is the card of the registration that serves the address, as a wake reads it (below): a prefix's serves every key under it, and where the registrations of several principals serve one address it has no card. Where there is none, the read answers `nothing`, whatever the cause. It says neither whose registration it is nor who holds it, but a card read does say that one principal's live registration serves the address now, and `nothing` where a card was read before, that this is no longer so. A card given before cards said what their address is for, to declare how its runtime is woken, is read the same way, by anyone. Who reads a card is munus's own rule, as this page is: the specification's says who is told of an agent, the scope, and awaits its model.

A door at a URL where no bell can ever be rung is refused as it opens, `door_unreachable`, naming the URL and why: a scheme other than `http` and `https`, a user or a password, a host written as an address the server does not allow, or `http` at a host written as an address of no private network (below). A host given as a name is held to the same rule at each bell, since it may resolve to another address each time.

## A bell

For each hand the plane records at a door, munus sends a `POST` to the door's URL whose body is the bell as JSON, of the wire's shape `bell`:

```json
{"hand": "h1", "task": "t1", "address": "review/c7", "attempt": "1", "counts_until": "1800000030"}
```

- `hand` is the hand's id. A bell rung again for the same hand names it again, so a door can take it as the bell's own id.
- `address` is the seat `<role>/<key>` the task waits at, which tells the door which of its keys the task is for.
- `counts_until` is the time, in the store's seconds, by which a reply counts.

The bell carries nothing the task says. The request carries:

- `content-type: application/json`;
- `content-digest: sha-256=:<base64>:`, the SHA-256 of the body, in RFC 9530's form;
- `authorization: Bearer <token>`, the workload's token, where the server's `doors.token` names its file. The file is read again at every bell, since a projected token is rotated. A start whose `doors.token` names a file it cannot read, or one that holds no token, is refused `settings_refused`.

A bell refused before it leaves, because the name resolved to an address the server does not allow, or in `http` to one of no private network, because the door's server is not trusted, or because the token's file is gone, is never sent: the server's log says it as `bell.refused`, naming the door's registration, its URL and why, never the token. Its hand runs out at the door's wait, as any unanswered hand does.

## The reply

The door replies with status 200 and a body of the wire's shape `rung`:

```json
{"reply": "taken"}
```

- `taken`: the runtime takes the task.
- `refused`: it declines it.
- `gone`: the task's key is gone at the door. The task ends, and a later task to that key is rung as any other. A runtime that stops for good ends its registration: a door that only stops answering leaves later tasks waiting.

Anything else is no reply:

- another status, a redirect among them, whose `Location` is never followed;
- a body of another shape;
- no answer before `counts_until`;
- an answer of more than 64 KiB.

A hand with no reply runs out at its wait, and the plane records `unknown`. That is charged to the door, never to the task, and the key is tried again a minute after the run-out, doubling to an hour. A reply after `counts_until` counts for nothing.

A reply in time ends its bell, whatever became of the task: the door reads as reached, and has room for its next bell. It moves the task only where the task still waits for that door. Where the task was cancelled, its deadline has passed or the registration has ended, the reply leaves the task as it is, and one still open waits at its seat for the next door. The door is not told.

The runtime may also take the task by acting on it, as a report or an answer does, even before the plane has its door's reply. That act takes the task and ends the hand, as `taken` would, and the door is handed its next task at once. A reply that comes after it decides nothing, and the hand is never charged to the door.

A pull takes nothing. The task is the runtime's once munus has recorded its `taken`, some milliseconds after the runtime sent it, so a pull that comes before is refused `not_held` and fetches nothing. The same refusal, or `not_holder` where its registration has ended, meets a runtime whose task moved on before its reply. It then reads the task as the seat the bell's `address` names: with `munus read task <task>` where that is its session's own seat, and through a client where its registration is of a prefix, in Python `client.read_task("<address>", "<task>")`. Where the task reads `waiting` or `taken`, it makes the same pull again, a few times at most. Where the task has ended, or the read shows nothing, it stops. One that takes the task before it answers the bell never meets this, since its take lands first. A take after the `taken` was recorded is answered `not_built`, the task being the runtime's already.

## When a door stops answering

Each bell that gets no reply is a line of the server's log, `bell.unanswered`. A door that stops answering at its first bell writes:

```json
{"event":"bell.unanswered","level":"info","space":"dev","registration":"hold-3","task":"task-41","attempt":"1","why":"timed_out","next":"1800000090"}
```

and, still down at its twentieth attempt at that key:

```json
{"event":"bell.unanswered","level":"info","space":"dev","registration":"hold-3","task":"task-41","attempt":"20","why":"status","status":"503","next":"1800050400"}
```

The line names the door's `registration`, the `task` its bell named and the `attempt` at its key. `next` is when that key is next tried, in whole seconds since 1970 by the clock of the server's store, as a bell's `counts_until` is. `why` says what came instead of a reply. Five words are the port's, which calls the door: `status`, another status than 200, which `status` gives; `timed_out`, no answer before `counts_until`; `unreached`, no connection to the door; `too_large`, an answer past 64 KiB; and `broken`, a connection that failed on the way. Two are the server's own: `garbled`, a 200 whose body is no reply; and `late`, a hand whose time had passed by the store's clock before it was rung, so it was not. The `why` word `unreached` is a bell that could not connect; a door's state `unreached`, below, is the text's, a door whose last hand ran out unanswered. A bell refused before it left is `bell.refused`, above, and never this.

There is one line for each bell, never folded. A key is rung once for each attempt, a minute after the run-out, doubling to an hour, so a door that stays down writes about thirty lines a day for each key at which a task waits: six in its first hour, then one an hour. A door has at most its `at_once` hands outstanding, each for its wait, so however many keys a prefix's door serves, it writes at most `at_once` lines in each wait: with one hand at once and a wait of 30 seconds, two a minute at most. Each bell is a hand in the ledger, with its own `act.landed` line, and its run-out is another, so these lines are never more than one for every two of the ledger's.

The registrant reads its door by the registration's id, the `registration` the line names and the `hold` that `munus register` answers:

```sh
munus read door hold-3
```

```json
{"door":{"state":"unreached","outstanding":[["task-41","20"]],"wait":"30","push":false,"waiting":"3","oldest":"3600","attempt":"20","next":"1800050400"}}
```

`state`, `outstanding`, `wait` and `push` are §13's read of a door. The rest are munus's own: `waiting`, how many tasks wait to be handed under the registration, its hands outstanding among them; `oldest`, how many seconds the oldest of them has been open; `attempt`, the attempt reached at the keys where a task waits, since their last reply: the highest of its hands outstanding and of those keys' last hand that ran out, and 0 where no such key has gone unanswered, as once the task that waited there is taken, though the door may still read `unreached`; and `next`, when a key's next attempt first falls due, in the store's seconds, as above. `oldest` and `next` are left out where there is none.

Only the registrant reads its door, as the registration it attends its seat by. Another seat's read answers nothing, the same whether a door is there or not, as the space's owner's does. The server's operator has the log.

A door that stops answering is the runtime's to mend. `why` says where to look: `unreached` is the route to the door's URL, `timed_out` a runtime that is slow or hung, `status` the door's own error. The `task`'s seat says which key the door was rung for. `munus read hold <registration>` says whether the registration is live: one whose lease runs ends where its heartbeat stops, and what it held waits again for another.

## A task set aside

A task shown to its holder three times with no turn finished, or given back twelve times, is set aside: munus stops offering it, so that one bad task cannot loop for ever, and its sender is told. `munus redrive <task>` sends it again, both its counts started afresh: from the session of the role's declarer, or as the space's owner with `--owner`, as `munus rule` is made. The task then waits at its seat again, and the door that serves the seat is rung for it in its turn, as for any other that waits there, whether or not a door had handed it before. A task whose question still stops its clock is rung only once its sender replies or its `reply_by` passes. Anyone else is refused `no_power`, a task that is not set aside `not_set_aside`, and one its author may not see, or none, `no_such_fact`. Neither client has a helper of its own for it: a redrive goes through `act`, as a `cancel` does, and no A2A method offers a task again.

## A wake's call

A send may ask for a wake at its address, or the card there may say each arrival wakes it (§8.4, rule 7). A wake is owed only where the runtime's own card says it may be woken, so a door that answers bells alone must not declare it.

The card read is the one given by the registration that serves the address, a registration by prefix included: the card of `review/cases` decides a wake at `review/cases/case-1`. Where several registrations of one principal cover the address, the one of exactly the seat serves, and otherwise the one begun first. That is §3.1's rule for the hold an act is made under; the text says nothing of which registration receives, and munus reads the same rule for it. Where the registrations of several principals serve the address, it is a pool (§3.4). Where a card among theirs says it may be woken, munus does not build the wake, since which of them receives would decide it. Where none does, the wake is deferred by the card, as each of theirs would defer it.

A wake is called only at the door of the registration that serves its address when it is called, and only where that registration's own card says it may be woken. What is owed keeps no registration: where another comes to serve the address since, that one's card and door are the ones read. Where no registration over the address has a door open, the wake waits for one, until 24 hours after it was asked. Each pass that would call it holds it as not built instead, at the first call and at each call again, and calls no door, while:

- another registration over the address has a door open and the serving one has none;
- the serving registration's card says it may not be woken, or it gave none;
- the registrations of a second principal serve the address too, a pool.

A held wake is called once what held it has passed and the door's schedule allows, unless its 24 hours end first. One held as a pool's is called once the registrations of one principal alone serve the address, the others released; and one held for the serving registration's card, once the registration that serves the address has a card that says it may be woken. Until then it stays held, to the end of its 24 hours.

A send owes a wake where it asks for one, or where a card at its address says arrivals wake it. A message that joins a task owes one the same way, at the seat it is sent to, under the card there: the task's seat for a message from its sender, the sender's for one from its holder. Its wake is decided as it is admitted, as a send's is, and its receipt says what was decided; the address keeps it beside its send's, each named by what arrived, the task or the message, and one call is made for all that are owed there as it begins. An `answer` owes no wake, whatever the sender's card says: munus decides a wake for a send alone, as the reference model does, though the specification calls an answer a joined message that also discharges (§4.3), and says that a card that declares arrivals wake it is woken by each. munus does not build a wake owed at an address of a selection, by a send of several copies, or at a pool where a card says it may be woken, and such a send is refused as not built. So:

- once a card by prefix says arrivals wake it, a send to a selection that holds a key it covers is refused, though it asks for no wake;
- at an address that two or more principals serve, by a registration of exactly the seat or by a prefix, a send that owes a wake is refused where a card among theirs says it may be woken.

A send to a selection opens a task at each of its addresses, and each is rung as a send to that address alone would be: a bell for each hand, its `address` the key the task is for, and nothing of what was said. A door by prefix that serves many of them has no more hands outstanding than its `at_once`, so the keys behind it are rung in turn as it replies. A send to a selection owes no wake: the command line refuses `--wake` beside more than one address, and a send that asks for one anyway is refused as not built. How long a list may be, what it is counted against and what it costs, `charter.limits` in [`settings.md`](settings.md) says.

For each call at an address where a wake is owed, munus sends a `POST` to the door's URL, the same URL a bell comes to, with the same headers as a bell. The body is the call as JSON, of the wire's shape `call`:

```json
{"wake": "t1", "address": "review/c7", "attempt": "1", "counts_until": "1800000030"}
```

- `wake` names the last arrival the call is for, of those that owed one there: the task a send opened, or the message that joined a task, which `munus read message <message>` reads with the task it is `about`. A repeated call may carry another name, that of what arrived since, so a door does not take the name as the call's own id.
- `address` is the seat it came to: the task's, or, for a message from the task's holder, its sender's.
- `attempt` counts the calls at the address, and not those for one name: from 1, since its schedule of retries last started.
- `counts_until` is the time by which an answer counts, in the store's seconds. An `ok` after it is no answer.

A door tells a call from a bell by its body alone, since the URL and the headers are the same: a call names `wake` and no `hand`, and a bell names `hand` and `task` and no `wake`. It reads the body only after the token and the digest pass. The Python client's `Door.came` makes the checks in that order and returns a bell or a call; a body that is no object, names neither `wake` nor `hand`, or names both is refused as a malformed bell, and one that names `wake` and no `hand` but is not a call's shape as a malformed call.

The call carries nothing that was said. The door answers status 200 with a body of the wire's shape `called`:

```json
{"reply": "ok"}
```

`ok` says a turn will run at the address, and answers for every wake the call was made for. It counts as one wake of the guard, and starts a fold there, 900 seconds by default, within which no other call is made. Anything else is no answer, as for a bell: another call is made on the door's schedule, a minute after the wait, doubling to an hour, until 24 hours after the wake was asked, and it counts for nothing in the guard. A wake at its task's own address is called for no more once a turn has fetched the task since, or the task has ended; one at another address, the sender's for the holder's message, is called for whatever becomes of the task. A call refused before it leaves, as a bell can be, is never sent: the server's log says it as `wake.refused`, naming the door's registration, its URL and why, never the token, and the wake is called again on its schedule.

## However many doors are due

A pass of the courier records at most 32 hands. What it leaves stays due, and the pass's landing starts the next at once, so every door due is rung in turn, in the order of the sends. A pass that cannot be decided within its rounds is made again over one due thing at a time, in the order a pass takes them, each landing starting the next, so everything due that can be decided alone lands. A thing that cannot be decided even alone stays due, and holds back only what waits on it, such as the next task at its key: the log says `courier.failed`, its `note` naming the space and the thing, or the first of several and how many more. It is tried again once something lands in the space, something else falls due there, or the server starts again. A fact the pass has no reaction built for, such as a task whose seat two live doors serve, is held: the pass records nothing of it and lands the rest, and the log says `courier.held`, naming the space, the fact and the step. The fact stays due as it stood, so it is never lost, and the next pass meets it again; that pass comes at a step in any space, at the next due time or within ten seconds, never at once for what was held. A wake that is held is looked at again once a door opens at its address, a card is given there, or what serves it changes, and it ends 24 hours after it was asked.

## Which addresses a bell reaches

munus rings a door's URL through its guarded outbound call:

- The host is resolved once for each bell, and the connection is made to the address checked, so a name whose answer changes between the check and the connection reaches nothing it was not allowed.
- Every public address may be rung, over `https`. An address that is not public is rung only where the server's `doors.allow` names a range that holds it. That covers this machine, private networks, link-local and shared addresses, the documentation, reserved and multicast ranges, and the ranges that carry IPv4 inside IPv6: NAT64's and 6to4's. Development allows `127.0.0.1`. Production allows none, so a door inside the cluster's network is named there, as `10.0.0.0/8`.
- A door is rung in `http` only at an address of this machine or of a private network that `doors.allow` names: loopback, 10/8, 172.16/12, 192.168/16, 100.64/10, link-local of both kinds, and `fc00::/7`. Every other address, whatever range holds it, is rung over `https` alone, whatever the policy names, a network's own use of another range included, as a cloud's subnet in a documentation range, `198.18.0.0/15` or `240.0.0.0/4`. Naming NAT64's prefix in a cluster lets its doors be rung over `https`, never over `http`.
- An IPv4 address written inside IPv6 is read as the IPv4 address it is, mapped (`::ffff:a.b.c.d`), translated (`::ffff:0:a.b.c.d`) or compatible (`::a.b.c.d`), for whether it may be rung; for whether it may be rung in `http`, only the mapped form is, and every other is judged as itself. An address written in another spelling the system reads, as `1572394766` or `0x5db8d70e`, is judged as the address it writes, when the door is registered and when it is rung alike. An IPv6 address with a zone is judged as its address when the door is registered, and when it is rung, the system's resolver reads its zone, and what it answers is judged and rung, on that interface.
- A cloud's metadata service is never rung, whatever `doors.allow` names, in any of those forms, nor in NAT64's or 6to4's.
- A door over `https` is rung only where its server's certificate is one the platform trusts for the URL's host; a server it does not trust, or one that speaks no TLS, is never rung, and the log says `bell.refused` or `wake.refused` with why. A door in `http` at an address of no private network is never rung: a bell carries the workload's token, which never crosses the internet in clear. A name is rung at the first address it resolves to that may be reached; in `http`, where that one is of no private network, the bell is refused whole, and no later address is tried, though `doors.allow` names it. A server needs the platform's certificate roots to start, which the project's image has: one that cannot read them is refused at its start, its note naming the roots and the move.

The settings are in [the settings' reference](settings.md).
