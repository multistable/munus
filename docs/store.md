# What a store must give

A store keeps the ledgers of the spaces. This page lists what a store must give to be admitted. The crate `munus-store` states it in code, and the storage suite holds every store to it.

## The list

A store must give all of these:

- one serialisable step within a space, or a single fenced writer;
- one atomic commit of a step: its entries, their facts, their measures and the heads;
- revisions in commit order, with nothing visible behind one already served (the specification, §9, clause 2);
- a commit acknowledged only once it survives a failover, with a stated recovery point;
- a feed of a space's entries from a cursor, or one answer that the cursor is too old;
- every read at one revision;
- four indexes: by id, by party, by overlap of regions, and by due time;
- one time that never runs back (§1.1);
- signals and refusals kept beside the ledger, taking no revision (§9, clause 7);
- no expiry of its own: a fact ends only by an entry (§9, clause 10);
- a backup at one revision, and a restore that begins a new era, after which each space's generation advances (§9, clause 4);
- an export and an import that keep revisions, generations, heads and ids.

## The calls, in their groups

Each group is a trait of its own, so a part of the plane is given one group and no other.

| Group | Trait | Calls |
|---|---|---|
| a step | `Ledger` | `read`, by one of the four indexes, which also says the era and the space's head it was read at; `sum`, what one group of a measure over a window holds, read at a time; `served`, what a seat's head was served; `begun`, how many facts were ever keyed at a region; `worked`, the last work under a hold; `counted`, one group of a measure over live facts; `turns`, the turns by one of their three keys; `contents`, the content kept with each of some entries; `time`, the store's time; `commit`, the one conditional commit |
| what takes no revision | `Beside` | `keep` and `signal`, a signal's last value kept and read; `keep_over`, a signal's last value kept over the value read; `pull`, a pull's turn kept over the turn it read; `count`, a refusal counted by its code, its rule and its author; `keep_last_able` and `last_able`, the last time the plane could admit anything for a space, kept and read |
| the courier | `Courier` | `due`, what is due by a time, in every space, the earliest first |
| followers | `Followers` | `feed`, a space's entries after a cursor; `save` and `cursor`, a follower's cursor saved and read |
| the operator | `Operator` | `backup`, `restore`, `export`, `import`; `backed`, what a backup holds, read without putting it back: its heads, the highest id of each kind the plane makes in each space, and its time; `past`, how many entries a space holds past a revision |

No call holds a transaction open after it returns. A store also says, through `Store`, which of these it lacks: durability, failover, a backup, several writers at once. That is each store's own word: a store that keeps nothing past its process lacks durability and failover, and whether it serves several writers at once is for each store to say.

`sum` reads one group of a measure over a window as the kernel's own function holds it: each amount a step appended that the window holds, at the time of the step's last entry, in the order of the steps and, within a step, in the order the step names them. The kernel sums them, and reads from them when the rate or the burst admits again what it refused. A window holds nothing recorded after the time it is read at; a rolling one what was recorded less than its length before, a fixed one what was recorded from its start and before its end.

`served` gives every item the space's steps served to a seat's head, in the order served. `begun` gives how many facts the space's steps ever keyed at exactly a region, each fact once, whatever later steps key it by, a prefix apart from a seat inside it: the holds begun there, which a hold's generation counts; it is a count the store keeps, and costs the facts begun at that region, never every fact. `worked` gives when the last work under a hold came. Each says the era and the space's head it was read at, as `read` and `sum` do. A store that has not built one answers `not_built`; both stores build the three.

`counted` gives how many ids count in one group of a measure over live facts (§1.4): each fact's last step states each group it counts in, the id it counts once there, and since when; a read counts each id once, leaves out what one fact counts where it is told to, and, where it is given a window, counts only what began to count where the window holds it, read at the time read, as the reference model holds it (`kernel::ledger::measure::within`), what began after that time included. Which facts count, in what and since when, the store is told and never decides, and it ends nothing by itself: what a fact counted stands until the fact's next step.

`contents` gives the content kept apart with the entry at each of some places in the space's order, in the order they are named, a place named twice answered twice, each byte for byte as its step gave it, or none where no entry of that generation is at that place, all at one revision, and says the era and the space's head it was read at; no place at all reads the head alone. Whose content a reader may read is the plane's to say (§8.3): the store keeps it and gives it back. A place past 2^63 is refused as `too_large`, before anything is read.

A read by id names any number of ids, and answers each once, however often it is named: the facts under them in the order of their ids, by the bytes of each, or the entries recorded under them in the order of their revisions; an id that names nothing finds nothing, and a read that names no id finds nothing and says the head alone. So the plane reads what one round of a decision asks by id in one read, whatever it asks: on Postgres each is one statement, on the embedded store one transaction.

A read by overlap of regions answers each fact one of whose regions overlaps the region asked, one seat, the seats under a prefix by whole segments, the numbered points of a type in an interval, or every seat of a role, as the kernel's `seats::region::overlaps` says; an interval that holds no seat overlaps nothing.

