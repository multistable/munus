// SPDX-License-Identifier: Apache-2.0
//! What outlives a carry that stopped short of its task's end: what the agent said as it settled the
//! task's message at once, kept in the state file for a later carry, and no longer than the task is
//! open at munus.

use wire::Waited;

use super::super::Fronted;
use super::Carry;
use super::acts::again;

/// Waits until munus has the end of `task`, where its carry stopped with what the agent said at once
/// still kept, and forgets the task then, whoever made that end: the deadline, a cancel, another
/// holder. It waits on each task once, and no more where a later carry made the end itself.
pub(in super::super) async fn outlived(front: &Fronted, task: &str) {
    let first = || (front.outlived.lock()).is_ok_and(|mut waited| waited.insert(task.to_owned()));
    if kept(front, task).is_none() || !first() {
        return;
    }
    while let Some(carry) = kept(front, task).filter(|_| !front.stopping()) {
        match again(front, || front.munus.ended(task)).await {
            Ok(Ok(Waited::Ended(_))) => carry.forget().await,
            Ok(Ok(Waited::NotEnded(_))) => {}
            // No wait mends it: the next start finds the end, or waits again.
            Ok(Ok(_)) | Err(_) => break,
            Ok(Err(refusal)) => {
                front.untaken(task, "the wait for its end", &refusal);
                break;
            }
        }
    }
    if let Ok(mut waited) = front.outlived.lock() {
        waited.remove(task);
    }
}

/// Returns the carry of `task` as it is kept, where it is kept with what the agent said at once.
fn kept<'a>(front: &'a Fronted, task: &'a str) -> Option<Carry<'a>> {
    (front.state.kept().tasks.remove(task))
        .filter(|sent| sent.settled.is_some())
        .map(|sent| Carry::of(front, task, sent))
}
