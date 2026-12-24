# Reasons

Every refusal that munus gives names its reason, and its code, which sets the exit class that a command ends with. Each reason has a page here, which says what happened, its causes, what to do and what the refusal's details carry. `munus describe <reason>` gives the same entry from the program you run. These pages are written from the registry of reasons by `cargo xtask gen`: edit the registry, never a page.

## Codes and exit classes

| Code | Exit class | What it means |
|---|---|---|
| `generic` | 1 | A refusal that no other code describes. |
| `usage` | 2 | The command was called in a form it does not take. |
| `not_found` | 3 | What the command was asked about does not exist. |
| `refused` | 4 | The plane's state or one of its rules refused the act. |
| `unauthenticated` | 5 | The caller is not authenticated. |
| `invalid_input` | 6 | The input does not have the shape the command takes. |
| `transient` | 7 | The command could not finish, and the same call may succeed later. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing. |

## Reasons

| Reason | Code | What happened |
|---|---|---|
| [`about_on_a_selection`](reasons/about_on_a_selection.md) | `invalid_input` | The send to a selection states a fact it is about. |
| [`agent_unfit`](reasons/agent_unfit.md) | `generic` | The agent at the card's URL cannot be fronted: its card, its interface, its credential or its address is one this runtime cannot use. |
| [`anchor_behind`](reasons/anchor_behind.md) | `generic` | The store holds entries past what the anchor beside it holds: the anchor is older than the store, so the server did not start. |
| [`anchor_unmatched`](reasons/anchor_unmatched.md) | `generic` | The anchor in the start's data directory holds nothing of the space that the store on Postgres has served, so the start cannot tell which revisions the store has issued. |
| [`answer_a_copy`](reasons/answer_a_copy.md) | `refused` | The answer names a set of copies, which no answer completes. |
| [`budget_without_task`](reasons/budget_without_task.md) | `invalid_input` | The act states a budget, and opens no task to carry it. |
| [`built_in`](reasons/built_in.md) | `refused` | The act would declare or amend a role named `owner`, the scope's built-in role, or take or offer one of its seats. |
| [`burst`](reasons/burst.md) | `refused` | A message would pass the burst, the limit on what one principal says within a minute. |
| [`busy`](reasons/busy.md) | `transient` | The server holds as many waits as it takes, or is stopping and holds none, so it did not hold this one. |
| [`cancel_the_root`](reasons/cancel_the_root.md) | `refused` | The act would cancel or amend one copy of a set under a line. |
| [`cap`](reasons/cap.md) | `refused` | The send would pass the cap of gated tasks at an address it names. |
| [`capacity_ended`](reasons/capacity_ended.md) | `refused` | The act names a capacity, a hold or a grant, that has ended or is not its author's. |
| [`charter_refused`](reasons/charter_refused.md) | `generic` | A role that the start's `charter.roles` declares could not be made to stand as the charter says, so the server did not start. |
| [`chartered`](reasons/chartered.md) | `refused` | The role is declared by the server's settings, `charter.roles`, which alone change it. |
| [`closed`](reasons/closed.md) | `refused` | What the act is on has ended. |
| [`copies_on_a_selection`](reasons/copies_on_a_selection.md) | `invalid_input` | The send to a selection states copies other than one. |
| [`copy_unfit`](reasons/copy_unfit.md) | `generic` | The file that `--from` names is no backup this store can put back, and nothing was restored. |
| [`copy_unwritten`](reasons/copy_unwritten.md) | `generic` | The backup's copy could not be written at the path that `--to` names, and nothing was written there. |
| [`credential_refused`](reasons/credential_refused.md) | `unauthenticated` | The server did not take the credential that the command sent. |
| [`credential_unusable`](reasons/credential_unusable.md) | `generic` | The command got no credential that it can send. |
| [`data_unusable`](reasons/data_unusable.md) | `generic` | The start cannot serve the data directory that `--data` names, as the directory stands. |
| [`database_refused`](reasons/database_refused.md) | `generic` | The store's database refuses what the start, the migration, the backup or the restore needs of it, or holds what the store does not take. |
| [`door_unreachable`](reasons/door_unreachable.md) | `invalid_input` | The door names a URL at which the plane never rings a bell. |
| [`empty_selection`](reasons/empty_selection.md) | `invalid_input` | The send names a selection of no seats. |
| [`era_behind`](reasons/era_behind.md) | `generic` | The store is at an era before its anchor's, so the server did not start. |
| [`fetch_unnamed`](reasons/fetch_unnamed.md) | `refused` | The pull names no task. |
| [`foreign_host`](reasons/foreign_host.md) | `usage` | The call named a host other than `127.0.0.1` or `localhost`. |
| [`full`](reasons/full.md) | `refused` | The take would take a place at a seat whose places are all held. |
| [`gated`](reasons/gated.md) | `refused` | The act is on a task that waits at a cap. |
| [`hops`](reasons/hops.md) | `refused` | The send would open a task deeper in a chain of sends than the guard on hops allows. |
| [`id_conflict`](reasons/id_conflict.md) | `refused` | Another act of the author is recorded under the act's id. |
| [`internal_error`](reasons/internal_error.md) | `generic` | The program met a fault of its own, and what was asked may or may not have been done. |
| [`invalid_setting`](reasons/invalid_setting.md) | `usage` | A setting's value is not one that the setting takes. |
| [`invalid_usage`](reasons/invalid_usage.md) | `usage` | The command was called in a form that it does not take. |
| [`invalid_value`](reasons/invalid_value.md) | `usage` | An option's value is not of the type that the option takes. |
| [`key_unusable`](reasons/key_unusable.md) | `generic` | No session can be kept at the key that the worktree's name gives: spelt as a file's name, it is longer than a file's name may be. |
| [`keys_unavailable`](reasons/keys_unavailable.md) | `transient` | The keys of the token's issuer could not be read, so the server could not check the call's token. |
| [`limit_chartered`](reasons/limit_chartered.md) | `refused` | The guard's line ([§6.7](spec/kernel.md#67-the-default-guards)) is set by the server's settings, `charter.limits`, which alone change it. |
| [`limit_refused`](reasons/limit_refused.md) | `generic` | A guard's line ([§6.7](spec/kernel.md#67-the-default-guards)) that the start's `charter.limits` sets could not be made to stand as the charter says, so the server did not start. |
| [`line_below_one`](reasons/line_below_one.md) | `invalid_input` | The send's line asks for fewer than one copy to close its set. |
| [`line_over_one_copy`](reasons/line_over_one_copy.md) | `invalid_input` | The send states a line over a single task. |
| [`line_past_copies`](reasons/line_past_copies.md) | `invalid_input` | The send's line asks for more tasks than the send opens. |
| [`malformed`](reasons/malformed.md) | `invalid_input` | The call is not in the form that its route takes. |
| [`missing_option`](reasons/missing_option.md) | `usage` | An option that the command requires is not given. |
| [`more_copies_than_places`](reasons/more_copies_than_places.md) | `invalid_input` | The send asks for more copies at one seat than the seat has places. |
| [`negative_cost`](reasons/negative_cost.md) | `invalid_input` | The cost is below zero. |
| [`no_change`](reasons/no_change.md) | `refused` | The act would change nothing. |
| [`no_credential`](reasons/no_credential.md) | `usage` | The command has no credential for the server it reaches. |
| [`no_offer`](reasons/no_offer.md) | `refused` | The take names no amendment offered of the task that its author may take. |
| [`no_power`](reasons/no_power.md) | `refused` | The principal has no power to make the act. |
| [`no_server`](reasons/no_server.md) | `usage` | No server is named for the command to reach. |
| [`no_session`](reasons/no_session.md) | `not_found` | No session is kept at the command's key, so it knows no server or seat to call. |
| [`no_such_fact`](reasons/no_such_fact.md) | `refused` | The act names an id that names no fact its author may see. |
| [`no_such_turn`](reasons/no_such_turn.md) | `refused` | The act names a turn that the principal has not pulled, as the seat the act is made as, since it last took that seat, or that it has already attended. |
| [`not_a_registration`](reasons/not_a_registration.md) | `refused` | The door or the card names a hold that is no registration. |
| [`not_an_ask`](reasons/not_an_ask.md) | `refused` | The addition names a set of copies, which has no expected set to add to. |
| [`not_asked`](reasons/not_asked.md) | `refused` | The answer is made as a seat outside the ask's expected set. |
| [`not_built`](reasons/not_built.md) | `generic` | The plane has not built what the call asks for. |
| [`not_custodian`](reasons/not_custodian.md) | `refused` | The principal does not have the task in custody as the seat the act is made as. |
| [`not_distinct`](reasons/not_distinct.md) | `refused` | The witness is the grantor that the gate asks another witness than. |
| [`not_eligible`](reasons/not_eligible.md) | `refused` | The role does not admit the principal that would take its seat. |
| [`not_fetched`](reasons/not_fetched.md) | `refused` | The send names a parent that its turn did not fetch. |
| [`not_held`](reasons/not_held.md) | `refused` | The pull names a task that the puller does not have in custody at the seat it pulls at, so it fetched nothing. |
| [`not_holder`](reasons/not_holder.md) | `refused` | The principal does not hold the seat, the hold or the task that the act needs, or may not act as `owner`. |
| [`not_owed`](reasons/not_owed.md) | `refused` | The principal did not send the task that the act would cancel. |
| [`not_running`](reasons/not_running.md) | `generic` | No server answers at the address that the session names. |
| [`not_set_aside`](reasons/not_set_aside.md) | `refused` | The act would offer again a task that is not set aside. |
| [`nothing_to_send_again`](reasons/nothing_to_send_again.md) | `not_found` | The session keeps no act under this id whose answer was lost. |
| [`nothing_to_wait_on`](reasons/nothing_to_wait_on.md) | `not_found` | The wait's id names no task that the session sees, and no message it sees that opened one. |
| [`one_copy_each`](reasons/one_copy_each.md) | `refused` | The take would give one principal a second copy of what was said at one seat. |
| [`over_budget`](reasons/over_budget.md) | `refused` | The send would give more than is left of the budget it draws on. |
| [`overrun`](reasons/overrun.md) | `refused` | The send would draw on a budget that has been passed. |
| [`pair`](reasons/pair.md) | `refused` | A message would pass the limit on exchanges between two parties. |
| [`parent_unnamed`](reasons/parent_unnamed.md) | `refused` | The send names a turn that fetched several tasks, and none of them as its parent. |
| [`parent_without_turn`](reasons/parent_without_turn.md) | `invalid_input` | The send names a parent and no turn. |
| [`plan_digest`](reasons/plan_digest.md) | `refused` | The apply names no plan its author made as the seat it acts as. |
| [`plan_ended`](reasons/plan_ended.md) | `refused` | The apply names a plan that no longer waits. |
| [`port_taken`](reasons/port_taken.md) | `generic` | The server could not listen at the port that its start names, on `127.0.0.1` or the address that `listen.address` names. |
| [`rate`](reasons/rate.md) | `refused` | A message would pass the rate, the limit on what one principal says within an hour. |
| [`reason_class`](reasons/reason_class.md) | `invalid_input` | The refusal of the task states a reason of no class. |
| [`repeat`](reasons/repeat.md) | `refused` | A message would repeat one from the same seat to the same address that is still unattended. |
| [`restore_moved`](reasons/restore_moved.md) | `generic` | The store or the copy is no longer as the plan that `--apply` names read it, and nothing was restored. |
| [`revoked`](reasons/revoked.md) | `refused` | The take's principal is revoked in the space. |
| [`schema_locked`](reasons/schema_locked.md) | `transient` | Another migration holds the schema's lock, so this one changed nothing. |
| [`schema_unmigrated`](reasons/schema_unmigrated.md) | `generic` | The store's schema holds no store yet, or one older than this `munus` reads. |
| [`selection_cap`](reasons/selection_cap.md) | `refused` | The selection names more seats than the line on selections allows. |
| [`selection_repeats`](reasons/selection_repeats.md) | `invalid_input` | The selection names a seat more than once. |
| [`server_not_plain`](reasons/server_not_plain.md) | `usage` | The session at the command's key names a server whose host is not plain, in itself or in an act it keeps, so the command calls no server. |
| [`server_untrusted`](reasons/server_untrusted.md) | `generic` | The command did not call the server, because it cannot trust the server with the token. |
| [`settings_refused`](reasons/settings_refused.md) | `generic` | The start's settings hold a value that its mode does not serve, or that no setting takes. |
| [`share`](reasons/share.md) | `refused` | The send would pass its principal's share of the cap of gated tasks at an address it names. |
| [`store_ahead`](reasons/store_ahead.md) | `generic` | A later release of munus has written this store, in a form this one does not read. |
| [`store_uncopied`](reasons/store_uncopied.md) | `generic` | The backup could not read the store that its settings name, and wrote no copy. |
| [`store_unopened`](reasons/store_unopened.md) | `generic` | The start could not open the store or the anchor that its data directory keeps, or make its space there. |
| [`store_unrestored`](reasons/store_unrestored.md) | `generic` | The restore could not read or write the store or the anchor that `--data` names, and did not finish. |
| [`store_untrusted`](reasons/store_untrusted.md) | `generic` | The start cannot trust the store's server as the store's address asks. |
| [`superseded`](reasons/superseded.md) | `refused` | A newer start of the same registration has replaced the runtime that made the act. |
| [`taken`](reasons/taken.md) | `refused` | The take is of a task that is not its author's to take: another holds it, or the author holds no seat the take lands at. |
| [`timed_out`](reasons/timed_out.md) | `transient` | The command did not finish within the time that its leaf allows. |
| [`token_refused`](reasons/token_refused.md) | `unauthenticated` | The server did not take the call's token as one that an issuer it trusts made for it. |
| [`token_unreadable`](reasons/token_unreadable.md) | `generic` | The token at the path that the session names is missing, or this user cannot read it. |
| [`too_large`](reasons/too_large.md) | `invalid_input` | The call's body is longer than the server takes. |
| [`turn_ended`](reasons/turn_ended.md) | `refused` | The act or the pull named a turn that has ended. |
| [`turn_unnamed`](reasons/turn_unnamed.md) | `refused` | The send states no turn while its registration has a turn open at the seat. |
| [`unauthenticated`](reasons/unauthenticated.md) | `unauthenticated` | The server did not let the call in. |
| [`unavailable`](reasons/unavailable.md) | `transient` | The plane's store did not answer, and what was asked may or may not have been done. |
| [`undeclared`](reasons/undeclared.md) | `refused` | The act names a role, or a seat of one, that the space does not declare. |
| [`undeclared_meter`](reasons/undeclared_meter.md) | `refused` | The act names a meter that is neither built in nor declared. |
| [`unknown_command`](reasons/unknown_command.md) | `usage` | No command of the tree has this path. |
| [`unknown_name`](reasons/unknown_name.md) | `not_found` | No path of the tree and no registered name is the one that was asked about. |
| [`unknown_option`](reasons/unknown_option.md) | `usage` | The command takes no option of this name. |
| [`unknown_route`](reasons/unknown_route.md) | `not_found` | No route of the API has this path. |
| [`unknown_space`](reasons/unknown_space.md) | `not_found` | The server serves no space of this name. |
| [`unsure`](reasons/unsure.md) | `transient` | The act's answer was lost, so the act may or may not have landed. |
| [`volume_full`](reasons/volume_full.md) | `generic` | The volume that holds the data directory, or this user's quota on it, has no room left for what the start keeps there. |
| [`wrong_method`](reasons/wrong_method.md) | `usage` | The route takes no call of this method. |
