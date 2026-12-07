# Security policy

[简体中文](../zh/SECURITY.md) | English

## Supported versions

Security fixes are applied to the latest 1.0.x release. Older builds are not
supported.

## Reporting a vulnerability

Please do not open a public issue for a suspected vulnerability.

Use GitHub Security Advisories for the repository when available, or contact
the maintainer privately through the repository's published contact channel.
Include:

- EasyRemote version and Windows version;
- the affected protocol or feature (RDP, SSH, Telnet, password storage,
  update/release packaging, etc.);
- reproduction steps or a minimal proof of concept;
- whether credentials, host keys, or local files may have been exposed.

Do not include real passwords, private keys, or production host names in the
report. Redact logs before sending them.

We will acknowledge a complete report as soon as practical, investigate it,
and coordinate disclosure after a fix is available.

## Scope

In scope:

- application password and data-envelope handling;
- DPAPI/AES encryption and key derivation;
- SSH host-key verification;
- RDP option/file injection;
- unsafe handling of credentials or temporary session files;
- release artifacts that do not match the published checksum.

Out of scope:

- vulnerabilities in Windows, `mstsc.exe`, WebView2, or third-party terminal
  libraries that are not reachable through EasyRemote;
- attacks that require an already-compromised Windows account or administrator
  access;
- social-engineering reports without a technical impact.

## Release verification

Each release publishes a SHA-256 checksum alongside the Windows zip. Verify it
before running the executable. A valid checksum does not replace code signing;
the current builds are unsigned.
