mod audio;
mod commands;
mod location;
mod prayer_engine;
mod prayer_state;
mod scheduler;

use commands::{
    AppState, clear_prayer, detect_location, get_active_prayer, get_cities_list,
    get_current_location, get_next_prayer_info, get_prayer_times, get_remaining,
    load_initial_state, set_detected_location, set_manual_city, start_prayer,
};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

const MONITOR_PREFIX: &str = "prayer-lock-monitor-";

/// هل طُبّق القفل الكامل على النوافذ؟
static LOCK_ENFORCED: AtomicBool = AtomicBool::new(false);
/// حارس إعادة الدخول: يمنع استدعاءً متداخلاً (حدث نافذة ← تطبيق قفل ← حدث نافذة ...).
static ENFORCING: AtomicBool = AtomicBool::new(false);
/// آخر مرة حاولنا فيها إعادة التركيز (للتهدئة).
static LAST_FOCUS_FIX_MS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize)]
pub struct PrayerStartedPayload {
    pub name: String,
    pub test_mode: bool,
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// على Wayland كثير من عمليات النوافذ تفشل أو تُتجاهل؛ نسجّل فقط ولا نكسر التطبيق.
fn log_step<T, E: std::fmt::Display>(what: &str, result: Result<T, E>) {
    if let Err(e) = result {
        eprintln!("lock: {} failed (ignored): {}", what, e);
    }
}

struct EnforceGuard;

impl EnforceGuard {
    fn acquire() -> Option<Self> {
        ENFORCING
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| EnforceGuard)
    }
}

impl Drop for EnforceGuard {
    fn drop(&mut self) {
        ENFORCING.store(false, Ordering::SeqCst);
    }
}

/// حل مؤقت موثق لـ Wayland (انظر README):
/// - GDK_BACKEND=x11 (عبر XWayland) كي تعمل مواضع النوافذ وAlways-on-Top والتركيز.
///   للتعطيل: PRAYER_NATIVE_WAYLAND=1 أو اضبط GDK_BACKEND بنفسك.
/// - WEBKIT_DISABLE_COMPOSITING_MODE=1 عند PRAYER_SAFE_RENDER=1 (للشاشة البيضاء).
#[cfg(target_os = "linux")]
fn configure_linux_env() {
    let is_wayland = std::env::var("XDG_SESSION_TYPE")
        .map(|v| v.eq_ignore_ascii_case("wayland"))
        .unwrap_or(false)
        || std::env::var_os("WAYLAND_DISPLAY").is_some();

    // set_var غير آمنة في edition 2024؛ نستدعيها هنا قبل إنشاء أي خيط.
    if is_wayland
        && std::env::var_os("GDK_BACKEND").is_none()
        && std::env::var_os("PRAYER_NATIVE_WAYLAND").is_none()
    {
        unsafe { std::env::set_var("GDK_BACKEND", "x11") };
    }

    if std::env::var_os("PRAYER_SAFE_RENDER").is_some()
        && std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none()
    {
        unsafe { std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1") };
    }
}

#[cfg(not(target_os = "linux"))]
fn configure_linux_env() {}

pub(crate) fn is_lock_active(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };

    state
        .prayer
        .lock()
        .ok()
        .and_then(|guard| guard.is_active().ok())
        .unwrap_or(false)
}

fn lock_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    log_step("main.set_decorations", window.set_decorations(false));
    log_step("main.set_fullscreen", window.set_fullscreen(true));
    log_step("main.set_always_on_top", window.set_always_on_top(true));
    log_step("main.set_resizable", window.set_resizable(false));
    log_step("main.set_skip_taskbar", window.set_skip_taskbar(true));
    log_step("main.show", window.show());
    log_step("main.set_focus", window.set_focus());
}

fn unlock_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    log_step("main.set_fullscreen(false)", window.set_fullscreen(false));
    log_step("main.set_always_on_top(false)", window.set_always_on_top(false));
    log_step("main.set_decorations(true)", window.set_decorations(true));
    log_step("main.set_resizable(true)", window.set_resizable(true));
    log_step("main.set_skip_taskbar(false)", window.set_skip_taskbar(false));
}