`turns` gives the turns a step or a pull kept (§4.6), each with what it is found by: by its own key, the registration that pulled it, that registration's incarnation and its name; by a task it fetched, the turns that fetched it, by the revision each pull saw and then by their keys; or by a registration, its turns open as they were last kept. It says the era and the space's head it was read at. A step keeps each turn it carries in place of the one before under its key. `pull` keeps a pull's turn in the same way, taking no revision, only where the turn under its key is still the one its decider read, or there is none where it read none, and says whether it kept it: a pull decided on a turn that a step or another pull has moved since writes nothing. A turn is what the plane keeps of a pull, and no signal's value is kept beside it. A step writes each turn it carries only over the turn it was read at under its key, as a pull does, and answers that the turn moved otherwise; and a step may rest on a signal's last value by its bytes, as it rests on one by its time, and `keep_over` keeps a value only over the one it read, so that a value that rests on the one before, as the furthest position of a cursor does, is never kept over one that came between; a value that states a due time it keeps, besides, only where no step moved the fact it names after the place it was decided at, so that a heartbeat decided before its hold's end was recorded is refused and decided again, never answered as kept beside a hold that has ended. On Postgres a step holds each turn it writes, and each value it rests on and the fact it names, until it commits, and a turn it read as none is written where none stands before the step's checks, so that a pull that would open it waits on the step; a pull and a keep over a value each keep what they are given in one write that waits on any writer of that turn or value, and write nothing where it moved, and a keep over a value first waits on any step that rests on a value about the same fact, so that it reads the fact as that step left it, a value read as none included.

A signal's last value, and the last time the plane could admit anything, are each kept in place of the one before, whatever its time: a store keeps what it is given. A refusal is counted by its code, its rule and its author, and not by its nearest names.

A store that takes its clock as a parameter is run under the storage suite with a clock that runs back on every read, so that the store's own guard against a time that runs back is what the suite holds. A call of the store that never returns hangs the clause that makes it, so a store's tests run the suite under a limit of time; work beside a writer that does not move breaks its clause after the factory's `patience`, which a store whose calls are right and slow raises.

## What is due, the feed and the operator's calls

A fact has one due time at most, so it is one item of the due list. A step makes, moves or removes it: the due time the step states for each fact it moves, or none. A signal's value may state a due time, and `keep` is told the place in the order its decider read at. Where the fact it names has a due time, no step has moved that fact since that place, and that place is an entry the space holds, the fact's due time becomes the value's, earlier or later. Otherwise the value is kept and no due time moves: a place a restore lost was read on a state that is gone. So a signal never makes or removes a due time: a late signal cannot bring back what a step ended. A step that is work under a hold also moves the due time of that hold, which it makes, moves or removes by what the work states, though the step states no fact of it, and is then the hold's last move.

What falls due by a time falls due at or before it, in `due` and in a read by due time alike. `due` reads every space, against the time asked and never the store's clock; it is asked for at least one item, and gives them in one order: of due time, then space, then the fact's id, each by its bytes. It reads on after an item where it is given one, whether the list still holds that item or not, so that a space whose items stand first never hides the spaces after it from a reader that reads on past them. A read by due time gives the facts of its space whose due time has come. A time not below 2^63 is refused as too large.

A feed is asked for at least one entry. It gives none where the cursor is at the head, and at least one where it is not. A cursor is too old when it is not the empty cursor and names no entry the space's ledger holds. The empty cursor stands before every entry and is never too old. After a restore, a cursor past the restored head names no entry; refusing a cursor of an earlier generation that still names one is the plane's (§9, clause 4). A follower's saved cursor is kept in place of the one before, whatever it names, for that follower in that space, and takes no revision; where none was saved, there is none.

A backup and an export give the head of each space that holds an entry, and a store holds a ledger, which an import refuses, when any space of it holds an entry. When a restore or an import answers any error, nothing is put back and the era does not begin: the store holds what it held. A supply may cut the bytes at other places than the sink was given them.

What takes no revision crosses the operator's calls so:

| | a backup and a restore | an export and an import |
|---|---|---|
| a signal's last value | put back as the backup holds it | taken as the export holds it |
| a turn, with the tasks it fetched | put back as the backup holds it | taken as the export holds it |
| the last time the plane could admit | put back as the backup holds it | taken as the export holds it |
| a follower's saved cursor | put back as the backup holds it | taken as the export holds it |
| a count of refusals | never goes back: the larger of the store's and the backup's | never goes back: the larger of the store's and the export's |

A count of refusals is kept outside the revision, as the plane's counts of ids are, so that no restore makes one twice (the specification, §9, clause 3). A restore onto a store that never held a count cannot know what was counted after the backup: where the store that counted it is lost, a count may give again a number it gave before. The anchor does not keep it, because a line may rest on a count of refusals (the specification, §6): a count reserved ahead would cross a line early after a restore, a floor for each space would cross it at once, and an exact count would write the anchor at every refusal, at a rate that whoever is refused sets. The era is the one given, and the store's time never goes back across a restore or an import. After a restore each fact falls due as the backup holds it.

A backup, a restore, an export and an import each hold the store's contents whole in memory, twice at its peak: an image and its copy, or bytes and their records. On the embedded store, at a thousand steps of one entry with a kilobyte of content and one fact, the image is 5.3 MB and a restore holds the write lock for 6 ms in memory and 21 ms on a file; at ten thousand, 51 MB, 84 ms and 248 ms. They were measured in a build with no optimisation, on a laptop under a load of about 30. On Postgres, at a thousand such steps, a backup's bytes are 1.2 MB, taken in 40 ms, and a restore holds the table of heads for 80 to 160 ms; at ten thousand, 11.8 MB, 1.3 to 1.6 s and 1.4 to 2.0 s, in the same build under a load of about 60.

