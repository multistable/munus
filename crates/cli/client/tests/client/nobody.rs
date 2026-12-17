// SPDX-License-Identifier: Apache-2.0
//! The address at which nothing listens, which the tests of a refused connection call: held, it
//! refuses a connection and its port is no other socket's; let go, its port is free at once.

use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};

use socket2::{Domain, Socket, Type};

use crate::scripted::nobody;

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
