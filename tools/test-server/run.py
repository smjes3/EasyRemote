#!/usr/bin/env python3
"""Start local SSH and Telnet endpoints for manual EasyRemote testing."""

from __future__ import annotations

import argparse
import ipaddress
import logging
import sys
import time
from pathlib import Path

from testserver.settings import Settings


def _parser() -> argparse.ArgumentParser:
    runtime_default = Path(__file__).resolve().parent / ".runtime"
    parser = argparse.ArgumentParser(
        description="Local SSH/Telnet test server for EasyRemote. Loopback only by default."
    )
    parser.add_argument("--host", default="127.0.0.1", help="bind address (default: 127.0.0.1)")
    parser.add_argument("--ssh-port", type=int, default=2222, help="SSH port (default: 2222)")
    parser.add_argument("--telnet-port", type=int, default=2323, help="Telnet port (default: 2323)")
    parser.add_argument("--user", default="demo", help="test username (default: demo)")
    parser.add_argument("--password", default="demo123", help="test password (default: demo123)")
    parser.add_argument(
        "--runtime-dir",
        default=str(runtime_default),
        help="where host/client keys are kept (default: ./.runtime beside run.py)",
    )
    parser.add_argument("--reset-keys", action="store_true", help="regenerate host and client keys")
    parser.add_argument("--no-ssh", action="store_true", help="disable the SSH endpoint")
    parser.add_argument("--no-telnet", action="store_true", help="disable the Telnet endpoint")
    parser.add_argument(
        "--allow-non-loopback",
        action="store_true",
        help="allow a non-loopback bind address (Telnet is plaintext; use only on an isolated LAN)",
    )
    parser.add_argument("--quiet", action="store_true", help="only log warnings and errors")
    return parser


def _is_loopback(host: str) -> bool:
    if host.lower() == "localhost":
        return True
    try:
        return ipaddress.ip_address(host).is_loopback
    except ValueError:
        return False


def _configure_stdout() -> None:
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    except AttributeError:
        pass


def _print_endpoint(label: str, host: str, port: int, settings: Settings, extra: str = "") -> None:
    print(f"  {label:<7} {host}:{port}")
    print(f"          user={settings.username}  password={settings.password}{extra}")


def main(argv: list[str] | None = None) -> int:
    _configure_stdout()
    args = _parser().parse_args(argv)
    if args.no_ssh and args.no_telnet:
        print("Both endpoints are disabled; nothing to start.", file=sys.stderr)
        return 2
    if not _is_loopback(args.host) and not args.allow_non_loopback:
        print(
            f"Refusing to bind {args.host}: use 127.0.0.1, or pass --allow-non-loopback "
            "for an isolated LAN test.",
            file=sys.stderr,
        )
        return 2

    logging.basicConfig(
        level=logging.WARNING if args.quiet else logging.INFO,
        format="%(asctime)s %(levelname)s %(message)s",
        datefmt="%H:%M:%S",
    )
    log = logging.getLogger("easyremote-test")

    settings = Settings(
        host=args.host,
        ssh_port=args.ssh_port,
        telnet_port=args.telnet_port,
        username=args.user,
        password=args.password,
        runtime_dir=Path(args.runtime_dir).expanduser().resolve(),
        allow_non_loopback=args.allow_non_loopback,
    )
    try:
        settings.runtime_dir.mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        print(f"Cannot create runtime directory {settings.runtime_dir}: {exc}", file=sys.stderr)
        return 1

    ssh_server = None
    telnet_server = None
    host_key = None
    client_key = None
    try:
        if not args.no_ssh:
            try:
                from testserver.keys import fingerprint, load_or_create_rsa, write_public_key
                from testserver.ssh import SshTestServer
            except ModuleNotFoundError as exc:
                print(f"Missing SSH dependency: {exc}. Run start.cmd to create .venv.", file=sys.stderr)
                return 2
            host_key = load_or_create_rsa(
                settings.runtime_dir / "ssh_host_rsa_key", reset=args.reset_keys
            )
            client_key_path = settings.runtime_dir / "client_rsa.pem"
            client_key = load_or_create_rsa(client_key_path, reset=args.reset_keys)
            write_public_key(client_key, settings.runtime_dir / "client_rsa.pub")
            ssh_server = SshTestServer(settings, host_key, [client_key], log)
            ssh_server.start()

        if not args.no_telnet:
            from testserver.telnet import TelnetTestServer, TelnetTestServer6

            server_class = TelnetTestServer6 if ":" in args.host else TelnetTestServer
            telnet_server = server_class((args.host, args.telnet_port), settings, log)
            telnet_server.start()

        print()
        print("EasyRemote local test server / 本地测试服务器")
        print("=" * 62)
        if ssh_server is not None:
            _print_endpoint("SSH", args.host, ssh_server.port, settings)
            print(f"          private key: {client_key_path}")
            print(f"          host key:    {fingerprint(host_key)}")
        if telnet_server is not None:
            _print_endpoint("Telnet", args.host, telnet_server.server_address[1], settings)
        print("-" * 62)
        if args.allow_non_loopback:
            print("  WARNING: non-loopback bind; Telnet sends credentials in plaintext.")
        else:
            print("  Bound to loopback only. Press Ctrl+C to stop.")
        print()

        while True:
            time.sleep(0.5)
    except KeyboardInterrupt:
        print("\nStopping...")
        return 0
    except OSError as exc:
        print(f"Could not start test server: {exc}", file=sys.stderr)
        return 1
    finally:
        if telnet_server is not None:
            telnet_server.stop()
        if ssh_server is not None:
            ssh_server.stop()


if __name__ == "__main__":
    raise SystemExit(main())