A copy taken beside a writer is at one revision on every store, but the storage suite cannot see a store tear one inside a window shorter than a commit: it makes a commit overlap the copy's first chunk, not the store's reading before it. Each store holds its copies to one revision by its own test.

## The bytes of a backup and of an export

A backup is the store's own, and comes back only into a store of the same kind. On the embedded store it is a database file of SQLite with the store's schema. A restore refuses as unreadable bytes that are not SQLite's, whose length is not the one their header states, that fail SQLite's own check, whose schema's version is another than the store's, or whose schema is not the store's own. A byte changed inside a value is not found by these checks, and nothing else finds it today: the server serves the value as changed. On Postgres it is an export's records under the opening `munus postgres backup` and a line feed, at format 1, read in one snapshot, so that only the port's restore begins an era, and a restore refuses any other bytes as unreadable; it turns the entries' trigger off inside its own transaction, which only the role that owns the store's tables may do, and with any other role it answers that the store is unusable, as the server refuses that role a privilege.

An export is one format for every store, number 4, which may change until the first release:

- it opens with `munus export` and a line feed, then the format's number;
- a number is 8 bytes, big-endian, below 2^63; an amount is 8 bytes of a signed integer; a text or bytes is its length as a number, then its bytes; a number that may be none is a byte 0, or a byte 1 and the number;
- then its records, each a byte for its kind and its fields, the kinds in this order, from 1: the store's time; each space's head; each entry with its content; each fact with its last step's revision and its due time; each party a fact names; each seat, prefix, interval and every seat of a role a fact covers, a kind each; each amount a step appended; each seat's head; each signal's last value; each count of refusals; each last time the plane could admit; each follower's saved cursor; each item served to a seat's head, at its place on the head; each last work under a hold; each fact ever keyed at a region, by the region's exact kept form; each kind of record the store does not keep; what each fact counts in; each turn, with 1 where it is open as written; each task a turn fetched, in the turn's order;
- a key is kept in the form the embedded store writes it;
- it ends with a byte 255, the count of records before it, and the 64-bit FNV-1a hash of every byte before the hash.

It carries no era, which an import is given, and none of a store's own index rows, which an import builds again. An import refuses an export in another format as `other_format`, with its number; an export whose seat's head advanced past the items it holds as `incomplete`, with the kind; and as unreadable another opening, a kind out of order, a field that does not read, another count or another hash. The hash finds an export torn, cut or changed by accident; it is no defence against a change made on purpose. A kind an export says its store did not keep is taken as none of it, by an import and by a restore alike, as that store moved forward by `munus migrate` holds none of it: a backup or an export taken before a migration is taken after it.

## Ending a process in the middle of a commit

A store that keeps what it commits past its process is held to it by a harness that ends a process in the middle of a commit, again and again. A child process commits steps and says, before each, that it begins it, and, after it, that it was acknowledged; the harness ends it with a signal it cannot catch, and then checks the store: every acknowledged step is there, nothing half-written is, and the store's own check of its data passes. A store that lacks durability is not run on it.

Two cases must fail on every such store, so that what the harness reads after a kill is known to find a fault where a kill falls inside it:

- a child that says a step was acknowledged before it commits it;
- the store opened with its journal switched off, or its nearest setting.

In each, the child holds itself inside its fault until it is ended, and the harness ends it there, so each breaks at its first kill on any machine. They say nothing of where in a step the kills of a run that must hold land.

A kill of a process loses nothing the operating system already holds. What it shows is whether what had reached the operating system is a whole prefix of the commits that holds every acknowledged step; whether a commit was flushed it never shows, and the embedded store holds that by the settings it reads back at every opening. On a hosted runner most drawn kills fall after a step's rows are written and before its acknowledgment, when the whole step is already with the operating system. So the embedded store's tests also stand a pair at the instant a journal is for: a child held after a step's rows and before the space's head moves, with a page cache of one page that spills so that part of the step has already reached the store's files, and ended there. The store as it ships, opened by its own opener, holds there: every acknowledged step, nothing of the held step, its check passing, and the step then taken again and landed. The same store with no journal breaks there. No case stands between the writes of one commit, since holding a child there would need a shim on the file layer, which is unsafe code; the rule of recovery the pair shows covers it: the write-ahead log is read up to its last commit and nothing after it.

On Postgres the process ended is a client, and the server rolls back what its connection left open; its pair holds a child once its commit's first flight has moved the space's head, before any row of the step is written, and ends it there: the commit as it ships, inside its transaction, holds, and the same commit with each statement committing alone breaks; a killed server is not held yet.

The embedded store on a file answers a commit once it is flushed: on Linux the flush is whole, and on macOS it reaches the drive, whose own cache a power cut can lose.

## The one commit

A step carries:

