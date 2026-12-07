# Contributing

[简体中文](../zh/CONTRIBUTING.md) | English

EasyRemote is a Windows desktop app built with Rust, Tauri 2, and a
framework-free HTML/CSS/JavaScript frontend. Changes should keep the app
portable and the build reproducible.

## Prerequisites

- Windows 10/11 x64.
- Rust stable via rustup.
- Either Visual Studio Build Tools with the "Desktop development with C++"
  workload, or a MinGW-w64 toolchain on `PATH`.
- Node.js 22 for frontend tests.
- WebView2 Evergreen Runtime for running the app.

`build.cmd` prefers MSVC when it is available and falls back to GNU when
`gcc` is available. `run.cmd` and `test.cmd` use the default toolchain; use
the same toolchain locally and in CI.

## Build and test

```bat
build.cmd
run.cmd
run.cmd --release
test.cmd
```

`build.cmd` copies release output to `dist/`. `run.cmd --release` starts the
release profile directly from Cargo and does not populate `dist/`. Run
`test.cmd` before opening a pull request; it covers i18n linting, JavaScript
syntax, Rust unit/contract tests, and the Node test suite. Frontend tests live
in `tests/frontend/`; npm metadata and `node_modules` live at the repository
root so they are not embedded in the Tauri binary.

For manual SSH/Telnet testing, run `tools/test-server/start.cmd`. It binds to
`127.0.0.1` by default; see that directory's `README_EN.md` for accounts,
ports, and commands.

## Code comments

Comments explain intent, constraints, and non-obvious platform behavior. They
must not restate the code or preserve obsolete implementations.

### Rust

- Every module starts with `//!` describing its responsibility and boundary.
- Every public item (`pub fn`, `pub struct`, `pub enum`, `pub type`) has a
  `///` summary. Non-trivial public functions document parameters, return
  values, errors, and security assumptions.
- Ordinary `//` comments explain why a choice was made, invariants, or Windows
  quirks. Do not use them to narrate obvious statements.
- Section headers use one line, for example
  `// ---- 屏幕工作区 ----`.
- Do not leave commented-out code. `TODO` and `FIXME` must include an issue or
  owner and must not remain in a release candidate.

### JavaScript, CSS, and HTML

- File headers use `/* ... */` to state the module's responsibility.
- Exported or non-obvious functions use `/** ... */` with parameters, return
  values, and side effects where they are not obvious.
- Local `//` comments explain browser quirks, event ordering, or accessibility
  decisions.
- CSS comments mark sections, not individual properties. HTML comments mark
  structural regions only.
- Remove debug `console.log` calls and stale product names before release.

### Batch files

- Keep `rem` comments close to the block they explain.
- Use Chinese for project rationale; tool names, commands, and protocol names
  may remain English.
- Never hard-code a developer's home directory. Use `%USERPROFILE%`,
  `%CARGO_HOME%`, or `where`/`vswhere` discovery.

## Pull requests

- Keep changes focused and include a test for behavior changes where possible.
- Do not commit `dist/`, `target/`, `/node_modules/`, credentials,
  private keys, `.rdp` files, or local settings.
- Update `README.md` for user-visible changes.
