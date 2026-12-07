"""Paramiko-based SSH endpoint with password and public-key authentication."""

from __future__ import annotations

import hmac
import logging
import socket
import threading
from typing import Callable

import paramiko

from .settings import Settings
from .shell import Shell


# libssh2 1.11 negotiates GEX by default, but Paramiko 5.x's server-side GEX
# path rejects its request ("Expecting packet from (30,), got 34"). Pin the
# fixed group14-sha256 exchange so EasyRemote and OpenSSH both work.
DEFAULT_KEX = ("diffie-hellman-group14-sha256",)


class SshServerInterface(paramiko.ServerInterface):
    """Accept one test account and expose an interactive PTY shell."""

    def __init__(
        self,
        settings: Settings,
        authorized_keys: list[paramiko.PKey],
        log: logging.Logger,
        allow_password: bool = True,
        allow_publickey: bool = True,
    ) -> None:
        self.settings = settings
        self.authorized_keys = authorized_keys
        self.log = log
        self.allow_password = allow_password
        self.allow_publickey = allow_publickey
        self.shell_ready = threading.Event()
        self.term = ""
        self.cols = 80
        self.rows = 24
        self._size_lock = threading.Lock()

    def check_auth_password(self, username: str, password: str) -> int:
        if not self.allow_password:
            return paramiko.AUTH_FAILED
        valid = username == self.settings.username and hmac.compare_digest(
            password.encode("utf-8"), self.settings.password.encode("utf-8")
        )
        self.log.info("ssh password auth user=%s ok=%s", username, valid)
        return paramiko.AUTH_SUCCESSFUL if valid else paramiko.AUTH_FAILED

    def check_auth_publickey(self, username: str, key: paramiko.PKey) -> int:
        if not self.allow_publickey:
            return paramiko.AUTH_FAILED
        valid = username == self.settings.username and any(
            hmac.compare_digest(key.asbytes(), allowed.asbytes())
            for allowed in self.authorized_keys
        )
        self.log.info(
            "ssh key auth user=%s fingerprint=%s ok=%s",
            username,
            key.fingerprint,
            valid,
        )
        return paramiko.AUTH_SUCCESSFUL if valid else paramiko.AUTH_FAILED

    def get_allowed_auths(self, username: str) -> str:
        allowed = []
        if self.allow_publickey:
            allowed.append("publickey")
        if self.allow_password:
            allowed.append("password")
        return ",".join(allowed)

    def check_channel_request(self, kind: str, chanid: int) -> int:
        if kind == "session":
            return paramiko.OPEN_SUCCEEDED
        return paramiko.OPEN_FAILED_ADMINISTRATIVELY_PROHIBITED

    def check_channel_pty_request(
        self,
        channel: paramiko.Channel,
        term: bytes | str,
        width: int,
        height: int,
        pixelwidth: int,
        pixelheight: int,
        modes: bytes,
    ) -> bool:
        del channel, pixelwidth, pixelheight, modes
        self.term = term.decode("utf-8", "replace") if isinstance(term, bytes) else term
        with self._size_lock:
            self.cols = max(20, width)
            self.rows = max(4, height)
        self.log.info("ssh pty term=%s size=%sx%s", self.term, self.cols, self.rows)
        return True

    def check_channel_shell_request(self, channel: paramiko.Channel) -> bool:
        del channel
        self.shell_ready.set()
        return True

    def check_channel_window_change_request(
        self,
        channel: paramiko.Channel,
        width: int,
        height: int,
        pixelwidth: int,
        pixelheight: int,
    ) -> bool:
        del channel, pixelwidth, pixelheight
        with self._size_lock:
            self.cols = max(20, width)
            self.rows = max(4, height)
        self.log.info("ssh resize size=%sx%s", self.cols, self.rows)
        return True

    def check_channel_exec_request(self, channel: paramiko.Channel, command: bytes) -> bool:
        del channel, command
        return False

    def check_channel_subsystem_request(self, channel: paramiko.Channel, name: str) -> bool:
        del channel, name
        return False

    @property
    def size(self) -> tuple[int, int]:
        with self._size_lock:
            return self.cols, self.rows


