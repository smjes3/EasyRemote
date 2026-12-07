//! EasyRemote —— Tauri 后端。
//! 前端是原生 HTML/CSS/JS，所有系统能力（DPAPI、注册表、凭据、RDP、SSH/Telnet）在这里。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod balloon;
mod cred;
mod dpapi;
mod events;
mod keys;
mod known_hosts;
mod l10n;
mod model;
mod rdp;
mod store;
mod term;
mod webview2;
mod winreg;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use model::{DetachedSpec, Link, PuttySetting, RdpSetting, StoreData};
use store::Prefs;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};

type Sessions = Arc<Mutex<HashMap<String, term::Terminal>>>;
static SESSIONS: OnceLock<Sessions> = OnceLock::new();
/// 解锁后的 AES 密钥与盐，供保存时使用；None 表示用 DPAPI。
static UNLOCKED_KEY: OnceLock<Mutex<Option<(store::Key, String)>>> = OnceLock::new();
/// --detach 子进程启动时读到的会话参数（主进程为 None）。
static DETACHED: OnceLock<Option<DetachedSpec>> = OnceLock::new();

fn sessions() -> &'static Sessions {
    SESSIONS.get_or_init(|| Arc::new(Mutex::new(HashMap::new())))
}

#[derive(serde::Serialize)]
struct AppState {
    data: StoreData,
    prefs: Prefs,
    locked: bool,
    error: Option<String>,
    detached: Option<DetachedSpec>,
}

#[tauri::command]
fn get_state() -> AppState {
    let prefs = Prefs::load();
    match store::load_data(None) {
        store::LoadResult::Plain(data)
        | store::LoadResult::LegacyPlain(data)
        | store::LoadResult::LegacyKdf(data) => AppState {
            data,
            prefs,
            locked: false,
            error: None,
            detached: None,
        },
        store::LoadResult::NeedPassword | store::LoadResult::BadPassword => AppState {
            data: StoreData::with_system_defaults(),
            prefs,
            locked: true,
            error: None,
            detached: None,
        },
        store::LoadResult::Fresh => AppState {
            data: StoreData::with_system_defaults(),
            prefs,
            locked: false,
            error: None,
            detached: None,
        },
        store::LoadResult::Failed(e) => AppState {
            data: StoreData::with_system_defaults(),
            prefs,
            locked: true,
            error: Some(e),
            detached: None,
        },
    }
}

#[tauri::command]
fn unlock(password: String) -> Result<AppState, String> {
    let prefs = Prefs::load();
    let salt = prefs.kdf_salt.clone().unwrap_or_default();
    let _key = store::key_from_password(&password, &salt)
        .ok_or_else(|| crate::tr!("main.invalid_salt"))?;
    match store::load_data(Some(&password)) {
        store::LoadResult::Plain(data)
        | store::LoadResult::LegacyPlain(data)
        | store::LoadResult::LegacyKdf(data) => {
            // 旧 KDF / 旧明文：换 PBKDF2 新盐重写一次
            let new_salt = store::new_salt();
            let new_key = store::key_from_password(&password, &new_salt)
                .ok_or_else(|| crate::tr!("main.derive_failed"))?;
            store::save_data(&data, Some(&new_key), &new_salt)?;
            let mut p = prefs;
            p.kdf_salt = Some(new_salt);
            p.has_password = true;
            p.save();
            *UNLOCKED_KEY
                .get_or_init(|| Mutex::new(None))
                .lock()
                .unwrap() = Some((new_key, p.kdf_salt.clone().unwrap_or_default()));
            Ok(AppState {
                data,
                prefs: p,
                locked: false,
                error: None,
                detached: None,
            })
        }
        store::LoadResult::BadPassword => Err(crate::tr!("main.bad_password")),
        store::LoadResult::Failed(e) => Err(e),
        _ => Err(crate::tr!("main.read_failed")),
    }
}

