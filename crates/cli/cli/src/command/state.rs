// SPDX-License-Identifier: Apache-2.0
//! The user's state directory, where a world has the program keep what is this user's own.

use std::path::PathBuf;

use super::World;

/// The variable that names the state directory, for tests alone.
pub const STATE_DIR: &str = "MUNUS_STATE_DIR";

/// Returns the state directory of `world`: `MUNUS_STATE_DIR`, else `$XDG_STATE_HOME/munus` where
/// that is absolute, else `$HOME/.local/state/munus`; none where neither is set.
#[must_use]
pub fn state_directory(world: &World) -> Option<PathBuf> {
    let set = |name| {
        world
            .variable(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    set(STATE_DIR)
        .or_else(|| {
            set("XDG_STATE_HOME")
                .filter(|path| path.is_absolute())
                .map(|path| path.join("munus"))
        })
        .or_else(|| set("HOME").map(|home| home.join(".local/state/munus")))
}
