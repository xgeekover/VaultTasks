//! Tauri 셸: 위젯 창, 트레이, 볼트 감시, 마감 알림 루프, 화면에서 부르는 명령.
//! 할 일 읽기·쓰기·알림 계산은 모두 `vaulttasks-core` 에 있다. 이 앱은 네트워크를 쓰지 않는다.

mod sent;
mod settings;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use chrono::{Local, NaiveDate, NaiveTime};
use vaulttasks_core::{
    NewTask, Priority, RecurrenceOutcome, ScanOptions, Scanner, Task, VaultSpec, edit, obsidian, remind,
    util::{parse_date, parse_hm},
};
use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};
use serde::Serialize;
use settings::{AppSettings, Store};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, UserAttentionType, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct VaultStatus {
    name: String,
    root: String,
    ok: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    tasks: Vec<Task>,
    vaults: Vec<VaultStatus>,
    files: usize,
    errors: Vec<String>,
    /// 마지막으로 훑은 시각 (로컬, ISO)
    scanned_at: String,
    millis: u64,
    seq: u64,
}

struct AppState {
    store: Store,
    scanner: Mutex<Scanner>,
    snapshot: Mutex<Snapshot>,
    sent: Mutex<sent::SentLog>,
    watcher: Mutex<Option<Debouncer<RecommendedWatcher>>>,
    /// 화면이 정한 실제 언어 ("ko" | "en"): 알림·트레이 글자에 쓴다
    lang: Mutex<String>,
    /// 파일 쓰기를 한 번에 하나씩: 빠르게 두 번 누를 때 같은 파일을 동시에 고쳐 한쪽 변경을 잃지 않게 한다.
    write_lock: Mutex<()>,
}

fn state(app: &AppHandle) -> State<'_, AppState> {
    app.state::<AppState>()
}

fn lang(app: &AppHandle) -> String {
    state(app).lang.lock().map(|l| l.clone()).unwrap_or_else(|_| "ko".into())
}

// ───────────────────────────── 스캔 ─────────────────────────────

fn scan_options(s: &AppSettings) -> ScanOptions {
    ScanOptions {
        global_filter: (!s.global_filter.is_empty()).then(|| s.global_filter.clone()),
        exclude: s.exclude.clone(),
    }
}

/// 볼트를 다시 훑고 화면에 알린다. 바뀐 파일만 다시 읽으므로 자주 불러도 된다.
fn rescan(app: &AppHandle) -> Snapshot {
    let st = state(app);
    let s = st.store.settings();
    let specs: Vec<VaultSpec> = s.vaults.iter().map(VaultSpec::new).collect();
    // 스캐너 잠금을 스냅샷 교체까지 쥐고 있어야, 먼저 시작한 스캔이 나중 결과를 덮어쓰지 않는다.
    let Ok(mut scanner) = st.scanner.lock() else { return Snapshot::default() };
    let r = scanner.scan(&specs, &scan_options(&s));
    let snap = {
        let mut g = st.snapshot.lock().unwrap_or_else(|e| e.into_inner());
        *g = Snapshot {
            tasks: r.tasks,
            vaults: specs
                .iter()
                .map(|v| VaultStatus { name: v.name.clone(), root: v.root.display().to_string(), ok: v.root.is_dir() })
                .collect(),
            files: r.files,
            errors: r.errors,
            scanned_at: Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
            millis: r.millis,
            seq: g.seq + 1,
        };
        g.clone()
    };
    drop(scanner);
    let _ = app.emit("tasks-changed", snap.seq);
    snap
}