#[tauri::command]
fn save_state(data: StoreData, prefs: Prefs) -> Result<(), String> {
    l10n::set_language(&prefs.language);
    prefs.save();
    let guard = UNLOCKED_KEY.get_or_init(|| Mutex::new(None));
    let held = guard.lock().unwrap();
    match held.as_ref() {
        Some((key, salt)) => store::save_data(&data, Some(key), salt),
        None => store::save_data(&data, None, ""),
    }
}

/// 设置/更换自定义密码：用前端已解锁的数据重新加密，避免要求重新输入旧密码。
#[tauri::command]
fn set_password(password: String, data: StoreData) -> Result<(), String> {
    if password.trim().is_empty() {
        return Err(crate::tr!("main.empty_password"));
    }
    let salt = store::new_salt();
    let key = store::key_from_password(&password, &salt)
        .ok_or_else(|| crate::tr!("main.derive_key_failed"))?;
    store::save_data(&data, Some(&key), &salt)?;
    let mut prefs = Prefs::load();
    prefs.has_password = true;
    prefs.kdf_salt = Some(salt.clone());
    prefs.save();
    *UNLOCKED_KEY
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap() = Some((key, salt));
    Ok(())
}

/// 取消自定义密码：数据退回 DPAPI 加密。
#[tauri::command]
fn clear_password(data: StoreData) -> Result<(), String> {
    store::save_data(&data, None, "")?;
    let mut prefs = Prefs::load();
    prefs.has_password = false;
    prefs.kdf_salt = None;
    prefs.save();
    if let Some(mut guard) = UNLOCKED_KEY.get_or_init(|| Mutex::new(None)).lock().ok() {
        *guard = None;
    }
    Ok(())
}

/// 应用数据目录（供设置页显示）。
#[tauri::command]
fn data_dir() -> String {
    store::data_dir().to_string_lossy().into_owned()
}

/// 选择 SSH 私钥并复制到受管目录；返回空路径表示用户取消。
/// 文件对话框和 ACL 设置都在阻塞线程执行，避免卡住 WebView 主线程。
#[tauri::command]
async fn import_private_key(link_id: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || keys::import_for(&link_id))
        .await
        .map_err(|e| crate::tr!("keys.task_failed", error = e))?
}

