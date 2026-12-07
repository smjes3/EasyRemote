"""Protocol-level tests for the local Telnet test endpoint."""

from __future__ import annotations

import unittest

from testserver.telnet import (
    DO,
    IAC,
    OPT_NAWS,
    OPT_SGA,
    OPT_TTYPE,
    SB,
    SE,
    WILL,
    TelnetCodec,
)


class TelnetCodecTests(unittest.TestCase):
    def test_plain_payload_passes_through(self) -> None:
        codec = TelnetCodec()
        self.assertEqual(codec.feed(b"hello\r\n"), b"hello\r\n")

    def test_client_will_ttype_gets_do(self) -> None:
        codec = TelnetCodec()
        self.assertEqual(codec.feed(bytes([IAC, WILL, OPT_TTYPE])), b"")
        self.assertEqual(codec.take_replies(), bytes([IAC, DO, OPT_TTYPE]))

    def test_split_iac_sequence(self) -> None:
        codec = TelnetCodec()
        self.assertEqual(codec.feed(bytes([IAC])), b"")
        self.assertEqual(codec.feed(bytes([WILL])), b"")
        self.assertEqual(codec.feed(bytes([OPT_SGA])), b"")
        self.assertEqual(codec.take_replies(), bytes([IAC, DO, OPT_SGA]))

    def test_naws_split_across_packets(self) -> None:
        codec = TelnetCodec()
        codec.feed(bytes([IAC, SB, OPT_NAWS]))
        codec.feed(b"\x00\x50")
        codec.feed(b"\x00\x18")
        codec.feed(bytes([IAC, SE]))
        self.assertEqual((codec.cols, codec.rows), (80, 24))

    def test_ttype_is_recorded(self) -> None:
        codec = TelnetCodec()
        codec.feed(bytes([IAC, SB, OPT_TTYPE, 0]) + b"XTERM-256COLOR" + bytes([IAC, SE]))
        self.assertEqual(codec.term, "XTERM-256COLOR")

    def test_escaped_iac_is_literal(self) -> None:
        codec = TelnetCodec()
        self.assertEqual(codec.feed(bytes([IAC, IAC])), bytes([IAC]))

    def test_unknown_option_is_rejected(self) -> None:
        codec = TelnetCodec()
        codec.feed(bytes([IAC, WILL, 99]))
        self.assertEqual(codec.take_replies(), bytes([IAC, 254, 99]))


if __name__ == "__main__":
    unittest.main()
