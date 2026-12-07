//! 数据模型：目录、连接与 RDP/SSH/Telnet 设置。

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 远程连接类型（对应 RemoteType 枚举）
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RemoteKind {
    Rdp,
    Ssh,
    Telnet,
}

#[allow(dead_code)]
impl RemoteKind {
    /// 协议显示名（RDP / SSH / Telnet）。
    pub fn label(self) -> &'static str {
        match self {
            RemoteKind::Rdp => "RDP",
            RemoteKind::Ssh => "SSH",
            RemoteKind::Telnet => "Telnet",
        }
    }

    /// 该协议的默认登录用户名。
    pub fn default_user(self) -> &'static str {
        match self {
            RemoteKind::Rdp => "Administrator",
            _ => "root",
        }
    }

    /// 该协议的默认端口。
    pub fn default_port(self) -> u16 {
        match self {
            RemoteKind::Rdp => 3389,
            RemoteKind::Ssh => 22,
            RemoteKind::Telnet => 23,
        }
    }
}

/// 打开方式（对应 DbItemSetting::OPEN_* 常量）
pub const OPEN_DEFAULT: u32 = 0;
/// 在选项卡中打开（当前 SSH/Telnet 的默认行为）。
pub const OPEN_TAB: u32 = 1;
/// 保留旧数据兼容：当前 UI 不提供“后台页”，但读取时必须识别。
#[allow(dead_code)]
pub const OPEN_BACKSTAGE: u32 = 2;
/// 保留旧数据兼容：独立窗口由 `detached` 流程实现。
#[allow(dead_code)]
pub const OPEN_WINDOW: u32 = 3;

/// 远程桌面尺寸（对应 DbItemSetting::DESKSIZE_* 常量）
pub const SIZE_DEFAULT: u32 = 0;
/// 尺寸自动（旧数据兼容值）。
pub const SIZE_AUTO: u32 = 1;
/// 全屏/铺满远程桌面（旧数据兼容值）。
pub const SIZE_FULLSCREEN: u32 = 2;
/// 3 起为固定分辨率，索引到 `DESKTOP_SIZES`
pub const SIZE_LIST_START: u32 = 3;

/// 常见分辨率列表（对应 CommonServices.GetSystemResolutions 的枚举结果）
pub const DESKTOP_SIZES: &[(u32, u32)] = &[
    (1024, 768),
    (1280, 720),
    (1280, 800),
    (1280, 1024),
    (1366, 768),
    (1440, 900),
    (1600, 900),
    (1680, 1050),
    (1920, 1080),
    (1920, 1200),
    (2560, 1440),
    (3840, 2160),
];

/// 目录（对应 DbItemDirectory）
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Directory {
    pub id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub name: String,
    /// 同级排序序号（越小越靠前）。旧数据缺省为 0，回退到按名称排序。
    #[serde(default)]
    pub sort_order: i32,
}

/// 连接条目（对应 DbItemRemoteLink 与各自的设置）；密码字段不实现 Debug。
#[derive(Clone, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    /// 同级排序序号（越小越靠前）。旧数据缺省为 0，回退到按名称排序。
    #[serde(default)]
    pub sort_order: i32,
    pub kind: RemoteKind,
    pub name: String,
    #[serde(default)]
    pub server: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub private_key: String,
    #[serde(default)]
    pub description: String,
    /// “身份认证设置”折叠状态
    #[serde(default = "yes")]
    pub expander_auth: bool,
    /// “远程连接设置”折叠状态
    #[serde(default = "yes")]
    pub expander_setting: bool,
    #[serde(default)]
    pub rdp: RdpSetting,
    #[serde(default)]
    pub putty: PuttySetting,
    /// 独立窗口大小/是否最大化
    #[serde(default)]
    pub window_width: f32,
    #[serde(default)]
    pub window_height: f32,
    #[serde(default)]
    pub window_maximized: bool,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Link")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("name", &self.name)
            .field("server", &self.server)
            .field("username", &self.username)
            .field(
                "password",
                &if self.password.is_empty() { "" } else { "***" },
            )
            .field("private_key", &self.private_key)
            .finish_non_exhaustive()
    }
}

fn yes() -> bool {
    true
}

#[allow(dead_code)]
impl Link {
    /// 新建连接条目；`parent` 为 `None` 时挂在根目录。
    pub fn new(kind: RemoteKind, parent: Option<String>, name: String) -> Self {
        Self {
            id: new_id(),
            parent_id: parent,
            sort_order: 0,
            kind,
            name,
            server: String::new(),
            username: kind.default_user().to_string(),
            password: String::new(),
            private_key: String::new(),
            description: String::new(),
            expander_auth: true,
            expander_setting: true,
            rdp: RdpSetting::default(),
            putty: PuttySetting::default(),
            window_width: 0.0,
            window_height: 0.0,
            window_maximized: false,
        }
    }

