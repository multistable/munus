# SPDX-License-Identifier: Apache-2.0
"""The server a client calls, named by its URL: the URL's rule (`address`), and the one form a
retry names it in (`written`), which the Rust client writes and the wire's
`fixtures/retry/servers.json` holds, so that two spellings of one URL are one server."""

from __future__ import annotations

import ipaddress
import re
from urllib.parse import urlsplit

#: The port of each scheme the client calls, where the server's URL names none.
PORTS = {"https": 443, "http": 80}

#: A name a host may be: ASCII letters, digits and `-._~!$&'()*+,;=`, as the Rust client takes.
NAME = re.compile(r"[A-Za-z0-9\-._~!$&'()*+,;=]+")

#: A label that the URL standard reads as a number: digits, or `0x` and hexadecimal digits.
NUMBER = re.compile(r"[0-9]+|0[xX][0-9A-Fa-f]*")

#: An IPv4 address as four decimal numbers from 0 to 255, each with no leading zero.
DOTTED = re.compile(r"(?:(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])\.){3}(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])")


def plain(host: str) -> bool:
    """Whether `host`, as the URL writes it, is plain, so that every client connects to the host it
    keeps and none rewrites it: an IPv6 address in brackets, with no zone; or a name of `NAME`'s
    characters whose last label, a last dot aside, is no `NUMBER`, or else an address `DOTTED`.
    A name outside ASCII is refused, so its user writes its `xn--` form."""
    if host.startswith("[") and host.endswith("]"):
        try:
            ipaddress.IPv6Address(host[1:-1])
        except ValueError:
            return False
        return "%" not in host
    last = host.removesuffix(".").rpartition(".")[2]
    return NAME.fullmatch(host) is not None and (NUMBER.fullmatch(last) is None or DOTTED.fullmatch(host) is not None)


def address(server: str) -> tuple[bool, str, int]:
    """Whether `server` is called over TLS, and the host and the port it names: a URL
    `https://<host>[:<port>]` or `http://<host>[:<port>]`, its scheme's port where it names none
    (`PORTS`). Raises `ValueError` for any other text, for a port that is not from 1 to 65535, for
    a URL with a user, a password, a path, a query or a fragment, for one with a space, a control
    character or DEL anywhere, which the standard library would drop or quote, and for one whose
    host is not `plain`, saying what a server is and nothing of the text, which may hold a secret."""
    try:
        parts = urlsplit(server)
        host, port = parts.hostname, parts.port
    except ValueError:
        # What it says may quote the text.
        host = port = None
    else:
        taken = parts.scheme in PORTS and parts.path in ("", "/") and not parts.netloc.endswith(":")
        blank = any(character <= " " or character == "\x7f" for character in server)
        named = parts.netloc.rpartition("]")[0] + "]" if parts.netloc.startswith("[") else parts.netloc.partition(":")[0]
        if not taken or blank or "@" in parts.netloc or "?" in server or "#" in server or not plain(named):
            host = None
        elif port is None:
            port = PORTS[parts.scheme]
    if not host or not port:
        raise ValueError(
            "a server is `https://<host>[:<port>]`, or `http://<host>[:<port>]` on this machine or a private network, "
            "with no user, path, query or fragment; its host an IPv6 address in brackets, an IPv4 address of four "
            "decimal numbers, or a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number, "
            "a name outside ASCII written in its `xn--` form"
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
