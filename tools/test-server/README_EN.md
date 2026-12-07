# Local SSH / Telnet Test Server

[简体中文](README.md)

A small manual-test endpoint for EasyRemote. It exercises SSH/Telnet login, PTY size, UTF-8 text, ANSI colors, scrolling, and disconnect states. It binds to `127.0.0.1` only by default and is not intended for a LAN or the public internet.

## Quick start

```bat
start.cmd
```

The first run creates `.venv` and installs Paramiko. Startup prints the actual ports, test account, client private-key path, and SSH host fingerprint.

Create a connection in EasyRemote:

| Protocol | Server | User | Password | Private key |
| --- | --- | --- | --- | --- |
| SSH | `127.0.0.1:2222` | `demo` | `demo123` | `.runtime\client_rsa.pem` |
| Telnet | `127.0.0.1:2323` | `demo` | `demo123` | not used |

SSH accepts both password and public-key authentication. Telnet prints `login:` and `Password:` prompts, so EasyRemote's saved-credential auto-login works directly.

On the first SSH connection EasyRemote records the host fingerprint using TOFU. The fingerprint stays stable as long as `.runtime` is kept. After `--reset-keys` the fingerprint changes; forget the host in EasyRemote, or remove the `127.0.0.1:2222` entry from `%APPDATA%\EasyRemote\known_hosts.json`.

## Commands

Type `help` after connecting.

```text
status / size        protocol, user, peer, terminal type, and PTY size
unicode / cjk        Chinese, Japanese, Korean, emoji, and box drawing
ansi / color         16-color, 256-color, truecolor, bold/underline/reverse
lines [n]            print n numbered lines for scrolling
long                 a 200-character line for wrapping
stream [n]           stream output in small batches
clear / cls          clear the screen
title <text>         set the terminal title (OSC)
history              command history
date / whoami / pwd  basic information
exit / quit          disconnect
```

## Options

```bat
start.cmd --help
start.cmd --ssh-port 2222 --telnet-port 2323
start.cmd --user demo --password demo123
start.cmd --reset-keys
start.cmd --no-ssh
start.cmd --no-telnet
```

Only loopback is allowed by default. For an isolated-LAN test only:

```bat
start.cmd --host 0.0.0.0 --allow-non-loopback
```

This exposes plaintext Telnet and may trigger a Windows Firewall prompt. Do not use it on an untrusted network.

## Test the server itself

```bat
test.cmd
```

Runs the Telnet protocol parser tests. Run `start.cmd` once first to create `.venv`.

## SSH compatibility matrix

```bat
ssh-matrix.cmd
```

The matrix starts several test servers on ephemeral ports and connects with both Paramiko and `ssh_matrix_probe` (the same `ssh2`/libssh2 dependency as EasyRemote). It currently covers:

- KEX: `diffie-hellman-group14-sha256` succeeds; a GEX server reproduces the original `Unable to exchange encryption keys`, and forcing GEX on the client is rejected
- Auth: password, RSA private key, wrong password, wrong key, unknown user, password-only server, publickey-only server
- Fallback: a wrong key plus the correct password falls back to password auth
- Session: initial PTY size, PTY size after `resize_pty`, and `status` output

The matrix does not cover Ed25519/ECDSA host keys, PPK, passphrase-protected keys, keyboard-interactive/2FA, or jump hosts. Those login modes are not implemented today; a passing matrix is not a claim that every SSH server works.

## Files

```text
tools/test-server/
  start.cmd                 create .venv, install deps, start servers
  ssh-matrix.cmd            run the SSH compatibility matrix
  run.py                    CLI and startup entry point
  ssh_matrix.py             matrix cases and report
  testserver/shell.py       shared line editor and demo commands
  testserver/ssh.py         Paramiko SSH server
  testserver/telnet.py      Telnet IAC negotiation and login
  testserver/keys.py        SSH host/client keys
  tests/                    Telnet protocol tests
  .runtime/                 runtime keys and logs (ignored, never committed)
```

## Security boundary

- This is a test server, not a general SSH/Telnet daemon; it implements only the subset EasyRemote uses.
- SSH pins `diffie-hellman-group14-sha256` so EasyRemote's libssh2 and Paramiko 5 interoperate; OpenSSH clients work too.
- The default account is public and loopback-only. Do not replace it with production credentials.
- Telnet sends usernames, passwords, and session data in plaintext.
- `.runtime/` contains host and client private keys; it is ignored by Git. Never commit or ship it.