/// 볼트 폴더를 감시한다. `.md` 파일이 바뀌면 0.5초 모았다가 다시 훑는다.
fn restart_watcher(app: &AppHandle) {
    let st = state(app);
    let s = st.store.settings();
    let handle = app.clone();
    let debouncer = new_debouncer(Duration::from_millis(500), move |res: DebounceEventResult| {
        let changed = match res {
            Ok(DebouncedEventBatch::Events(events)) => {
                events.iter().any(|e| e.path.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")))
            }
            // 놓친 이벤트가 있으면 전체를 다시 훑는다.
            Ok(DebouncedEventBatch::Rescan) => true,
            Ok(_) => false,
            Err(_) => false,
        };
        if changed {
            rescan(&handle);
        }
    });
    let mut debouncer = match debouncer {
        Ok(d) => d,
        Err(e) => {
            eprintln!("파일 감시를 시작하지 못함: {e}");
            return;
        }
    };
    for v in &s.vaults {
        let p = Path::new(v);
        if p.is_dir()
            && let Err(e) = debouncer.watcher().watch(p, RecursiveMode::Recursive) {
                eprintln!("{v} 감시 실패: {e}");
            }
    }
    if let Ok(mut w) = st.watcher.lock() {
        *w = Some(debouncer);
    }
}

// ───────────────────────────── 알림 ─────────────────────────────

fn check_reminders(app: &AppHandle) {
    let st = state(app);
    let s = st.store.settings();
    if !s.reminders.enabled {
        return;
    }
    let now = Local::now().naive_local();
    let tasks = st.snapshot.lock().map(|g| g.tasks.clone()).unwrap_or_default();
    let alerts = {
        let Ok(mut sent) = st.sent.lock() else { return };
        let alerts = remind::pending(&tasks, now, &s.reminders, |k| sent.contains(k));
        if alerts.is_empty() {
            return;
        }
        for a in &alerts {
            sent.insert(&a.key, now);
        }
        sent.save();
        alerts
    };
    let lang = lang(app);
    if alerts.len() > 3 {
        let (t, b) = remind::summary(&alerts, &lang);
        notify(app, &t, &b);
    } else {
        for a in &alerts {
            let (t, b) = remind::message(a, &lang);
            notify(app, &t, &b);
        }
    }
    let _ = app.emit("reminder", &alerts);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.request_user_attention(Some(UserAttentionType::Informational));
    }
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        eprintln!("알림 실패: {e}");
    }
}

// ───────────────────────────── 창·트레이 ─────────────────────────────

fn apply_window(app: &AppHandle, s: &AppSettings) {
    let Some(w) = app.get_webview_window("main") else { return };
    let (top, bottom) = match s.window_level.as_str() {
        "top" => (true, false),
        "bottom" => (false, true),
        _ => (false, false),
    };
    // 둘 다 켜지는 순간이 없게 끄는 쪽을 먼저 한다
    if !top {
        let _ = w.set_always_on_top(false);
    }
    if !bottom {
        let _ = w.set_always_on_bottom(false);
    }
    if top {
        let _ = w.set_always_on_top(true);
    }
    if bottom {
        let _ = w.set_always_on_bottom(true);
    }
    let _ = w.set_skip_taskbar(s.skip_taskbar);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            show_main(app);
        }
    }
}

fn tray_text(lang: &str, key: &str) -> &'static str {
    let en = lang == "en";
    match key {
        "toggle" => if en { "Show / Hide" } else { "보이기 / 숨기기" },
        "add" => if en { "New task…" } else { "새 할 일…" },
        "refresh" => if en { "Refresh" } else { "새로고침" },
        "pin" => if en { "Always on top" } else { "항상 위에" },
        "settings" => if en { "Settings" } else { "설정" },
        _ => if en { "Quit VaultTasks" } else { "VaultTasks 종료" },
    }
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let l = lang(app);
    let s = state(app).store.settings();
    let toggle = MenuItem::with_id(app, "toggle", tray_text(&l, "toggle"), true, None::<&str>)?;
    let add = MenuItem::with_id(app, "add", tray_text(&l, "add"), true, None::<&str>)?;
    let refresh = MenuItem::with_id(app, "refresh", tray_text(&l, "refresh"), true, None::<&str>)?;
    let pin = CheckMenuItem::with_id(app, "pin", tray_text(&l, "pin"), true, s.window_level == "top", None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", tray_text(&l, "settings"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tray_text(&l, "quit"), true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&toggle, &add, &refresh, &sep1, &pin, &settings, &sep2, &quit])
}

fn update_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), build_tray_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_tray_menu(app)?;
    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("VaultTasks")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "toggle" => toggle_main(app),
            "add" => {
                show_main(app);
                let _ = app.emit("open-add", ());
            }
            "refresh" => {
                let h = app.clone();
                std::thread::spawn(move || {
                    rescan(&h);
                });
            }
            "pin" => {
                let st = state(app);
                let mut s = st.store.settings();
                s.window_level = if s.window_level == "top" { "normal".into() } else { "top".into() };
                if let Ok(saved) = st.store.save(s) {
                    apply_window(app, &saved);
                    let _ = app.emit("settings-changed", &saved);
                }
                update_tray(app);
            }
            "settings" => {
                show_main(app);
                let _ = app.emit("open-settings", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                toggle_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

// ───────────────────────────── 명령 ─────────────────────────────

/// 블로킹 작업(파일 읽기·쓰기)을 화면 스레드 밖에서
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| format!("작업 실행 중 오류: {e}"))?
}

#[tauri::command]
fn get_settings(st: State<'_, AppState>) -> AppSettings {
    st.store.settings()
}

