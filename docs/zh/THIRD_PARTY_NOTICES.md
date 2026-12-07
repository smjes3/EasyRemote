# 第三方声明

简体中文 | [English](../en/THIRD_PARTY_NOTICES.md)

EasyRemote 以 Apache License 2.0 分发。以下组件被包含在应用中，或随应用分发。

本文件是中文导读，许可证法律原文以英文版为准：[English](../en/THIRD_PARTY_NOTICES.md)。

## SimpleRemote

- 项目：https://github.com/beckzhu/SimpleRemote
- 许可证：Apache License 2.0
- 版权：SimpleRemote 贡献者

Rust 实现是对原 C# / WPF 项目远程管理概念和工作流的重写。

## xterm.js 和 @xterm/addon-fit

- 项目：https://github.com/xtermjs/xterm.js
- 许可证：MIT
- 版权：(c) 2014 The xterm.js authors
- 部分版权：(c) 2012-2013, Christopher Jeffrey

`frontend/vendor/xterm.js`、`frontend/vendor/addon-fit.js` 和 `frontend/vendor/xterm.css` 包含或派生自这些项目。完整 MIT 文本见英文版。

## libssh2 和 ssh2

- 项目：https://github.com/libssh2/libssh2
- Rust 绑定：https://crates.io/crates/ssh2
- libssh2 许可证：BSD-3-Clause
- 版权：Sara Golemon、Mikhail Gusarov、The Written Word、Eli Fant、Daniel Stenberg、Simon Josefsson、Markus Friedl、Microsoft Corp. 及其他 libssh2 贡献者。

`ssh2` 默认静态链接 libssh2。完整 BSD-3-Clause 文本见英文版。

## Rust 依赖

精确依赖图由 `src-tauri/Cargo.lock` 固定。1.0.0 构建的直接依赖如下：

| Crate | 版本 | 许可证 |
| --- | --- | --- |
| `tauri` / `tauri-build` / `tauri-plugin-single-instance` | 2.x | Apache-2.0 OR MIT |
| `serde` / `serde_json` | 1.x | MIT OR Apache-2.0 |
| `ssh2` | 0.9.x | MIT OR Apache-2.0 |
| `libssh2-sys`（捆绑 libssh2） | 0.3.x | MIT OR Apache-2.0；libssh2 为 BSD-3-Clause |
| `vt100` | 0.15.x | MIT |
| `encoding_rs` | 0.8.x | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| `aes-gcm` | 0.10.x | Apache-2.0 OR MIT |
| `pbkdf2` | 0.12.x | MIT OR Apache-2.0 |
| `sha2` | 0.10.x | MIT OR Apache-2.0 |
| `base64` | 0.22.x | MIT OR Apache-2.0 |
| `uuid` | 1.x | Apache-2.0 OR MIT |
| `rfd` | 0.14.x | MIT |
| `windows` | 0.62.x | MIT OR Apache-2.0 |

传递依赖遵循各自的许可证。完整许可证和版权文本可从各 crate 的包元数据及源码发行包获取。项目自身代码为 Apache-2.0；本声明不改变任何第三方许可证。

## Microsoft Edge WebView2

- 产品：Microsoft Edge WebView2 Evergreen Runtime / Bootstrapper
- 项目：https://developer.microsoft.com/microsoft-edge/webview2/
- 发布包可能包含从微软官方 `go.microsoft.com` 引导链接下载的 `MicrosoftEdgeWebview2Setup.exe`，用于在运行时缺失时帮助用户安装。
- WebView2 适用微软的许可条款。EasyRemote 不修改或重新分发运行时本身；引导程序仍是微软组件。

## Microsoft WebView2Loader

GNU 工具链构建可能把 `WebView2Loader.dll` 放在可执行文件旁。它属于 Microsoft WebView2 SDK，适用微软的再分发条款。MSVC 构建静态链接该加载器，不单独分发 DLL。