    /// 主机:端口 拆分，缺省端口按协议补全
    pub fn host_port(&self) -> (String, u16) {
        let raw = self.server.trim();
        if raw.is_empty() {
            return (String::new(), self.kind.default_port());
        }
        // 支持 IPv6 字面量 [::1]:22
        if let Some(rest) = raw.strip_prefix('[') {
            if let Some((host, tail)) = rest.split_once(']') {
                let port = tail
                    .strip_prefix(':')
                    .and_then(|p| p.parse::<u16>().ok())
                    .unwrap_or_else(|| self.kind.default_port());
                return (host.to_string(), port);
            }
        }
        // 没有方括号的多冒号地址按裸 IPv6 处理：整段是主机，端口用协议默认值。
        // 如 `::1`、`2001:db8::1`；显式端口必须写成 `[::1]:2222`。
        if raw.matches(':').count() > 1 {
            return (raw.to_string(), self.kind.default_port());
        }
        match raw.rsplit_once(':') {
            Some((host, port)) if !host.is_empty() && port.parse::<u16>().is_ok() => {
                (host.to_string(), port.parse().unwrap())
            }
            _ => (raw.to_string(), self.kind.default_port()),
        }
    }

    /// 返回可直接用于显示和 mstsc 参数的主机:端口；IPv6 主机自动加方括号。
    pub fn endpoint(&self) -> String {
        let (host, port) = self.host_port();
        if host.is_empty() {
            return String::new();
        }
        format!("{}:{}", bracketed_host(&host), port)
    }

    /// 生成带主机和端口的显示标题；空主机时回退到条目名。
    pub fn display_title(&self) -> String {
        let (host, port) = self.host_port();
        if host.is_empty() {
            self.name.clone()
        } else if port == self.kind.default_port() {
            format!("{} ({})", self.name, bracketed_host(&host))
        } else {
            format!("{} ({}:{})", self.name, bracketed_host(&host), port)
        }
    }
}

/// IPv6 主机在 URL/命令行/标题里需要方括号；普通主机原样返回。
fn bracketed_host(host: &str) -> String {
    if host.matches(':').count() > 1 && !host.starts_with('[') {
        format!("[{}]", host)
    } else {
        host.to_string()
    }
}

/// 独立窗口会话的启动参数：写进 DPAPI 加密的临时文件，由 `--detach` 子进程读取。
#[derive(Clone, Serialize, Deserialize)]
pub struct DetachedSpec {
    pub link: Link,
    pub setting: PuttySetting,
}

/// SSH/Telnet 设置；0 或 None 表示继承默认值。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PuttySetting {
    #[serde(default)]
    pub open_mode: u32,
    /// 终端字号（原版 SizeIndex 对 putty 无用，这里直接存字号）
    #[serde(default)]
    pub font_size: u32,
    /// 终端字体名；空串继承默认 Consolas
    #[serde(default)]
    pub font_name: String,
    /// 光标：0 使用默认 1 方块 2 下划线 3 竖线
    #[serde(default)]
    pub cursor: u32,
    /// 配色方案名
    #[serde(default)]
    pub color_scheme: String,
    /// 字符集标签，如 UTF-8/GBK/GB18030/Big5/Shift_JIS/Windows-1252
    #[serde(default)]
    pub charset: String,
    /// 鼠标动作：0 默认 1 混合 2 xterm 3 Windows
    #[serde(default)]
    pub mouse_action: u32,
    /// 退格键：0 默认 1 Control-H，2 Control-?
    #[serde(default)]
    pub backspace: u32,
    /// Home/End：0 默认 1 标准 2 rxvt
    #[serde(default)]
    pub home_end: u32,
    /// 功能键：0 默认 1 ESC[n~ 2 Linux 3 Xterm R6 4 VT400 5 VT100+ 6 SCO
    #[serde(default)]
    pub function_keys: u32,
    /// 将 East Asian Ambiguous 字符按双宽处理（None=继承默认）
    #[serde(default)]
    pub cjk_ambig_wide: Option<bool>,
    /// CapsLock 切换西里尔输入（None=继承默认）
    #[serde(default)]
    pub caps_lock_cyr: Option<bool>,
    /// 每个 CR 后补 LF（None=继承默认）
    #[serde(default)]
    pub cr_implies_lf: Option<bool>,
    /// 每个 LF 后补 CR（None=继承默认）
    #[serde(default)]
    pub lf_implies_cr: Option<bool>,
}

impl Default for PuttySetting {
    fn default() -> Self {
        // 与原版 DbItemSettingSsh::FromDefault 保持一致
        Self {
            open_mode: OPEN_DEFAULT,
            font_size: 0,
            font_name: String::new(),
            cursor: 0,
            color_scheme: String::new(),
            charset: String::new(),
            mouse_action: 0,
            backspace: 0,
            home_end: 0,
            function_keys: 0,
            cjk_ambig_wide: None,
            caps_lock_cyr: None,
            cr_implies_lf: None,
            lf_implies_cr: None,
        }
    }
}