#[tauri::command]
async fn save_settings(app: AppHandle, settings: AppSettings) -> CmdResult<AppSettings> {
    blocking(move || {
        let st = state(&app);
        let before = st.store.settings();
        let saved = st.store.save(settings).map_err(err)?;
        apply_window(&app, &saved);
        if before.autostart != saved.autostart {
            let al = app.autolaunch();
            let r = if saved.autostart { al.enable() } else { al.disable() };
            if let Err(e) = r {
                eprintln!("자동 시작 설정 실패: {e}");
            }
        }
        if before.vaults != saved.vaults || before.exclude != saved.exclude || before.global_filter != saved.global_filter {
            restart_watcher(&app);
            rescan(&app);
        }
        if before.window_level != saved.window_level {
            update_tray(&app);
        }
        Ok(saved)
    })
    .await
}

/// 화면이 정한 언어를 알려 준다 (알림·트레이 글자용)
#[tauri::command]
fn set_ui_language(app: AppHandle, lang: String) {
    let l = if lang.starts_with("en") { "en" } else { "ko" };
    let changed = {
        let st = state(&app);
        let mut g = st.lang.lock().unwrap_or_else(|e| e.into_inner());
        let c = *g != l;
        *g = l.to_string();
        c
    };
    if changed {
        update_tray(&app);
    }
}

