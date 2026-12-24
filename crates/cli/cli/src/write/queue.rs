// SPDX-License-Identifier: Apache-2.0
//! What a server's log holds for its writer's thread, so that whoever tells the log never waits
//! on its stream: at most [`HELD`] lines told, a line told past them dropped and counted where it
//! falls; and `server.ready` and `server.stopped`, which are never dropped.
//!
//! Nothing is given to the writer before the log opens, by `server.ready` or `server.stopped`:
//! a line told before then waits, so that `server.ready` is the log's first line, and the lines
//! told before it follow it. `server.stopped` is its last, given once every line held and every
//! count of lines dropped has been. A count is given where its lines would have stood: before
//! the line held next after them, or once nothing is held, when there is room again.

use std::collections::VecDeque;

/// The most lines told that the log holds for its writer; a line told while it holds as many is
/// dropped and counted. A thousand lines are more than a pipe holds, so a reader that is only
/// slow loses none, and they are a few hundred KiB at most.
pub const HELD: usize = 1_024;

/// What the writer writes next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// `server.ready`'s line, the log's first.
    Ready(String),
    /// A line told.
    Told(String),
    /// How many lines told were dropped at this place.
    Dropped(u64),
    /// `server.stopped`'s line, the log's last.
    Stopped(String),
}

/// What a server's log holds for its writer.
#[derive(Debug, Default)]
pub struct Queue {
    /// `server.ready`'s line, once told and until it is given.
    ready: Option<String>,
    /// Each line told and not yet given, in order, with how many were dropped just before it.
    told: VecDeque<(u64, String)>,
    /// How many lines were dropped since the last line held.
    dropped: u64,
    /// How many lines were dropped since the queue was made, which no count given takes back.
    lost: u64,
    /// `server.stopped`'s line, once told and until it is given.
    stopped: Option<String>,
    /// Whether `server.ready` or `server.stopped` was told: only then is anything given.
    opened: bool,
}

impl Queue {
    /// Holds `server.ready`'s line, to be given first, and opens the log.
    pub fn ready(&mut self, line: String) {
        self.ready = Some(line);
        self.opened = true;
    }

    /// Holds `line` where fewer than [`HELD`] lines told wait, and returns whether it did;
    /// otherwise counts it dropped where it falls.
    pub fn told(&mut self, line: String) -> bool {
        if self.told.len() < HELD {
            self.told
                .push_back((std::mem::take(&mut self.dropped), line));
            true
        } else {
            self.dropped = self.dropped.saturating_add(1);
            self.lost = self.lost.saturating_add(1);
            false
        }
    }

    /// Returns how many lines told were dropped since the queue was made, however many counts it
    /// has given since.
    pub const fn lost(&self) -> u64 {
        self.lost
    }

    /// Whether the log has opened, so that its writer is given what is held.
    pub const fn is_open(&self) -> bool {
        self.opened
    }

    /// Holds `server.stopped`'s line, to be given last, and opens the log where it was not.
    pub fn stopped(&mut self, line: String) {
        self.stopped = Some(line);
        self.opened = true;
    }

    /// Returns what the writer writes next and lets it go: `server.ready`; then each line held,
    /// the count of lines dropped before it first; then the count dropped after the last;
    /// then `server.stopped`. None before the log opens, and while it holds nothing to give.
    pub fn next(&mut self) -> Option<Next> {
        if !self.opened {
            return None;
        }
        if let Some(ready) = self.ready.take() {
            return Some(Next::Ready(ready));
        }
        if let Some((dropped, _)) = self.told.front_mut()
            && *dropped > 0
        {
            return Some(Next::Dropped(std::mem::take(dropped)));
        }
        if let Some((_, line)) = self.told.pop_front() {
            return Some(Next::Told(line));
        }
        if self.dropped > 0 {
            return Some(Next::Dropped(std::mem::take(&mut self.dropped)));
        }
        self.stopped.take().map(Next::Stopped)
    }
}

#[cfg(test)]
mod tests {
    use super::{HELD, Next, Queue};

    /// Returns everything `queue` gives, in order, until it gives nothing.
    fn given(queue: &mut Queue) -> Vec<Next> {
        std::iter::from_fn(|| queue.next()).collect()
    }

    /// Returns the line told numbered `number`.
    fn line(number: usize) -> String {
        format!("line {number}\n")
    }

