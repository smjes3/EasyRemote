"""Minimal Telnet endpoint with IAC negotiation, login, and a demo shell."""

from __future__ import annotations

import hmac
import logging
import socket
import socketserver
import threading
from typing import Callable

from .settings import Settings
from .shell import LineReader, Shell

IAC = 255
DONT = 254
DO = 253
WONT = 252
WILL = 251
SB = 250
SE = 240

OPT_SGA = 3
OPT_TTYPE = 24
OPT_NAWS = 31


class TelnetCodec:
    """Incremental Telnet parser for the subset EasyRemote actually uses."""

    def __init__(self) -> None:
        self._state = "data"
        self._command = 0
        self._sub_option = 0
        self._sub_data = bytearray()
        self._replies = bytearray()
        self._local_options: set[int] = set()
        self._remote_options: set[int] = set()
        self.term = ""
        self.cols = 80
        self.rows = 24

    def initial(self) -> bytes:
        """Ask for terminal type/NAWS and enable suppress-go-ahead."""
        # These options are already requested below; record them so a peer's
        # WILL/DO acknowledgement does not produce a duplicate reply.
        self._local_options.add(OPT_SGA)
        self._remote_options.update((OPT_TTYPE, OPT_NAWS, OPT_SGA))
        return bytes(
            [
                IAC, WILL, OPT_SGA,
                IAC, DO, OPT_TTYPE,
                IAC, DO, OPT_NAWS,
                IAC, DO, OPT_SGA,
                IAC, SB, OPT_TTYPE, 1, IAC, SE,
            ]
        )

    def feed(self, data: bytes) -> bytes:
        """Consume bytes and return ordinary payload with IAC sequences removed."""
        payload = bytearray()
        for value in data:
            if self._state == "data":
                if value == IAC:
                    self._state = "iac"
                else:
                    payload.append(value)
            elif self._state == "iac":
                if value == IAC:
                    payload.append(IAC)
                    self._state = "data"
                elif value in (WILL, WONT, DO, DONT):
                    self._command = value
                    self._state = "negotiation"
                elif value == SB:
                    self._state = "sub-option"
                else:
                    self._state = "data"
            elif self._state == "negotiation":
                self._negotiate(self._command, value)
                self._state = "data"
            elif self._state == "sub-option":
                self._sub_option = value
                self._sub_data.clear()
                self._state = "sub-data"
            elif self._state == "sub-data":
                if value == IAC:
                    self._state = "sub-iac"
                else:
                    self._sub_data.append(value)
            elif self._state == "sub-iac":
                if value == SE:
                    self._subnegotiate(self._sub_option, bytes(self._sub_data))
                    self._state = "data"
                elif value == IAC:
                    self._sub_data.append(IAC)
                    self._state = "sub-data"
                else:
                    self._state = "sub-data"
        return bytes(payload)

    def take_replies(self) -> bytes:
        """Return and clear queued negotiation replies."""
        data = bytes(self._replies)
        self._replies.clear()
        return data

    def _reply(self, *values: int) -> None:
        self._replies.extend(values)

    def _negotiate(self, command: int, option: int) -> None:
        if command == DO:
            # The peer asks us to enable an option.
            if option in (OPT_SGA, OPT_TTYPE, OPT_NAWS):
                if option not in self._local_options:
                    self._local_options.add(option)
                    self._reply(IAC, WILL, option)
            else:
                self._reply(IAC, WONT, option)
        elif command == WILL:
            # The peer announces an option; accept only the ones we understand.
            if option in (OPT_SGA, OPT_TTYPE, OPT_NAWS):
                if option not in self._remote_options:
                    self._remote_options.add(option)
                    self._reply(IAC, DO, option)
            else:
                self._reply(IAC, DONT, option)
        elif command == DONT:
            self._local_options.discard(option)
        elif command == WONT:
            self._remote_options.discard(option)

    def _subnegotiate(self, option: int, data: bytes) -> None:
        if option == OPT_TTYPE and data:
            if data[0] == 1:  # SEND
                self._reply_subnegotiation(OPT_TTYPE, b"\x00XTERM-256COLOR")
            elif data[0] == 0:  # IS
                self.term = data[1:].decode("ascii", "replace")
        elif option == OPT_NAWS and len(data) >= 4:
            self.cols = max(20, int.from_bytes(data[0:2], "big"))
            self.rows = max(4, int.from_bytes(data[2:4], "big"))

    def _reply_subnegotiation(self, option: int, data: bytes) -> None:
        self._replies.extend((IAC, SB, option))
        self._replies.extend(data)
        self._replies.extend((IAC, SE))