/// ينشئ نافذة الشاشة رقم index إن لم توجد ويضبطها. الفشل الوحيد المُرجَع هو فشل الإنشاء.
fn apply_monitor_window(
    app: &AppHandle,
    index: usize,
    monitor: &tauri::Monitor,
    show_window: bool,
) -> Result<(), String> {
    let label = format!("{}{}", MONITOR_PREFIX, index);

    let window = match app.get_webview_window(&label) {
        Some(window) => window,
        None => tauri::WebviewWindowBuilder::new(
            app,
            label.as_str(),
            tauri::WebviewUrl::App("index.html".into()),
        )
        .title("وقت الصلاة")
        .decorations(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(true)
        .visible(false)
        .build()
        .map_err(|e| e.to_string())?,
    };

    log_step("monitor.set_decorations", window.set_decorations(false));
    log_step("monitor.set_always_on_top", window.set_always_on_top(true));
    log_step("monitor.set_resizable", window.set_resizable(false));
    log_step("monitor.set_skip_taskbar", window.set_skip_taskbar(true));
    log_step(
        "monitor.set_position",
        window.set_position(tauri::Position::Physical(*monitor.position())),
    );
    log_step(
        "monitor.set_size",
        window.set_size(tauri::Size::Physical(*monitor.size())),
    );

    if show_window {
        log_step("monitor.show", window.show());
    }

    Ok(())
}

fn prepare_monitor_windows(app: &AppHandle) -> Result<(), String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;

    for (index, monitor) in monitors.iter().enumerate() {
        if let Err(e) = apply_monitor_window(app, index, monitor, false) {
            eprintln!("lock: prepare monitor {} failed: {}", index, e);
        }
    }

    Ok(())
}

/// تطبيق القفل الكامل (الإنشاء + الأبعاد + الإظهار). يُستدعى عند بدء القفل
/// وعند الاستعادة وكل ~5 ثوانٍ من الـ watchdog (لالتقاط توصيل شاشة جديدة).
/// محمي من إعادة الدخول.
pub(crate) fn enforce_lock_windows(app: &AppHandle) -> Result<(), String> {
    let Some(_guard) = EnforceGuard::acquire() else {
        return Ok(());
    };

    lock_main_window(app);

    let monitors = app.available_monitors().map_err(|e| e.to_string())?;

    for (index, monitor) in monitors.iter().enumerate() {
        if let Err(e) = apply_monitor_window(app, index, monitor, true) {
            eprintln!("lock: monitor {} failed: {}", index, e);
        }
    }

    LOCK_ENFORCED.store(true, Ordering::SeqCst);
    Ok(())
}

/// إعادة تركيز خفيفة ومهدّأة: لا تفعل شيئاً إذا كانت أي نافذة من نوافذنا
/// عليها التركيز (هذا ما يكسر حلقة Focused(false) ↔ set_focus بين النوافذ).
fn refocus_if_needed(app: &AppHandle, min_interval_ms: u64) {
    let any_focused = app
        .webview_windows()
        .values()
        .any(|w| w.is_focused().unwrap_or(false));

    if any_focused {
        return;
    }

    let now = now_ms();
    let last = LAST_FOCUS_FIX_MS.load(Ordering::SeqCst);

    if now.saturating_sub(last) < min_interval_ms {
        return;
    }

    LAST_FOCUS_FIX_MS.store(now, Ordering::SeqCst);

    if let Some(window) = app.get_webview_window("main") {
        log_step("refocus.set_always_on_top", window.set_always_on_top(true));
        log_step("refocus.set_focus", window.set_focus());
    }
}

/// فحص خفيف (كل 250ms) بدون إعادة إنشاء/تحجيم: إظهار، إلغاء التصغير، ملء الشاشة، تركيز.
fn reassert_lock_windows(app: &AppHandle) {
    let Some(_guard) = EnforceGuard::acquire() else {
        return;
    };

    for (label, window) in app.webview_windows() {
        if label != "main" && !label.starts_with(MONITOR_PREFIX) {
            continue;
        }

        if window.is_minimized().unwrap_or(false) {
            log_step("reassert.unminimize", window.unminimize());
        }

        if !window.is_visible().unwrap_or(true) {
            log_step("reassert.show", window.show());
        }

        if label == "main" && !window.is_fullscreen().unwrap_or(true) {
            log_step("reassert.fullscreen", window.set_fullscreen(true));
        }
    }

    drop(_guard);
    refocus_if_needed(app, 1000);
}