    /// Nothing is given before the log opens, and `server.ready` comes first, before the lines
    /// told before it.
    ///
    /// Scenario: a queue told two lines, read; then told `server.ready`, read; then told a
    /// third line and `server.stopped`, read.
    ///
    /// Expected behavior:
    /// - before `server.ready` it gives nothing, and holds both lines;
    /// - then it gives `server.ready`, then the two lines in order;
    /// - then the third line, then `server.stopped`, then nothing.
    #[test]
    fn nothing_is_given_before_the_log_opens_and_ready_comes_first() {
        let mut queue = Queue::default();
        let held = [queue.told(line(1)), queue.told(line(2))];
        let before = given(&mut queue);
        queue.ready("ready\n".to_owned());
        let opened = given(&mut queue);
        queue.told(line(3));
        queue.stopped("stopped\n".to_owned());
        let ended = given(&mut queue);

        assert_eq!(held, [true, true]);
        assert_eq!(before, []);
        assert_eq!(
            opened,
            [
                Next::Ready("ready\n".to_owned()),
                Next::Told(line(1)),
                Next::Told(line(2)),
            ]
        );
        assert_eq!(
            ended,
            [Next::Told(line(3)), Next::Stopped("stopped\n".to_owned())]
        );
    }

    /// A line told while the queue holds as many as it may is dropped and counted where it
    /// falls, and neither `server.ready` nor `server.stopped` is ever dropped.
    ///
    /// Scenario: a queue told `HELD` lines and three more before the log opens; then
    /// `server.ready`; then, once the writer has taken one line, a line more; then
    /// `server.stopped`; and, the queue read, two lines more dropped after the stop's word.
    ///
    /// Expected behavior:
    /// - the first `HELD` lines are held, the three after them dropped, and the line told once
    ///   there was room held;
    /// - it gives `server.ready`, the `HELD` lines in order, the count `3`, the line told after,
    ///   then `server.stopped`, last.
    #[test]
    fn a_line_past_the_bound_is_dropped_and_counted_and_ready_and_stopped_never_are() {
        let mut queue = Queue::default();
        let held: Vec<bool> = (1..=HELD + 3)
            .map(|number| queue.told(line(number)))
            .collect();
        queue.ready("ready\n".to_owned());
        let first = [queue.next(), queue.next()];
        let room = queue.told(line(0));
        queue.stopped("stopped\n".to_owned());
        let rest = given(&mut queue);

        let mut expected = vec![true; HELD];
        expected.extend([false; 3]);
        assert_eq!(held, expected);
        assert!(room);
        assert_eq!(
            first,
            [
                Some(Next::Ready("ready\n".to_owned())),
                Some(Next::Told(line(1)))
            ]
        );
        let mut tail: Vec<Next> = (2..=HELD).map(|number| Next::Told(line(number))).collect();
        tail.extend([
            Next::Dropped(3),
            Next::Told(line(0)),
            Next::Stopped("stopped\n".to_owned()),
        ]);
        assert_eq!(rest, tail);
    }

    /// The lines dropped since the queue was made stay counted once their counts are given, and
    /// a line held counts none.
    ///
    /// Scenario: a queue told `HELD` lines and two more, opened; everything it holds is given;
    /// then, once there is room, a line more is told.
    ///
    /// Expected behavior:
    /// - two lines are lost before and after the queue gives their count, and after a line more
    ///   is held.
    #[test]
    fn the_lines_lost_since_the_queue_was_made_stay_counted_once_given() {
        let mut queue = Queue::default();
        for number in 1..=HELD + 2 {
            queue.told(line(number));
        }
        queue.ready(
            "ready
"
            .to_owned(),
        );
        let before = queue.lost();
        let given = given(&mut queue);
        let after = queue.lost();
        queue.told(line(0));

        assert!(given.contains(&Next::Dropped(2)));
        assert_eq!((before, after, queue.lost()), (2, 2, 2));
    }

    /// The count of lines dropped after the last held is given once nothing is held, before
    /// `server.stopped`, and a count is given once.
    ///
    /// Scenario: an open queue told `HELD` lines, then two more; the writer takes every line
    /// held; then `server.stopped`, and the queue is read again.
    ///
    /// Expected behavior:
    /// - after the `HELD` lines it gives the count `2` once, then nothing;
    /// - then `server.stopped` alone.
    #[test]
    fn the_count_after_the_last_line_is_given_when_there_is_room_and_once() {
        let mut queue = Queue::default();
        queue.ready("ready\n".to_owned());
        for number in 1..=HELD + 2 {
            queue.told(line(number));
        }
        let taken = given(&mut queue);
        queue.stopped("stopped\n".to_owned());
        let last = given(&mut queue);

        assert_eq!(taken.len(), HELD + 2);
        assert_eq!(taken.last(), Some(&Next::Dropped(2)));
        assert_eq!(
            taken
                .iter()
                .filter(|next| matches!(next, Next::Dropped(_)))
                .count(),
            1
        );
        assert_eq!(last, [Next::Stopped("stopped\n".to_owned())]);
    }
}