#[tauri::command]
fn get_snapshot(st: State<'_, AppState>) -> Snapshot {
    st.snapshot.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
async fn refresh(app: AppHandle) -> CmdResult<Snapshot> {
    blocking(move || Ok(rescan(&app))).await
}

/// 화면에 보이는 할 일을 찾아 (파일 절대 경로, 할 일) 로
fn find_task(app: &AppHandle, id: &str) -> CmdResult<(PathBuf, Task)> {
    let st = state(app);
    let g = st.snapshot.lock().map_err(err)?;
    let t = g.tasks.iter().find(|t| t.id == id).cloned().ok_or("할 일을 찾지 못했습니다. 새로고침 후 다시 시도하세요.")?;
    let root = g.vaults.get(t.vault).map(|v| PathBuf::from(&v.root)).ok_or("볼트를 찾지 못했습니다.")?;
    Ok((root.join(&t.path), t))
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

#[tauri::command]
async fn toggle_task(app: AppHandle, id: String, done: bool) -> CmdResult<RecurrenceOutcome> {
    blocking(move || {
        let st = state(&app);
        let _w = st.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let (path, t) = find_task(&app, &id)?;
        let opts = state(&app).store.settings().write;
        let out = edit::toggle_in_file(&path, t.line, &t.raw, done, today(), opts).map_err(err)?;
        rescan(&app);
        Ok(out)
    })
    .await
}

#[tauri::command]
async fn set_due(app: AppHandle, id: String, date: Option<String>, time: Option<String>) -> CmdResult<()> {
    blocking(move || {
        let st = state(&app);
        let _w = st.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let (path, t) = find_task(&app, &id)?;
        let due = match date.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
            Some(d) => {
                let d = parse_date(d).ok_or("날짜 형식이 올바르지 않습니다.")?;
                let tm: Option<NaiveTime> = time.as_deref().and_then(parse_hm);
                Some((d, tm))
            }
            None => None,
        };
        let opts = state(&app).store.settings().write;
        edit::set_due_in_file(&path, t.line, &t.raw, due, opts).map_err(err)?;
        rescan(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn update_task(app: AppHandle, id: String, text: Option<String>, priority: Option<Priority>) -> CmdResult<()> {
    blocking(move || {
        let st = state(&app);
        let _w = st.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let (path, t) = find_task(&app, &id)?;
        // 글이 그대로면 줄을 다시 짜지 않는다 (필드 위치를 건드리지 않게)
        let text = text.filter(|x| x.trim() != t.text.trim());
        let priority = priority.filter(|p| *p != t.priority);
        if text.is_none() && priority.is_none() {
            return Ok(());
        }
        let s = st.store.settings();
        let gf = (!s.global_filter.is_empty()).then_some(s.global_filter.as_str());
        edit::update_in_file(&path, t.line, &t.raw, text.as_deref(), priority, gf, s.write).map_err(err)?;
        rescan(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn delete_task(app: AppHandle, id: String) -> CmdResult<()> {
    blocking(move || {
        let st = state(&app);
        let _w = st.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let (path, t) = find_task(&app, &id)?;
        edit::delete_in_file(&path, t.line, &t.raw).map_err(err)?;
        rescan(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn add_task(app: AppHandle, task: NewTask) -> CmdResult<String> {
    blocking(move || {
        let st = state(&app);
        let _w = st.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let s = st.store.settings();
        let root = s.vaults.get(s.inbox_vault).or(s.vaults.first()).ok_or("먼저 설정에서 볼트 폴더를 추가하세요.")?;
        let root = PathBuf::from(root);
        if !root.is_dir() {
            return Err(format!("볼트 폴더를 찾을 수 없습니다: {}", root.display()));
        }
        let mut task = task;
        if s.add_created_date {
            task.created = Some(today());
        }
        if task.due.is_none() {
            task.due_time = None;
        }
        let gf = (!s.global_filter.is_empty()).then_some(s.global_filter.as_str());
        let line = edit::build_task_line(&task, s.write.default_style, gf).map_err(err)?;
        let path = edit::resolve_in_vault(&root, &s.inbox_path, today()).map_err(err)?;
        edit::append_line(&path, &line).map_err(err)?;
        rescan(&app);
        Ok(path.strip_prefix(&root).unwrap_or(&path).display().to_string())
    })
    .await
}

#[tauri::command]
fn open_task(app: AppHandle, id: String) -> CmdResult<()> {
    let (_, t) = find_task(&app, &id)?;
    let name = {
        let st = state(&app);
        let g = st.snapshot.lock().map_err(err)?;
        g.vaults.get(t.vault).map(|v| v.name.clone()).unwrap_or_default()
    };
    app.opener().open_url(obsidian::open_uri(&name, &t.path), None::<&str>).map_err(err)
}

/// 설치된 Obsidian 이 기억하는 볼트 폴더 (있는 것만)
#[tauri::command]
fn detect_vaults(app: AppHandle) -> Vec<String> {
    let (Ok(config), Ok(home)) = (app.path().config_dir(), app.path().home_dir()) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for c in obsidian::config_candidates(&config, &home) {
        if let Ok(json) = std::fs::read_to_string(&c) {
            for p in obsidian::vaults_from_config(&json) {
                let s = p.display().to_string();
                if p.is_dir() && !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    out
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> CmdResult<Option<String>> {
    blocking(move || {
        Ok(app.dialog().file().blocking_pick_folder().and_then(|f| f.into_path().ok()).map(|p| p.display().to_string()))
    })
    .await
}

#[tauri::command]
fn test_notification(app: AppHandle) {
    let (t, b) = if lang(&app) == "en" {
        ("VaultTasks · Test", "Notifications are working.")
    } else {
        ("VaultTasks · 테스트", "알림이 이렇게 표시됩니다.")
    };
    notify(&app, t, b);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    os: String,
    settings_path: String,
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        os: std::env::consts::OS.into(),
        settings_path: state(&app).store.path().display().to_string(),
    }
}

/// 앱에 들어간 오픈소스 패키지 목록과 라이선스 전문 (빌드 전에 scripts/gen-licenses.mjs 가 만든다)
#[tauri::command]
fn third_party_licenses() -> &'static str {
    include_str!("../../licenses/third-party.json")
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

// ───────────────────────────── 시작 ─────────────────────────────

pub fn run() {
    use tauri_plugin_window_state::StateFlags;

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| show_main(app)))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let store = Store::load(&handle)?;
            let sent = sent::SentLog::load(app.path().app_data_dir()?.join("reminders-sent.json"));
            app.manage(AppState {
                store,
                scanner: Mutex::new(Scanner::new()),
                snapshot: Mutex::new(Snapshot::default()),
                sent: Mutex::new(sent),
                watcher: Mutex::new(None),
                lang: Mutex::new("ko".into()),
                write_lock: Mutex::new(()),
            });
            let s = state(&handle).store.settings();
            apply_window(&handle, &s);
            if let Err(e) = setup_tray(&handle) {
                eprintln!("트레이 아이콘을 만들지 못함: {e}");
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
            }
            // 첫 스캔 → 감시 → 알림 루프. 2분마다 다시 훑어 감시가 놓친 변화(네트워크 드라이브 등)도 잡는다.
            std::thread::spawn(move || {
                rescan(&handle);
                restart_watcher(&handle);
                // 화면이 언어를 알려 줄 틈을 준다
                std::thread::sleep(Duration::from_secs(3));
                let mut ticks: u32 = 0;
                loop {
                    check_reminders(&handle);
                    std::thread::sleep(Duration::from_secs(20));
                    ticks = ticks.wrapping_add(1);
                    if ticks.is_multiple_of(6) {
                        rescan(&handle);
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                if state(app).store.settings().close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            set_ui_language,
            get_snapshot,
            refresh,
            toggle_task,
            set_due,
            update_task,
            delete_task,
            add_task,
            open_task,
            detect_vaults,
            pick_folder,
            test_notification,
            app_info,
            third_party_licenses,
            hide_window,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("VaultTasks 실행 실패");
}
