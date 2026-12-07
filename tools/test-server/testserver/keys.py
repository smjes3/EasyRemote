"""RSA host/client key handling for the SSH test endpoint."""

from __future__ import annotations

import base64
import hashlib
import os
import stat
from pathlib import Path

import paramiko


def fingerprint(key: paramiko.PKey) -> str:
    """Return the OpenSSH SHA-256 fingerprint used by EasyRemote's TOFU check."""
    digest = hashlib.sha256(key.asbytes()).digest()
    return "SHA256:" + base64.b64encode(digest).decode("ascii").rstrip("=")


def load_or_create_rsa(path: Path, bits: int = 3072, reset: bool = False) -> paramiko.RSAKey:
    """Load an RSA key, generating it on first use or when ``reset`` is set."""
    path.parent.mkdir(parents=True, exist_ok=True)
    if reset and path.exists():
        path.unlink()
    if path.exists():
        try:
            return paramiko.RSAKey(filename=str(path))
        except Exception as exc:  # noqa: BLE001 - surface the path in the error
            raise RuntimeError(
                f"Cannot read RSA key {path}: {exc}. "
                "Use --reset-keys only if you accept a new host fingerprint."
            ) from exc

    key = paramiko.RSAKey.generate(bits)
    key.write_private_key_file(str(path))
    try:
        os.chmod(path, stat.S_IRUSR | stat.S_IWUSR)
    except OSError:
        pass
    return key


def write_public_key(key: paramiko.PKey, path: Path) -> None:
    """Write an OpenSSH-style public key next to the private key."""
    path.write_text(f"{key.get_name()} {key.get_base64()} easyremote-test\n", encoding="ascii")