- the era its writer holds;
- the space's head as the read saw it;
- each signal it rests on, with the time of the value that was read;
- the entries of what fell due and then the act's entry, in the order of their revisions, each with its content kept apart;
- each fact it makes or moves, saying which, with the keys it is found by and what it counts in;
- what it adds to each measure, in the order a read sums it;
- what it serves to each seat's head, in order;
- the work under a hold it is, where it is one, which changes no fact;
- each signal's last value it rests on, by the bytes that were read, or none;
- each turn it opens, moves or ends, which is no fact, with the turn it was read at under its key, or none.

A step that lands keeps each item it serves after those served before to the same seat's head; keeps its work in place of the last under that hold, which, where the space holds the hold as a fact, makes the hold's due time the work's, removing it where the work states none, and counts as the hold's last move, after the step's own facts are written; counts each fact of it once at each region it is keyed at that it was never keyed at before; and keeps each turn in place of the one before under its key.

A generation, a revision, a time, an era, and the first and last point of an interval of seats are below 2^63. A call that names a greater one is refused whole under `too_large` and does nothing; it is not unavailable, and a retry is refused again. A commit checks this before anything else, so a step that is too large and of a stale era, or on a moved head, is refused as `too_large`.

The commit lands the step only when all three of these hold:

1. the step's era is the store's;
2. the space's head is the one the step expects;
3. each signal it rests on still has, as its last value, the one that was read: by its time for a guard, and by its bytes, or none, for a value;
4. each turn it carries is still, under its key, the one it was read at, or there is none where none was read.

When the era differs, the commit is refused. When the head moved, the commit says so and gives the head as it is now. When the head is in place and a signal changed, it names each signal that changed, its guards' and then its values', in the order the step names them; a signal of which no value was ever kept has changed for a guard. When only a turn moved, it names each turn that did. In each case nothing is written.

A step is also refused when:

- it holds no entry;
- an entry does not follow the one before it: in the same generation at the next revision, or at a later generation and any later revision;
- an entry takes a time before that of the entry it follows;
- an entry's author already has an entry under its id from an earlier step;
- a fact it makes is under an id that already names a fact of its space (`made_twice`): an id names one thing, so a count of made ids that went back is refused, and the fact the id names stands. A fact it moves is written in place of the one before.

These are checked in that order, each over the whole step before the next. An entry's author, for an id and for a count, is the principal and the seat it named, the scope's owner, or the plane, and never the capacity or the chain of holds it named; the owner is an author apart from the same principal at a seat. The entries one step holds under one author and id are one act's, as a take the act lands on its way and the act's own entry are, and each is kept at its place among them, in the step's order: an act is held once, and grows by no later step. A store that has not built an act of several entries refuses such a step as not built.

## The anchor

Beside the store stands an anchor: one record outside what a backup restores. It holds:

- the store's era;
- each space's generation;
- the last signed checkpoint;
- the counts from which the plane makes its ids: from a count, the next id is the one after it;
- each space's highest revision issued.

It has three calls: `read`; `advance`, which moves forward the values it names; and `record`, which records a checkpoint in place of the last. A value that is not after the one held is refused, and nothing is written. An advance is taken in the order it names its values, and each must be after what stands when it is reached: a generation, a count or a highest revision issued named twice at one value is refused, and named twice ascending, the last stands. Nothing in the anchor goes back. Every number it holds is below 2^63: a value or a checkpoint's number that is not is refused under `too_large`, before any other check, and nothing is written. An anchor that outlives its process holds, after a call cut short by the process's end, what stood before the call or what the call answered, never a part of each. `MemoryAnchor` keeps an anchor in memory.

`FileAnchor`, of the crate `munus-anchor-file`, keeps it in one file. The file is made once, where nothing is, and opened after: a missing file is never made again by a start, since it would read as a new anchor and hide a restore that brought an old store back; only `munus restore` makes one, beside the copy it puts back. Its bytes are an export's form of records under the opening `munus anchor` and a line feed, at format 1: the era, each generation, each count, each highest revision issued and the checkpoint, each key once and in order, then the end record and its hash; a file at another format is refused in words. A change takes the exclusive lock of `<name>.lock` beside the file, reads the file as it stands, applies the port's rule, writes the whole file to `<name>.next`, flushes it, renames it over the file and flushes the folder; a read takes no lock. Its limits:

- The whole file is read and written at every call: at 10,000 spaces, each with a generation, seven counts and a highest revision issued, the file is 3.4 MB and an advance took 170 ms and a read 118 ms, in a build with no optimisation on a laptop under a load of about 15.
- One lock orders every space's advances, and a holder that is stopped, and not ended, holds every writer until it goes on.
- The anchor's file lies outside whatever copies the store's files, which the anchor cannot see, so the host's check of that is owed.

`ObjectAnchor`, of the crate `munus-anchor-object`, keeps it in one object, `<prefix>/anchor`, of a bucket of a server that speaks S3's protocol, in the file's bytes. Before anything else, every opening makes a probe object beside it, `<prefix>/anchor.probe`, refuse a second create and an update on an ETag the server never gave, or the anchor is not opened: a server that ignored those conditions would let a second writer overwrite the first. The probe is never deleted. `new` then makes the anchor by a create that the server refuses where an object is, and `at` opens one made before; a missing object is never made again. A read is one request for the bytes and their ETag. An advance or a record reads, applies the port's rule and writes the whole object by an update conditional on the ETag it read, so a second writer is refused by the server and never overwrites; a race lost is read again and ruled again, at most 64 times, then answers `unavailable`. A write is one request that carries the whole object, its length and its signed hash, so a write cut short is refused and the object holds what stood or what was answered; that the server keeps what it acknowledged is the server's own. A write whose answer was lost is `unavailable` too, and the caller reads again: the client sends no request twice. That it signs the body's hash and sends nothing twice are each one setting of the client, held by review. Its keys come from its settings alone. Its limits:

