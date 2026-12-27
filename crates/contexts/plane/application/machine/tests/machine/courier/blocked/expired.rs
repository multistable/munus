// SPDX-License-Identifier: Apache-2.0
//! A message about a task whose deadline has passed, before the courier has recorded its end
//! (§4.3; §8.1, step 4; §8.4, rule 9): the message's own step records the end and opens a task for
//! the message, which its door is rung for as for any other task sent there.

use kernel::saying::send::{Send, Topic};
use kernel::shape::ledger::Time;
use kernel::shape::task::Ending;

use super::super::answered::{ending, opened as sent_by};
use super::back::rung;
use super::*;

/// A message about a task past its deadline ends that task and opens one of its own, which is rung
/// at its key's next attempt, whether or not the task before it had been rung.
///
/// Scenario: ana sends a task to a key where the runtime's door is open, and once its deadline
/// passes, before the courier does, a message about it. The deadline is 50 and the courier did not
/// pass before; or it passed at 0 and at 30, the bell unanswered; or it so passed and the deadline
/// is 100, when the task's next attempt is due and not made. The courier then passes at the deadline
/// and at 89, 90, 99 and 100.
///
/// Expected behavior:
/// - the message lands: the first task ends `expired`, and the message opens another;
/// - the other is first rung at 50, at 90, a minute after the first one's bell ran out, and at 100.
#[test]
fn a_message_about_a_task_past_its_deadline_opens_one_that_is_rung() {
    let cases: [(&[u64], u64); 3] = [(&[], 50), (&[0, 30], 50), (&[0, 30], 100)];
    let came = cases.map(|(passes, deadline)| {
        let name = format!("expired-{}-{deadline}", passes.len());
        let (mut world, registration) = registered_world(&name);
        opened(&world, "runtime", &registration);
        let stated = |about, deadline| {
            let Stated::Send(sending) = send(keyed(0), &format!("{about:?}")) else {
                panic!("a send");
            };
            Stated::Send(Send {
                about,
                deadline,
                ..sending
            })
        };
        let first = sent_by(&mut world, stated(None, Some(Time(deadline))));
        let before: Vec<Id> = passes.iter().flat_map(|now| rung(&world, *now)).collect();
        world.at(deadline);
        let about = Topic::Task(first.clone());
        let other = sent_by(&mut world, stated(Some(about), None));

        assert_eq!(before.len(), passes.len() / 2);
        assert_eq!(ending(&world, &first), Some(Ending::Expired));
        ([deadline, 89, 90, 99, 100].into_iter())
            .filter(|now| *now >= deadline)
            .find(|now| rung(&world, *now) == [other.clone()])
    });

    assert_eq!(came, [Some(50), Some(90), Some(100)]);
}
