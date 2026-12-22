# SPDX-License-Identifier: Apache-2.0
"""The server a client calls, named by its URL: the URL's rule (`address`), and the one form a
retry names it in (`written`), which the Rust client writes and the wire's
`fixtures/retry/servers.json` holds, so that two spellings of one URL are one server."""

from __future__ import annotations

import ipaddress
from urllib.parse import urlsplit

#: The port of each scheme the client calls, where the server's URL names none.
PORTS = {"https": 443, "http": 80}


def address(server: str) -> tuple[bool, str, int]:
    """Whether `server` is called over TLS, and the host and the port it names: a URL
    `https://<host>[:<port>]` or `http://<host>[:<port>]`, its scheme's port where it names none
    (`PORTS`). Raises `ValueError` for any other text, for a port that is not from 1 to 65535, for
    a URL with a user, a password, a path, a query or a fragment, and for one with a space, a
    control character or DEL anywhere, which the standard library would drop or quote, saying what
    a server is and nothing of the text, which may hold a secret."""
    try:
        parts = urlsplit(server)
        host, port = parts.hostname, parts.port
    except ValueError:
        # What it says may quote the text.
        host = port = None
    else:
        taken = parts.scheme in PORTS and parts.path in ("", "/") and not parts.netloc.endswith(":")
        blank = any(character <= " " or character == "\x7f" for character in server)
        if not taken or blank or "@" in parts.netloc or "?" in server or "#" in server:
            host = None
        elif port is None:
            port = PORTS[parts.scheme]
    if not host or not port:
        raise ValueError(
            "a server is `https://<host>[:<port>]`, or `http://<host>[:<port>]` on this machine or a private network, "
            "with no user, path, query or fragment"
        )
    return parts.scheme == "https", host, port


def written(server: str) -> str:
    """`server` in its one written form, `<scheme>://<host>:<port>`, as a retry names it: the scheme
    and the host in lower case, an IPv6 address as `ipaddress` writes it, in brackets, and the port
    always, its scheme's where the URL names none. Raises `ValueError` as `address` does."""
    secured, host, port = address(server)
    if ":" in host:
        host = f"[{ipaddress.ip_address(host)}]"
    return f"{'https' if secured else 'http'}://{host}:{port}"
