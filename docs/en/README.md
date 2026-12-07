<h1 align="center">EasyRemote</h1>

<p align="center">
  <a href="../../README.md">简体中文</a> | English
</p>

<p align="center">
  <img alt="Rust + Tauri 2" src="https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%202-b7410e?style=flat-square&logo=rust">
  <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-0078D4?style=flat-square">
  <img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-3a3a3a?style=flat-square">
  <img alt="Status: v1.0.0" src="https://img.shields.io/badge/status-v1.0.0-2ea44f?style=flat-square">
</p>

EasyRemote is a Windows remote connection manager built with **Rust + Tauri 2**, supporting RDP, SSH, and Telnet.

## Relationship to SimpleRemote

EasyRemote follows the interaction model of the C#/WPF SimpleRemote and rewrites it in Rust + Tauri. The rewrite removes the .NET/WPF, ActiveX MSTSC, and external PuTTY dependencies, and concentrates security-sensitive work in Rust: encrypted storage, SSH host-key verification, RDP argument-injection guards, and reproducible builds. It is not a complete replacement yet: embedded RDP and auto-update are still missing.

## Features

- **RDP**: generates `.rdp` files or launches `mstsc.exe`, with display, multi-monitor, audio, keyboard, and local-resource redirection settings.
- **SSH**: password or managed private-key login, PTY resize, and TOFU host-key verification.
- **Telnet**: basic IAC negotiation and saved-login support; use it only on trusted networks.
- **Terminal**: xterm.js with themes, PuTTY key mappings, mouse modes, and CJK charsets.
- **Data protection**: Windows DPAPI or PBKDF2-HMAC-SHA256 + AES-256-GCM.
- Tray icon, close-to-tray, single-instance activation, and start-at-login.

## Download

Download the Windows x64 portable zip from [Releases](../../releases/latest), extract it, and run `easyremote.exe`. The first launch creates `%APPDATA%\EasyRemote`.

Requirements: Windows 10 22H2 / Windows 11, x64, with the WebView2 Evergreen Runtime. The release zip includes Microsoft's official Bootstrapper and offers to install the runtime if it is missing. **Windows 7 is not supported.**

> Telnet sends usernames, passwords, and session data in plaintext. Saved credentials protect data at rest only; they do not encrypt the connection. Prefer SSH.
>
> The executable is unsigned. Windows SmartScreen may warn you; verify the SHA-256 published with the release before running it.

## Build

You need Rust stable and Visual Studio Build Tools (Desktop development with C++) or MinGW-w64. Node.js 22 is only needed for tests.

```bat
build.cmd
run.cmd
test.cmd
```

## Documentation

- [Contributing](CONTRIBUTING.md) ([中文](../zh/CONTRIBUTING.md))
- [Security policy](SECURITY.md) ([中文](../zh/SECURITY.md))
- [Third-party notices](THIRD_PARTY_NOTICES.md) ([中文](../zh/THIRD_PARTY_NOTICES.md))

Release notes are published on [GitHub Releases](../../releases).

## License

[Apache-2.0](../../LICENSE)
