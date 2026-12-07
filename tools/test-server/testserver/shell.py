"""Shared line editor and demo shell for the local SSH/Telnet endpoints."""

from __future__ import annotations

import datetime as dt
import shlex
import time
from typing import Callable, Protocol


class ByteIO(Protocol):
    """Blocking byte stream exposed by an SSH channel or a Telnet socket."""

    @property
    def term(self) -> str: ...

    @property
    def size(self) -> tuple[int, int]: ...

    def write(self, data: bytes) -> None: ...

    def read_byte(self) -> int | None: ...


class LineReader:
    """Minimal line editor: backspace, Ctrl+C/D/L, and up/down history."""

    def __init__(self, io: ByteIO) -> None:
        self.io = io

    def read_line(
        self,
        prompt: str,
        echo: bool = True,
        history: list[str] | None = None,
    ) -> str | None:
        """Read one line; ``None`` means the peer closed the connection."""
        self.io.write(prompt.encode("utf-8"))
        buf = bytearray()
        items = history if history is not None else []
        pos = len(items)
        saved = b""

        while True:
            value = self.io.read_byte()
            if value is None:
                return None
            if value in (10, 13):
                self.io.write(b"\r\n")
                return buf.decode("utf-8", "replace")
            if value in (8, 127):
                if buf:
                    buf.pop()
                    if echo:
                        self.io.write(b"\b \b")
                pos = len(items)
                saved = b""
                continue
            if value == 3:
                self.io.write(b"^C\r\n")
                return ""
            if value == 4:
                if not buf:
                    return None
                continue
            if value == 12:
                self._redraw(prompt, bytes(buf))
                continue
            if value == 27:
                sequence = self._read_escape()
                if sequence is None:
                    return None
                if sequence == b"[A" and items:
                    if pos == len(items):
                        saved = bytes(buf)
                    pos = max(0, pos - 1)
                    buf = bytearray(items[pos].encode("utf-8"))
                    self._redraw(prompt, bytes(buf))
                elif sequence == b"[B" and items:
                    if pos < len(items):
                        pos += 1
                        buf = bytearray(saved if pos == len(items) else items[pos].encode("utf-8"))
                        self._redraw(prompt, bytes(buf))
                continue
            if value == 9:
                self.io.write(b"    ")
                continue
            if value < 32:
                continue
            buf.append(value)
            pos = len(items)
            saved = b""
            if echo:
                self.io.write(bytes((value,)))

    def _read_escape(self) -> bytes | None:
        """Read a CSI sequence; return e.g. ``b"[A"`` for Up."""
        value = self.io.read_byte()
        if value is None:
            return None
        if value != ord("["):
            return bytes((value,))
        sequence = bytearray(b"[")
        while True:
            value = self.io.read_byte()
            if value is None:
                return None
            sequence.append(value)
            if 0x40 <= value <= 0x7E:
                return bytes(sequence)

    def _redraw(self, prompt: str, buf: bytes) -> None:
        self.io.write(b"\r\x1b[2K" + prompt.encode("utf-8") + buf)


