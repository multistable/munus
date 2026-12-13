// SPDX-License-Identifier: Apache-2.0
//! A gate on `127.0.0.1` in front of the tests' Postgres: open, it forwards each connection to the
//! database; cut, it closes every connection it holds and each new one at once, as a database that
//! cannot be reached; opened again, it forwards again. It stops when it is dropped.

use std::io;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

/// A gate in front of a database, on a port of `127.0.0.1`.
pub struct Gate {
    /// The port it listens on.
    pub port: u16,
    /// Whether it forwards.
    open: Arc<AtomicBool>,
    /// Whether it was dropped.
    stopped: Arc<AtomicBool>,
    /// Every stream it holds, each side of each connection forwarded.
    held: Arc<Mutex<Vec<TcpStream>>>,
}

impl Gate {
    /// Starts a gate, open, forwarding each connection to `to`, the database's `host:port`.
    pub fn start(to: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let gate = Self {
            port,
            open: Arc::new(AtomicBool::new(true)),
            stopped: Arc::new(AtomicBool::new(false)),
            held: Arc::new(Mutex::new(Vec::new())),
        };
        let (open, stopped, held, to) = (
            Arc::clone(&gate.open),
            Arc::clone(&gate.stopped),
            Arc::clone(&gate.held),
            to.to_owned(),
        );
        thread::spawn(move || {
            for client in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(client) = client else { continue };
                if !open.load(Ordering::SeqCst) {
                    drop(client.shutdown(Shutdown::Both));
                    continue;
                }
                let Ok(server) = TcpStream::connect(&to) else {
                    continue;
                };
                forward(&client, &server, &held);
            }
        });
        gate
    }

    /// Cuts every connection it holds, and each new one until it is opened again.
    pub fn cut(&self) {
        self.open.store(false, Ordering::SeqCst);
        for stream in self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
        {
            drop(stream.shutdown(Shutdown::Both));
        }
    }

    /// Forwards each new connection again.
    pub fn open(&self) {
        self.open.store(true, Ordering::SeqCst);
    }
}

impl Drop for Gate {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.cut();
        drop(TcpStream::connect(("127.0.0.1", self.port)));
    }
}

/// Copies each of `client` and `server` to the other on a thread of its own, keeping both among
/// `held`.
fn forward(client: &TcpStream, server: &TcpStream, held: &Mutex<Vec<TcpStream>>) {
    let copies = [(client, server), (server, client)].map(|(from, to)| {
        let (from, to) = (from.try_clone(), to.try_clone());
        thread::spawn(move || {
            if let (Ok(mut from), Ok(mut to)) = (from, to) {
                drop(io::copy(&mut from, &mut to));
                drop(to.shutdown(Shutdown::Both));
            }
        })
    });
    drop(copies);
    let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
    held.extend(
        [client, server]
            .into_iter()
            .filter_map(|stream| stream.try_clone().ok()),
    );
}
