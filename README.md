<h1 align="center">EasyRemote</h1>

<p align="center">
  简体中文 | <a href="docs/en/README.md">English</a>
</p>

<p align="center">
  <img alt="Rust + Tauri 2" src="https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%202-b7410e?style=flat-square&logo=rust">
  <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-0078D4?style=flat-square">
  <img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-3a3a3a?style=flat-square">
  <img alt="Status: v1.0.0" src="https://img.shields.io/badge/status-v1.0.0-2ea44f?style=flat-square">
</p>

EasyRemote 是一个基于 **Rust + Tauri 2** 的 Windows 远程连接管理工具，支持 RDP、SSH、Telnet。

## 与 SimpleRemote 的关系

EasyRemote 参考 C#/WPF 版 SimpleRemote 的交互，用 Rust + Tauri 重写。主要变化是不再依赖 .NET/WPF、ActiveX MSTSC 和外部 PuTTY，并把加密存储、SSH 主机密钥校验、RDP 参数防注入和可重复构建集中到 Rust 侧。它不是旧版的完全替代：内嵌 RDP、自动更新等旧功能尚未复刻。

## 功能

- **RDP**：生成 `.rdp` 或调用 `mstsc.exe`，支持分辨率、多显示器、音频、键盘和本地资源重定向。
- **SSH**：密码或受管私钥登录、PTY 尺寸同步、TOFU 主机密钥校验。
- **Telnet**：基础 IAC 协商、保存凭据自动登录，仅建议用于隔离网络。
- **终端**：xterm.js，支持主题、PuTTY 键位、鼠标模式和 CJK 字符集。
- **数据保护**：Windows DPAPI 或 PBKDF2-HMAC-SHA256 + AES-256-GCM。
- 系统托盘、关闭到托盘、单实例和开机自启。

## 下载

从 [Releases](releases/latest) 下载 Windows x64 便携版 zip，解压后运行 `easyremote.exe`。首次启动会创建 `%APPDATA%\EasyRemote`。

系统要求：Windows 10 22H2 / Windows 11，x64；需要 WebView2 Evergreen Runtime。Release 包附带微软官方 Bootstrapper，缺失时会提示安装。**Windows 7 不支持。**

> Telnet 的用户名、密码和会话内容均为明文传输；保存凭据只保护磁盘数据，不加密连接。优先使用 SSH。
>
> 当前 exe 未签名，Windows 可能显示 SmartScreen 提示；运行前请核对 Release 中的 SHA-256。

## 构建

需要 Rust stable、Visual Studio Build Tools（C++ 桌面开发）或 MinGW-w64；Node.js 22 仅用于测试。

```bat
build.cmd
run.cmd
test.cmd
```

## 文档

- [English README](docs/en/README.md)
- [贡献指南](docs/zh/CONTRIBUTING.md) / [Contributing](docs/en/CONTRIBUTING.md)
- [安全政策](docs/zh/SECURITY.md) / [Security policy](docs/en/SECURITY.md)
- [第三方声明](docs/zh/THIRD_PARTY_NOTICES.md) / [Third-party notices](docs/en/THIRD_PARTY_NOTICES.md)

版本更新见 [GitHub Releases](releases/latest)。

## License

[Apache-2.0](LICENSE)