/// 以独立窗口打开 SSH/Telnet 会话：参数写进 DPAPI 临时文件，派生子进程读取后删除。
#[tauri::command]
fn terminal_detach(link: Link, setting: PuttySetting) -> Result<(), String> {
    let mut spec = DetachedSpec {
        link,
        setting: setting.clone(),
    };
    // 子进程的前端直接用 link.putty 建会话，先把本次设置并进去。
    spec.link.putty = setting;
    let text = serde_json::to_vec(&spec).map_err(|e| e.to_string())?;
    let blob = dpapi::protect(&text).ok_or_else(|| crate::tr!("main.dpapi_failed"))?;
    let path = store::data_dir().join(format!("detach-{}.bin", model::new_id()));
    store::atomic_write(&path, &blob).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe)
        .arg("--detach")
        .arg(&path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn rdp_launch(link: Link, setting: RdpSetting) -> Result<String, String> {
    rdp::launch(&link, &setting)
}

/// 托盘右键菜单（语言跟随设置）。
fn build_tray_menu(app: &tauri::AppHandle, language: &str) -> tauri::Result<Menu<tauri::Wry>> {
    l10n::set_language(language);
    let show_label = crate::tr!("tray.show");
    let quit_label = crate::tr!("tray.quit");
    let show = MenuItem::new(app, &show_label, true, None::<&str>)?;
    let quit = MenuItem::new(app, &quit_label, true, None::<&str>)?;
    Menu::with_items(app, &[&show, &quit])
}

/// 设置页切换语言后刷新托盘菜单，不必重启。
#[tauri::command]
fn refresh_tray_language(
    app: tauri::AppHandle,
    tray: tauri::State<'_, tauri::tray::TrayIcon>,
    language: String,
) -> Result<(), String> {
    // 立即写回语言，关闭窗口时托盘气泡/菜单才能读到新值；前端的 markDirty 稍后还会保存其他偏好。
    let mut prefs = Prefs::load();
    if prefs.language != language {
        prefs.language = language.clone();
        prefs.save();
    }
    l10n::set_language(&language);
    let menu = build_tray_menu(&app, &language).map_err(|e| e.to_string())?;
    tray.set_menu(Some(menu)).map_err(|e| e.to_string())
}

#[tauri::command]
fn bootup_state() -> bool {
    crate::winreg::value_exists(
        crate::winreg::Root::CurrentUser,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        "EasyRemote",
    )
}

#[tauri::command]
fn set_bootup(enable: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let run = r"Software\Microsoft\Windows\CurrentVersion\Run";
    // 升级后清掉旧版自启项，避免重复启动
    let _ = crate::winreg::delete_value(crate::winreg::Root::CurrentUser, run, "SimpleRemoteRust");
    if enable {
        crate::winreg::write_string(
            crate::winreg::Root::CurrentUser,
            run,
            "EasyRemote",
            &exe.display().to_string(),
        )
    } else {
        crate::winreg::delete_value(crate::winreg::Root::CurrentUser, run, "EasyRemote")
    }
}

#[tauri::command]
fn host_keys() -> Vec<(String, String)> {
    known_hosts::entries()
}

#[tauri::command]
fn forget_host(host: String) {
    known_hosts::forget(&host);
}

#[tauri::command]
fn forget_all_hosts() {
    known_hosts::forget_all();
}

#[tauri::command]
fn terminal_open(
    link: Link,
    setting: PuttySetting,
    cols: u16,
    rows: u16,
) -> Result<String, String> {
    let id = model::new_id();
    let sid = id.clone();
    let wake: term::Wake = Arc::new(move || {
        events::terminal(&sid, "", "", "");
    });
    let t = term::Terminal::connect_with(&link, &setting, cols, rows, wake);
    sessions().lock().unwrap().insert(id.clone(), t);
    // 轻量轮询：有更新才 emit（文本量小，30Hz 足够）
    let poll_id = id.clone();
    std::thread::spawn(move || {
        let mut last_rev = u64::MAX;
        let mut last_status = String::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(33));
            let guard = sessions().lock().unwrap();
            let Some(t) = guard.get(&poll_id) else { break };
            let rev = t.revision();
            let state = t.state();
            let status = state.text();
            let kind = state.kind();
            let changed = rev != last_rev || status != last_status;
            let screen = if changed { Some(t.screen_text()) } else { None };
            drop(guard);
            if changed {
                last_rev = rev;
                last_status = status.clone();
                events::terminal(&poll_id, screen.as_deref().unwrap_or(""), &status, kind);
            }
        }
    });
    Ok(id)
}

/// 前端可能在 terminal-update 事件之后才拿到 session id（认证失败可能发生在
/// terminal_open 返回前几毫秒），因此额外提供一次主动快照，避免错误状态被吞掉。
#[tauri::command]
fn terminal_snapshot(id: String) -> Result<term::Snapshot, String> {
    let guard = sessions().lock().unwrap();
    let t = guard
        .get(&id)
        .ok_or_else(|| crate::tr!("term.session_not_found"))?;
    Ok(t.snapshot())
}

#[tauri::command]
fn terminal_send(id: String, data: Vec<u8>) {
    if let Some(t) = sessions().lock().unwrap().get(&id) {
        t.send(data);
    }
}

#[tauri::command]
fn terminal_resize(id: String, cols: u16, rows: u16) {
    if let Some(t) = sessions().lock().unwrap().get_mut(&id) {
        t.resize(cols, rows);
    }
}

