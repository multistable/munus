// SPDX-License-Identifier: Apache-2.0
//! What a send offers next where its receipt names an address nobody holds: the read of the
//! session's own seat, which lists what it sent that is still open, after what it offers anyway;
//! and not after a send made as another seat, which that read does not show.

use munus_cli::Tree;
use munus_cli::session::SESSION;
use serde_json::{Value, json};

use crate::sessions::plane::unheld::{NOBODY_ONCE, NOBODY_PLAN};
use crate::sessions::{Failed, Place, answered};

/// The wait on `task-1`, as a send that opened it offers it.
const WAIT: &str = "munus wait task-1";
/// The read now of `message-1`, as a send to a list offers it.
const NOW: &str = "munus wait message-1 --seconds 0";
/// The read of the session's own seat.
const SEAT: &str = "munus read seat";

/// The commands `line` offers next, in order.
fn offered(line: &Value) -> Vec<&str> {
    (line["next_actions"].as_array().into_iter().flatten())
        .filter_map(|next| next["command"].as_str())
        .collect()
}

/// What `munus send <words> --text status` prints.
fn sent(tree: &Tree, words: &[&str]) -> Result<Value, Failed> {
    answered(tree, &[&["send"], words, &["--text", "status"]].concat())
}

/// A send made as the session's own seat whose receipt names an address nobody holds prints it, and
/// offers the read of that seat, after the wait it offers anyway.
///
/// Scenario: ana's session sends to one address nobody holds, whose task the plane names; to a list
/// of one nobody holds and bo; to the first with `--as agent/ana`, her own seat; and to an address
/// that somebody holds.
///
/// Expected behavior:
/// - the first prints `unheld`, that address, and offers the wait on its task, then `munus read
///   seat`, saying why;
/// - the second offers the read now of its message, then `munus read seat`;
/// - the third offers what the first does;
/// - the last prints no `unheld`, and offers the wait alone.
#[test]
fn a_send_to_an_address_nobody_holds_offers_the_read_of_the_session_s_own_seat()
-> Result<(), Failed> {
    let place = Place::new("unheld-own")?;
    let tree = place.tree(&[])?;

    let one = sent(&tree, &["agent/nobody-opens"])?;
    let list = sent(&tree, &["agent/nobody", "agent/bo"])?;
    let own = sent(&tree, &["agent/nobody-opens", "--as", "agent/ana"])?;
    let held = sent(&tree, &["agent/opens"])?;

    assert_eq!(
        one["result"]["unheld"],
        json!(["agent/nobody-opens"]),
        "{one}"
    );
    assert_eq!(offered(&one), [WAIT, SEAT]);
    assert_eq!(
        one["next_actions"][1]["description"],
        "Nobody holds an address in `unheld`: read what you sent that is still open, and where each task stands"
    );
    assert_eq!(list["result"]["unheld"], json!(["agent/nobody"]), "{list}");
    assert_eq!(offered(&list), [NOW, SEAT]);
    assert_eq!(offered(&own), [WAIT, SEAT]);
    assert_eq!(held["result"].get("unheld"), None, "{held}");
    assert_eq!(offered(&held), [WAIT]);
    Ok(())
}

/// A send made as another seat prints the address nobody holds and offers no read of the session's
/// own seat, which does not list it.
///
/// Scenario: ana's session sends to an address nobody holds with `--as agent/two`; then again where
/// the plane loses the first answer, which `munus again` sends again.
///
/// Expected behavior:
/// - each prints `unheld`, and offers the wait on its task alone.
#[test]
fn a_send_made_as_another_seat_offers_no_read_of_the_session_s_own() -> Result<(), Failed> {
    let place = Place::new("unheld-as")?;
    let tree = place.tree(&[])?;

    let first = sent(&tree, &["agent/nobody-opens", "--as", "agent/two"])?;
    let lost = sent(&tree, &["agent/nobody-opens-once", "--as", "agent/two"])?;
    let id = (lost["error"]["details"]["id"].as_str()).ok_or("the act's id")?;
    let again = answered(&tree, &["again", id])?;

    assert_eq!(
        first["result"]["unheld"],
        json!(["agent/nobody-opens"]),
        "{first}"
    );
    assert_eq!(offered(&first), [WAIT]);
    let named = json!(["agent/nobody-opens-once"]);
    assert_eq!(again["result"]["unheld"], named, "{again}");
    assert_eq!(offered(&again), [WAIT]);
    Ok(())
}

/// An apply, and `again` of a send, offer the read of the session's own seat as the send does; and
/// `again` of a send that the session made at a seat it has left does not.
///
/// Scenario: ana's session applies a plan whose receipt names an address nobody holds; then a send
/// to such an address loses its answer, and `munus again` sends it again; then another does, and she
/// registers as `review/ana` before `munus again`.
///
/// Expected behavior:
/// - the apply offers the read now of its message, then `munus read seat`;
/// - the first `again` offers the wait on the task, then `munus read seat`;
/// - the second offers the wait alone, though its receipt names the address too.
#[test]
fn an_apply_and_a_send_made_again_offer_it_while_the_session_keeps_the_seat_they_were_made_as()
-> Result<(), Failed> {
    let place = Place::new("unheld-again")?;
    let tree = place.tree(&[(SESSION, Some("a"))])?;
    let id = |lost: &Value| lost["error"]["details"]["id"].as_str().map(str::to_owned);
    answered(&tree, &["register", "--role", "agent", "--data", "data"])?;

    let applied = answered(&tree, &["apply", NOBODY_PLAN])?;
    let lost = id(&sent(&tree, &["agent/nobody-opens-once"])?).ok_or("the act's id")?;
    let again = answered(&tree, &["again", &lost])?;
    let left = id(&sent(&tree, &["agent/nobody-opens-once"])?).ok_or("the act's id")?;
    answered(&tree, &["register", "--role", "review", "--data", "data"])?;
    let elsewhere = answered(&tree, &["again", &left])?;

    assert_eq!(offered(&applied), [NOW, SEAT], "{applied}");
    assert_eq!(offered(&again), [WAIT, SEAT], "{again}");
    let named = json!(["agent/nobody-opens-once"]);
    assert_eq!(elsewhere["result"]["unheld"], named, "{elsewhere}");
    assert_eq!(offered(&elsewhere), [WAIT]);
    Ok(())
}

/// `again` of an apply offers the read of the session's own seat as the apply does.
///
/// Scenario: ana's session applies a plan, whose receipt names an address nobody holds, and loses
/// the answer; `munus again` sends the apply again.
///
/// Expected behavior:
/// - `again` prints `unheld`, and offers the read now of the message, then `munus read seat`.
#[test]
fn an_apply_made_again_offers_the_read_of_the_session_s_own_seat() -> Result<(), Failed> {
    let place = Place::new("unheld-applied-again")?;
    let tree = place.tree(&[])?;

    let lost = answered(&tree, &["apply", NOBODY_ONCE])?;
    let id = (lost["error"]["details"]["id"].as_str()).ok_or("the act's id")?;
    let again = answered(&tree, &["again", id])?;

    assert_eq!(
        again["result"]["unheld"],
        json!(["agent/nobody"]),
        "{again}"
    );
    assert_eq!(offered(&again), [NOW, SEAT]);
    Ok(())
}
