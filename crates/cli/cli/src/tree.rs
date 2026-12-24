// SPDX-License-Identifier: Apache-2.0
//! The program's tree: every leaf, in the order `describe` lists them.
//!
//! It stands apart from [`Command`](crate::Command) and [`Tree`], which each
//! leaf uses, so that the leaves and what they are made of use each other one
//! way only.

use crate::session::front;
use crate::{Error, Tree, World, describe, serve, session};

/// Returns the program's tree: every leaf that exists today, in a world with no variable, no
/// working directory and no server, so that no leaf reads the machine's state unasked.
///
/// # Errors
///
/// [`Error`] when a leaf's declaration is one that the wire refuses, which is a fault of the program.
///
/// # Examples
///
/// ```
/// assert!(munus_cli::tree()?.command("describe").is_some());
/// # Ok::<(), munus_cli::Error>(())
/// ```
pub fn tree() -> Result<Tree, Error> {
    tree_in(World::none())
}

/// Returns the program's tree, its leaves running in `world`: the process's own in the program,
/// and a test's own in a test.
///
/// # Errors
///
/// As [`tree`].
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree_in(munus_cli::World::none())?;
/// assert!(tree.command("register").is_some());
/// # Ok::<(), munus_cli::Error>(())
/// ```
pub fn tree_in(world: World) -> Result<Tree, Error> {
    let mut commands = vec![
        describe::command()?,
        serve::command()?,
        serve::config::check()?,
        serve::config::show()?,
        serve::migrate::command()?,
        serve::store::backup::command()?,
        serve::store::restore::command()?,
        session::doctor()?,
        session::register()?,
        session::show()?,
        session::rule()?,
    ];
    commands.extend(session::acts()?);
    commands.push(session::again()?);
    commands.push(session::pull()?);
    commands.push(session::attend()?);
    commands.extend(session::reads()?);
    commands.push(front::command()?);
    Ok(Tree::in_world(commands, world)
        .describing(serve::settings::schema::described()?)
        .carrying(describe::skills::carried()?))
}
