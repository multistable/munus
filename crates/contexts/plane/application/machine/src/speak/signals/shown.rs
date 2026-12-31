// SPDX-License-Identifier: Apache-2.0
//! The two cursors of the wire (§4.6), each made as an agent's seat by a runtime that has shown its
//! agent something: a task (`wire::Cursor`), or the seat's news through an item (`wire::News`).
//!
//! One for a task names no seat in the kernel: whoever reports it holds the task at the seat it is
//! at. It answers the task and the position shown at that seat, which it does not move, `0` where
//! no news was reported there; or neither, where the plane keeps nothing of it: a task unknown or
//! not held, or a principal that does not attend its seat, whatever seat it is made as. One the
//! kernel would keep of a task at a seat other than the one it is made as stops as not built and
//! keeps nothing.
//!
//! One for what came back answers the position shown at its seat after it, the furthest reported,
//! so one behind it is answered that; or none, where its principal does not attend the seat. A mark
//! is read here (`speak/reads/mark.rs`), and what it holds is the kernel's to judge, after whose
//! the seat is: so one that does not attend the seat is answered alike whatever its mark. The
//! kernel's `malformed` is answered in the words of the mark it was given, as an `after` that is no
//! `more` of its read is, and is not counted.

use kernel::admit::cursor::{News, Sight};
use kernel::saying::turn::Show;
use kernel::saying::turn::news::Through;
use kernel::shape::ledger::{Id, Signalled as Kept};
use kernel::shape::parties::{Credential, Principal};
use kernel::shape::seats::Seat;
use store::{Anchor, Beside, Ledger};
use wire::{CursorKept, Natural, NewsKept, Signalled, Text};

use super::{Heard, answered};
use crate::converse::Halt;
use crate::machine::{Case, Failed, Machine, Refuses, Writing};
use crate::speak::message::{spelled, text};
use crate::speak::reads::mark;

/// A cursor the wire carried, as the kernel's.
pub(super) enum Reported {
    /// One for a task, and the seat it is made as, which the kernel's does not name.
    Task(Show, Seat),
    /// One for what came back, and its mark as it came.
    News(Through, Text),
}

impl Reported {
    /// Returns the cursor for a task that `cursor` is, sent with `credential` and made as `seat`.
    pub(super) fn task(credential: Credential, cursor: &wire::Cursor, seat: Seat) -> Self {
        let task = Id(cursor.task.as_str().to_owned());
        Self::Task(Show { credential, task }, seat)
    }

    /// Returns the cursor for what came back that `news` is, sent with `credential` and made as
    /// `seat`.
    pub(super) fn news(credential: Credential, news: &wire::News, seat: Seat) -> Self {
        let mark = mark::read(&seat, news.mark.as_str());
        let through = Through {
            credential,
            seat,
            mark,
        };
        Self::News(through, news.mark.clone())
    }
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Hears a cursor once: decided, then kept.
    pub(super) async fn told_shown(
        &self,
        writing: &Writing<'_>,
        acting: &Principal,
        reported: &Reported,
    ) -> Result<Heard, Halt> {
        match reported {
            Reported::Task(show, seat) => self.cursor_for_a_task(writing, acting, show, seat).await,
            Reported::News(through, mark) => {
                self.cursor_for_news(writing, acting, through, mark).await
            }
        }
    }

    /// Hears a cursor for a task once, made as `seat`: decided, held to be one its seat reports,
    /// then kept.
    async fn cursor_for_a_task(
        &self,
        writing: &Writing<'_>,
        acting: &Principal,
        show: &Show,
        seat: &Seat,
    ) -> Result<Heard, Halt> {
        let decided = self.decided::<Sight>(acting, show).await?;
        if let Ok(Some(Kept::Cursor { seat: at, .. })) = &decided.heard.kept
            && at != seat
        {
            return Err(Halt::Failed(Failed::NotBuilt(format!(
                "a cursor made as `{}` of a task at `{}`: a cursor is kept at the seat its task is \
                 at, and made as that seat",
                spelled(seat),
                spelled(at)
            ))));
        }
        let heard = self.keep_decided(writing, decided).await?;
        let kept = match &heard.kept {
            Ok(Some(Kept::Cursor { task, place, .. })) => {
                let place = Natural::from(place.unwrap_or_default().0);
                CursorKept::new(Some(place)).of(text(&task.0)?)
            }
            Ok(None) => CursorKept::new(None),
            Ok(Some(_)) | Err(_) => return Ok(answered("cursor", &heard)?),
        };
        Ok(Heard::Kept(Signalled::Cursor(kept)))
    }

    /// Hears a cursor for what came back once, whose mark is `mark` as it came: decided, then kept.
    async fn cursor_for_news(
        &self,
        writing: &Writing<'_>,
        acting: &Principal,
        through: &Through,
        mark: &Text,
    ) -> Result<Heard, Halt> {
        let decided = self.decided::<News>(acting, through).await?;
        let heard = self.keep_decided(writing, decided).await?;
        let place = match &heard.kept {
            Ok(Some(Kept::News { place, .. })) => Some(Natural::from(place.0)),
            Ok(None) => None,
            Err(refusal) if refusal.code.0 == "malformed" => {
                return Err(Halt::Failed(none_of_its_marks(mark)));
            }
            Ok(Some(_)) | Err(_) => return Ok(answered("news", &heard)?),
        };
        Ok(Heard::Kept(Signalled::News(NewsKept::new(place))))
    }
}

/// Returns the refusal of `mark`, which no item of the seat's news carries now.
fn none_of_its_marks(mark: &Text) -> Failed {
    let words = format!(
        "`mark` is the mark that an item of this seat's `news` carries, and `{}` is none \
         of this seat's now: read the seat's news again, and give back the mark of the \
         last item shown",
        mark.as_str()
    );
    Failed::Refuses(Refuses::new(Case::Form, words).of(None))
}
