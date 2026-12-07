#!/usr/bin/env python3
r"""Live SSH compatibility matrix for EasyRemote's test server and libssh2.

The Python cases exercise the Paramiko server contract (KEX pinning, auth
policy, PTY). The Rust cases drive ``ssh_matrix_probe``, which links the same
libssh2 version as EasyRemote, so the client-side handshake and auth paths are
covered too.

Run from the repository root::

    tools\test-server\.venv\Scripts\python.exe tools\test-server\ssh_matrix.py
"""

from __future__ import annotations

import argparse
import logging
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import paramiko

from testserver.settings import Settings
from testserver.ssh import DEFAULT_KEX, SshTestServer

ROOT = Path(__file__).resolve().parents[2]
PROBE_SRC = ROOT / "src-tauri" / "examples" / "ssh_matrix_probe.rs"
PROBE_EXE = ROOT / "src-tauri" / "target" / "debug" / "examples" / (
    "ssh_matrix_probe.exe" if sys.platform == "win32" else "ssh_matrix_probe"
)


class Matrix:
    def __init__(self) -> None:
        self.passed = 0
        self.failed: list[str] = []

    def check(self, name: str, fn) -> None:
        try:
            detail = fn()
        except Exception as exc:  # noqa: BLE001 - report every matrix failure
            self.failed.append(name)
            print(f"[FAIL] {name}: {exc}")
        else:
            self.passed += 1
            print(f"[PASS] {name}" + (f" ({detail})" if detail else ""))

    def finish(self) -> int:
        print(f"\n{self.passed} passed, {len(self.failed)} failed")
        if self.failed:
            print("failed: " + ", ".join(self.failed))
            return 1
        return 0


def build_probe() -> None:
    cargo = shutil.which("cargo")
    if cargo is None:
        raise RuntimeError("cargo not found; install Rust stable to run libssh2 cases")
    subprocess.run(
        [
            cargo,
            "build",
            "--manifest-path",
            str(ROOT / "src-tauri" / "Cargo.toml"),
            "--example",
            "ssh_matrix_probe",
            "--locked",
        ],
        check=True,
    )
    if not PROBE_EXE.is_file():
        raise RuntimeError(f"probe was not built: {PROBE_EXE}")


def login_client(
    port: int,
    *,
    username: str = "demo",
    password: str | None = None,
    pkey: paramiko.PKey | None = None,
    kex: str | None = None,
) -> paramiko.SSHClient:
    client = paramiko.SSHClient()
    client.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    disabled = {}
    if kex is not None:
        disabled["kex"] = [
            name for name in paramiko.Transport._preferred_kex if name != kex
        ]
    client.connect(
        "127.0.0.1",
        port,
        username=username,
        password=password,
        pkey=pkey,
        look_for_keys=False,
        allow_agent=False,
        timeout=5,
        banner_timeout=5,
        auth_timeout=5,
        disabled_algorithms=disabled,
    )
    return client


def shell_status(client: paramiko.SSHClient, width: int = 90, height: int = 28) -> str:
    channel = client.get_transport().open_session()
    channel.get_pty(width=width, height=height)
    channel.invoke_shell()
    time.sleep(0.2)
    channel.send("status\n")
    time.sleep(0.4)
    data = b""
    while channel.recv_ready():
        data += channel.recv(8192)
    channel.close()
    text = data.decode("utf-8", "replace")
    if "protocol=SSH" not in text:
        raise AssertionError(f"status command missing: {text!r}")
    return f"{width}x{height}"


