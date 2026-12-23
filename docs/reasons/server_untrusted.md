# server_untrusted

The command did not call the server, because it cannot trust the server with the token.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

`in_clear`: the server is written `http://`, and its host is on the public internet, where the token would cross in clear. `certificate`: the server's certificate is not one this machine trusts for the server's host. It was issued by an authority the machine does not trust, it is for another host, or it is out of date; or the machine's trust could not be read. `handshake`: the server at that address speaks no TLS this client does (1.2 or 1.3), as a server speaking plain HTTP there does. In each, nothing was sent. The command line and the Rust client trust the authorities in the keychain on macOS, in the certificate store on Windows, and in the system bundle or `SSL_CERT_FILE` on Linux; the Python client trusts the context its caller gives or, by default, the bundle its Python reads or `SSL_CERT_FILE` names, with the certificate store on Windows as well, and never the keychain on macOS.

## What to do

By `cause`: `in_clear`, name the server `https://` in `--server`, `MUNUS_SERVER` or the profile, then `munus register` again; `certificate`, add its issuer to this machine's trust, or tell whoever runs it; `handshake`, name its `https` port. Never write `http://` to pass.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `cause` | Why the server is not trusted with the token: `in_clear`, `certificate` or `handshake`. |

## See also

- `munus describe server_untrusted` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