- It holds only as well as the bucket it is given: the bucket's replication, its versions and its lifecycle lie outside the anchor's sight, so the host's check that nothing removes the object or brings an older version of it back is owed.
- A plain `http` endpoint is taken only on the loopback address, since a reply that is not sent over TLS can be changed on its way.
- The whole object is read and written at every call, as the file is, and every space's advances race on the one object.

The highest revision issued and each count of made ids are kept by a block reserved ahead, which is the plane's duty: a block is 64 revisions, or 64 ids of a kind. The anchor holds a revision at or past every revision a step of the space has landed at, and each count at or past every id of its kind made: before the plane lets a step land past either, it advances the anchor a block ahead, the block holding the step's last revision or id and those after it, and commits the step only once the anchor answers, so that the anchor is written once a block and not once a step. The plane holds in memory what it last read of its anchor or advanced it to, and a conversation reads that, and the anchor only where the plane holds nothing of it: the first after a start, after the space is made, and after an advance that failed, refused or unanswered. What it reads of the anchor it takes as spent: it makes no id at or below a count it read, so the ids of a kind are not consecutive: after a start, or where another server, or another machine on the same store, passed the mark, they go on past a block; and an advance names each count first one past the mark the plane holds, which the anchor refuses where another writer passed it. So the anchor is written before the first step after a start that makes an id of a kind, before each step that makes an id past its count or lands past the highest revision issued, and never on a read. A restore through the store's port, of a place kept or of one lost and put back in a new place, moves the store's era and writes nothing to the anchor. The first start after it moves the anchor, in one write, to that era and each space the anchor holds to its next generation, but for a space that has issued no revision, which has landed nothing a copy could hold; each space moved then records the restore at its own start: it commits the restore's own entry, past the space's highest revision issued, and the end of each hold the copy holds live. A start ended between the two writes, or two starts at once, leave each space's restore recorded once. A server that served the store as it was restored serves it no more, whether or not another start has moved the anchor since: every act and read stops as not built until it is restarted. A start that finds the store's head past what its anchor holds is refused `anchor_behind`, and one that finds the store at an era before its anchor's, a copy older than the last restore put back by hand or an anchor that is not the store's own, another store's or one that served before the store was made anew beside it, `era_behind`. Neither writes anything of the ledger; an anchor that held no generation of the space has been given its first before `era_behind` is found. A copy of the store put back by hand is not a restore through the port; the way to do that, which keeps the anchor as it stands, is [A store across releases](#a-store-across-releases). A store's part is to land a later generation at any later revision; the operator's calls are told nothing of the anchor.

## A server on Postgres, and `munus migrate`

A server keeps its store on Postgres where its settings say `store.kind = "postgres"` ([the settings](settings.md)): the database's address in `store.url`, with no password; the password, where the address's user needs one, in `MUNUS_STORE_PASSWORD` or in the file `store.password_file` names, read again at each new connection, so that a rotated password needs no restart; the schema in `store.schema`, `munus` unless it names another; how many connections it holds for its calls in `store.pool`, beside one for its courier's loop; how long a connection is waited for in `store.timeout`; and the directory that keeps its anchor, and the start's lock, in `store.data`. No password is ever said: `munus config show` says `(hidden)` for one given apart, and says an address with any credential in it redacted; a start says where the password is given.

An address is read one way, by the settings' check and the store alike: its keys decoded and matched whatever their case, so that `SSLMODE` and `ssl%6Dode` are `sslmode`. An address that gives a key twice, in its query or in its head and its query, that names a key the store does not read, or that holds a password in any form, as its user's, a `:` before the first `@` of what the store hands the driver, its head as given and its query encoded, or as `password=` in its query, is refused as `settings_refused`, naming the key given twice or not read, and never a part where a password may stand. An `@` in its query, its bundle's path, or its database's name after a user is read as written, and a server connects with the address as its settings name it. An address with no user whose database's name holds an `@` after a port, such as `postgresql://db:5432/mu@nus`, is refused as holding a password, since the driver reads it as the user `db` with the password `5432/mu` at the host after the `@`: write that `@` as `%40`.

TLS is `verify-full`: the server's certificate verified against the CA bundle `store.ca` names, its roots alone, and its name against the address's host; or the same named in the address, `sslmode=verify-full&sslrootcert=<bundle>`. Production refuses an address that does not verify its server against a bundle, as `settings_refused`; a start that cannot trust its server as its address asks is refused as `store_untrusted`.

A connection the server ended, as a restart does, or a pooler in front of it, or the network, is opened again as the next call takes it, within `store.timeout`: only a call that met the end answers `unavailable`, and the calls after it run on a fresh connection. A commit that met it may have landed, as any whose answer was lost, and its retry under the act's id is answered as it was recorded.

