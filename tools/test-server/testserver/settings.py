"""Settings shared by both local test endpoints."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Settings:
    """Credentials and runtime paths for one test-server process."""

    host: str
    username: str
    password: str
    runtime_dir: Path
    ssh_port: int = 2222
    telnet_port: int = 2323
    allow_non_loopback: bool = False
