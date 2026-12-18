// SPDX-License-Identifier: Apache-2.0
//! What an act at an address where nothing listens answers, through the client of munus over
//! HTTP: `not_running` where no attempt of it may have reached a server, and `unsure` once one may
//! have, as for a retry sent again, whatever its address met then.

use munus_cli::session::Sessions;
use munus_cli::{SystemPlane, SystemRandom};

use super::{scripted, world_of};
use crate::sessions::{Failed, KEY, Place, answered};

/// An act no attempt of which reached a server is `not_running`; sent again, as one that may have
/// landed, it is `unsure`, with `munus again <id>`, though its address still refuses.
///
/// Scenario: a session `ana` at a loopback address where nothing listens, the client making one
/// attempt of each call; `munus send agent/bo --text status`; then `munus again <id>` of the act
/// the session kept; then the same send line, which sends that act again.
///
/// Expected behavior:
/// - the send answers `not_running`, naming the session's address, and the session keeps its act;
/// - `again` and the same line each answer `unsure` with the act's id, whose one next action is
///   `munus again <id>`;
/// - the session still keeps the act, and that one alone.
#[test]
fn an_act_that_reached_no_server_is_not_running_and_sent_again_is_unsure() -> Result<(), Failed> {
    let place = Place::new("unreached")?;
    let nobody = scripted::nobody();
    let mut session = place.session(KEY);
    session.server = format!("http://{}", nobody.address());
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let once = SystemPlane::trying(std::num::NonZeroU32::MIN);
    let tree = munus_cli::tree_in(world_of(&place, once))?;
    let line = ["send", "agent/bo", "--text", "status"];

    let sent = answered(&tree, &line)?;
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    let id = kept.unsure.first().ok_or("the act kept")?.id.clone();
    let again = answered(&tree, &["again", &id])?;
    let same = answered(&tree, &line)?;

    assert_eq!(sent["error"]["reason"], "not_running", "{sent}");
    assert_eq!(sent["error"]["details"]["server"], session.server, "{sent}");
    for unsure in [&again, &same] {
        assert_eq!(unsure["error"]["reason"], "unsure", "{unsure}");
        assert_eq!(unsure["error"]["details"]["id"], id.as_str(), "{unsure}");
        assert_eq!(
            unsure["next_actions"][0]["command"],
            format!("munus again {id}")
        );
    }
    let after = place.kept(KEY)?.ok_or("ana's session")?;
    let ids: Vec<&str> = after.unsure.iter().map(|kept| kept.id.as_str()).collect();
    assert_eq!(ids, [id.as_str()]);
    Ok(())
}
