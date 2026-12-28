// SPDX-License-Identifier: Apache-2.0
//! A2A beside the API, in one process: what the settings say of it, given to `api-a2a` as the
//! values it takes ([`facing`]), over the same machine and the same identity; and the run of the two
//! under one stop ([`both`]).

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;

use api_a2a::{Callers, Cards, Declares, Facing, Hosts, Issuer, Others, Server, Told};
use cli::serve::settings::Mode;
use cli::serve::{A2a, Event, Failed as Said, Failure, Identity, Serve};
use cli::{Error, Unstarted};
use listen::Stop;
use machine::{Development, Speak};
use tokio::net::TcpListener;
use tokio::sync::watch;
use wire::{Reason, Text};

use super::loops;
use super::repeats::Repeats;

/// Who makes a call over A2A that carries development's token and states nobody: A2A has no word
/// for a principal, so its clients send a token alone.
const GUEST: &str = "guest";

/// The role that development's callers act under, each at its own name, where the settings name no
/// address for them.
const CALLERS: &str = "a2a";

/// Returns the edge that serves A2A for `start` as `a2a` says, on `listener`, which holds `port`,
/// over `machine`, letting a call in by `identity`, the API's own seam; but in development a call
/// that states nobody is [`GUEST`]'s. It tells `repeats` what no answer says.
///
/// # Errors
///
/// [`Error::Wire`] where a name of the settings is no text, which their check refused before.
pub fn edge<M: Speak + 'static>(
    start: &Serve,
    a2a: &A2a,
    (listener, port): (TcpListener, u16),
    (machine, identity): (Arc<M>, Arc<dyn machine::Identity>),
    repeats: &Arc<Repeats>,
) -> Result<Server<M>, Error> {
    let identity = match start.identity() {
        Identity::Development(token) => {
            Arc::new(Development::new(token.as_str()).unstated(GUEST)) as Arc<dyn machine::Identity>
        }
        Identity::Issuers(_) => identity,
    };
    let (telling, space) = (Arc::clone(repeats), start.space().to_owned());
    let facing = facing(start, a2a, port)?;
    let declares = facing.declares;
    Ok(
        Server::new(listener, machine, identity, facing).telling(move |told| match told {
            Told::Failed(failed) => loops::told(&telling, &space, Event::CallFailed, failed),
            Told::Unseated(principal) => {
                telling.told(Event::CallerUnseated, unseated(&space, principal));
            }
            Told::Untaken(principal, seat, reason) => {
                let said = untaken(&space, (principal, seat), reason, declares);
                telling.told(Event::CallerUnseated, said);
            }
        }),
    )
}

/// Returns what stands around the edge of `start`, served at `port` as `a2a` says: a call names
/// this machine in development, and every principal has an address there; in production a call names
/// any host, and only the principals the settings name have one.
fn facing(start: &Serve, a2a: &A2a, port: u16) -> Result<Facing, Error> {
    let named = (a2a.callers.iter())
        .map(|(principal, seat)| Ok((Text::new(principal)?, Text::new(seat)?)))
        .collect::<Result<_, wire::Error>>()?;
    let (hosts, others, declares) = match start.mode() {
        Mode::Development => (
            Hosts::Loopback,
            Others::Under(Text::new(CALLERS)?),
            Declares::CharterOrRule,
        ),
        Mode::Production => (Hosts::Any, Others::Nobody, Declares::Charter),
    };
    let issuers = match start.identity() {
        Identity::Development(_) => Vec::new(),
        Identity::Issuers(issuers) => (issuers.iter())
            .map(|issuer| Issuer {
                issuer: issuer.issuer.clone(),
                audience: issuer.audience.clone(),
            })
            .collect(),
    };
    Ok(Facing {
        space: Text::new(start.space())?,
        base: a2a.base(port),
        hosts,
        callers: Callers { named, others },
        cards: if a2a.public_cards {
            Cards::Anyone
        } else {
            Cards::LetIn
        },
        root: a2a.root.as_deref().map(Text::new).transpose()?,
        issuers,
        declares,
    })
}

