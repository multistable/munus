// SPDX-License-Identifier: Apache-2.0
//! How a client times a call and tries it again: its attempts, its pauses, its deadline, the time
//! a connection and an answer take, how long connections that fail go on, and whom it tells that
//! it tries again.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use super::Client;
use crate::retries::Told;

impl Client {
    /// Returns the client making at most `attempts` attempts of a call, 1 turning retries off; by default, as many as its deadline allows.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::num::NonZeroU32;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let once = Client::new(server, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn attempts(mut self, attempts: NonZeroU32) -> Self {
        self.retries.attempts = attempts;
        self
    }

    /// Returns the client pausing at most `first` after a call's first attempt, twice as long after each next, and never more than `most`; by default 100 ms and 2 s.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let quick = Client::new(server, "dev_0123", &Text::new("ana")?)?
    ///     .backoff(Duration::from_millis(1), Duration::from_millis(4));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn backoff(mut self, first: Duration, most: Duration) -> Self {
        self.retries.first = first;
        self.retries.most = most;
        self
    }

    /// Returns the client cutting a call `deadline` after its first attempt, and a wait its seconds later still; by default 30 s.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let brief = Client::new(server, "dev_0123", &Text::new("ana")?)?.deadline(Duration::from_secs(5));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn deadline(mut self, deadline: Duration) -> Self {
        self.retries.deadline = deadline;
        self
    }

    /// Returns the client ending a call once connections refused, or not made within the time to
    /// connect, have gone on in a row for `time` from the first of them, where its deadline has not
    /// ended it first; by default only the deadline does, so that a caller that runs for long rides
    /// through a server's restart. A command a person or an agent waits on states a short time, so
    /// that a server that is gone is told soon. A host that cannot be reached is never tried again.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let told_soon = Client::new(server, "dev_0123", &Text::new("ana")?)?.refused_within(Duration::from_secs(10));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn refused_within(mut self, time: Duration) -> Self {
        self.retries.refused = time;
        self
    }

    /// Returns the client telling `told`, once a call, the first time it tries again after a
    /// connection refused or not made, how long it goes on trying; by default it tells nobody.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::sync::Arc;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let telling = Client::new(server, "dev_0123", &Text::new("ana")?)?.telling(Arc::new(|_| {}));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn telling(mut self, told: Arc<Told>) -> Self {
        self.told = Some(told);
        self
    }

    /// Returns the client waiting `time` for each attempt's connection to be made, apart from the
    /// time its answer takes; by default 10 s, and never past the call's deadline. An address that
    /// answers no attempt cannot be told from a slow one, so the call fails
    /// [`Unconnected`](crate::Transport::Unconnected) once that time passes, or its deadline comes
    /// as it connects: never late.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let prompt = Client::new(server, "dev_0123", &Text::new("ana")?)?.connect_within(Duration::from_secs(2));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn connect_within(mut self, time: Duration) -> Self {
        self.retries.connect = time;
        self
    }

    /// Returns the client waiting `time` for an attempt's whole answer once its connection is made, and a wait's the seconds it asks for longer; by default 10 s.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let brisk = Client::new(server, "dev_0123", &Text::new("ana")?)?.answer_within(Duration::from_secs(1));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn answer_within(mut self, time: Duration) -> Self {
        self.retries.answer = time;
        self
    }
}
