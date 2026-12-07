//! 前后端契约测试：静态校验命令注册、事件、资源与配置一致。

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

fn workspace_root() -> PathBuf {
    // 测试运行目录是 src-tauri/，前端与配置都在上一级
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("src-tauri 应有父目录")
        .to_path_buf()
}

/// 汇总终端模块的运行时源码；会话类型与工作线程已拆分到两个文件。
fn term_source(root: &Path) -> String {
    let mut source = read(root, "src-tauri/src/term.rs");
    source.push('\n');
    source.push_str(&read(root, "src-tauri/src/term/session.rs"));
    source
}

fn read(root: &Path, rel: &str) -> String {
    let path = root.join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("无法读取 {}: {}", path.display(), e))
}

/// 按 index.html 的加载顺序汇总前端运行时脚本，契约测试不依赖单文件布局。
fn frontend_source(root: &Path) -> String {
    const FILES: &[&str] = &[
        "frontend/js/core.js",
        "frontend/js/ui.js",
        "frontend/js/render.js",
        "frontend/js/actions.js",
        "frontend/js/shell.js",
        "frontend/js/drag.js",
        "frontend/js/boot.js",
    ];
    FILES
        .iter()
        .map(|rel| read(root, rel))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 提取 `invoke('name', ...)` / `invoke("name", ...)` 的命令名。
fn invoked_commands(js: &str) -> HashSet<String> {
    let re = Regex::new(r#"\binvoke\(\s*['"]([a-zA-Z_][a-zA-Z0-9_]*)['"]"#).unwrap();
    re.captures_iter(js).map(|c| c[1].to_string()).collect()
}

/// 提取 `generate_handler![ ... ]` 中注册的命令名。
fn registered_commands(rs: &str) -> HashSet<String> {
    let re = Regex::new(r"generate_handler!\s*\[([\s\S]*?)\]").unwrap();
    let mut out = HashSet::new();
    for cap in re.captures_iter(rs) {
        for name in cap[1].split(',') {
            let name = name.trim();
            if !name.is_empty() {
                out.insert(name.to_string());
            }
        }
    }
    out
}

/// 提取 `listen('name', ...)` 的事件名。
fn listened_events(js: &str) -> HashSet<String> {
    let re = Regex::new(r#"\blisten\(\s*['"]([a-zA-Z_][a-zA-Z0-9_-]*)['"]"#).unwrap();
    re.captures_iter(js).map(|c| c[1].to_string()).collect()
}

/// 提取后端 `app.emit("name", ...)` 的事件名。
fn emitted_events(rs: &str) -> HashSet<String> {
    let re = Regex::new(r#"\.emit\(\s*"([a-zA-Z_][a-zA-Z0-9_-]*)""#).unwrap();
    re.captures_iter(rs).map(|c| c[1].to_string()).collect()
}

#[test]
fn frontend_invokes_are_registered_in_backend() {
    let root = workspace_root();
    let js = frontend_source(&root);
    let html = read(&root, "frontend/index.html");
    let rs = read(&root, "src-tauri/src/main.rs");

    let mut called = invoked_commands(&js);
    called.extend(invoked_commands(&html)); // index.html 里的探针也走 invoke
    let registered = registered_commands(&rs);

    assert!(
        !called.is_empty(),
        "未能从前端解析出任何 invoke 命令，正则可能失效"
    );
    assert!(
        !registered.is_empty(),
        "未能从后端解析出 generate_handler 注册项"
    );

    let missing: Vec<_> = called.difference(&registered).collect();
    assert!(
        missing.is_empty(),
        "前端调用了后端未注册的命令（会导致 invoke 静默失败）：{:?}。已注册: {:?}",
        missing,
        registered
    );
}

#[test]
fn frontend_listens_are_emitted_by_backend() {
    let root = workspace_root();
    let js = frontend_source(&root);
    let events = read(&root, "src-tauri/src/events.rs");

    let listened = listened_events(&js);
    let emitted = emitted_events(&events);

    assert!(!listened.is_empty(), "未能解析出前端 listen 事件");
    let missing: Vec<_> = listened.difference(&emitted).collect();
    assert!(
        missing.is_empty(),
        "前端监听了后端未发出的事件（永远不会收到推送）：{:?}。后端发出: {:?}",
        missing,
        emitted
    );
}

#[test]
fn html_local_assets_exist() {
    let root = workspace_root();
    let html = read(&root, "frontend/index.html");

    // 只检查相对路径的本地资源，跳过 http(s):// 与内联
    let re = Regex::new(r#"(?:src|href)="([^":]+)""#).unwrap();
    let mut checked = 0;
    for cap in re.captures_iter(&html) {
        let rel = &cap[1];
        if rel.starts_with("http") || rel.starts_with("data:") || rel.starts_with('#') {
            continue;
        }
        let path = root.join("frontend").join(rel);
        assert!(
            path.exists(),
            "index.html 引用的资源不存在: {} (期望 {})",
            rel,
            path.display()
        );
        checked += 1;
    }
    assert!(checked > 0, "未解析到任何本地资源引用");
}

#[test]
fn build_script_outputs_dist_and_handles_webview2_loader() {
    let root = workspace_root();
    let cmd_path = root.join("build.cmd");
    let cmd = read(&root, "build.cmd");
    assert!(
        cmd.contains("dist"),
        "build.cmd 必须把产物集中复制到 dist/，不能散落在仓库根目录"
    );
    assert!(
        cmd.contains("stable-x86_64-pc-windows-msvc"),
        "build.cmd 未尝试 MSVC 工具链：只有 MSVC 会把 WebView2Loader 静态链进 exe"
    );
    assert!(
        cmd.contains("stable-x86_64-pc-windows-gnu"),
        "build.cmd 缺少 GNU 回退，没装 Visual Studio 的机器将无法构建"
    );
    assert!(
        cmd.contains("WebView2Loader.dll"),
        "GNU 回退路径必须把 WebView2Loader.dll 复制到 dist/，否则运行时弹「找不到 WebView2Loader.dll」"
    );
    assert!(
        !cmd.contains("copy /Y target\\release\\easyremote.exe ..\\easyremote.exe"),
        "build.cmd 不应再把 exe 复制回仓库根目录"
    );
    // Windows 批处理必须是 CRLF，否则 cmd.exe 会截断命令。
    let bytes = fs::read(&cmd_path).expect("读取 build.cmd 失败");
    let crlf = bytes.windows(2).filter(|w| *w == b"\r\n").count();
    let lf = bytes.iter().filter(|&&b| b == b'\n').count();
    assert_eq!(
        crlf, lf,
        "build.cmd 必须使用 CRLF 换行（CRLF={}, LF={}），否则 cmd.exe 会截断命令",
        crlf, lf
    );
}

/// 日常开发要能 `run.cmd` 直接起，不必先 build 再双击 exe。
#[test]
fn run_script_runs_cargo_directly() {
    let root = workspace_root();
    let path = root.join("run.cmd");
    assert!(path.exists(), "缺少 run.cmd 开发启动脚本");
    let cmd = fs::read_to_string(&path).expect("读取 run.cmd 失败");
    assert!(cmd.contains("cargo"), "run.cmd 未调用 cargo");
    assert!(cmd.contains("%*"), "run.cmd 未把参数透传给 cargo run");
    assert!(
        !cmd.contains("easyremote.exe"),
        "run.cmd 不应依赖已构建的 exe"
    );
    let bytes = fs::read(&path).expect("读取 run.cmd 字节失败");
    let crlf = bytes.windows(2).filter(|w| *w == b"\r\n").count();
    let lf = bytes.iter().filter(|&&b| b == b'\n').count();
    assert_eq!(crlf, lf, "run.cmd 必须是 CRLF 换行");
}

#[test]
fn global_tauri_is_enabled_for_plain_js_frontend() {
    let root = workspace_root();
    let conf = read(&root, "src-tauri/tauri.conf.json");
    // 前端运行时脚本通过 window.__TAURI__ 调用后端，没有打包 @tauri-apps/api，
    // 因此必须启用 withGlobalTauri，否则 invoke 全部为 undefined。
    let js = frontend_source(&root);
    assert!(
        js.contains("window.__TAURI__"),
        "前端已不依赖全局 API，本测试需同步更新"
    );
    assert!(
        conf.contains("\"withGlobalTauri\"") && conf.contains("true"),
        "tauri.conf.json 必须设置 app.withGlobalTauri=true，否则纯 JS 前端拿不到 window.__TAURI__"
    );
}

#[test]
fn i18n_dictionary_covers_all_used_keys() {
    let root = workspace_root();
    let html = read(&root, "frontend/index.html");
    assert!(html.contains("i18n.js"), "index.html 未引入 i18n.js");

    let js = frontend_source(&root);
    let en = read(&root, "frontend/locales/en-US.json");
    let used: HashSet<String> = Regex::new(r#"I18N\.t\('([^']+)'"#)
        .unwrap()
        .captures_iter(&js)
        .map(|c| c[1].to_string())
        .collect();
    assert!(used.len() > 50, "i18n 调用数过少，前端文案可能未接入");

    let dict: HashSet<String> = Regex::new(r#"(?m)^[ \t]*"([^"]+)":"#)
        .unwrap()
        .captures_iter(&en)
        .map(|c| c[1].to_string())
        .collect();
    let missing: Vec<&String> = used.iter().filter(|k| !dict.contains(*k)).collect();
    assert!(
        missing.is_empty(),
        "英文资源缺少以下文案 key: {:?}",
        missing
    );

    let store = read(&root, "src-tauri/src/store.rs");
    assert!(
        store.contains("pub language: String"),
        "Prefs 缺少 language 字段，界面语言无法持久化"
    );
}

/// 默认界面语言必须按系统时区决定：只有中国标准时间默认中文，其余默认英文。
/// 防止以后有人把 d_lang() 改回无条件 zh-CN。
#[test]
fn default_language_follows_timezone() {
    let root = workspace_root();
    let store = read(&root, "src-tauri/src/store.rs");
    assert!(
        store.contains("fn language_for_timezone("),
        "缺少按时区判断默认语言的纯函数"
    );
    assert!(
        store.contains("\"China Standard Time\""),
        "未用 Windows 时区 ID 识别中国时区"
    );
    assert!(
        store.contains("language_for_timezone(tz.as_deref())"),
        "d_lang() 未复用时区判断函数"
    );
    assert!(
        !store.contains("fn d_lang() -> String {\n    \"zh-CN\".into()"),
        "默认语言不能无条件写死为中文"
    );

    // 前端兜底也必须是英文，避免后端缺字段时非中国用户看到中文
    let js = frontend_source(&root);
    assert!(
        js.contains("S.prefs.language || 'en-US'"),
        "前端初始化语言兜底应为英文"
    );
    let i18n = read(&root, "frontend/i18n.js");
    assert!(
        i18n.contains("DEFAULT_LANG = 'en-US'"),
        "i18n 默认语言应为英文（由后端按时区覆盖）"
    );
}

/// 后端生效的设置字段必须出现在前端编辑表单里。
#[test]
fn connection_settings_cover_backend_fields() {
    let root = workspace_root();
    let js = frontend_source(&root);
    let model = read(&root, "src-tauri/src/model.rs");
    let field_re = Regex::new(r"pub ([a-z_]+):").unwrap();

    for (struct_name, attr, excluded) in [
        ("RdpSetting", "data-rdp=\"", vec![] as Vec<&str>), // RDP 只有独立窗口，open_mode 已移除
        (
            "PuttySetting",
            "data-putty=\"",
            // 鼠标动作/CJK 宽度/CapsLock 西里尔均已复刻，不再排除任何字段
            vec![] as Vec<&str>,
        ),
    ] {
        let start = model
            .find(&format!("pub struct {}", struct_name))
            .unwrap_or_else(|| panic!("model.rs 缺少 {}", struct_name));
        let tail = &model[start..];
        let end = tail.find("\n}").expect("结构体未闭合");
        let body = &tail[..end];

        let redirs_line = js
            .lines()
            .find(|l| l.trim_start().starts_with("const REDIRS"))
            .unwrap_or("");
        let mut checked = 0;
        for cap in field_re.captures_iter(body) {
            let field = &cap[1];
            if excluded.contains(&field) {
                continue;
            }
            // 字段可能直接写成 data-rdp="x"，也可能通过 sel()/chk()/REDIRS 循环生成。
            let direct = format!("{}{}\"", attr, field);
            let via_helper = format!(
                "'{}', '{}'",
                struct_name.trim_end_matches("Setting").to_lowercase(),
                field
            );
            let via_tri = format!("triPutty('{}'", field);
            let in_redirs =
                field.starts_with("redirect_") && redirs_line.contains(&format!("'{}'", field));
            assert!(
                js.contains(&direct)
                    || js.contains(&via_helper)
                    || js.contains(&via_tri)
                    || in_redirs,
                "前端表单缺少后端生效字段 {}.{}",
                struct_name,
                field
            );
            checked += 1;
        }
        assert!(
            checked > 5,
            "{} 字段解析异常，只找到 {}",
            struct_name,
            checked
        );
    }

    assert!(js.contains("t.dataset.rdp"), "RDP 字段没有回写处理");
    assert!(js.contains("t.dataset.putty"), "终端字段没有回写处理");
    assert!(
        js.contains("data-act=\"reset-setting\""),
        "缺少重置设置按钮"
    );
}

/// RDP 本地资源重定向必须复用 SSH 远程连接设置的标题/两列字段样式，不再套灰色独立盒子。
#[test]
fn rdp_redirection_uses_remote_settings_style() {
    let root = workspace_root();
    let js = frontend_source(&root);
    let css = read(&root, "frontend/styles.css");

    assert!(
        js.contains("class=\"redir-section\""),
        "RDP 重定向未使用统一的子区块标题"
    );
    assert!(
        js.contains("<div class=\"dgrid2\">") && js.contains("for (const [key, label] of REDIRS)"),
        "RDP 重定向未复用远程设置的两列字段网格"
    );
    assert!(
        css.contains(".dgroup h4, .redir-section h4"),
        "重定向标题未复用远程设置标题样式"
    );
    assert!(
        css.contains(".redir-section { margin-top: 14px; }"),
        "重定向子区块缺少统一间距"
    );
    assert!(!css.contains(".redir-box"), "旧的灰色重定向盒子样式仍残留");
}

/// RDP 音频映射：微软标准 0=本地/1=远程/2=不播放。
/// 旧代码把「本机播放/远程播放」写反，声音留在远端且本地音量合成器无会话可调。
#[test]
fn rdp_audio_mode_mapping_is_correct() {
    let root = workspace_root();
    let rdp = read(&root, "src-tauri/src/rdp.rs");
    let js = frontend_source(&root);
    let zh = read(&root, "frontend/locales/zh-CN.json");
    let en = read(&root, "frontend/locales/en-US.json");

    // 前端选项顺序必须与后端分支一致：0默认 1本机 2远程 3不播放
    assert!(
        js.contains("const RDP_AUDIO = ['option.use_default','rdp.audio.local','rdp.audio.remote','rdp.audio.none']"),
        "RDP 音频选项顺序变了，需同步核对后端映射"
    );
    // 后端映射：1→0（本地）、2→1（远程）、3→2（不播放）
    assert!(
        rdp.contains("2 => 1, // 在远程计算机播放"),
        "远程播放应映射 audiomode 1"
    );
    assert!(
        rdp.contains("3 => 2, // 不播放"),
        "不播放应映射 audiomode 2"
    );
    assert!(
        rdp.contains("_ => 0, // 默认 / 本机播放"),
        "本机播放应映射 audiomode 0"
    );
    // 显式音频设置必须让直连回退到 .rdp 文件，否则设置形同虚设
    assert!(
        rdp.contains("setting.direct && direct_is_safe(setting)"),
        "直连模式未对文件级设置做回退"
    );
    // 界面应说明音量合成器行为
    assert!(zh.contains("音量合成器"), "RDP 详情缺少音量合成器说明");
    assert!(en.contains("Volume Mixer"), "i18n 缺少音量合成器英文文案");
}

/// 终端设置必须有真实消费方，防止出现只在界面上存在的空壳选项。
#[test]
fn terminal_settings_have_real_consumers() {
    let root = workspace_root();
    let js = frontend_source(&root);
    let keys = read(&root, "frontend/keys.js");
    let width = read(&root, "frontend/width.js");
    let mouse = read(&root, "frontend/mouse.js");
    let html = read(&root, "frontend/index.html");
    let term = term_source(&root);
    let model = read(&root, "src-tauri/src/model.rs");

    assert!(html.contains("keys.js"), "index.html 未引入 keys.js");
    assert!(
        html.contains("settings.js"),
        "index.html 未引入 settings.js"
    );
    assert!(html.contains("width.js"), "index.html 未引入 width.js");
    assert!(html.contains("mouse.js"), "index.html 未引入 mouse.js");
    assert!(
        html.find("settings.js").unwrap() < html.find("js/core.js").unwrap(),
        "settings.js 必须在 js/core.js 之前加载"
    );
    assert!(
        html.find("width.js").unwrap() < html.find("js/core.js").unwrap(),
        "width.js 必须在 js/core.js 之前加载"
    );
    assert!(
        html.find("mouse.js").unwrap() < html.find("js/core.js").unwrap(),
        "mouse.js 必须在 js/core.js 之前加载"
    );
    assert!(
        keys.contains("function translate("),
        "keys.js 缺少 translate 纯函数"
    );
    assert!(
        js.contains("TermKeys.translate(d, keyOpts, "),
        "terminal_send 未经过按键翻译"
    );
    assert!(
        js.contains("TermWidth.apply(term"),
        "CJK 宽度设置未接入 xterm"
    );
    assert!(
        js.contains("installTermMouse(wrap, term"),
        "鼠标动作未接入终端容器"
    );
    assert!(
        width.contains("charProperties"),
        "width.js 未包装 xterm 字符宽度"
    );
    assert!(mouse.contains("rightButton"), "mouse.js 缺少右键行为映射");
    assert!(mouse.contains("middleButton"), "mouse.js 缺少中键行为映射");
    assert!(
        js.contains("TermSettings.cursorStyle"),
        "光标设置未经过映射"
    );
    assert!(js.contains("TermSettings.fontSize"), "字号设置未经过校验");
    assert!(js.contains("TermSettings.fontFamily"), "字体名未经过映射");
    assert!(
        js.contains("TermSettings.openModeTarget"),
        "打开方式未经过映射"
    );
    assert!(
        js.contains("THEMES.get(e.putty.color_scheme)"),
        "配色方案未传给 xterm"
    );
    assert!(
        js.contains("data-putty=\"charset\""),
        "详情页缺少字符集下拉"
    );
    assert!(
        js.contains("data-putty=\"font_name\""),
        "详情页缺少字体名输入"
    );
    assert!(js.contains("k === 'charset'"), "字符集下拉没有回写处理");
    assert!(
        term.contains("StreamDecoder::new(charset)"),
        "字符集解码器未接入会话"
    );
    assert!(term.contains("Charset::from_label"), "字符集标签未映射");

    // 结构体字段逐个核对消费方
    let fields = [
        ("open_mode", js.contains("e.putty.open_mode")),
        ("font_size", js.contains("e.putty.font_size")),
        ("font_name", js.contains("e.putty.font_name")),
        ("cursor", js.contains("e.putty.cursor")),
        ("color_scheme", js.contains("e.putty.color_scheme")),
        ("charset", term.contains("setting.charset")),
        ("mouse_action", js.contains("e.putty.mouse_action")),
        ("backspace", keys.contains("backspace")),
        ("home_end", keys.contains("home_end")),
        ("function_keys", keys.contains("function_keys")),
        ("cjk_ambig_wide", js.contains("e.putty.cjk_ambig_wide")),
        ("caps_lock_cyr", js.contains("e.putty.caps_lock_cyr")),
        ("cr_implies_lf", term.contains("setting.cr_implies_lf")),
        ("lf_implies_cr", term.contains("setting.lf_implies_cr")),
    ];
    let start = model
        .find("pub struct PuttySetting")
        .expect("缺少 PuttySetting");
    let body = &model[start..start + model[start..].find("\n}").unwrap()];
    let field_re = Regex::new(r"pub ([a-z_]+):").unwrap();
    let declared: HashSet<String> = field_re
        .captures_iter(body)
        .map(|c| c[1].to_string())
        .collect();
    for (field, consumed) in fields {
        assert!(declared.contains(field), "PuttySetting 缺少字段 {field}");
        assert!(consumed, "PuttySetting.{field} 没有消费方（空壳设置）");
    }
    assert_eq!(
        declared.len(),
        fields.len(),
        "新增了终端设置字段但未登记消费方: {:?}",
        declared
    );
}

/// SSH / Telnet 连接链路的静态验证：前端调用、后台标签容器、后端双协议分发。
/// 运行期连接仍需人工验证；本测试保证代码层面的链路完整，不会再出现「切过去是空白终端」。
#[test]
fn ssh_telnet_connection_paths_are_wired() {
    let root = workspace_root();
    let js = frontend_source(&root);
    let term = term_source(&root);
    let main = read(&root, "src-tauri/src/main.rs");

    for cmd in [
        "terminal_open",
        "terminal_snapshot",
        "terminal_send",
        "terminal_resize",
        "terminal_close",
    ] {
        assert!(
            js.contains(&format!("invoke('{}'", cmd)),
            "前端缺少 {} 调用",
            cmd
        );
    }
    assert!(js.contains("term.open(wrap)"), "xterm 没有 attach 到 DOM");
    assert!(
        js.contains("wrap.className = 'termwrap hidden'"),
        "后台连接必须自建隐藏容器，否则切换标签后终端为空白"
    );
    assert!(
        js.contains("obj.pending"),
        "后台连接缺少延迟到激活时才执行的启动逻辑"
    );
    assert!(term.contains("fn ssh_worker("), "后端缺少 SSH 会话实现");
    assert!(
        term.contains("fn telnet_worker("),
        "后端缺少 Telnet 会话实现"
    );
    assert!(term.contains("match cfg.kind"), "后端没有按协议分发会话");
    assert!(
        js.contains("data-field=\"private_key\""),
        "SSH 详情缺少私钥路径输入"
    );
    assert!(
        term.contains("key_file: link.private_key.clone()"),
        "SSH 会话未使用私钥路径"
    );
    assert!(
        term.contains("if let Err(e) = sess.userauth_pubkey_file")
            && term.contains("sess.userauth_password")
            && term.contains("term.both_auth_failed"),
        "私钥失败后必须回退密码，并保留两类认证错误"
    );
    assert!(js.contains("termstatus"), "前端缺少终端状态条");
    assert!(
        main.contains("fn terminal_snapshot("),
        "后端缺少终端状态快照"
    );
    assert!(
        term.contains("telnet_prompt_user"),
        "Telnet 缺少自动登录提示识别"
    );
    assert!(
        term.contains("telnet_login_failed"),
        "Telnet 缺少登录失败识别"
    );
}

/// 设置打开密码必须二次输入、默认隐藏，并带眼睛切换。
#[test]
fn app_password_setup_requires_confirmation_and_eye() {
    let root = workspace_root();
    let html = read(&root, "frontend/index.html");
    let js = frontend_source(&root);
    let logic = read(&root, "frontend/logic.js");
    let zh = read(&root, "frontend/locales/zh-CN.json");
    let en = read(&root, "frontend/locales/en-US.json");

    assert!(html.contains("id=\"dlg-pw\""), "缺少密码输入框");
    assert!(html.contains("id=\"dlg-pw2\""), "缺少确认密码输入框");
    assert!(html.contains("id=\"dlg-pw-msg\""), "密码字段缺少预留校验区");
    assert!(
        html.contains("id=\"dlg-pw2-msg\""),
        "确认密码字段缺少预留校验区"
    );
    assert!(html.contains("class=\"pw-eye\""), "缺少眼睛按钮");
    assert!(js.contains("password: true"), "设置密码未启用密码模式");
    assert!(
        js.contains("confirmPassword: true"),
        "设置密码未要求二次输入"
    );
    assert!(js.contains("bindPasswordEye"), "眼睛按钮未绑定切换逻辑");
    assert!(
        js.contains("refreshPasswordState"),
        "密码校验未改为输入时实时反馈"
    );
    assert!(
        logic.contains("passwordSetupState"),
        "缺少逐字段密码状态校验"
    );
    assert!(
        zh.contains("\"error.password_mismatch\""),
        "缺少中文密码不一致提示"
    );
    assert!(
        en.contains("\"error.password_mismatch\""),
        "缺少英文密码不一致提示"
    );
    assert!(
        zh.contains("\"dialog.confirm_hint\""),
        "缺少中文确认密码前置提示"
    );
    assert!(
        en.contains("\"dialog.confirm_hint\""),
        "缺少英文确认密码前置提示"
    );
    assert!(js.contains("action.show_password"), "缺少显示密码辅助文案");
}

/// 排序字段必须贯穿前后端：数据模型、前端渲染、拖放逻辑、单元测试。
#[test]
fn tree_ordering_is_persisted_and_wired() {
    let root = workspace_root();
    let model = read(&root, "src-tauri/src/model.rs");
    let js = frontend_source(&root);
    let html = read(&root, "frontend/index.html");
    let logic = read(&root, "frontend/logic.js");

    assert!(
        model.contains("pub sort_order: i32"),
        "后端 Directory/Link 缺少 sort_order 字段"
    );
    assert!(
        js.contains("(a.sort_order ?? 0) - (b.sort_order ?? 0)"),
        "treeNodes 未按 sort_order 排序，拖动排序不会被渲染"
    );
    assert!(
        js.contains("logic.js") || html.contains("logic.js"),
        "index.html 未引入 logic.js"
    );
    assert!(
        logic.contains("function planDrop(") && logic.contains("function wouldCycle("),
        "拖放纯逻辑缺少 planDrop/wouldCycle"
    );
}

/// 前端不得再用原生 confirm/prompt：WebView2 会把标题显示成 tauri.localhost。
#[test]
fn no_native_dialogs_and_custom_modal_exists() {
    let root = workspace_root();
    let js = frontend_source(&root);
    let html = read(&root, "frontend/index.html");

    // 只允许注释里出现这两个词，调用处必须是 0
    let code: String = js
        .lines()
        .filter(|l| {
            !l.trim_start().starts_with("/*")
                && !l.trim_start().starts_with("*")
                && !l.trim_start().starts_with("//")
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("confirm("),
        "仍有原生 confirm() 调用，标题会显示 tauri.localhost"
    );
    assert!(!code.contains("prompt("), "仍有原生 prompt() 调用");
    assert!(js.contains("function showDialog("), "缺少应用内对话框实现");
    assert!(html.contains("id=\"dlg\""), "index.html 缺少对话框 DOM");
}

/// 前端纯逻辑单测必须存在且可通过（node 环境下执行，不启动应用）。
#[test]
fn frontend_logic_tests_pass() {
    let root = workspace_root();
    let tests_dir = root.join("tests").join("frontend");
    for name in ["logic.test.js", "drag.test.js"] {
        let test_js = tests_dir.join(name);
        assert!(test_js.exists(), "缺少 tests/frontend/{}", name);
        let output = std::process::Command::new("node")
            .arg(&test_js)
            .current_dir(&tests_dir)
            .output();
        match output {
            Ok(o) if o.status.success() => {
                let s = String::from_utf8_lossy(&o.stdout);
                assert!(s.contains("通过"), "{} 输出异常: {}", name, s);
            }
            Ok(o) => panic!("{} 未通过: {}", name, String::from_utf8_lossy(&o.stderr)),
            Err(e) => eprintln!("跳过 Node 单测（环境未安装 node）: {}", e),
        }
    }
}

/// 拖放与右键的防回归检查。
#[test]
fn dragdrop_and_contextmenu_guards() {
    let root = workspace_root();
    let js = frontend_source(&root);
    let logic = read(&root, "frontend/logic.js");
    // WebView2 下 HTML5 DnD 不可靠，必须使用 pointer 事件自行实现
    for (needle, msg) in [
        (
            "addEventListener('pointerdown'",
            "缺少 pointerdown 拖拽起点",
        ),
        (
            "addEventListener('pointermove'",
            "缺少 pointermove 拖拽过程",
        ),
        ("addEventListener('pointerup'", "缺少 pointerup 落点提交"),
        (
            "Logic.dropTarget(",
            "未使用可单测的落点计算 Logic.dropTarget",
        ),
        ("Logic.planDrop(", "松手后未调用 Logic.planDrop 提交排序"),
        ("Logic.wouldCycle(", "拖放缺少目录成环检测"),
        ("suppressClick", "拖拽结束后未抑制误触点击"),
    ] {
        assert!(js.contains(needle), "{}", msg);
    }
    assert!(
        !js.contains("dragstart"),
        "仍残留 HTML5 dragstart，可能与指针拖拽冲突"
    );
    assert!(
        !js.contains("draggable=\"true\""),
        "仍残留 draggable 属性，会触发原生拖拽"
    );
    assert!(
        logic.contains("function dropTarget"),
        "logic.js 缺少 dropTarget 纯函数"
    );
    // 单条插入线：创建时必须同时设置 id 与 class，否则 CSS 选不中、线不可见
    let css = read(&root, "frontend/styles.css");
    assert!(
        js.contains("line.id = 'drop-line';"),
        "缺少唯一插入线元素 id"
    );
    assert!(
        js.contains("line.className = 'drop-line';"),
        "插入线未绑定 .drop-line class"
    );
    assert!(
        css.contains(".drop-line { position: fixed;"),
        "缺少插入线定位样式"
    );
    assert!(css.contains("height: 2px"), "插入线缺少可见高度");
    assert!(
        !css.contains(".node.drop-before {"),
        "仍在用节点阴影画插入线（会出现两条蓝线）"
    );
    // 松手时按最终坐标重算，且原地松手按取消处理
    assert!(js.contains("cancelled"), "缺少原地松手取消判定");
    assert!(
        js.contains("Logic.dropTarget(dragCandidates(), e.clientY)"),
        "pointerup 未按松手坐标重算落点"
    );
    // 空隙必须归到下一节点之前，而不是所有节点之后
    assert!(logic.contains("y <= c.top"), "dropTarget 缺少空隙归位逻辑");
    assert!(
        js.contains("document.addEventListener('contextmenu'"),
        "缺少全局右键处理"
    );
    let ctx = js
        .split("document.addEventListener('contextmenu'")
        .nth(1)
        .unwrap();
    let ctx = &ctx[..ctx.find("});").unwrap_or(ctx.len()).min(900)];
    assert!(
        ctx.contains("e.preventDefault()"),
        "非树区域的原生右键菜单没有禁用"
    );
    // 树剪贴板与旧版快捷键
    for (needle, msg) in [
        ("data-menu=\"cut\"", "右键菜单缺少剪切"),
        ("data-menu=\"copy\"", "右键菜单缺少复制"),
        ("data-menu=\"paste\"", "右键菜单缺少粘贴"),
        ("function cloneSubtree", "缺少子树克隆实现"),
        ("key === 'F2'", "缺少 F2 重命名快捷键"),
        ("key === 'Delete'", "缺少 Delete 删除快捷键"),
        (
            "key === 'c' || key === 'x' || key === 'v'",
            "缺少 Ctrl+C/X/V 快捷键",
        ),
        (
            "e.target.closest('input, textarea, select",
            "快捷键未避开输入控件",
        ),
    ] {
        assert!(js.contains(needle), "{}", msg);
    }
}

/// RDP 同一链接必须复用已有 mstsc 进程，而不是每次新开。
#[test]
fn rdp_reuses_same_link_instance() {
    let root = workspace_root();
    let rdp = read(&root, "src-tauri/src/rdp.rs");
    let js = frontend_source(&root);
    let zh = read(&root, "src-tauri/locales/zh-CN.json");
    assert!(rdp.contains("running_map"), "缺少按链接 id 的运行实例表");
    assert!(
        rdp.contains("process_alive(pid)"),
        "未检查已有 mstsc 进程是否存活"
    );
    assert!(rdp.contains("SetForegroundWindow"), "未把已有窗口提到前台");
    assert!(
        rdp.contains("rdp.session_switched") && zh.contains("已切换到已有会话"),
        "未返回复用提示"
    );
    assert!(
        js.contains("toast.session_switched"),
        "前端未提示复用已有会话"
    );
}

/// 连接树右键菜单必须覆盖已复刻的打开、新建、重命名、删除入口。
#[test]
fn tree_context_menu_covers_core_actions() {
    let root = workspace_root();
    let js = frontend_source(&root);
    for needle in [
        "data-menu=\"open-win\"",
        "data-menu=\"open-tab\"",
        "data-menu=\"open-bg\"",
        "data-menu=\"new-rdp\"",
        "data-menu=\"new-ssh\"",
        "data-menu=\"new-telnet\"",
        "data-menu=\"new-dir\"",
        "data-menu=\"rename\"",
        "data-menu=\"delete\"",
    ] {
        assert!(js.contains(needle), "右键菜单缺少 {}", needle);
    }
}

/// 品牌一致性：改名后所有用户可见处必须统一，且标题只出现一处（避免重复）。
#[test]
fn branding_is_consistent_and_title_not_duplicated() {
    let root = workspace_root();
    let conf = read(&root, "src-tauri/tauri.conf.json");
    let html = read(&root, "frontend/index.html");
    let js = frontend_source(&root);
    let cargo = read(&root, "src-tauri/Cargo.toml");

    assert!(
        conf.contains("\"productName\": \"EasyRemote\""),
        "tauri.conf.json 产品名未更新"
    );
    assert!(conf.contains("\"title\": \"EasyRemote\""), "窗口标题未更新");
    assert!(
        html.contains("<title>EasyRemote</title>"),
        "HTML 标题未更新"
    );
    assert!(cargo.contains("name = \"easyremote\""), "Cargo 包名未更新");

    // 标题只出现在窗口标题栏：应用头部 brand 只有图标，不重复产品名
    // （title="EasyRemote" 是悬停提示，不算可见重复，故只查 <b> 文本节点）
    let brand = html
        .split("class=\"brand\"")
        .nth(1)
        .unwrap_or("")
        .split("</div>")
        .next()
        .unwrap_or("");
    assert!(
        !brand.contains("<b>"),
        "应用头部仍显示品牌文字，与窗口标题重复"
    );
    assert!(
        !html.contains("id=\"top-settings\""),
        "顶栏设置按钮应已删除（设置统一在左侧导航）"
    );
    assert!(
        !js.contains("#top-settings"),
        "前端脚本仍引用已删除的顶栏设置按钮"
    );
}

/// 界面精简：窗口标题栏已有图标与产品名，应用内不再重复顶栏/汉堡开关。
#[test]
fn ui_simplification_guards() {
    let root = workspace_root();
    let html = read(&root, "frontend/index.html");
    let js = frontend_source(&root);
    let css = read(&root, "frontend/styles.css");
    let zh = read(&root, "frontend/locales/zh-CN.json");

    assert!(!html.contains("id=\"topbar\""), "整条顶栏应已删除");
    assert!(!html.contains("id=\"cmd-trigger\""), "顶栏搜索按钮应已删除");
    assert!(!html.contains("id=\"top-new\""), "顶栏新建按钮应已删除");
    assert!(
        !js.contains("#topbar") && !js.contains("#cmd-trigger") && !js.contains("#top-new"),
        "前端脚本仍引用已删除的顶栏元素"
    );
    assert!(!css.contains(".topbar {"), "styles.css 仍残留顶栏样式");
    assert!(
        html.contains("Ctrl+K") == false && js.contains("'k'"),
        "顶栏删除后仍需保留 Ctrl+K 命令面板入口"
    );

    assert!(!js.contains("toggle-pane"), "导航栏汉堡开关应已删除");
    assert!(
        !js.contains("pref-pane"),
        "设置里的「显示左侧导航栏」应已删除"
    );
    assert!(!css.contains(".toggle {"), "汉堡按钮样式应已删除");
    assert!(
        !js.contains("host_key_remembered") && !zh.contains("已记住主机密钥"),
        "详情页不应再显示没有状态依据的主机密钥徽章"
    );
    assert!(!css.contains(".badge.safe"), "主机密钥徽章样式应已删除");
    assert!(
        html.contains("id=\"nav\" class=\"rail\""),
        "左侧导航栏必须常驻渲染"
    );

    assert!(!js.contains("复刻"), "关于页文案不应再出现「复刻」");
    assert!(!zh.contains("复刻"), "i18n 文案不应再出现「复刻」");
    assert!(js.contains("about.description"), "关于页文案未接入语义 key");
    assert!(
        zh.contains("用 Rust + Tauri 开发的远程连接管理工具。"),
        "关于页文案未更新"
    );
}

/// 关闭到托盘必须复刻旧版 Windows 气泡，而不是只隐藏窗口。
#[test]
fn tray_balloon_is_wired_and_bilingual() {
    let root = workspace_root();
    let main = read(&root, "src-tauri/src/main.rs");
    let balloon = read(&root, "src-tauri/src/balloon.rs");
    let zh_backend = read(&root, "src-tauri/locales/zh-CN.json");
    let en_backend = read(&root, "src-tauri/locales/en-US.json");
    let en_front = read(&root, "frontend/locales/en-US.json");

    assert!(main.contains("balloon::show"), "关闭到托盘时未调用气泡");
    assert!(
        main.contains("minimize_to_tray"),
        "气泡应受“关闭到托盘”开关控制"
    );
    assert!(
        zh_backend.contains("应用程序在后台运行"),
        "缺少旧版中文气泡正文"
    );
    assert!(
        en_backend.contains("EasyRemote is running in the background"),
        "缺少英文气泡正文"
    );
    assert!(
        balloon.contains("NIF_INFO") && balloon.contains("Shell_NotifyIconW"),
        "气泡未使用 Windows Shell_NotifyIcon"
    );
    assert!(
        !balloon.contains("Shell_NotifyIconW(NIM_ADD")
            && !balloon.contains("Shell_NotifyIconW(NIM_DELETE"),
        "气泡不能临时 NIM_ADD 第二个托盘图标，否则托盘会出现两个 EasyRemote"
    );
    assert!(
        balloon.contains("Shell_NotifyIconGetRect") && main.contains("with_inner_tray_icon"),
        "气泡未复用 Tauri 托盘图标的 hWnd/uID"
    );
    assert!(
        main.contains("build_tray_menu") && en_backend.contains("Show main window"),
        "托盘菜单未按语言生成"
    );
    assert!(
        en_front.contains("\"language.zh_cn\": \"Simplified Chinese\""),
        "语言下拉仍硬编码中文"
    );
}

/// 目录行与连接行等高，折叠图标放大，目录选中态和拖入收纳提示必须存在。
#[test]
fn folder_rows_match_connection_height_and_selected_state() {
    let root = workspace_root();
    let css = read(&root, "frontend/styles.css");
    let js = frontend_source(&root);
    let zh = read(&root, "frontend/locales/zh-CN.json");
    let en = read(&root, "frontend/locales/en-US.json");

    assert!(
        css.contains(".s-item { height: 52px;"),
        "连接行高度基线变了，需同步目录行"
    );
    assert!(
        css.contains(".grp-h { height: 52px;"),
        "目录行未与连接行等高"
    );
    assert!(
        css.contains(".grp-h .caret::before") && css.contains("width: 9px; height: 9px"),
        "目录折叠图标未放大"
    );
    assert!(
        js.contains("S.selected===d.id?'selected':''"),
        "目录行缺少选中态"
    );
    assert!(js.contains("folder.empty_hint"), "目录空详情未接入语义 key");
    assert!(
        zh.contains("右键目录可新建连接"),
        "目录空详情中文文案未更新"
    );
    assert!(
        js.contains("function detailDropDir") && js.contains("viaDetail: true"),
        "详情页尚未接入拖入目录收纳"
    );
    assert!(
        en.contains("right-click the folder"),
        "目录空详情缺少英文翻译"
    );
    assert!(
        js.contains("Logic.dropTarget(") && js.contains("Logic.planDrop("),
        "拖连接进目录的落点逻辑未接线"
    );
}

/// SSH 私钥必须导入受管目录并收紧 ACL，不能只保存外部路径。
#[test]
fn ssh_private_key_import_is_managed() {
    let root = workspace_root();
    let keys = read(&root, "src-tauri/src/keys.rs");
    let main = read(&root, "src-tauri/src/main.rs");
    let js = frontend_source(&root);
    let cargo = read(&root, "src-tauri/Cargo.toml");

    assert!(
        keys.contains("data_dir().join(\"keys\")"),
        "私钥未复制到受管 keys 目录"
    );
    assert!(
        keys.contains("icacls") && keys.contains("/inheritance:r"),
        "导入私钥后未收紧 ACL"
    );
    assert!(keys.contains("MAX_KEY_BYTES"), "私钥导入缺少大小限制");
    assert!(
        main.contains("fn import_private_key") && main.contains("import_private_key,"),
        "私钥导入命令未注册"
    );
    assert!(
        main.contains("async fn import_private_key")
            && main.contains("spawn_blocking(move || keys::import_for(&link_id))"),
        "私钥导入不能在 Tauri 命令线程里同步打开文件对话框"
    );
    assert!(
        js.contains("data-act=\"import-key\"") && js.contains("readonly"),
        "详情页缺少私钥导入入口或路径仍可手改"
    );
    assert!(cargo.contains("rfd"), "缺少原生文件选择依赖");
}

/// 首页标签必须在渲染时翻译，不能把初始化时的英文固化进 S.tabs。
#[test]
fn home_tab_translates_at_render_time() {
    let root = workspace_root();
    let js = frontend_source(&root);
    assert!(
        js.contains("titleKey: 'nav.home'"),
        "首页标签未保存翻译 key"
    );
    assert!(
        js.contains("I18N.t(t.titleKey || 'nav.home')"),
        "renderTabs 未按当前语言翻译"
    );
    assert!(
        !js.contains("title: I18N.t('nav.home')"),
        "首页标签仍在初始化时固化翻译"
    );
    assert!(!js.contains("rail-lock"), "左下角纯装饰锁未删除");
}

/// 后端用户可见文案必须跟界面语言走，不能只翻译前端。
#[test]
fn backend_user_messages_follow_language() {
    let root = workspace_root();
    let term = term_source(&root);
    let rdp = read(&root, "src-tauri/src/rdp.rs");
    let main = read(&root, "src-tauri/src/main.rs");
    let l10n = read(&root, "src-tauri/src/l10n.rs");
    let zh = read(&root, "src-tauri/locales/zh-CN.json");
    let en = read(&root, "src-tauri/locales/en-US.json");

    assert!(
        l10n.contains("pub fn text") && l10n.contains("set_language"),
        "缺少后端资源化翻译助手"
    );
    assert!(
        term.contains("TermStatus::Connecting => crate::tr!(\"term.connecting\")"),
        "终端状态未走翻译资源"
    );
    assert!(
        en.contains("\"term.connect_failed\"") && en.contains("\"term.ssh_handshake\""),
        "终端错误缺少英文资源"
    );
    assert!(
        rdp.contains("crate::tr!(\"rdp.opening\"") && en.contains("\"rdp.session_switched\""),
        "RDP 返回状态缺少英文资源"
    );
    assert!(
        main.contains("l10n::set_language(&Prefs::load().language)"),
        "启动时未同步后端语言"
    );
    assert!(
        main.contains("l10n::set_language(&prefs.language)")
            && main.contains("l10n::set_language(&language)"),
        "切换语言后后端未同步"
    );
    assert!(
        zh.contains("\"tray.show\"") && en.contains("\"main.bubble_message\""),
        "托盘/气泡文案未进入后端资源文件"
    );
    assert!(
        !l10n.contains("format!(\"") && !l10n.contains("msg("),
        "后端仍在代码里拼双语字符串"
    );
}

#[test]
fn no_runtime_artifacts_committed() {
    // 诊断阶段产生的旁路文件不应留在仓库里
    let root = workspace_root();
    let artifacts = [
        "SimpleRemote-main-start.txt",
        "SimpleRemote-before-setup.txt",
        "SimpleRemote-setup-entry.txt",
        "SimpleRemote-setup.txt",
        "SimpleRemote-setup2.txt",
        "setup2.txt",
    ];
    for name in artifacts {
        assert!(
            !root.join(name).exists(),
            "发现遗留诊断文件 {}，应删除",
            name
        );
    }
    // 项目已完全迁移 Tauri，egui 旧代码与旧截图不再是交付物
    assert!(
        !root.join("legacy-egui").exists(),
        "legacy-egui/ 旧代码应已删除"
    );
    assert!(
        !root.join("assets").join("home.png").exists(),
        "assets/ 旧截图应已删除"
    );
    assert!(
        !root.join("Cargo.lock").exists(),
        "根目录孤立的 Cargo.lock 应已删除"
    );
    assert!(
        !root.join("simpleremote.exe").exists(),
        "改名前的 simpleremote.exe 应已删除"
    );
}

/// 一键测试门禁必须存在，且 Windows 批处理为 CRLF（否则 cmd.exe 截断命令）。
#[test]
fn test_gate_script_exists_and_is_crlf() {
    let root = workspace_root();
    let path = root.join("test.cmd");
    assert!(path.exists(), "缺少 test.cmd 一键测试门禁");
    let cmd = fs::read_to_string(&path).expect("读取 test.cmd 失败");
    assert!(cmd.contains("cargo"), "test.cmd 未运行 cargo test");
    assert!(cmd.contains("node"), "test.cmd 未运行前端逻辑测试");
    assert!(cmd.contains("drag.test.js"), "test.cmd 未运行拖拽集成测试");
    assert!(cmd.contains("keys.test.js"), "test.cmd 未运行按键序列测试");
    assert!(
        cmd.contains("settings.test.js"),
        "test.cmd 未运行光标/字号/打开方式测试"
    );
    assert!(
        cmd.contains("themes.test.js"),
        "test.cmd 未运行配色方案测试"
    );
    assert!(cmd.contains("i18n-lint.js"), "test.cmd 未运行 i18n 门禁");
    assert!(
        root.join("tools/i18n-lint.js").exists(),
        "缺少 tools/i18n-lint.js"
    );
    let ci = read(&root, ".github/workflows/ci.yml");
    assert!(ci.contains("test.cmd"), "CI 未运行 test.cmd 的完整测试门禁");
    assert!(
        cmd.contains("cargo test --locked"),
        "test.cmd 未运行带 --locked 的 Rust 测试"
    );
    let bytes = fs::read(&path).expect("读取 test.cmd 字节失败");
    let crlf = bytes.windows(2).filter(|w| *w == b"\r\n").count();
    let lf = bytes.iter().filter(|&&b| b == b'\n').count();
    assert_eq!(crlf, lf, "test.cmd 必须是 CRLF 换行");
}
