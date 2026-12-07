# Third-party notices

[简体中文](../zh/THIRD_PARTY_NOTICES.md) | English

EasyRemote is distributed under the Apache License 2.0. The following
components are included in, or distributed with, the application.

## SimpleRemote

- Project: https://github.com/beckzhu/SimpleRemote
- License: Apache License 2.0
- Copyright: the SimpleRemote contributors

The Rust implementation is a reimplementation of the remote-management
concept and workflow of the original C# / WPF project.

## xterm.js and @xterm/addon-fit

- Project: https://github.com/xtermjs/xterm.js
- License: MIT
- Copyright (c) 2014 The xterm.js authors
- Portions copyright (c) 2012-2013, Christopher Jeffrey

The files `frontend/vendor/xterm.js`, `frontend/vendor/addon-fit.js`, and
`frontend/vendor/xterm.css` include or are derived from these projects.

### MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## libssh2 and ssh2

- Project: https://github.com/libssh2/libssh2
- Rust bindings: https://crates.io/crates/ssh2
- libssh2 license: BSD-3-Clause
- Copyright: Sara Golemon, Mikhail Gusarov, The Written Word, Eli Fant,
  Daniel Stenberg, Simon Josefsson, Markus Friedl, Microsoft Corp., and
  other libssh2 contributors.

`ssh2` statically links a bundled libssh2 by default. The libssh2 BSD-3-Clause
text is reproduced below.

```text
Copyright (C) 2004-2007 Sara Golemon <sarag@libssh2.org>
Copyright (C) 2005,2006 Mikhail Gusarov <dottedmag@dottedmag.net>
Copyright (C) 2006-2007 The Written Word, Inc.
Copyright (C) 2007 Eli Fant <elifantu@mail.ru>
Copyright (C) 2009-2023 Daniel Stenberg
Copyright (C) 2008, 2009 Simon Josefsson
Copyright (C) 2000 Markus Friedl
Copyright (C) 2015 Microsoft Corp.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice,
   this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from this
   software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
```

## Rust dependencies

The exact dependency graph is pinned by `src-tauri/Cargo.lock`. Direct
dependencies in the 1.0.0 build are:

| Crate | Version | License |
| --- | --- | --- |
| `tauri` / `tauri-build` / `tauri-plugin-single-instance` | 2.x | Apache-2.0 OR MIT |
| `serde` / `serde_json` | 1.x | MIT OR Apache-2.0 |
| `ssh2` | 0.9.x | MIT OR Apache-2.0 |
| `libssh2-sys` (bundled libssh2) | 0.3.x | MIT OR Apache-2.0; libssh2 is BSD-3-Clause |
| `vt100` | 0.15.x | MIT |
| `encoding_rs` | 0.8.x | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| `aes-gcm` | 0.10.x | Apache-2.0 OR MIT |
| `pbkdf2` | 0.12.x | MIT OR Apache-2.0 |
| `sha2` | 0.10.x | MIT OR Apache-2.0 |
| `base64` | 0.22.x | MIT OR Apache-2.0 |
| `uuid` | 1.x | Apache-2.0 OR MIT |
| `rfd` | 0.14.x | MIT |
| `windows` | 0.62.x | MIT OR Apache-2.0 |

Transitive crates remain under their own licenses. License and copyright
texts are available from each crate's package metadata and source
distribution; release maintainers should regenerate the dependency list for
the exact tagged build before publishing. The project's own code is
Apache-2.0; this notice does not change any third-party license.


## Microsoft Edge WebView2

- Product: Microsoft Edge WebView2 Evergreen Runtime / Bootstrapper
- Project: https://developer.microsoft.com/microsoft-edge/webview2/
- The release package may include `MicrosoftEdgeWebview2Setup.exe`, downloaded
  from Microsoft's official `go.microsoft.com` bootstrapper link, to help users
  install the runtime when it is missing.
- WebView2 is governed by Microsoft's applicable license terms. EasyRemote
  does not modify or redistribute the runtime itself; the bootstrapper remains
  a Microsoft component.

## Microsoft WebView2Loader

The GNU toolchain build may place `WebView2Loader.dll` next to the executable.
It is part of the Microsoft WebView2 SDK and is subject to Microsoft's
redistribution terms. The MSVC build links the loader statically and does not
ship the DLL separately.