pub(crate) fn release_lock_windows(app: &AppHandle) -> Result<(), String> {
    if !LOCK_ENFORCED.swap(false, Ordering::SeqCst) {
        return Ok(());
    }

    unlock_main_window(app);

    for (label, window) in app.webview_windows() {
        if label.starts_with(MONITOR_PREFIX) {
            let _ = window.hide();
        }
    }

    Ok(())
}

/// تفعيل قفل صلاة لمدة 15 دقيقة:
/// 1. حفظ الحالة أولاً.
/// 2. تفعيل النوافذ فوق الشاشات.
/// 3. إرسال حدث فتح الشاشة.
///
/// الصوت يُشغَّل في scheduler داخل thread مستقل.
pub(crate) fn activate_prayer_lock(
    app: &AppHandle,
    prayer_name: Option<String>,
    test_mode: bool,
) -> Result<i64, String> {
    let remaining = {
        let state = app.state::<AppState>();
        let mut guard = state.prayer.lock().map_err(|e| e.to_string())?;

        if !guard.is_active().unwrap_or(false) {
            guard
                .start_prayer(prayer_name.clone(), test_mode)
                .map_err(|e| e.to_string())?;

            let path = state.state_path.clone();
            guard.save(&path).map_err(|e| e.to_string())?;
        } else if guard.prayer_name.is_none() {
            guard.prayer_name = prayer_name.clone();

            let path = state.state_path.clone();
            guard.save(&path).map_err(|e| e.to_string())?;
        }

        guard.remaining_seconds().map_err(|e| e.to_string())?
    };

    // فشل النوافذ لا يلغي القفل المحفوظ ولا الحدث.
    if let Err(e) = enforce_lock_windows(app) {
        eprintln!("lock: enforce failed: {}", e);
    }

    let payload = PrayerStartedPayload {
        name: prayer_name.unwrap_or_else(|| "صلاة".to_string()),
        test_mode,
    };

    let _ = app.emit("prayer_started", payload);

    Ok(remaining)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    configure_linux_env();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let handle = app.handle().clone();

            let prayer = load_initial_state(&handle);

            let state_path = commands::state_path(&handle)
                .unwrap_or_else(|_| std::path::PathBuf::from("prayer_state.json"));

            let loc_path = commands::location_path(&handle)
                .unwrap_or_else(|_| std::path::PathBuf::from("location.json"));

            let saved_loc = location::load_user_location(&loc_path);

            app.manage(AppState {
                prayer: Mutex::new(prayer),
                state_path,
                location: Mutex::new(saved_loc),
                location_path: loc_path,
            });

            let _ = prepare_monitor_windows(&handle);

            // استعادة القفل بعد إعادة التشغيل إن كان ما زال فعالاً.
            if is_lock_active(&handle) {
                let _ = enforce_lock_windows(&handle);
            }

            let adhan_path = handle
                .path()
                .app_data_dir()
                .map(|d| d.join("adhan.mp3"))
                .unwrap_or_else(|_| std::path::PathBuf::from("adhan.mp3"));

            scheduler::spawn_scheduler(handle.clone(), adhan_path);

            // Watchdog كل 250ms: فحص خفيف؛ وكل 20 دورة (~5s) تطبيق كامل
            // لالتقاط تغيّر الشاشات بدون وميض.
            let watchdog_handle = handle.clone();

            thread::spawn(move || {
                let mut tick: u64 = 0;

                loop {
                    if is_lock_active(&watchdog_handle) {
                        if !LOCK_ENFORCED.load(Ordering::SeqCst) || tick % 20 == 0 {
                            let _ = enforce_lock_windows(&watchdog_handle);
                        } else {
                            reassert_lock_windows(&watchdog_handle);
                        }
                    } else {
                        let _ = release_lock_windows(&watchdog_handle);
                    }

                    tick = tick.wrapping_add(1);
                    thread::sleep(Duration::from_millis(250));
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle();

            if !is_lock_active(app) {
                return;
            }

            match event {
                // منع الإغلاق فقط؛ لا نستدعي enforce هنا.
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                }
                // لا نستدعي enforce (كانت تسبب حلقة): نعيد التركيز فقط
                // إن لم تكن أي نافذة لنا مركَّزة، وبتهدئة 500ms.
                tauri::WindowEvent::Focused(false) => {
                    refocus_if_needed(app, 500);
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            get_remaining,
            get_active_prayer,
            start_prayer,
            clear_prayer,
            get_next_prayer_info,
            get_prayer_times,
            get_cities_list,
            detect_location,
            set_detected_location,
            get_current_location,
            set_manual_city
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