No wait of a server's on its store is left without a bound, since a server that hangs answers nothing and closes nothing. A connection, the start's or one opened again in a lost one's place, is waited for at most `store.timeout`: its handshake, its settings, the user's rights the start reads, and the store's version read back; past it, the start is refused as `database_refused`, and a call answers `unavailable`. A call waits for the server's answers at most thirty seconds, past the ten a commit or a keep over a value waits on a lock: past them its connection is cut, the call answers `unavailable`, and the next call opens a fresh connection. A deadline that passes just as a call lets its connection go cuts it before the next call takes it, or not at all, so that a later call never meets a cut meant for an earlier one. A commit cut so may have landed, as any whose answer was lost, and its retry under the act's id is answered as it was recorded.

A server opens its store at the version this program reads, and at no other, and moves nothing. At its start it checks the server's version, PostgreSQL 16 or later, and the settings a commit's durability rests on; its TLS as configured; the schema's version against the program's; and its user's rights on its schema: `USAGE` there, and `SELECT`, `INSERT`, `UPDATE` and `DELETE` on each table of the store's. A schema that holds nothing, or a store at an older version, is refused as `schema_unmigrated`, whose fix is `munus migrate`; anything else the database refuses, or holds that the store does not take, such as a table of another's in the store's schema, as `database_refused`, naming what it found. A start whose anchor holds nothing of a space the store has served, as one whose `store.data` was lost or names another directory, is refused as `anchor_unmatched`, naming the space and the directory, and makes no anchor there: an anchor made beside a store that has served could issue a revision twice.

`munus migrate`, on the same settings as `serve`, holds readable the password's file they name, and not the workload token's, since it rings no door; it makes the store's tables in an empty schema, or moves a store made at the fifth version or after forward, and does nothing to a store at this version; `--plan` says what it would do and changes nothing. It speaks to `store.migrate_url`, the database's own address where `store.url` goes through a pooler, since it holds an advisory lock of its session's for its run: the one session lock the store ever takes. Of two migrations at once, the second waits on the first's lock and then finds the store made. It waits thirty seconds at most, and is then refused as `schema_locked`, having changed nothing, whose code, `transient`, says that the same migration may pass later: the first lets the lock go when it ends, and one that was killed only once the statement it had in flight ends. A migration, planned or applied, waits at most `store.timeout` for its connection, its settings and the user's rights it reads, and is then refused as `database_refused`; and thirty seconds for another migration's lock. Past its rights check, a migration bounds only its wait for another migration's lock; a server that hangs then, at the lock's own statements or in a plan's reads, is waited for as long as it takes. What it reads and makes once it holds the lock has no bound either: a change to a large store's tables takes as long as it takes, and a migration is run by hand, where a server that hangs is seen. It needs `USAGE` and `CREATE` on the schema to make the store there, or to move it forward, which makes tables; a server's user then needs its rights on the tables made. It never makes a database, a schema, a role or an extension, and it never moves a store back to an older version: a newer one is refused as `store_ahead`. A store in memory or in a directory is made, and moved forward, at its start, and `munus migrate` says it needs nothing.

## A store across releases

A release reads what the releases before it wrote, and writes in its own spelling what it writes from then on: an upgrade is a stop and a start on the same store, and an agent goes on with the turn it had open. It goes forward only.

A store says how new it is. Each start, and each `munus migrate` that applies, reads the store's mark before it writes anything, and raises it to its own spelling where it is lower or absent, before the server makes its space or says `server.ready`; where the mark is its own already, it writes nothing. The mark is the spelling's number in decimal digits, a form that never changes, kept beside the ledger, so a backup and an export carry it with every other value kept there. A release put back on a store whose mark is past its own, or whose schema is at a later version, refuses to start, as `store_ahead`, and writes nothing to the store or its anchor; `munus migrate` refuses it alike. A mark in a form a release cannot read is a later release's, and is refused the same way, as `unknown`.

Two servers on one store on Postgres, one of them a later release: the later one marks the store as it starts; the earlier one, already running, goes on serving as it does now, and is refused at its next start.

To go back to an earlier release after an upgrade:

1. Stop the server.
2. Leave the store as it is: the earlier release cannot read what the later one wrote, and a store is never moved back.
3. Either start the later release again on it, or put back the copy of the store taken, with the server stopped, before the upgrade, and start the earlier release on that copy, keeping the anchor as it stands: never put back the anchor with the store. The ids the plane makes are then never made twice, since the anchor kept their counts. A release up to 0.1.0-alpha.7 says in its own `store_ahead` fix to restore the anchor with the store: keep the anchor all the same.

What the later release served after the copy was taken is not in it: a task made since reads as nothing, and an act made since and made again by its author under its id is a new act. The revisions it was served at are issued again, to other entries, so a revision kept from after the copy names another entry. The incarnations given since, each the generation of a registration, are given again, since a seat's count of the holds begun at it is kept with the ledger. The earlier release cannot tell that a restore happened.