def shell_resize(client: paramiko.SSHClient) -> str:
    channel = client.get_transport().open_session()
    channel.get_pty(width=90, height=28)
    channel.invoke_shell()
    time.sleep(0.2)
    channel.send("size\n")
    time.sleep(0.3)
    first = b""
    while channel.recv_ready():
        first += channel.recv(8192)
    if b"90x28" not in first:
        raise AssertionError(f"initial PTY size missing: {first!r}")
    channel.resize_pty(width=120, height=40)
    time.sleep(0.2)
    channel.send("size\n")
    time.sleep(0.4)
    second = b""
    while channel.recv_ready():
        second += channel.recv(8192)
    channel.close()
    if b"120x40" not in second:
        raise AssertionError(f"resized PTY size missing: {second!r}")
    return "90x28 -> 120x40"


def expect_auth_failure(fn) -> None:
    try:
        fn()
    except paramiko.AuthenticationException:
        return
    raise AssertionError("authentication unexpectedly succeeded")


def expect_handshake_failure(fn) -> None:
    try:
        fn()
    except paramiko.SSHException:
        return
    raise AssertionError("handshake unexpectedly succeeded")


def probe(
    port: int,
    *,
    password: str | None = None,
    key: str | None = None,
    kex: str | None = None,
    expect: str = "ok",
) -> str:
    cmd = [
        str(PROBE_EXE),
        "--host",
        "127.0.0.1",
        "--port",
        str(port),
        "--user",
        "demo",
        "--expect",
        expect,
    ]
    if password is not None:
        cmd += ["--password", password]
    if key is not None:
        cmd += ["--key", key]
    if kex is not None:
        cmd += ["--kex", kex]
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=20)
    except subprocess.TimeoutExpired as exc:
        raise AssertionError(f"probe timed out: {exc}") from exc
    output = (proc.stdout + proc.stderr).strip()
    if proc.returncode != 0:
        raise AssertionError(f"probe exit {proc.returncode}: {output}")
    if expect == "ok" and "RESULT ok" not in output:
        raise AssertionError(f"probe did not report success: {output}")
    if expect == "auth-fail" and "RESULT auth-fail" not in output:
        raise AssertionError(f"probe did not report auth failure: {output}")
    if expect == "handshake-fail" and "RESULT handshake-fail" not in output:
        raise AssertionError(f"probe did not report handshake failure: {output}")
    return output.replace("\n", " | ")


