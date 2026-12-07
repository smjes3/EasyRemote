//! 终端会话：SSH（libssh2）/ Telnet + vt100 解析，供前端渲染。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::model::{Link, PuttySetting};

/// 终端会话的阶段状态；错误状态保留可展示的原因。
#[derive(Clone, Debug, PartialEq)]
pub enum TermStatus {
    Connecting,
    Connected,
    Closed,
    Error(String),
}

impl TermStatus {
    /// 按当前语言返回状态文本。
    pub fn text(&self) -> String {
        match self {
            TermStatus::Connecting => crate::tr!("term.connecting"),
            TermStatus::Connected => crate::tr!("term.connected"),
            TermStatus::Closed => crate::tr!("term.closed"),
            TermStatus::Error(e) => crate::tr!("term.connect_failed", error = e),
        }
    }

    /// 给前端做状态条颜色/提示用的稳定枚举名，不随 UI 语言变化。
    pub fn kind(&self) -> &'static str {
        match self {
            TermStatus::Connecting => "connecting",
            TermStatus::Connected => "connected",
            TermStatus::Closed => "closed",
            TermStatus::Error(_) => "error",
        }
    }

    /// 会话是否仍在连接中或已连通。
    pub fn is_alive(&self) -> bool {
        matches!(self, TermStatus::Connecting | TermStatus::Connected)
    }
}

/// 前端/工作线程发给终端会话的命令。
pub enum TermCmd {
    Data(Vec<u8>),
    Resize(u16, u16),
    Close,
}

/// 终端字符集。SSH/Telnet 传来的字节按此解码成 UTF-8 后再交给 vt100。
#[derive(Clone, Copy, Debug)]
pub enum Charset {
    Utf8,
    Gbk,
    Gb18030,
    Big5,
    Other(&'static encoding_rs::Encoding),
}

impl PartialEq for Charset {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.encoding(), other.encoding())
    }
}

impl Eq for Charset {}

impl Charset {
    /// 空串/未知标签回退 UTF-8；其余交给 encoding_rs 的标签表（覆盖 Windows-125x、
    /// Shift_JIS、EUC-KR、KOI8-R 等常见编码）。
    pub fn from_label(label: &str) -> Self {
        let label = label.trim();
        if label.is_empty() {
            return Charset::Utf8;
        }
        match label.to_ascii_uppercase().as_str() {
            "UTF-8" | "UTF8" => Charset::Utf8,
            "GBK" => Charset::Gbk,
            "GB18030" => Charset::Gb18030,
            "BIG5" => Charset::Big5,
            _ => encoding_rs::Encoding::for_label(label.as_bytes())
                .map(Charset::Other)
                .unwrap_or(Charset::Utf8),
        }
    }

    fn encoding(self) -> &'static encoding_rs::Encoding {
        match self {
            Charset::Utf8 => encoding_rs::UTF_8,
            Charset::Gbk => encoding_rs::GBK,
            Charset::Gb18030 => encoding_rs::GB18030,
            Charset::Big5 => encoding_rs::BIG5,
            Charset::Other(enc) => enc,
        }
    }
}

/// 流式解码器：处理 GBK/Big5 的多字节字符被 TCP 分包截断的情况。
/// UTF-8 直接透传，交给 vt100 自己解析（它本身就按 UTF-8 处理）。
pub struct StreamDecoder {
    decoder: Option<encoding_rs::Decoder>,
}

impl StreamDecoder {
    /// 按字符集创建流式解码器；UTF-8 不做额外转码。
    pub fn new(charset: Charset) -> Self {
        Self {
            decoder: if charset == Charset::Utf8 {
                None
            } else {
                Some(charset.encoding().new_decoder())
            },
        }
    }

    /// 输入原始字节，输出可交给 vt100 的 UTF-8 字节。
    pub fn decode(&mut self, data: &[u8]) -> Vec<u8> {
        let Some(decoder) = self.decoder.as_mut() else {
            return data.to_vec();
        };
        let mut out = String::with_capacity(data.len() * 3 / 2 + 4);
        // last=false：不完整的尾部字节留在解码器内部，等下一批数据
        let _ = decoder.decode_to_string(data, &mut out, false);
        out.into_bytes()
    }

    /// 流结束：把解码器里残留的半个字符冲出来（非法字节会变成 U+FFFD）。
    pub fn finish(&mut self) -> Vec<u8> {
        let Some(decoder) = self.decoder.as_mut() else {
            return Vec::new();
        };
        let mut out = String::new();
        let _ = decoder.decode_to_string(&[], &mut out, true);
        out.into_bytes()
    }
}

/// 唤醒 UI 重绘的回调：有输出/状态变化时调用，替代“固定间隔轮询”
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// 新建会话后主动拉取的一次状态，避免 terminal-update 早于前端拿到 session id。
#[derive(Clone, Debug, serde::Serialize)]
pub struct Snapshot {
    pub screen: String,
    pub status: String,
    pub kind: String,
}

/// 终端会话
pub struct Terminal {
    pub parser: Arc<Mutex<vt100::Parser>>,
    /// 输出修订号：每处理完一批数据 +1，用来判断是否需要重绘
    revision: Arc<AtomicU64>,
    pub status: Arc<Mutex<TermStatus>>,
    tx: Sender<TermCmd>,
    pub scroll: usize,
    pub cols: u16,
    pub rows: u16,
}

