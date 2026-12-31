// SPDX-License-Identifier: Apache-2.0
//! The API's routes over the machine in process: a server of `api-http` on the loopback address,
//! over the machine on the embedded store in memory behind the storage suite's `Faults`, called
//! through the client and, where the client cannot send a call, byte for byte. Each route answers
//! as the machine does; nothing there is an answer, and a hidden thing is answered as a missing
//! one, byte for byte; an act sent twice at once, or again after its answer was lost, lands once;
//! each refusal reaches the client as its problem, decided, every time, its body past the bound
//! too; what the store or the anchor failed is answered by its own status; an act other writers
//! overtake at every decision is answered 503 and lands once when the client sends it again, and
//! many senders at once land every act once (`contended`); callers that never read their answers
//! silence no one (`unread`); a body that holds a field the server does not know is refused before
//! the machine is asked (`known`); what came back to a seat is read, and reported as shown
//! (`news`); and waits and the held clock over the machine with its follower and the courier's loop
//! running, as a host runs them. Only a host may import the client, the server and the machine
//! together, as the in-process driver of the journeys does.

mod contended;
mod drained;
mod failed;
mod held;
mod known;
mod live;
mod news;
mod raced;
mod refused;
mod served;
mod spoken;
mod unread;