So keep a copy of the store alone, taken before an upgrade while the server is stopped, where you may want to go back. In a data directory the store is the file `ledger` and, where they stand beside it, `ledger-wal` and `ledger-shm`, which a stop that was not clean leaves holding entries `ledger` does not yet hold: copy them together with the server stopped, and put them back together in place of those the later release left, removing any it left that the copy does not hold; the anchor is the file `anchor`; on Postgres the store is its schema, and the anchor stays in `store.data`.

What each release reads and writes, and so which number in a refusal's `holds` names which release:

| Release | Spelling | Embedded store's schema | Postgres store's schema | Marks the store |
|---|---|---|---|---|
| 0.1.0-alpha.1 | 1 | 12 | 5 | no |
| 0.1.0-alpha.2 | 1 | 12 | 5 | no |
| 0.1.0-alpha.3 | 3 | 13 | 6 | no |
| 0.1.0-alpha.4 | 4 | 13 | 7 | no |
| 0.1.0-alpha.5 | 6 | 13 | 7 | yes |
| 0.1.0-alpha.6 | 6 | 13 | 7 | yes |
| 0.1.0-alpha.7 | 7 | 13 | 7 | yes |
| 0.1.0-alpha.8 | 7 | 13 | 7 | yes |
| 0.1.0-alpha.9 | 7 | 13 | 7 | yes |