impl PuttySetting {
    /// 系统默认（对应 FromDefault）
    pub fn system_default() -> Self {
        Self {
            open_mode: OPEN_TAB,
            font_size: 13,
            font_name: "Consolas".into(),
            // 0=使用默认设置 1=显示块 2=下划线 3=垂直线
            cursor: 2,
            color_scheme: "默认配色".into(),
            charset: "UTF-8".into(),
            // 0=默认 1=混合 2=xterm 3=Windows（与旧版 MouseAction 一致）
            mouse_action: 1,
            // 0=默认 1=Backspace(^H) 2=Delete(^?)
            backspace: 2,
            // 0=默认 1=标准 2=rxvt
            home_end: 1,
            // 0=默认 1=ESC[n~ 2=Linux 3=Xterm R6 4=VT400 5=VT100+ 6=SCO
            function_keys: 3,
            cjk_ambig_wide: Some(false),
            caps_lock_cyr: Some(false),
            cr_implies_lf: Some(false),
            lf_implies_cr: Some(false),
        }
    }
}

/// RDP 设置；固定用 mstsc 独立窗口，无 open_mode。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RdpSetting {
    #[serde(default)]
    pub size_index: u32,
    /// 连接速度：0 默认 1 调制解调器 2 低速宽带 3 卫星 4 高速宽带 5 WAN 6 LAN 7 自动
    #[serde(default)]
    pub performance: u32,
    /// 颜色深度：0 默认 1 15位 2 16位 3 24位 4 32位
    #[serde(default)]
    pub color_depth: u32,
    /// 音频：0 默认 1 本地播放 2 远程播放 3 不播放
    #[serde(default)]
    pub audio: u32,
    /// 录音：0 默认 1 录制 2 不录制
    #[serde(default)]
    pub audio_capture: u32,
    /// 组合键：0 默认 1 本地 2 远程 3 仅全屏时远程
    #[serde(default)]
    pub keyboard: u32,
    #[serde(default)]
    pub redirect_printer: Option<bool>,
    #[serde(default)]
    pub redirect_clipboard: Option<bool>,
    #[serde(default)]
    pub redirect_smartcard: Option<bool>,
    #[serde(default)]
    pub redirect_port: Option<bool>,
    #[serde(default)]
    pub redirect_drive: Option<bool>,
    /// 命令行直连：不打开 .rdp 文件（绕开 Windows 2026-04 之后新增的文件安全提示），
    /// 代价是音频/重定向等“文件级”设置不生效，只有分辨率、全屏和凭据生效。
    #[serde(default)]
    pub direct: bool,
}

impl Default for RdpSetting {
    fn default() -> Self {
        Self {
            size_index: SIZE_DEFAULT,
            performance: 0,
            color_depth: 0,
            audio: 0,
            audio_capture: 0,
            keyboard: 0,
            redirect_printer: None,
            redirect_clipboard: None,
            redirect_smartcard: None,
            redirect_port: None,
            redirect_drive: None,
            direct: false,
        }
    }
}

impl RdpSetting {
    /// 系统默认（对应 DbItemSettingRdp::FromDefault）
    pub fn system_default() -> Self {
        Self {
            size_index: SIZE_AUTO,
            performance: 7,
            color_depth: 4,
            audio: 1,
            audio_capture: 2,
            keyboard: 3,
            redirect_printer: Some(false),
            redirect_clipboard: Some(false),
            redirect_smartcard: Some(false),
            redirect_port: Some(false),
            redirect_drive: Some(false),
            direct: true,
        }
    }
}

/// 全局默认设置（原版的 Setting_xxx 里 id="default" 的记录）
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Defaults {
    #[serde(default)]
    pub rdp: RdpSetting,
    #[serde(default)]
    pub ssh: PuttySetting,
    #[serde(default)]
    pub telnet: PuttySetting,
}

#[allow(dead_code)]
impl Defaults {
    /// 按系统默认值构造三类协议的默认设置。
    pub fn system() -> Self {
        Self {
            rdp: RdpSetting::system_default(),
            ssh: PuttySetting::system_default(),
            telnet: PuttySetting::system_default(),
        }
    }

    /// 返回指定协议使用的终端默认设置。
    pub fn putty(&self, kind: RemoteKind) -> &PuttySetting {
        match kind {
            RemoteKind::Telnet => &self.telnet,
            _ => &self.ssh,
        }
    }
}

/// 保存的树/连接数据（对应 LiteDB 里的五张表）
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct StoreData {
    #[serde(default)]
    pub dirs: Vec<Directory>,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default)]
    pub defaults: Defaults,
}

impl StoreData {
    /// 构造只含系统默认设置的空白数据。
    pub fn with_system_defaults() -> Self {
        Self {
            dirs: Vec::new(),
            links: Vec::new(),
            defaults: Defaults::system(),
        }
    }
}

/// 生成 UUID v4（前端使用 crypto.randomUUID，保持同一种 ID 语义）。
pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests;
