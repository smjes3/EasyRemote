# 本地 SSH / Telnet 测试服务器

[English](README_EN.md)

用于在 EasyRemote 里手动验证 SSH/Telnet 登录、PTY 尺寸、UTF-8 字符、ANSI 颜色、滚动和断线状态。默认只监听 `127.0.0.1`，不面向局域网或公网。

## 快速开始

```bat
start.cmd
```

首次运行会创建 `.venv` 并安装 Paramiko。启动后终端会打印实际端口、测试账号、客户端私钥路径和 SSH 主机指纹。

在 EasyRemote 中新建连接：

| 协议 | 服务器 | 用户名 | 密码 | 私钥 |
| --- | --- | --- | --- | --- |
| SSH | `127.0.0.1:2222` | `demo` | `demo123` | `.runtime\client_rsa.pem` |
| Telnet | `127.0.0.1:2323` | `demo` | `demo123` | 不使用 |

SSH 密码和私钥两种方式都支持。Telnet 会输出 `login:` 和 `Password:`，EasyRemote 的保存凭据自动登录可以直接使用。

第一次连接 SSH 时，EasyRemote 会按 TOFU 记录主机指纹。只要不删除 `.runtime`，后续启动的指纹不变。执行 `--reset-keys` 后指纹会变化，需要在 EasyRemote 中忘记该主机，或删除 `%APPDATA%\EasyRemote\known_hosts.json` 中 `127.0.0.1:2222` 的记录。

## 可用命令

连接成功后输入 `help` 查看完整列表。

```text
status / size        当前协议、用户名、对端地址、终端类型和 PTY 尺寸
unicode / cjk        中文、日文、韩文、Emoji 和制表符
ansi / color         16 色、256 色、真彩色、粗体/下划线/反显
lines [n]            输出 n 行，测试滚动
long                 200 字符长行，测试换行
stream [n]           分批输出，测试实时刷新
clear / cls          清屏
title <text>         设置窗口标题（OSC）
history              命令历史
date / whoami / pwd  基本信息
exit / quit          断开
```

## 参数

```bat
start.cmd --help
start.cmd --ssh-port 2222 --telnet-port 2323
start.cmd --user demo --password demo123
start.cmd --reset-keys
start.cmd --no-ssh
start.cmd --no-telnet
```

默认只允许回环地址。确实需要在隔离局域网测试时，才使用：

```bat
start.cmd --host 0.0.0.0 --allow-non-loopback
```

这会同时暴露明文 Telnet，并可能触发 Windows 防火墙提示。不要在不可信网络使用。

## 测试服务器本身

```bat
test.cmd
```

运行 Telnet 协议解析的单元测试。需要先执行一次 `start.cmd` 创建 `.venv`。

## SSH 兼容性矩阵

```bat
ssh-matrix.cmd
```

矩阵会在临时端口启动多个测试服务器，并同时用 Paramiko 和 `ssh_matrix_probe`（与 EasyRemote 相同的 `ssh2`/libssh2）连接。当前覆盖：

- KEX：`diffie-hellman-group14-sha256` 正常协商；GEX 服务端复现原来的 `Unable to exchange encryption keys`，固定 GEX 的客户端也会被拒绝
- 认证：密码、RSA 私钥、错误密码、错误私钥、未知用户、仅密码服务器、仅公钥服务器
- 回退：错误私钥 + 正确密码会回退到密码登录
- 会话：PTY 初始尺寸、`resize_pty` 后的尺寸、`status` 命令输出

矩阵不覆盖 Ed25519/ECDSA 主机密钥、PPK、带口令私钥、keyboard-interactive/2FA 和跳板机；这些属于当前未实现的登录方式，不能把矩阵通过理解为“所有 SSH 服务器都兼容”。

## 文件

```text
tools/test-server/
  start.cmd                 创建 .venv、安装依赖、启动服务
  ssh-matrix.cmd            运行 SSH 兼容性矩阵
  run.py                    命令行参数和启动入口
  ssh_matrix.py             矩阵用例与报告
  testserver/shell.py       共享行编辑器和演示命令
  testserver/ssh.py         Paramiko SSH 服务
  testserver/telnet.py      Telnet IAC 协商和登录
  testserver/keys.py        SSH 主机/客户端密钥
  tests/                    Telnet 协议测试
  .runtime/                 运行时密钥和日志（已忽略，不提交）
```

## 安全边界

- 这是测试服务器，不是通用 SSH/Telnet 服务端；只实现 EasyRemote 用到的协议子集。
- SSH 固定使用 `diffie-hellman-group14-sha256`，以兼容 EasyRemote 使用的 libssh2 和 Paramiko 5；OpenSSH 客户端也可以连接。
- 默认账号是公开的测试账号，且只绑定回环地址。不要改成生产账号。
- Telnet 的用户名、密码和会话内容全部明文传输。
- `.runtime/` 中有主机私钥和客户端私钥，已加入 `.gitignore`，不要提交或打包。