/// Returns what `caller.unseated` says of `principal`, who called in `space`: who it was, and the
/// setting that gives it an address, which its answer does not say.
fn unseated(space: &str, principal: &Text) -> Said {
    let principal = principal.as_str();
    Said {
        space: space.to_owned(),
        kind: Failure::Refused,
        note: format!(
            "`{principal}` called an agent over A2A and has no address to act as: to let it in, name it in `a2a.callers`, `\"{principal}\" = \"<role>/<key>\"`"
        ),
        repeated: 0,
    }
}

/// Returns what `caller.unseated` says of `principal`, who called in `space` and could not take
/// `seat` for `reason`, its role undeclared or not admitting it: who it was, the seat, and what
/// declares the role, as `declares` says: `charter.roles`, and in development also `munus rule`.
fn untaken(
    space: &str,
    (principal, seat): (&Text, &Text),
    reason: Reason,
    declares: Declares,
) -> Said {
    let role = seat.as_str().split('/').next().unwrap_or_default();
    let refused = if reason == Reason::NotEligible {
        format!("the role `{role}` does not admit it: admit it in the role's `eligible`")
    } else {
        format!("the space does not declare the role `{role}`: declare it")
    };
    let or = match declares {
        Declares::CharterOrRule => {
            format!(
                ", or with `munus rule {role} --eligible any --scope key` (`--port`, `--data` or `--server`)"
            )
        }
        Declares::Charter => String::new(),
    };
    Said {
        space: space.to_owned(),
        kind: Failure::Refused,
        note: format!(
            "`{principal}` called an agent over A2A as `{seat}`, and {refused} in `charter.roles`{or}"
        ),
        repeated: 0,
    }
}

/// Runs `api` and, where there is one, `edge`, each of which ends once `stop` holds how, until both
/// have ended. `stop` is told once `asked` says how; or, where either ended before, that the other
/// stops at once, since a server that answers one of the two alone looks whole and is not.
///
/// # Errors
///
/// What the API ended with, or else what the edge did.
pub async fn both(
    api: impl Future<Output = Result<(), Error>>,
    edge: impl Future<Output = Result<(), Error>>,
    asked: impl Future<Output = Stop>,
    stop: &watch::Sender<Option<Stop>>,
) -> Result<(), Error> {
    let (mut api, mut edge, mut asked) = (pin!(api), pin!(edge), pin!(asked));
    let (mut served, mut edged) = (None, None);
    poll_fn(|context| {
        if stop.borrow().is_none()
            && let Poll::Ready(how) = asked.as_mut().poll(context)
        {
            stop.send_replace(Some(how));
        }
        if served.is_none()
            && let Poll::Ready(ended) = api.as_mut().poll(context)
        {
            served = Some(ended);
            alone(stop);
        }
        if edged.is_none()
            && let Poll::Ready(ended) = edge.as_mut().poll(context)
        {
            edged = Some(ended);
            alone(stop);
        }
        match (&served, &edged) {
            (Some(_), Some(_)) => Poll::Ready(()),
            (Some(_) | None, None) | (None, Some(_)) => Poll::Pending,
        }
    })
    .await;
    served.unwrap_or(Ok(())).and(edged.unwrap_or(Ok(())))
}

/// Tells `stop` that what still runs stops at once, where nothing was told before.
fn alone(stop: &watch::Sender<Option<Stop>>) {
    stop.send_if_modified(|how| {
        let first = how.is_none();
        if first {
            *how = Some(Stop::Now);
        }
        first
    });
}

/// Returns once `told` holds how to stop, saying it; at once where its sender is gone.
pub async fn stopping(mut told: watch::Receiver<Option<Stop>>) -> Stop {
    match told.wait_for(Option::is_some).await {
        Ok(how) => how.unwrap_or(Stop::Now),
        Err(_) => Stop::Now,
    }
}

/// Runs `edge` until `told` says how to stop it; where there is none, ends once that is said.
///
/// # Errors
///
/// [`Unstarted::Unbound`] where its listener's address could not be read.
pub async fn served<M: Speak + 'static>(
    edge: Option<Server<M>>,
    told: watch::Receiver<Option<Stop>>,
) -> Result<(), Error> {
    let Some(edge) = edge else {
        stopping(told).await;
        return Ok(());
    };
    (edge.run(stopping(told)).await).map_err(|_| Error::Unstarted(Unstarted::Unbound))
}

#[cfg(test)]
mod tests;