class SshChannelIO:
    """Adapt a Paramiko channel to the byte interface used by ``Shell``."""

    def __init__(self, channel: paramiko.Channel, server: SshServerInterface) -> None:
        self.channel = channel
        self.server = server
        self._pending = bytearray()
        self._skip_lf = False
        self.closed = False

    @property
    def term(self) -> str:
        return self.server.term

    @property
    def size(self) -> tuple[int, int]:
        return self.server.size

    def write(self, data: bytes) -> None:
        if not data or self.closed:
            return
        try:
            self.channel.sendall(data)
        except (OSError, paramiko.SSHException):
            self.closed = True

    def read_byte(self) -> int | None:
        while not self._pending:
            try:
                data = self.channel.recv(4096)
            except (OSError, paramiko.SSHException):
                return None
            if not data:
                return None
            self._pending.extend(data)

        value = self._pending.pop(0)
        if self._skip_lf:
            self._skip_lf = False
            if value == 10:
                return self.read_byte()
        if value == 13:
            self._skip_lf = True
        return value


class SshTestServer:
    """Threaded SSH listener bound to one host/port."""

    def __init__(
        self,
        settings: Settings,
        host_key: paramiko.RSAKey,
        authorized_keys: list[paramiko.PKey],
        log: logging.Logger,
        on_client: Callable[[], None] | None = None,
        kex: tuple[str, ...] = DEFAULT_KEX,
        allow_password: bool = True,
        allow_publickey: bool = True,
    ) -> None:
        self.settings = settings
        self.host_key = host_key
        self.authorized_keys = authorized_keys
        self.log = log
        self.on_client = on_client or (lambda: None)
        self.kex = kex
        self.allow_password = allow_password
        self.allow_publickey = allow_publickey
        self.port = settings.ssh_port
        self._stop = threading.Event()
        self._socket: socket.socket | None = None
        self._thread: threading.Thread | None = None

    def start(self) -> None:
        """Bind and start accepting connections."""
        family = socket.AF_INET6 if ":" in self.settings.host else socket.AF_INET
        sock = socket.socket(family, socket.SOCK_STREAM)
        # Windows' SO_REUSEADDR lets a second start.cmd bind the same port and
        # silently split connections between two servers. Fail fast instead.
        if hasattr(socket, "SO_EXCLUSIVEADDRUSE"):
            sock.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        else:
            sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        sock.bind((self.settings.host, self.settings.ssh_port))
        sock.listen(16)
        sock.settimeout(0.5)
        self._socket = sock
        self.port = sock.getsockname()[1]
        self._thread = threading.Thread(target=self._accept_loop, name="ssh-test-server", daemon=True)
        self._thread.start()

    def stop(self) -> None:
        """Stop accepting and close the listener; active sessions exit on their own."""
        self._stop.set()
        if self._socket is not None:
            try:
                self._socket.close()
            except OSError:
                pass
        if self._thread is not None:
            self._thread.join(timeout=2)

    def _accept_loop(self) -> None:
        assert self._socket is not None
        while not self._stop.is_set():
            try:
                connection, address = self._socket.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            thread = threading.Thread(
                target=self._handle,
                args=(connection, address),
                name=f"ssh-{address[0]}:{address[1]}",
                daemon=True,
            )
            thread.start()

    def _handle(self, connection: socket.socket, address: tuple[str, int]) -> None:
        peer = f"{address[0]}:{address[1]}"
        self.log.info("ssh connected peer=%s", peer)
        transport: paramiko.Transport | None = None
        channel: paramiko.Channel | None = None
        try:
            transport = paramiko.Transport(connection)
            transport.add_server_key(self.host_key)
            transport.local_version = "SSH-2.0-EasyRemoteTest_1.0"
            transport.get_security_options().kex = self.kex
            server = SshServerInterface(
                self.settings,
                self.authorized_keys,
                self.log,
                allow_password=self.allow_password,
                allow_publickey=self.allow_publickey,
            )
            transport.start_server(server=server)
            channel = transport.accept(20)
            if channel is None:
                self.log.warning("ssh client did not open a session peer=%s", peer)
                return
            if not server.shell_ready.wait(10):
                self.log.warning("ssh client did not request a shell peer=%s", peer)
                return
            self.on_client()
            Shell(SshChannelIO(channel, server), "SSH", self.settings.username, peer).run()
        except paramiko.SSHException as exc:
            self.log.info("ssh session ended peer=%s: %s", peer, exc)
        except Exception:  # noqa: BLE001 - one bad client must not kill the server
            self.log.exception("ssh handler failed peer=%s", peer)
        finally:
            if channel is not None:
                try:
                    channel.close()
                except Exception:  # noqa: BLE001 - peer may already be gone
                    pass
            if transport is not None:
                try:
                    transport.close()
                except Exception:  # noqa: BLE001 - peer may already be gone
                    pass
            try:
                connection.close()
            except OSError:
                pass
            self.log.info("ssh disconnected peer=%s", peer)
