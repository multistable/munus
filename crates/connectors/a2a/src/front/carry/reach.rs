// SPDX-License-Identifier: Apache-2.0
//! The carry's calls to the agent, each waited for while the task is open at munus, and no longer:
//! only an agent out of reach is called again, from a second to thirty apart. What it answers for
//! good ends the call.

use std::convert::Infallible;
use std::fmt;

use wire::{Open, Position};

use super::{Carry, FIRST, LONGEST, Stop};
use crate::{Failed, ForGood};

/// What a call to the agent came to for good.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Final {
    /// The agent knows no such task: it restarted, or forgot it.
    Unknown,
    /// The agent refused the call for good, or its answer is none the front can read.
    Never(ForGood),
}

impl fmt::Display for Final {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => write!(formatter, "{}", Failed::Unknown),
            Self::Never(why) => write!(formatter, "{why}"),
        }
    }
}

impl Carry<'_> {
    /// Calls the agent with `call` until it answers, with backoff from a second to thirty, while
    /// the front runs and the task is open at munus: an agent out of reach keeps its task, and
    /// munus's deadline ends it there. A call still open once munus has the task's end is dropped.
    pub(super) async fn reach<T, F: Future<Output = Result<T, Failed>>>(
        &self,
        call: impl Fn() -> F,
    ) -> Result<Result<T, Final>, Stop> {
        let mut pause = FIRST;
        let mut refused = false;
        loop {
            let answered = tokio::select! {
                answered = call() => answered,
                stop = self.watched() => return Err(stop),
            };
            let failed = match answered {
                Ok(answer) => return Ok(Ok(answer)),
                Err(Failed::Unknown) => return Ok(Err(Final::Unknown)),
                Err(Failed::ForGood(why)) => return Ok(Err(Final::Never(why))),
                Err(failed) => failed,
            };
            let file = (self.front.start.agent_token.as_ref())
                .map_or_else(|| "--agent-token".into(), |file| file.to_string_lossy());
            if let Some(refusal) = super::super::ending::unmendable(&failed, &mut refused, &file) {
                self.front.end(refusal);
                return Err(Stop::FrontEnds);
            }
            if refused {
                // The credential was refused once: its file is read again at the next call,
                // made at once, and a second refusal ends the front.
                continue;
            }
            self.front.told(self.task, &failed);
            let seen = self.held().await?;
            self.waited(&seen, pause).await?;
            pause = (pause * 2).min(LONGEST);
        }
    }

    /// Watches the task at munus while a call to the agent is open, waiting on it as its holder once
    /// a second has passed, and returns what stops the carry, once something does: a cancel ends the
    /// call as it comes. A task whose agent is still answering its message is reported, as one it
    /// works on is: an agent may answer with a message once its work is done.
    async fn watched(&self) -> Stop {
        if self.front.paused(FIRST).await.is_err() {
            return Stop::FrontEnds;
        }
        let watched = async {
            let mut pause = FIRST;
            loop {
                let mut seen = self.held().await?;
                if seen.position == Open::Known(Position::Taken) {
                    self.report().await?;
                    seen = self.held().await?;
                }
                self.waited(&seen, pause).await?;
                pause = (pause * 2).min(LONGEST);
            }
        };
        let watched: Result<Infallible, Stop> = watched.await;
        let Err(stop) = watched;
        stop
    }
}
