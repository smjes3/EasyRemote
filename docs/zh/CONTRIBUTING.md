# 贡献指南

简体中文 | [English](../en/CONTRIBUTING.md)

EasyRemote 是一个使用 Rust、Tauri 2 和无框架 HTML/CSS/JavaScript 前端构建的 Windows 桌面应用。改动应保持应用便携、构建可重复。

## 环境要求

- Windows 10/11 x64。
- 通过 rustup 安装 Rust stable。
- Visual Studio Build Tools 的“使用 C++ 的桌面开发”工作负载，或 `PATH` 中的 MinGW-w64 工具链。
- Node.js 22，仅用于前端测试。
- 运行应用需要 WebView2 Evergreen Runtime。

`build.cmd` 优先使用 MSVC；没有 MSVC 时回退到 GNU，并要求 `gcc` 可用。`run.cmd` 和 `test.cmd` 使用默认工具链；本地和 CI 应保持一致。

## 构建与测试

```bat
build.cmd
run.cmd
run.cmd --release
test.cmd
```

`build.cmd` 会把 release 产物复制到 `dist/`。`run.cmd --release` 直接从 Cargo 启动 release 配置，不填充 `dist/`。提交 Pull Request 前请运行 `test.cmd`；它会执行 i18n 检查、JavaScript 语法检查、Rust 单元/契约测试和 Node 测试。前端测试位于 `tests/frontend/`；npm 元数据和 `node_modules` 放在仓库根目录，避免被打进 Tauri 二进制。

需要本地 SSH/Telnet 端点做手工联调时，运行 `tools/test-server/start.cmd`。它默认只监听 `127.0.0.1`，账号、端口和命令见该目录的 `README.md`。

## 代码注释

注释应解释意图、约束和非显然的平台行为，不要复述代码，也不要保留过期实现。

### Rust

- 每个模块以 `//!` 开头，说明职责和边界。
- 每个公开项（`pub fn`、`pub struct`、`pub enum`、`pub type`）都要有 `///` 摘要。非平凡的公开函数要说明参数、返回值、错误和安全假设。
- 普通 `//` 注释解释选择原因、不变量或 Windows 特例，不要逐句翻译代码。
- 分节标题使用单行，例如 `// ---- 屏幕工作区 ----`。
- 不要保留注释掉的代码。`TODO` 和 `FIXME` 必须带 issue 或负责人，且不能留在发布候选版本中。

### JavaScript、CSS 和 HTML

- 文件头用 `/* ... */` 说明模块职责。
- 导出函数或非显然函数使用 `/** ... */`，在需要时说明参数、返回值副作用。
- 局部 `//` 注释解释浏览器差异、事件顺序或无障碍考虑。
- CSS 注释只标记区块，不逐条解释属性；HTML 注释只标记结构区域。
- 发布前移除调试用 `console.log` 和过期产品名。

### 批处理文件

- `rem` 注释贴近它解释的代码块。
- 项目理由用中文；工具名、命令和协议名可保留英文。
- 不要把开发者主目录写死，使用 `%USERPROFILE%`、`%CARGO_HOME%` 或 `where`/`vswhere` 探测。

## Pull Request

- 改动保持聚焦；行为变化尽量附带测试。
- 不要提交 `dist/`、`target/`、`/node_modules/`、凭据、私钥、`.rdp` 文件或本地设置。
- 用户可见变化同步更新 `README.md`。
