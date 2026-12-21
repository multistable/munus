// SPDX-License-Identifier: Apache-2.0
//! A throwaway Postgres for the tests of the store on Postgres, and of the program that serves
//! and migrates a store on it, which no test starts itself.
//!
//! Where the tests the stage runs hold those of `munus-store-postgres` or `munus` and the caller
//! has not set
//! [`VARIABLE`], the stage starts a container of the image the tool pins, by its digest, published
//! on the loopback address alone with trust for every connection, waits until its server answers
//! over TCP, and gives the tests its address in [`VARIABLE`]; it removes the container once the
//! tests and their timing alone have run, whatever they found. With no Docker the stage fails, in
//! words that say what to install or what to set: no test of the store is passed over. A caller
//! that sets [`VARIABLE`] gives its own database, and nothing is started.

use super::containers::{self, Kind, Server};
use crate::affected::Scope;
use crate::context::Context;
use crate::finding::Outcome;
use crate::stage::tool::Tool;
use crate::system::{Invocation, System};

/// The variable that gives the store's tests the address of their database.
pub const VARIABLE: &str = "MUNUS_TEST_POSTGRES_URL";

/// The crate whose tests need a Postgres.
pub const CRATE: &str = "munus-store-postgres";

/// The crates whose tests need a Postgres: the store's, and the program's, which serves and
/// migrates a store on it.
const NEEDS: &[&str] = &[CRATE, "munus"];

/// The server, as the stage starts it.
pub const POSTGRES: Kind = Kind {
    word: "postgres",
    server: "Postgres",
    needs: NEEDS,
    variable: VARIABLE,
    pin: "postgres",
    repository: "ghcr.io/multistable/munus-ci/library/postgres",
};

/// The port the image's server listens on, inside its container.
const PORT: &str = "5432/tcp";

/// Starts a container of the pinned image where the tests chosen need one and the caller gave
/// none, and returns it once its server answers over TCP.
///
/// # Errors
///
/// The stage's outcome, a tool's failure, when Docker is missing or does not start the container,
/// the image is not pinned, or the server never answers; a container started is removed first.
pub fn started(context: &Context, system: &dyn System, scope: &Scope) -> Result<Server, Outcome> {
    let tool = Tool::new(
        "docker",
        &format!(
            "Install Docker and start it, so that `verify` starts a throwaway Postgres for the \
             tests of `{CRATE}`, or set `{VARIABLE}` to the address of a database those tests \
             may make schemas in."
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
                "127.0.0.1::5432",
                "--env",
                "POSTGRES_HOST_AUTH_METHOD=trust",
                "--env",
                "POSTGRES_USER=munus",
                "--env",
                "POSTGRES_DB=munus",
                "--tmpfs",
                "/var/lib/postgresql/data",
                image,
            ],
            &context.root,
        )
    };
    let ready = |name: &str| {
        let address = containers::published(context, system, &tool, (name, PORT))?;
        let asked = Invocation::new(
            "docker",
            &[
                "exec",
                name,
                "pg_isready",
                "--host",
                "127.0.0.1",
                "--username",
                "munus",
                "--dbname",
                "munus",
                "--quiet",
            ],
            &context.root,
        );
        containers::answered(system, (&POSTGRES, &tool), name, &asked)?;
        Ok(format!("postgresql://munus@{address}/munus"))
    };
    containers::started((context, system, scope), (&POSTGRES, &tool), &run, &ready)
}