Each release reads every spelling and schema below its own. Whoever cuts a release adds its line here, as [the release's steps](release.md) say.

## A copy of the store, `munus backup`

`munus backup --to <file>`, on the same settings as `serve`, writes the store's backup to a new file, beside any server that serves it, and stops none. With `--data`, or `store.data`, it copies the store in that directory; on Postgres, the store in `store.schema`, through `store.url`. It opens the store as it stands, at its own version, and changes neither its content nor its version; as any opening of a data directory's store does, it applies to `ledger` a log that a stop which was not clean left in `ledger-wal`, and then removes the log, so the file's bytes may change though what it holds does not. A store it cannot read is refused as `store_uncopied`, by `why`: `none` where there is no store, since a backup makes none; `behind` where it is at a version before this release's, and `ahead` where a later release wrote it, each copied with the release that serves it, or by hand as [a store across releases](#a-store-across-releases) says, never started or migrated first; `unreadable` otherwise. A server in memory keeps nothing to copy, so the command needs `--data` or a store on Postgres. A `--to` in the data directory, or under it, is refused as `invalid_value` before anything is read: a copy there could be taken for the store's own file or its log.

The copy is the store's own backup, as [the bytes of a backup](#the-bytes-of-a-backup-and-of-an-export) give it, at one revision of every space even while a server writes, and never the anchor. It comes back only through the port's restore, into a store of the same kind. The command prints the copy's path, its length and its sha256, and the head of each space it holds: its generation and its revision.

It writes the copy to a draft beside `--to`, readable by its owner alone, flushes it, and only then links it at `--to`, so that a copy is at `--to` whole or not at all. It never writes over anything: a file, a directory or a link already there is refused as `copy_unwritten`, with `why` `exists`, before the store is read, and so is one that comes there while the copy is written. A volume with no room left is refused with `why` `full`, and a directory that is missing or that this user may not write, or a volume that keeps no hard links, as some removable and network volumes do, with `why` `unwritable`. Each refusal removes the draft and leaves `--to` as it was. A kill ends it with no line on its output. The limit of 300 seconds ends it as `timed_out`, printed while the copy is still being read or written; the program then exits without removing its draft. Either can leave a draft beside `--to`, named `.<name>.draft.<hex>` after the name `--to` gives, readable by its owner alone, empty or holding part of a copy. A run made again writes a new draft and removes none; a draft is safe to remove by hand. A store whose copy takes longer than the limit is never copied by running the command again: copy it by hand, as the next paragraph says.

The copy is held whole in memory before a byte is written, twice at its peak, as every backup is: at ten thousand steps of a kilobyte, about 51 MB in a directory and 12 MB on Postgres. Past what the host's memory holds, the process is ended by the system, or ends itself, with no line on its output and a draft left as a kill leaves one; inside a server's own container, the system may end the server instead. Copy such a store by hand with every server on it stopped, as [a store across releases](#a-store-across-releases) says, or on Postgres with the database's own tools, such as `pg_dump` of the store's schema. The plane cannot see a restore of such a copy: put it back only as [a store across releases](#a-store-across-releases) puts back a copy by hand, keeping the anchor as it stands.

## A restore of the store, `munus restore`

`munus restore --from <file>`, on the same settings as `serve`, puts back a copy that `munus backup` wrote in place of the store a server keeps in `--data`, or `store.data`, beginning a new era; it brings the anchor up to the copy, making it where none stands, and never lowers it. A store on Postgres is not restored by this release: it is refused as `not_built` before the copy or the store is read. A server in memory keeps nothing to put back, so the command needs `--data`.

It takes `--plan` or `--apply <digest>`, one of them. `--plan` reads the store as it stands, the anchor and the copy, and says what the restore would do, writing nothing of the store's content or the anchor's: the copy's length, sha256 and heads; the store's era and heads, or that none stands; `lost`, for each space of a standing store, how many entries it holds past the copy's head there, all of them where the copy lacks the space; whether an anchor stands, and each value of it the restore raises, from what it holds to what the copy needs; the era the restore begins; and the plan's digest. The digest covers the canonical `--data`, the copy's sha256 and the store by its era and heads, which every act moves, and not the anchor. It offers its own line with `--plan` replaced by `--apply` and the digest, but where a word of it passes 128 characters, and first `munus backup` where a store stands, since the restore replaces it. `--apply` reads the copy once, makes the plan again and restores only where its digest is the one named, putting back the bytes it hashed; otherwise it is refused as `restore_moved`, naming both digests and the store as it now stands, and writes nothing: plan again. Reading the settings makes the data directory and its lock's file where they are missing, as a start does, and opening the store applies a log a stop which was not clean left.

Both run under the lock that a start of these settings takes, taken without waiting, so run a restore with the server's own settings: other settings may name another file to lock in the same directory. A start holds it only while it opens the store and makes its space, so a restore beside one is refused as `store_unrestored` with `why` `locked`. A serving server holds no lock. Stop every server on this store before `--apply`: one left running does not serve what the restore puts back, and what it takes after the plan is lost. Where the ledger stands in `--data`, the restore lands in the file the server has open, and from then on the server refuses each act until it is restarted; an act that lands between the apply's check and the port's restore is replaced, and `lost` does not count it. Where the ledger was moved out of `--data`, or removed, while a server still has it open, the restore puts the copy back into a new file, and the server goes on serving the old one, at the old era, until it stops: what it takes after the plan is lost at its next start. The apply's steps, in order:

1. Where no `ledger` stands, it makes a draft of one beside it, `ledger.draft`, which no start reads, removing first a draft an earlier apply or start left there.
2. Where the anchor holds anything, it raises each count of made ids and each highest revision issued that the copy needs above what the anchor holds.
3. It puts the copy back through the store's port, at the era one past the later of the store's and the anchor's, each read just before: into the draft, where there is one. The draft is then closed, its log folded into its file, moved to `ledger` in one rename, and the directory flushed, so that the move outlasts a crash.
4. Where no anchor stands, it makes one. It then raises every value still below what the copy needs, each space's generation among them; the era is never raised.

The order is what keeps a kill safe. Cut short before the port's restore, it leaves the store as it was beside an anchor with numbers skipped. Where no ledger stood, cut short before the draft is moved, it leaves no ledger but the draft, so a start does what it did before the apply: it refuses beside an anchor that holds anything, and beside none it serves the directory as a new one, removing the draft. Cut short after it, it leaves a store that every start refuses, for no anchor, a space the anchor lacks or a generation behind, or one a start finds restored whole. A value another writer raised past the copy's is left as it is. The era begun is the later one because a start refuses a store at an era before its anchor's as `era_behind`, and serves one at its anchor's own era as it stands, with no record of the restore. The next start records the restore as a restore through the port is recorded, each space at its next generation, past every revision issued.

Where the apply takes a value of the anchor from the copy, both the plan and the apply say: "The apply takes these values of the anchor from the copy, so what was given after the copy is not known: a revision, a bookmark, a token or an id given since may be given again here, and the generation tells the two apart only where the store was not itself restored after the copy was taken." So take a new copy once a server has started after a restore: a copy older than a restore, put back where no anchor stands, can reach the generation that restore began.

A copy it cannot put back is refused as `copy_unfit`, by `why`: `other_kind`, no backup of this kind of store; `other_release`, an image at another schema version, with `holds` and `reads`; `time_ahead`, a copy whose time is past this machine's clock, which a restore would keep, since the store's time never goes back. A store or an anchor it cannot read or write is refused as `store_unrestored`, by `why`: `behind`, a store at a version this release does not open, whose `ledger`, `ledger-wal` and `ledger-shm` are moved out together, kept, so that the restore drafts a new one; `locked`; `unreadable` and `unwritten`; and `full`. A store or an anchor a later release wrote is refused as `store_ahead`. `restore_moved` and `copy_unfit` come before anything is written. `store_unrestored` can come after a write: after the anchor's numbers are raised (step 2), or after the port's restore has landed (step 3), where the draft cannot be moved into place or the anchor made or raised (step 4). A restore stopped part-way, by a refusal or a kill, is finished by planning and applying again: the plan says what stands, the store at the era the apply began where the port's restore landed, and the apply puts the copy back and brings the anchor up to it. A `--from` that names no regular file once its links are followed, a directory, a pipe or a device, is refused as `invalid_value` before a byte of it is read. The plan and the apply hold the store's contents whole in memory three times at their peak: the copy, its image as the store reads it, and the store's own backup, whose heads the plan reads. Past what the host's memory holds, the process is ended by the system, or ends itself, with no line on its output, leaving what a kill at that point leaves, which planning and applying again finishes; inside a server's own container, the system may end the server instead. Put back such a copy by hand with every server on it stopped, as [a store across releases](#a-store-across-releases) says.

## What a store never does

- It never ends a fact by itself.
- It never decides: it keeps what it is given.
- It never reads what the plane wrote of an entry or a fact; it keeps the bytes and the keys.
- It never reserves an item for a time.

## Not in the port yet

- a search group: an entry's vector written, the index asked;
- the retirement of what lies behind a stated horizon;
- the removal of an entry's content for a redaction;
- the start of an era at the promotion of a replica.

Each store carries its own migrations and its schema's version.
