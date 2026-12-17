// SPDX-License-Identifier: Apache-2.0
//! A port of `127.0.0.1` booked for the built program, held from the moment the system chooses it
//! until the program binds it, so that no other socket of the machine is given it in between; and
//! a door's port booked beside its listener while the door is away, so that it comes back there.
//!
//! A stream bound to the port, then connected to a listener of its own that never accepts it,
//! holds the port: a connection there is refused, the system gives the port to no socket that asks
//! for one, and a socket that does not ask to reuse an address in use cannot bind it; a listener
//! that asks to, as std's does on Unix and so the program's, binds and listens there beside it.
//! The port is bound before the stream connects, never chosen by the connection: on Linux a port
//! that a connection chose is given again to another whose far end differs.

use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;

use socket2::{Domain, SockAddr, Socket, Type};

use crate::serve::running::Running;

/// A port of `127.0.0.1` that a stream of the test's own holds, so that no other socket is given
/// it until the value is dropped.
pub struct Booked {
    /// The port.
    port: u16,
    /// The stream that holds the port, and the listener of its own it is connected to, which
    /// never accepts it: dropping them lets the port go at once, the listener resetting the
    /// stream, so that the port waits out no close.
    #[expect(
        dead_code,
        reason = "held only for its port, which dropping it lets go"
    )]
    holder: (Socket, TcpListener),
}

impl Booked {
    /// The port it holds, for the test to hand the program.
    pub const fn port(&self) -> u16 {
        self.port
    }
}

/// Books a port the system chooses, held until the program has bound it, so that no other socket
/// takes it first.
pub fn booked() -> Booked {
    booking(0, Asks::Reuse)
}

/// Books `port`, a [`sharing`] listener's, beside it, holding the port while that listener goes
/// and another comes back there.
pub fn booked_beside(port: u16) -> Booked {
    booking(port, Asks::Share)
}

/// Returns a listener at `port` of `127.0.0.1`, `0` for one the system chooses, which shares its
/// port with a booking beside it, so that it may go and come back while the port is no other's.
pub fn sharing(port: u16) -> TcpListener {
    let socket = reusing(Asks::Share);
    socket.bind(&loopback(port)).unwrap();
    socket.listen(128).unwrap();
    socket.into()
}

/// Returns the booking of `port`, `0` for one the system chooses: a stream bound there, asking
/// what `asks` says, then connected to a listener of its own that never accepts it, made first, so
/// that on a system that hands ports out in order the port after the booking's is free.
fn booking(port: u16, asks: Asks) -> Booked {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = reusing(asks);
    socket.bind(&loopback(port)).unwrap();
    socket
        .connect(&listener.local_addr().unwrap().into())
        .unwrap();
    let port = socket.local_addr().unwrap().as_socket().unwrap().port();
    Booked {
        port,
        holder: (socket, listener),
    }
}

/// What a socket of the tests' asks of a port in use.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// To reuse an address in use, as the program's listener does, so that it binds beside a
    /// booking.
    Reuse,
    /// To share the port too, as a door's listener and its booking do, so that each binds beside
    /// the other.
    Share,
}

/// Returns a stream's socket that asks of a port in use what `asks` says.
fn reusing(asks: Asks) -> Socket {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    socket.set_reuse_address(true).unwrap();
    if asks == Asks::Share {
        socket.set_reuse_port(true).unwrap();
    }
    socket
}

/// Returns `port` of `127.0.0.1`, as a socket's address.
fn loopback(port: u16) -> SockAddr {
    SocketAddr::from(([127, 0, 0, 1], port)).into()
}

/// Returns what a socket that does not ask to reuse an address in use meets binding `port`.
fn plain_bind(port: u16) -> Option<ErrorKind> {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    socket.bind(&loopback(port)).err().map(|error| error.kind())
}

/// Returns what a connection to `port` meets: none where it is taken.
pub fn connection(port: u16) -> Option<ErrorKind> {
    TcpStream::connect(("127.0.0.1", port))
        .err()
        .map(|error| error.kind())
}

/// A booked port is no other socket's, and the built program, whose listener asks to reuse an
/// address in use, binds it and serves there.
///
/// Scenario: a port booked; a connection to it; a socket that does not ask to reuse an address
/// in use, bound there; then the built program started in development with `--port` that port.
///
/// Expected behavior:
/// - the connection is refused, and the bind fails, the address in use;
/// - the program is ready, its API at the booked port, and a connection there is taken.
#[test]
fn a_booked_port_is_no_other_socket_s_and_the_program_binds_it() {
    let booked = booked();
    let port = booked.port();
    let (refused, plain) = (connection(port), plain_bind(port));
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));

    let running = Running::start_with(&folder, &["--port", &port.to_string()], &[]);
    let ready = running.ready();

    assert_eq!(
        (refused, plain),
        (
            Some(ErrorKind::ConnectionRefused),
            Some(ErrorKind::AddrInUse)
        )
    );
    assert!(ready.is_some(), "not ready: {}", running.err());
    assert_eq!(running.address().port(), port);
    assert_eq!(connection(port), None);
}

/// A port booked beside its listener stays no other socket's while the listener is gone, and a
/// listener comes back there.
///
/// Scenario: a sharing listener at a port the system chooses; that port booked beside it; the
/// listener dropped; a connection there, and a socket that does not ask to reuse an address in
/// use bound there; then a sharing listener at the port again, the booking let go, and a
/// connection.
///
/// Expected behavior:
/// - while the listener is gone, the connection is refused, and the bind fails, the address in
///   use;
/// - the listener that comes back binds the port, and takes the last connection.
#[test]
fn a_port_booked_beside_its_listener_stays_no_other_s_while_it_is_gone() {
    let listener = sharing(0);
    let port = listener.local_addr().unwrap().port();
    let booking = booked_beside(port);
    drop(listener);
    let (refused, plain) = (connection(port), plain_bind(port));

    let back = sharing(port);
    drop(booking);
    let taken = TcpStream::connect(("127.0.0.1", port)).map(drop);
    let accepted = back.accept().map(drop);

    assert_eq!(
        (refused, plain),
        (
            Some(ErrorKind::ConnectionRefused),
            Some(ErrorKind::AddrInUse)
        )
    );
    assert!(taken.is_ok() && accepted.is_ok(), "{taken:?} {accepted:?}");
}