class Shell:
    """Small command shell that makes terminal behaviour easy to observe."""

    HELP = (
        "Commands:\r\n"
        "  help                 show this list\r\n"
        "  status / size        connection, terminal type and PTY size\r\n"
        "  echo <text>          echo text\r\n"
        "  unicode / cjk        UTF-8 Chinese, Japanese, Korean and emoji\r\n"
        "  ansi / color         16, 256 and truecolor samples\r\n"
        "  lines [n]            print n numbered lines (default 20, max 200)\r\n"
        "  long                 long line for wrapping tests\r\n"
        "  stream [n]           stream n lines with a small delay (default 10)\r\n"
        "  clear / cls          clear the screen\r\n"
        "  title <text>         set the terminal title (OSC)\r\n"
        "  bell                 send BEL\r\n"
        "  history              show command history\r\n"
        "  date, whoami, pwd    basic information\r\n"
        "  exit / quit          disconnect\r\n"
    )

    def __init__(
        self,
        io: ByteIO,
        protocol: str,
        username: str,
        peer: str,
        log: Callable[[str], None] | None = None,
    ) -> None:
        self.io = io
        self.protocol = protocol
        self.username = username
        self.peer = peer
        self.log = log or (lambda _message: None)
        self.history: list[str] = []

    def run(self) -> None:
        """Show the banner and serve commands until the peer leaves."""
        self._banner()
        reader = LineReader(self.io)
        while True:
            line = reader.read_line(self.prompt, history=self.history)
            if line is None:
                return
            line = line.strip()
            if not line:
                continue
            self.history.append(line)
            if line.lower() in {"exit", "quit", "logout"}:
                self._write("bye\r\n")
                return
            self._dispatch(line)

    @property
    def prompt(self) -> str:
        return f"{self.username}@easyremote-test:~$ "

    def _banner(self) -> None:
        cols, rows = self.io.size
        term = self.io.term or "unknown"
        self._write(
            f"\r\nEasyRemote {self.protocol} test shell\r\n"
            f"user={self.username}  peer={self.peer}  term={term}  size={cols}x{rows}\r\n"
            'Type "help" for commands, "exit" to disconnect.\r\n\r\n'
        )

    def _write(self, text: str) -> None:
        self.io.write(text.encode("utf-8"))

    def _dispatch(self, line: str) -> None:
        try:
            parts = shlex.split(line)
        except ValueError as exc:
            self._write(f"parse error: {exc}\r\n")
            return
        if not parts:
            return
        command = parts[0].lower()
        arg = " ".join(parts[1:])

        if command in {"help", "?"}:
            self._write(self.HELP)
        elif command in {"status", "size"}:
            self._status()
        elif command == "echo":
            self._write(f"{arg}\r\n")
        elif command in {"unicode", "cjk", "utf8"}:
            self._unicode()
        elif command in {"ansi", "color"}:
            self._ansi()
        elif command == "lines":
            self._lines(arg)
        elif command == "long":
            self._long()
        elif command in {"stream", "progress"}:
            self._stream(arg)
        elif command in {"clear", "cls"}:
            self._write("\x1b[2J\x1b[H")
        elif command == "title":
            self._title(arg)
        elif command == "bell":
            self._write("\a")
        elif command == "history":
            self._history()
        elif command == "date":
            self._write(dt.datetime.now().astimezone().strftime("%Y-%m-%d %H:%M:%S %Z\r\n"))
        elif command == "whoami":
            self._write(f"{self.username}\r\n")
        elif command == "pwd":
            self._write("~\r\n")
        elif command == "uname":
            self._write("EasyRemote-Test\r\n")
        else:
            self._write(f'command not found: {command} (type "help")\r\n')

    def _status(self) -> None:
        cols, rows = self.io.size
        self._write(
            f"protocol={self.protocol}\r\n"
            f"user={self.username}\r\n"
            f"peer={self.peer}\r\n"
            f"term={self.io.term or 'unknown'}\r\n"
            f"size={cols}x{rows}\r\n"
            "encoding=UTF-8\r\n"
        )

    def _unicode(self) -> None:
        self._write(
            "中文：你好，世界。EasyRemote 本地测试。\r\n"
            "日本語：こんにちは、世界。\r\n"
            "한국어: 안녕하세요, 세계.\r\n"
            "Emoji: 😀 🚀 ✅\r\n"
            "Box: ┌────────┬────────┐\r\n"
            "     │ 中文   │ ABC    │\r\n"
            "     └────────┴────────┘\r\n"
        )

    def _ansi(self) -> None:
        out = ["\r\n16 colors:\r\n"]
        for code in range(30, 38):
            out.append(f"\x1b[{code}m {code:02d} \x1b[0m")
        out.append("\r\nbright:\r\n")
        for code in range(90, 98):
            out.append(f"\x1b[{code}m {code:02d} \x1b[0m")
        out.append("\r\nattributes: \x1b[1mbold\x1b[0m \x1b[4munderline\x1b[0m "
                   "\x1b[7mreverse\x1b[0m\r\n")
        out.append("256 colors:\r\n")
        for index in range(16, 52, 6):
            out.append("".join(f"\x1b[48;5;{i}m  {i:03d}  \x1b[0m" for i in range(index, index + 6)))
            out.append("\r\n")
        out.append(
            "truecolor: \x1b[38;2;255;80;80mRED\x1b[0m "
            "\x1b[38;2;80;220;120mGREEN\x1b[0m "
            "\x1b[38;2;80;160;255mBLUE\x1b[0m\r\n"
        )
        self._write("".join(out))

    def _lines(self, arg: str) -> None:
        try:
            count = int(arg) if arg else 20
        except ValueError:
            self._write("lines: expected a number\r\n")
            return
        count = max(1, min(count, 200))
        for index in range(1, count + 1):
            self._write(f"{index:04d}  EasyRemote test line {index}\r\n")

    def _long(self) -> None:
        ruler = "".join(str(i % 10) for i in range(1, 201))
        self._write(f"200-char ruler:\r\n{ruler}\r\n")

    def _stream(self, arg: str) -> None:
        try:
            count = int(arg) if arg else 10
        except ValueError:
            self._write("stream: expected a number\r\n")
            return
        count = max(1, min(count, 50))
        for index in range(1, count + 1):
            self._write(f"stream {index:02d}/{count:02d}\r\n")
            time.sleep(0.1)
        self._write("stream done\r\n")

    def _title(self, arg: str) -> None:
        text = arg.replace("\x07", "").replace("\x1b", "") or "EasyRemote test"
        self._write(f"\x1b]0;{text}\x07")

    def _history(self) -> None:
        if not self.history:
            self._write("(empty)\r\n")
            return
        for index, item in enumerate(self.history, 1):
            self._write(f"{index:3d}  {item}\r\n")
