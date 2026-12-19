// SPDX-License-Identifier: Apache-2.0
//! The address at which nothing listens, which the tests of a refused connection call: held, it
//! refuses a connection and its port is no other socket's; let go, its port is free at once.

use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener, TcpStream};

use socket2::{Domain, Socket, Type};

/// An address on the loopback at which nothing listens, held: while the value lives, a connection
/// there is refused and its port is given to no socket that asks the system for one, so that a
/// test counting on a refusal never reaches a server that a test beside it started.
///
/// The port is a stream's, bound by the system before the stream connected to a listener of its
/// own that never accepts it. A port taken and let go is the system's again, to give the next
/// socket that asks for one. A socket bound there and never listening would hold it too, but macOS
/// drops a connection to such a socket unanswered, where Linux refuses it; a connected stream's
/// port is refused on both. The port is bound before the stream connects, never left to the
/// connection to choose: on Linux a port that a connection chose is given again to another whose
/// far end differs, so a call to the address could be given it and connect to itself.
pub struct Nobody {
    /// The address at which nothing listens: the stream's own.
    address: SocketAddr,
    /// The listener and the stream connected to it, held for the port. Dropping them lets the
    /// port go at once: the listener, which never accepted the stream, resets it, so it waits out
    /// no close on the port.
    #[expect(
        dead_code,
        reason = "held only for its port, which dropping it lets go"
    )]
    held: (TcpListener, TcpStream),
}

impl Nobody {
    /// The address at which nothing listens.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }
}

/// Holds an address on the loopback at which nothing listens, until the value is dropped.
pub fn nobody() -> Nobody {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    socket
        .bind(&SocketAddr::from(([127, 0, 0, 1], 0)).into())
        .unwrap();
    socket
        .connect(&listener.local_addr().unwrap().into())
        .unwrap();
    let stream = TcpStream::from(socket);
    Nobody {
        address: stream.local_addr().unwrap(),
        held: (listener, stream),
    }
}

/// An address at which nothing listens refuses a connection while it is held, and its port is no
/// other socket's until it is let go.
///
/// Scenario: an address on the loopback at which nothing listens, held; a connection to it, and a
/// socket bound at it that does not ask to reuse an address in use; then the address let go, and
/// a listener bound at it.
///
/// Expected behavior:
/// - the connection is refused;
/// - the socket is refused the port, which is in use;
/// - once the address is let go, the listener is bound at it.
#[test]
fn an_address_where_nothing_listens_refuses_a_connection_and_holds_its_port_until_let_go() {
    let held = nobody();
    let address = held.address();

    let connected = TcpStream::connect(address).map_err(|error| error.kind());
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    let bound = socket.bind(&address.into()).map_err(|error| error.kind());
    drop(held);
    let listening = TcpListener::bind(address).map(|listener| listener.local_addr().unwrap());

    assert_eq!(connected.err(), Some(ErrorKind::ConnectionRefused));
    assert_eq!(bound, Err(ErrorKind::AddrInUse));
    assert_eq!(listening.ok(), Some(address));
}