#[tauri::command]
fn terminal_close(id: String) {
    sessions().lock().unwrap().remove(&id);
}

#[tauri::command]
fn app_log(text: String) {
    events::log(&text);
}

/// 前端自查：把页面启动信息写进应用日志，便于无界面干扰地验证 WebView 是否正常。
#[tauri::command]
fn frontend_probe(text: String) {
    events::log(&format!("FRONTEND {}", text));
}

fn main() {
    // WebView2 缺失时 Tauri 无法创建窗口；先给出明确的安装提示，避免“无窗口闪退”。
    if !webview2::ensure_runtime() {
        std::process::exit(1);
    }

    // --detach 子进程是独立会话：不参与官方单实例插件，也不抢主窗口焦点。
    let args: Vec<String> = std::env::args().collect();
    let detached = args.iter().any(|a| a == "--detach");
    let spec = if detached {
        let mut found = None;
        if let Some(pos) = args.iter().position(|a| a == "--detach") {
            if let Some(path) = args.get(pos + 1) {
                let p = std::path::PathBuf::from(path);
                if let Ok(blob) = std::fs::read(&p) {
                    if let Some(text) = dpapi::unprotect(&blob) {
                        found = serde_json::from_slice::<DetachedSpec>(&text).ok();
                    }
                }
                // 一次性参数：读完即删，避免连接密码长期留在磁盘上
                let _ = std::fs::remove_file(&p);
            }
        }
        found
    } else {
        None
    };
    let _ = DETACHED.set(spec);

    let mut builder = tauri::Builder::default();
    if !detached {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }));
    }

    builder
        .setup(|app| {
            events::init(app.handle().clone());
            l10n::set_language(&Prefs::load().language);
            // 启动时清理 7 天前的临时 .rdp（含主机与用户名）
            rdp::cleanup_stale_rdp();
            if let Some(window) = app.get_webview_window("main") {
                if let Some(spec) = DETACHED.get().and_then(|s| s.as_ref()) {
                    let _ = window.set_title(&spec.link.display_title());
                }
                let hide_on_close = window.clone();
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if Prefs::load().minimize_to_tray {
                            api.prevent_close();
                            // 取消关闭后必须主动隐藏；否则窗口只是“关不掉”却还留在屏幕上。
                            // 隐藏后前端不再收到事件，托盘图标负责恢复。
                            let _ = hide_on_close.hide();
                            // 旧版关闭到托盘时会弹一个 Windows 通知区域气泡，这里复刻。
                            // 必须复用 Tauri 托盘图标自己的 hWnd/uID，不能临时 NIM_ADD
                            // 第二个图标，否则托盘里会短暂出现两个 EasyRemote。
                            let title = crate::tr!("main.bubble_title");
                            let message = crate::tr!("main.bubble_message");
                            if let Some(tray) = app_handle.try_state::<tauri::tray::TrayIcon>() {
                                let _ = tray.with_inner_tray_icon(move |inner| {
                                    balloon::show(inner.window_handle() as isize, &title, &message);
                                });
                            }
                        }
                    }
                });
            }

            // 系统托盘：左键恢复，右键菜单“显示 / 退出”
            let menu = build_tray_menu(app.handle(), &Prefs::load().language)?;
            let icon = app.default_window_icon().cloned().unwrap();
            let tray = TrayIconBuilder::new()
                .icon(icon)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(w) = tray.app_handle().get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            app.manage(tray);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            unlock,
            save_state,
            set_password,
            clear_password,
            data_dir,
            import_private_key,
            refresh_tray_language,
            terminal_detach,
            rdp_launch,
            bootup_state,
            set_bootup,
            host_keys,
            forget_host,
            forget_all_hosts,
            terminal_open,
            terminal_snapshot,
            terminal_send,
            terminal_resize,
            terminal_close,
            app_log,
            frontend_probe
        ])
        .run(tauri::generate_context!())
        .expect("Tauri 启动失败");
}