#[allow(dead_code)]
impl Terminal {
    /// 建立会话：SSH 走 libssh2，Telnet 走裸 TCP
    /// （不关心重绘的场合使用；界面走 connect_with）
    #[allow(dead_code)]
    pub fn connect(link: &Link, setting: &PuttySetting, cols: u16, rows: u16) -> Self {
        Self::connect_with(link, setting, cols, rows, Arc::new(|| {}))
    }

    /// 带唤醒回调的建连：有新输出时主动请求重绘，UI 不再定期空转
    pub fn connect_with(
        link: &Link,
        setting: &PuttySetting,
        cols: u16,
        rows: u16,
        wake: Wake,
    ) -> Self {
        let charset = Charset::from_label(&setting.charset);
        let parser = Arc::new(Mutex::new(vt100::Parser::new(
            rows.max(4),
            cols.max(20),
            2000,
        )));
        let status = Arc::new(Mutex::new(TermStatus::Connecting));
        let peer_closed = Arc::new(Mutex::new(false));
        let revision = Arc::new(AtomicU64::new(0));
        let (tx, rx) = channel();

        let (host, port) = link.host_port();
        let mut cfg = ConnCfg {
            kind: link.kind,
            host,
            port,
            user: link.username.clone(),
            pass: link.password.clone(),
            key_file: link.private_key.clone(),
        };

        let parser_c = parser.clone();
        let status_c = status.clone();
        let closed_c = peer_closed.clone();
        let (c0, r0) = (cols, rows);
        let line_fix = (
            setting.lf_implies_cr.unwrap_or(false),
            setting.cr_implies_lf.unwrap_or(false),
        );
        let rev_c = revision.clone();
        let wake_c = wake.clone();
        thread::Builder::new()
            .name(format!("session-{}", link.name))
            .spawn(move || match cfg.kind {
                crate::model::RemoteKind::Telnet => {
                    telnet_worker(
                        &mut cfg, r0 as u32, c0 as u32, parser_c, status_c, closed_c, rx, line_fix,
                        charset, rev_c, wake_c,
                    );
                }
                _ => {
                    ssh_worker(
                        &mut cfg, r0 as u32, c0 as u32, parser_c, status_c, closed_c, rx, line_fix,
                        charset, rev_c, wake_c,
                    );
                }
            })
            .expect("无法创建会话线程");

        Terminal {
            parser,
            revision,
            status,
            tx,
            scroll: 0,
            cols,
            rows,
        }
    }

    /// 当前输出修订号
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    /// 当前终端状态；锁中毒时按已关闭处理。
    pub fn state(&self) -> TermStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(TermStatus::Closed)
    }

    /// 当前屏幕与状态的一次性快照；前端拿到 session id 后立即拉取。
    pub fn snapshot(&self) -> Snapshot {
        let state = self.state();
        Snapshot {
            screen: self.screen_text(),
            status: state.text(),
            kind: state.kind().to_string(),
        }
    }

    /// 会话是否仍在连接中或已连通。
    pub fn is_alive(&self) -> bool {
        self.state().is_alive()
    }

    /// 发送键鼠输入到远端；空数据直接忽略。
    pub fn send(&self, data: Vec<u8>) {
        if !data.is_empty() {
            let _ = self.tx.send(TermCmd::Data(data));
        }
    }

    /// 更新终端行列数，并同步 vt100 解析器和工作线程。
    pub fn resize(&mut self, cols: u16, rows: u16) {
        if cols == self.cols && rows == self.rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        let _ = self.tx.send(TermCmd::Resize(cols, rows));
        if let Ok(mut p) = self.parser.lock() {
            p.set_size(rows.max(4), cols.max(20));
        }
    }

    /// 按滚轮增量调整回看位置，范围限制在 `0..`。
    pub fn adjust_scroll(&mut self, delta: f32) {
        if delta == 0.0 {
            return;
        }
        let offset = (self.scroll as i64 - (delta / 24.0) as i64).max(0) as usize;
        self.scroll = offset;
        if let Ok(mut p) = self.parser.lock() {
            p.set_scrollback(offset);
        }
    }

    /// 回到终端输出底部。
    pub fn scroll_to_bottom(&mut self) {
        self.scroll = 0;
        if let Ok(mut p) = self.parser.lock() {
            p.set_scrollback(0);
        }
    }

    /// 供前端渲染的整屏文本（保留换行与空格）
    pub fn screen_text(&self) -> String {
        if let Ok(p) = self.parser.lock() {
            p.screen().contents()
        } else {
            String::new()
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // 通知工作线程退出（关闭 channel 后线程也会自行结束）
        let _ = self.tx.send(TermCmd::Close);
    }
}

pub(super) struct ConnCfg {
    pub(super) kind: crate::model::RemoteKind,
    pub(super) host: String,
    pub(super) port: u16,
    pub(super) user: String,
    pub(super) pass: String,
    pub(super) key_file: String,
}

use super::{ssh_worker, telnet_worker};