class TelnetIO:
    """Socket adapter with the same byte interface as ``SshChannelIO``."""

    def __init__(self, sock: socket.socket, peer: str, log: logging.Logger) -> None:
        self.sock = sock
        self.peer = peer
        self.log = log
        self.codec = TelnetCodec()
        self._pending = bytearray()
        self._skip_lf = False
        self.closed = False

    @property
    def term(self) -> str:
        return self.codec.term

    @property
    def size(self) -> tuple[int, int]:
        return self.codec.cols, self.codec.rows

    def start(self) -> None:
        self.write(self.codec.initial())

    def write(self, data: bytes) -> None:
        if not data or self.closed:
            return
        try:
            self.sock.sendall(data)
        except OSError:
            self.closed = True

    def read_byte(self) -> int | None:
        while not self._pending:
            try:
                data = self.sock.recv(4096)
            except OSError:
                return None
            if not data:
                return None
            self._pending.extend(self.codec.feed(data))
            replies = self.codec.take_replies()
            if replies:
                self.write(replies)

        value = self._pending.pop(0)
        if self._skip_lf:
            self._skip_lf = False
            if value == 10:
                return self.read_byte()
        if value == 13:
            self._skip_lf = True
        return value


class TelnetHandler(socketserver.BaseRequestHandler):
    """One Telnet login + shell session."""

    server: "TelnetTestServer"

    def handle(self) -> None:
        peer = f"{self.client_address[0]}:{self.client_address[1]}"
        self.server.log.info("telnet connected peer=%s", peer)
        try:
            self.request.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        except OSError:
            pass
        io = TelnetIO(self.request, peer, self.server.log)
        io.start()
        io.write(b"\r\nEasyRemote Telnet test server\r\n")
        reader = LineReader(io)
        for _attempt in range(3):
            username = reader.read_line("login: ", echo=True)
            if username is None:
                return
            password = reader.read_line("Password: ", echo=False)
            if password is None:
                return
            valid = hmac.compare_digest(
                username.strip().encode("utf-8"), self.server.settings.username.encode("utf-8")
            ) and hmac.compare_digest(
                password.encode("utf-8"), self.server.settings.password.encode("utf-8")
            )
            if valid:
                self.server.on_client()
                Shell(io, "Telnet", self.server.settings.username, peer).run()
                return
            io.write(b"Login incorrect\r\n")
        io.write(b"Too many failed logins.\r\n")
        self.server.log.info("telnet disconnected peer=%s", peer)


class TelnetTestServer(socketserver.ThreadingTCPServer):
    """Threaded Telnet listener; bind to loopback by default."""

    # On Windows SO_REUSEADDR allows a second process to bind the same port.
    # A test server should fail loudly instead of splitting connections.
    allow_reuse_address = False
    daemon_threads = True

    def __init__(
        self,
        address: tuple[str, int],
        settings: Settings,
        log: logging.Logger,
        on_client: Callable[[], None] | None = None,
    ) -> None:
        self.settings = settings
        self.log = log
        self.on_client = on_client or (lambda: None)
        self._thread: threading.Thread | None = None
        super().__init__(address, TelnetHandler)

    def start(self) -> None:
        self._thread = threading.Thread(target=self.serve_forever, name="telnet-test-server", daemon=True)
        self._thread.start()

    def stop(self) -> None:
        try:
            self.shutdown()
        except Exception:  # noqa: BLE001 - shutdown is best effort
            pass
        self.server_close()
        if self._thread is not None:
            self._thread.join(timeout=2)


class TelnetTestServer6(TelnetTestServer):
    """IPv6 variant selected when the bind host is an IPv6 literal."""

    address_family = socket.AF_INET6
