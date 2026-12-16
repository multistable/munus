// SPDX-License-Identifier: Apache-2.0
//! A throwaway object store for the tests of the anchor as an object, which no test starts itself.
//!
//! Where the tests the stage runs hold those of `munus-anchor-object` and the caller has not set
//! [`VARIABLE`], the stage starts a container of versitygw, a server of S3's protocol, at the
//! image the tool pins by its digest, published on the loopback address alone and keeping its
//! objects in memory; makes its bucket, a folder; waits until it answers over TCP; and gives the
//! tests its address in [`VARIABLE`], with its keys and its bucket. It removes the container once
//! the tests and their timing alone have run, whatever they found. With no Docker the stage fails,
//! in words that say what to install or what to set: no test of the anchor is passed over. A
//! caller that sets [`VARIABLE`] gives its own server, and nothing is started.
//!
//! The keys are fixed and throwaway: the server lives as long as the stage, on the loopback
//! address. They reach the container in Docker's own environment, never in a program's argument,
//! and the tests in the address's user part; no note or failure prints either.

// jscpd:ignore-start: each server's module names what `containers` hands it, as Postgres's does
use super::containers::{self, Kind, Server, said};
use crate::affected::Scope;
use crate::context::Context;
use crate::finding::Outcome;
use crate::stage::tool::Tool;
use crate::system::{Invocation, System};
// jscpd:ignore-end

/// The variable that gives the anchor's tests their server: its `http` address, its user part the
/// key's id and secret joined by `:`, its path the bucket.
pub const VARIABLE: &str = "MUNUS_TEST_OBJECT_STORE_URL";

/// The crate whose tests need an object store.
pub const CRATE: &str = "munus-anchor-object";

/// The server, as the stage starts it.
const VERSITYGW: Kind = Kind {
    word: "objects",
    server: "versitygw",
    needs: &[CRATE],
    variable: VARIABLE,
    pin: "versitygw",
    repository: "ghcr.io/versity/versitygw",
};

/// The port the image's server listens on, inside its container.
const PORT: &str = "7070/tcp";

/// The id of the throwaway server's one access key.
const ID: &str = "munus-verify";

/// The secret of the throwaway server's one access key.
const SECRET: &str = "munus-verify-throwaway";

/// The bucket the tests write in: a folder of the server's store.
const BUCKET: &str = "munus";

/// Starts a container of the pinned image where the tests chosen need one and the caller gave
/// none, and returns it once its bucket is made and its server answers over TCP.
///
/// # Errors
///
/// The stage's outcome, a tool's failure, when Docker is missing or does not start the container,
/// the image is not pinned, the bucket cannot be made, or the server never answers; a container
/// started is removed first.
pub fn started(context: &Context, system: &dyn System, scope: &Scope) -> Result<Server, Outcome> {
    let tool = Tool::new(
        "docker",
        &format!(
            "Install Docker and start it, so that `verify` starts a throwaway object store for \
             the tests of `{CRATE}`, or set `{VARIABLE}` to the `http` address of a server on the \
             loopback address, its user part the key's id and secret joined by `:` and its path a \
             bucket those tests may write in."
        ),
    );
    let run = |name: &str, image: &str| {
        Invocation::new(
            "docker",
            &[
                "run",
                "--detach",
                "--rm",
                "--name",
                name,
                "--publish",
                "127.0.0.1::7070",
                "--env",
                "ROOT_ACCESS_KEY",
                "--env",
                "ROOT_SECRET_KEY",
                "--env",
                "VGW_BACKEND=posix",
                "--env",
                "VGW_BACKEND_ARG=/data",
                "--tmpfs",
                "/data",
                image,
            ],
            &context.root,
        )
        .with_env("ROOT_ACCESS_KEY", ID)
        .with_env("ROOT_SECRET_KEY", SECRET)
    };
    let ready = |name: &str| {
        let address = containers::published(context, system, &tool, (name, PORT))?;
        let folder = format!("/data/{BUCKET}");
        let made = Invocation::new(
            "docker",
            &["exec", name, "mkdir", "-p", &folder],
            &context.root,
        );
        said(&tool, &made, &tool.launch(system, &made)?)?;
        let asked = Invocation::new(
            "docker",
            &["exec", name, "nc", "-z", "127.0.0.1", "7070"],
            &context.root,
        );
        containers::answered(system, (&VERSITYGW, &tool), name, &asked)?;
        let keys = [ID, SECRET].join(":");
        Ok(format!("http://{keys}@{address}/{BUCKET}"))
    };
    containers::started((context, system, scope), (&VERSITYGW, &tool), &run, &ready)
}