def start_server(
    tmp: Path,
    *,
    kex: tuple[str, ...] = DEFAULT_KEX,
    allow_password: bool = True,
    allow_publickey: bool = True,
) -> tuple[SshTestServer, paramiko.RSAKey, paramiko.RSAKey]:
    host_key = paramiko.RSAKey.generate(2048)
    client_key = paramiko.RSAKey.generate(2048)
    log = logging.getLogger("ssh-matrix")
    log.handlers[:] = [logging.NullHandler()]
    log.setLevel(logging.WARNING)
    settings = Settings(
        host="127.0.0.1",
        ssh_port=0,
        telnet_port=0,
        username="demo",
        password="demo123",
        runtime_dir=tmp,
    )
    server = SshTestServer(
        settings,
        host_key,
        [client_key],
        log,
        kex=kex,
        allow_password=allow_password,
        allow_publickey=allow_publickey,
    )
    server.start()
    return server, client_key, host_key


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--no-build", action="store_true", help="reuse the existing probe")
    args = parser.parse_args()

    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    except AttributeError:
        pass
    # Expected negative cases otherwise dump Paramiko tracebacks to stderr.
    logging.getLogger("paramiko").setLevel(logging.CRITICAL)

    if not args.no_build:
        build_probe()
    elif not PROBE_EXE.is_file():
        print(f"missing probe: {PROBE_EXE}", file=sys.stderr)
        return 2

    matrix = Matrix()
    with tempfile.TemporaryDirectory(prefix="easyremote-ssh-matrix-") as temp:
        tmp = Path(temp)
        key_path = tmp / "client_rsa.pem"
        wrong_key_path = tmp / "wrong_rsa.pem"

        server, client_key, _ = start_server(tmp)
        client_key.write_private_key_file(str(key_path))
        wrong_key = paramiko.RSAKey.generate(2048)
        wrong_key.write_private_key_file(str(wrong_key_path))
        port = server.port
        try:
            matrix.check(
                "paramiko-password",
                lambda: shell_status(login_client(port, password="demo123")),
            )
            matrix.check(
                "paramiko-pty-resize",
                lambda: shell_resize(login_client(port, password="demo123")),
            )
            matrix.check(
                "paramiko-publickey",
                lambda: shell_status(login_client(port, pkey=client_key)),
            )
            matrix.check(
                "paramiko-wrong-password",
                lambda: expect_auth_failure(lambda: login_client(port, password="wrong")),
            )
            matrix.check(
                "paramiko-wrong-key",
                lambda: expect_auth_failure(lambda: login_client(port, pkey=wrong_key)),
            )
            matrix.check(
                "paramiko-unknown-user",
                lambda: expect_auth_failure(
                    lambda: login_client(
                        port, username="nobody", password="demo123"
                    )
                ),
            )
            matrix.check(
                "paramiko-kex-group14",
                lambda: shell_status(login_client(port, password="demo123", kex=DEFAULT_KEX[0])),
            )
            matrix.check(
                "paramiko-kex-gex-rejected",
                lambda: expect_handshake_failure(
                    lambda: login_client(
                        port,
                        password="demo123",
                        kex="diffie-hellman-group-exchange-sha256",
                    )
                ),
            )

            matrix.check(
                "libssh2-password",
                lambda: probe(port, password="demo123"),
            )
            matrix.check(
                "libssh2-publickey",
                lambda: probe(port, key=str(key_path)),
            )
            matrix.check(
                "libssh2-wrong-password",
                lambda: probe(port, password="wrong", expect="auth-fail"),
            )
            matrix.check(
                "libssh2-wrong-key",
                lambda: probe(port, key=str(wrong_key_path), expect="auth-fail"),
            )
            matrix.check(
                "libssh2-key-falls-back-to-password",
                lambda: probe(port, key=str(wrong_key_path), password="demo123"),
            )
            matrix.check(
                "libssh2-forced-group14",
                lambda: probe(port, password="demo123", kex=DEFAULT_KEX[0]),
            )
            matrix.check(
                "libssh2-forced-gex-fails",
                lambda: probe(
                    port,
                    password="demo123",
                    kex="diffie-hellman-group-exchange-sha256",
                    expect="handshake-fail",
                ),
            )
        finally:
            server.stop()

        # Reproduce the original Paramiko 5 GEX/libssh2 failure. This must fail
        # at handshake; a success here means the regression is gone but this
        # case is no longer testing what it claims.
        gex_server, _, _ = start_server(
            tmp, kex=("diffie-hellman-group-exchange-sha256",)
        )
        try:
            matrix.check(
                "libssh2-gex-repro",
                lambda: probe(
                    gex_server.port, password="demo123", expect="handshake-fail"
                ),
            )
        finally:
            gex_server.stop()

        # Auth-policy cases: each server advertises only one method.
        password_only, _, _ = start_server(tmp, allow_publickey=False)
        try:
            matrix.check(
                "password-only-server-key-rejected",
                lambda: expect_auth_failure(
                    lambda: login_client(password_only.port, pkey=client_key)
                ),
            )
            matrix.check(
                "password-only-server-password",
                lambda: shell_status(
                    login_client(password_only.port, password="demo123")
                ),
            )
        finally:
            password_only.stop()

        key_only, key_only_key, _ = start_server(tmp, allow_password=False)
        try:
            matrix.check(
                "key-only-server-password-rejected",
                lambda: expect_auth_failure(
                    lambda: login_client(key_only.port, password="demo123")
                ),
            )
            matrix.check(
                "key-only-server-key",
                lambda: shell_status(
                    login_client(key_only.port, pkey=key_only_key)
                ),
            )
        finally:
            key_only.stop()

    return matrix.finish()


if __name__ == "__main__":
    raise SystemExit(main())
