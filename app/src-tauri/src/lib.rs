mod audio;
mod clipboard;
mod config;
mod gemini;
mod history;
mod hotkeys;
mod platform;

use parking_lot::Mutex;
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WindowEvent};
use tokio::sync::oneshot;

use crate::audio::{list_input_devices, AudioDeviceInfo, AudioRecorder};
use crate::config::{config_path, load_config, save_config, AppConfig};
use crate::gemini::GeminiClient;
use crate::history::{HistoryEntry, HistoryStore};
use crate::hotkeys::{validate_hotkeys, GlobalHotkeyManager, HotkeyEvent};
use crate::platform::{detect_platform, PlatformInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControllerMode {
    Idle,
    Starting,
    Recording,
    Processing,
    Finishing,
    Updating,
}

#[derive(Debug, Clone, Serialize)]
struct PillStatePayload {
    state: String, // "hidden" | "recording" | "editing" | "processing" | "error"
    message: String,
}

struct RuntimeState {
    mode: ControllerMode,
    active_is_edit: bool,
    hold_edit_shortcut: Option<bool>,
    target_window: Option<isize>,
    captured_selection: String,
    cancel_processing: Option<oneshot::Sender<()>>,
}

pub struct AppState {
    platform: PlatformInfo,
    config: Mutex<AppConfig>,
    history: Mutex<HistoryStore>,
    recorder: AudioRecorder,
    gemini: GeminiClient,
    runtime: Mutex<RuntimeState>,
    hotkeys: Mutex<Option<GlobalHotkeyManager>>,
    settings_tab: Mutex<String>,
    pill_activity: AtomicU64,
}

impl AppState {
    fn new() -> Self {
        Self {
            platform: detect_platform(),
            config: Mutex::new(load_config()),
            history: Mutex::new(HistoryStore::load_default()),
            recorder: AudioRecorder::new(),
            gemini: GeminiClient::new(),
            runtime: Mutex::new(RuntimeState {
                mode: ControllerMode::Idle,
                active_is_edit: false,
                hold_edit_shortcut: None,
                target_window: None,
                captured_selection: String::new(),
                cancel_processing: None,
            }),
            hotkeys: Mutex::new(None),
            settings_tab: Mutex::new("general".into()),
            pill_activity: AtomicU64::new(0),
        }
    }
}

#[cfg(target_os = "windows")]
fn ensure_single_instance_or_focus() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(
            lp_mutex_attributes: *const core::ffi::c_void,
            b_initial_owner: i32,
            lp_name: *const u16,
        ) -> *mut core::ffi::c_void;
    }

    let name: Vec<u16> = "Local\\VoxTypeSingleInstanceMutex\0"
        .encode_utf16()
        .collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let title: Vec<u16> = "VoxType — Settings & History\0".encode_utf16().collect();
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            return false;
        }
    }
    true
}

#[cfg(not(target_os = "windows"))]
fn ensure_single_instance_or_focus() -> bool {
    true
}

#[cfg(target_os = "windows")]
fn configure_pill_win32_no_activate(pill: &tauri::WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST,
    };
    if let Ok(hwnd) = pill.hwnd() {
        unsafe {
            let ex = GetWindowLongPtrW(hwnd.0 as _, GWL_EXSTYLE);
            SetWindowLongPtrW(
                hwnd.0 as _,
                GWL_EXSTYLE,
                ex | (WS_EX_NOACTIVATE as isize)
                    | (WS_EX_TOOLWINDOW as isize)
                    | (WS_EX_TOPMOST as isize),
            );
        }
    }
}

#[cfg(target_os = "windows")]
fn show_pill_no_activate(pill: &tauri::WebviewWindow, x: i32, y: i32, w: i32, h: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SW_SHOWNOACTIVATE,
    };
    if let Ok(hwnd) = pill.hwnd() {
        unsafe {
            SetWindowPos(hwnd.0 as _, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
            ShowWindow(hwnd.0 as _, SW_SHOWNOACTIVATE);
        }
    } else {
        let _ = pill.set_position(PhysicalPosition::new(x, y));
        let _ = pill.show();
    }
}

fn position_and_show_pill(app: &AppHandle, state_name: &str, message: &str) {
    let app_handle = app.clone();
    let st = state_name.to_string();
    let msg = message.to_string();
    let _ = app.run_on_main_thread(move || {
        if let Some(pill) = app_handle.get_webview_window("pill") {
            let _ = pill.emit(
                "pill-state",
                PillStatePayload {
                    state: st,
                    message: msg,
                },
            );

            if let Ok(Some(monitor)) = pill.primary_monitor() {
                let size = monitor.size();
                let pos = monitor.position();
                let scale = monitor.scale_factor();
                let pill_w = (340.0 * scale) as i32;
                let pill_h = (64.0 * scale) as i32;
                let x = pos.x + (size.width as i32 - pill_w) / 2;
                let y = pos.y + size.height as i32 - pill_h - (54.0 * scale) as i32;

                #[cfg(target_os = "windows")]
                show_pill_no_activate(&pill, x, y, pill_w, pill_h);

                #[cfg(not(target_os = "windows"))]
                {
                    let _ = pill.set_position(PhysicalPosition::new(x, y));
                    let _ = pill.show();
                }
            } else {
                let _ = pill.show();
            }
        }
    });
}

fn hide_pill(app: &AppHandle) {
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(pill) = app_handle.get_webview_window("pill") {
            let _ = pill.emit(
                "pill-state",
                PillStatePayload {
                    state: "hidden".to_string(),
                    message: String::new(),
                },
            );
            let _ = pill.hide();
        }
    });
}

fn open_settings_window(app: &AppHandle, tab: &str) {
    *app.state::<Arc<AppState>>().settings_tab.lock() = tab.to_string();
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        let _ = win.emit("open-tab", tab);
    }
}

fn show_temporary_error(app: &AppHandle, state: &Arc<AppState>, message: &str) {
    let activity = state.pill_activity.fetch_add(1, Ordering::SeqCst) + 1;
    position_and_show_pill(app, "error", message);
    let (app, state) = (app.clone(), state.clone());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(3200)).await;
        let _runtime = state.runtime.lock();
        if state.pill_activity.load(Ordering::SeqCst) == activity {
            hide_pill(&app);
        }
    });
}

fn handle_hotkey_event(app: &AppHandle, event: HotkeyEvent) {
    if std::env::var("VOXTYPE_DEBUG").is_ok() {
        eprintln!("[voxtype] HotkeyEvent: {event:?}");
    }
    let state = app.state::<Arc<AppState>>().inner().clone();
    let trigger_mode = state.config.lock().trigger_mode.clone();

    match event {
        HotkeyEvent::Cancel | HotkeyEvent::LeftAltInterrupted => {
            let mut rt = state.runtime.lock();
            if rt.mode == ControllerMode::Recording
                && (event == HotkeyEvent::Cancel || rt.hold_edit_shortcut == Some(false))
            {
                state.recorder.cancel();
                hide_pill(app);
                rt.mode = ControllerMode::Idle;
                rt.captured_selection.clear();
                rt.hold_edit_shortcut = None;
                rt.target_window = None;
            } else if event == HotkeyEvent::Cancel && rt.mode == ControllerMode::Processing {
                if let Some(cancel) = rt.cancel_processing.take() {
                    let _ = cancel.send(());
                }
                state.pill_activity.fetch_add(1, Ordering::SeqCst);
                hide_pill(app);
                rt.mode = ControllerMode::Idle;
            }
        }
        HotkeyEvent::LeftAltPress => {
            if trigger_mode == "hold" {
                begin_recording(app, state, false, Some(false));
            }
        }
        HotkeyEvent::LeftAltRelease => {
            if trigger_mode == "toggle" {
                toggle_recording(app, state, false);
            } else if state.runtime.lock().hold_edit_shortcut == Some(false) {
                finish_recording(app, state);
            }
        }
        HotkeyEvent::DictatePress => {
            if trigger_mode == "toggle" {
                toggle_recording(app, state, false);
            } else {
                begin_recording(app, state, false, Some(false));
            }
        }
        HotkeyEvent::DictateRelease => {
            if state.runtime.lock().hold_edit_shortcut == Some(false) {
                finish_recording(app, state);
            }
        }
        HotkeyEvent::EditPress => {
            if trigger_mode == "toggle" {
                toggle_recording(app, state, true);
            } else {
                begin_recording(app, state, true, Some(true));
            }
        }
        HotkeyEvent::EditRelease => {
            if state.runtime.lock().hold_edit_shortcut == Some(true) {
                finish_recording(app, state);
            }
        }
    }
}

fn toggle_recording(app: &AppHandle, state: Arc<AppState>, force_edit: bool) {
    let current = state.runtime.lock().mode;
    match current {
        ControllerMode::Idle => begin_recording(app, state, force_edit, None),
        ControllerMode::Recording => finish_recording(app, state),
        ControllerMode::Starting
        | ControllerMode::Processing
        | ControllerMode::Finishing
        | ControllerMode::Updating => {}
    }
}

fn begin_recording(
    app: &AppHandle,
    state: Arc<AppState>,
    force_edit: bool,
    hold_edit_shortcut: Option<bool>,
) {
    {
        let mut rt = state.runtime.lock();
        if rt.mode != ControllerMode::Idle {
            return;
        }
        rt.mode = ControllerMode::Starting;
        state.pill_activity.fetch_add(1, Ordering::SeqCst);
    }

    let cfg = state.config.lock().clone();
    if cfg.resolved_api_key().is_empty() {
        open_settings_window(app, "ai");
        show_temporary_error(app, &state, "Set GEMINI_API_KEY in Settings");
        state.runtime.lock().mode = ControllerMode::Idle;
        return;
    }

    // Pre-warm TLS/HTTP2 connection to Google's API while user is speaking
    state.gemini.prewarm();

    // Check selected text for Speak-to-Edit
    let target_window = clipboard::foreground_window();
    let selected = if hold_edit_shortcut.is_none() && (force_edit || cfg.auto_detect_selection) {
        clipboard::capture_selected_text(&state.platform, target_window)
    } else {
        String::new()
    };

    if hold_edit_shortcut.is_none() && force_edit && selected.trim().is_empty() {
        show_temporary_error(app, &state, "Highlight text first for Voice Edit");
        state.runtime.lock().mode = ControllerMode::Idle;
        return;
    }

    let is_edit = force_edit || !selected.trim().is_empty();
    let app_for_lvl = app.clone();
    let on_level = Arc::new(move |level: f32| {
        if let Some(pill) = app_for_lvl.get_webview_window("pill") {
            let _ = pill.emit("audio-level", level);
        }
    });

    if let Err(err) = state
        .recorder
        .start(cfg.input_device_name.clone(), on_level)
    {
        show_temporary_error(app, &state, &format!("Mic error: {err}"));
        state.runtime.lock().mode = ControllerMode::Idle;
        return;
    }

    {
        let mut rt = state.runtime.lock();
        rt.mode = ControllerMode::Recording;
        rt.active_is_edit = is_edit;
        rt.hold_edit_shortcut = hold_edit_shortcut;
        rt.target_window = target_window;
        rt.captured_selection = selected;
    }

    position_and_show_pill(
        app,
        if is_edit { "editing" } else { "recording" },
        if is_edit { "Voice Edit" } else { "Listening" },
    );
}

fn finish_recording(app: &AppHandle, state: Arc<AppState>) {
    let (mut is_edit, mut selected_source, target_window, hold_edit_shortcut) = {
        let mut rt = state.runtime.lock();
        if rt.mode != ControllerMode::Recording {
            return;
        }
        rt.mode = ControllerMode::Starting;
        let is_edit = rt.active_is_edit;
        let sel = std::mem::take(&mut rt.captured_selection);
        (
            is_edit,
            sel,
            rt.target_window.take(),
            rt.hold_edit_shortcut.take(),
        )
    };

    let (wav_bytes, duration) = state.recorder.stop();
    if wav_bytes.is_empty() || duration < 0.15 {
        let mut rt = state.runtime.lock();
        show_temporary_error(app, &state, "No speech captured. Check your microphone.");
        rt.mode = ControllerMode::Idle;
        return;
    }

    let cfg = state.config.lock().clone();
    if let Some(force_edit) = hold_edit_shortcut {
        if force_edit || cfg.auto_detect_selection {
            selected_source = clipboard::capture_selected_text(&state.platform, target_window);
        }
        if force_edit && selected_source.trim().is_empty() {
            show_temporary_error(app, &state, "Highlight text first for Voice Edit");
            state.runtime.lock().mode = ControllerMode::Idle;
            return;
        }
        is_edit = !selected_source.trim().is_empty();
    }

    let (cancel, mut cancelled) = oneshot::channel();
    let activity = state.pill_activity.load(Ordering::SeqCst);
    {
        let mut rt = state.runtime.lock();
        rt.cancel_processing = Some(cancel);
        rt.mode = ControllerMode::Processing;
        position_and_show_pill(app, "processing", "Transcribing… · Esc to cancel");
    }

    let app_clone = app.clone();
    let state_clone = state.clone();

    tauri::async_runtime::spawn(async move {
        let started = Instant::now();
        let is_current = || state_clone.pill_activity.load(Ordering::SeqCst) == activity;
        let work = async {
            let transcript = state_clone.gemini.transcribe(&cfg, &wav_bytes).await?;
            if transcript.is_empty() {
                return Err("No speech detected. Try speaking closer to the microphone.".into());
            }
            {
                let rt = state_clone.runtime.lock();
                if rt.mode != ControllerMode::Processing || !is_current() {
                    return Err("Canceled.".into());
                }
                let message = if is_edit {
                    "Editing… · Esc to cancel"
                } else {
                    "Polishing… · Esc to cancel"
                };
                position_and_show_pill(&app_clone, "processing", message);
            }
            if is_edit {
                let text = state_clone
                    .gemini
                    .edit_selected_text(&cfg, &selected_source, &transcript)
                    .await?;
                if text.is_empty() {
                    return Err("Gemini returned no replacement text.".into());
                }
                Ok::<_, String>((text, false))
            } else {
                match state_clone.gemini.polish_dictation(&cfg, &transcript).await {
                    Ok(text) if !text.is_empty() => Ok((text, false)),
                    _ => Ok((transcript, true)),
                }
            }
        };
        let res = tokio::select! {
            biased;
            _ = &mut cancelled => return,
            result = work => result,
        };
        let latency_ms = started.elapsed().as_millis() as u64;
        {
            let mut rt = state_clone.runtime.lock();
            if rt.mode != ControllerMode::Processing || !is_current() {
                return;
            }
            rt.cancel_processing.take();
            rt.mode = ControllerMode::Finishing;
        }

        match res {
            Ok((text, unpolished)) => {
                let kind = if is_edit { "edit" } else { "dictate" };
                let tone = if unpolished {
                    "verbatim".into()
                } else {
                    cfg.tone_mode
                };
                position_and_show_pill(&app_clone, "processing", "Pasting…");
                let state_for_paste = state_clone.clone();
                let (pasted, entry) = tauri::async_runtime::spawn_blocking(move || {
                    let pasted = clipboard::paste_text(
                        &state_for_paste.platform,
                        &text,
                        cfg.restore_clipboard,
                        target_window,
                    );
                    let entry = state_for_paste.history.lock().add(
                        text,
                        kind,
                        &tone,
                        selected_source,
                        latency_ms,
                    );
                    (pasted, entry)
                })
                .await
                .unwrap_or_else(|err| (false, Err(err.to_string())));
                let history_saved = match entry {
                    Ok(entry) => {
                        let _ = app_clone.emit("history-updated", &entry);
                        true
                    }
                    Err(err) => {
                        eprintln!("[voxtype] {err}");
                        false
                    }
                };
                match (pasted, history_saved) {
                    (true, true) if unpolished => show_temporary_error(
                        &app_clone,
                        &state_clone,
                        "Pasted the transcript. Polishing was unavailable.",
                    ),
                    (true, true) => hide_pill(&app_clone),
                    (true, false) => show_temporary_error(
                        &app_clone,
                        &state_clone,
                        "Pasted, but couldn’t save History.",
                    ),
                    (false, true) => show_temporary_error(
                        &app_clone,
                        &state_clone,
                        "Couldn’t paste. Open History to copy.",
                    ),
                    (false, false) => show_temporary_error(
                        &app_clone,
                        &state_clone,
                        "Couldn’t paste or save History.",
                    ),
                }
            }
            Err(err) => {
                show_temporary_error(&app_clone, &state_clone, &err);
            }
        }
        state_clone.runtime.lock().mode = ControllerMode::Idle;
    });
}

// ---------------------------------------------------------------------------
// Tauri IPC Commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_platform_info(state: State<'_, Arc<AppState>>) -> PlatformInfo {
    state.platform.clone()
}

#[tauri::command]
fn get_config(state: State<'_, Arc<AppState>>) -> AppConfig {
    state.config.lock().clone()
}

#[tauri::command]
fn get_config_file_path() -> String {
    config_path().to_string_lossy().into_owned()
}

#[tauri::command]
fn get_settings_tab(state: State<'_, Arc<AppState>>) -> String {
    state.settings_tab.lock().clone()
}

#[tauri::command]
fn save_app_config(
    state: State<'_, Arc<AppState>>,
    new_config: AppConfig,
) -> Result<AppConfig, String> {
    let runtime = state.runtime.lock();
    if runtime.mode != ControllerMode::Idle {
        return Err("Finish or cancel dictation before saving settings.".into());
    }
    validate_hotkeys(&new_config.dictate_hotkey, &new_config.edit_hotkey)?;
    save_config(&new_config)?;
    {
        let mut cfg = state.config.lock();
        *cfg = new_config.clone();
    }
    if let Some(hk) = state.hotkeys.lock().as_ref() {
        hk.update_hotkeys(&new_config.dictate_hotkey, &new_config.edit_hotkey);
    }
    Ok(new_config)
}

#[tauri::command]
fn set_hotkey_suspended(state: State<'_, Arc<AppState>>, suspended: bool) -> Result<(), String> {
    let runtime = state.runtime.lock();
    if suspended && runtime.mode != ControllerMode::Idle {
        return Err("Finish or cancel dictation before changing shortcuts.".into());
    }
    if let Some(hk) = state.hotkeys.lock().as_ref() {
        hk.set_suspended(suspended);
    }
    Ok(())
}

#[tauri::command]
fn list_microphones() -> Vec<AudioDeviceInfo> {
    list_input_devices()
}

#[tauri::command]
async fn test_api_key(
    state: State<'_, Arc<AppState>>,
    config_override: AppConfig,
) -> Result<String, String> {
    state.gemini.test_connection(&config_override).await
}

#[tauri::command]
async fn fetch_gemini_models(
    state: State<'_, Arc<AppState>>,
    config_override: AppConfig,
) -> Result<Vec<String>, String> {
    state.gemini.list_available_models(&config_override).await
}

#[tauri::command]
fn preview_pill(app: AppHandle) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    let activity = {
        let runtime = state.runtime.lock();
        if runtime.mode != ControllerMode::Idle {
            return;
        }
        state.pill_activity.fetch_add(1, Ordering::SeqCst) + 1
    };
    tauri::async_runtime::spawn(async move {
        let update = |name, message| {
            let _runtime = state.runtime.lock();
            if state.pill_activity.load(Ordering::SeqCst) == activity {
                position_and_show_pill(&app, name, message);
            }
        };
        update("recording", "Listening");
        for i in 0..16 {
            if state.pill_activity.load(Ordering::SeqCst) != activity {
                return;
            }
            let lvl = 0.25 + 0.65 * ((i as f32 * 0.6).sin().abs());
            if let Some(pill) = app.get_webview_window("pill") {
                let _ = pill.emit("audio-level", lvl);
            }
            tokio::time::sleep(std::time::Duration::from_millis(85)).await;
        }
        update("processing", "Polishing...");
        tokio::time::sleep(std::time::Duration::from_millis(900)).await;
        let _runtime = state.runtime.lock();
        if state.pill_activity.load(Ordering::SeqCst) == activity {
            hide_pill(&app);
        }
    });
}

#[tauri::command]
fn get_history(state: State<'_, Arc<AppState>>, query: String) -> Vec<HistoryEntry> {
    state.history.lock().list(&query)
}

#[tauri::command]
fn delete_history_entry(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    state.history.lock().delete(&id)
}

#[tauri::command]
fn clear_history(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.history.lock().clear()
}

#[tauri::command]
fn copy_text(state: State<'_, Arc<AppState>>, text: String) -> bool {
    clipboard::set_clipboard_text(&state.platform, &text)
}

#[cfg(target_os = "windows")]
async fn fetch_app_update(app: &AppHandle) -> Result<Option<tauri_plugin_updater::Update>, String> {
    use tauri_plugin_updater::{Error, UpdaterExt};

    let updater = app
        .updater_builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|err| format!("Updates are unavailable. {err}"))?;
    updater.check().await.map_err(|err| match err {
        Error::ReleaseNotFound => {
            "Couldn’t load a published update from GitHub. Try again later.".into()
        }
        _ => format!("Couldn’t check for updates. {err}"),
    })
}

#[tauri::command]
async fn check_app_update(app: AppHandle) -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        Ok(fetch_app_update(&app).await?.map(|update| update.version))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        Err("In-app updates are available on Windows.".into())
    }
}

#[tauri::command]
async fn install_app_update(app: AppHandle, version: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let state = app.state::<Arc<AppState>>();
        {
            let mut runtime = state.runtime.lock();
            if runtime.mode != ControllerMode::Idle {
                return Err("Finish or cancel dictation before installing the update.".into());
            }
            runtime.mode = ControllerMode::Updating;
        }
        let result = async {
            let mut update = fetch_app_update(&app)
                .await?
                .filter(|update| update.version == version)
                .ok_or_else(|| {
                    "The available version changed. Check for updates again.".to_string()
                })?;
            update.timeout = Some(std::time::Duration::from_secs(180));
            // The Windows installer exits the current process after successful launch.
            update
                .download_and_install(|_, _| {}, || {})
                .await
                .map_err(|err| format!("Couldn’t install the update. {err}"))
        }
        .await;
        state.runtime.lock().mode = ControllerMode::Idle;
        result
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, version);
        Err("In-app updates are available on Windows.".into())
    }
}

// ---------------------------------------------------------------------------
// Application Bootstrap
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if !ensure_single_instance_or_focus() {
        return;
    }

    let app_state = Arc::new(AppState::new());

    let builder = tauri::Builder::default();
    #[cfg(target_os = "windows")]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    let context = tauri::generate_context!();
    #[cfg(target_os = "windows")]
    let context = {
        let mut context = context;
        if let Some(settings) = context
            .config_mut()
            .app
            .windows
            .iter_mut()
            .find(|window| window.label == "main")
        {
            settings.decorations = false;
        }
        context
    };

    builder
        .manage(app_state.clone())
        .invoke_handler(tauri::generate_handler![
            get_platform_info,
            get_config,
            get_config_file_path,
            get_settings_tab,
            save_app_config,
            set_hotkey_suspended,
            list_microphones,
            test_api_key,
            fetch_gemini_models,
            preview_pill,
            get_history,
            delete_history_entry,
            clear_history,
            copy_text,
            check_app_update,
            install_app_update,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Configure Floating Pill window transparency & Win32 non-activating style
            if let Some(pill) = app.get_webview_window("pill") {
                let _ = pill.set_background_color(Some(Color(0, 0, 0, 0)));
                #[cfg(target_os = "windows")]
                configure_pill_win32_no_activate(&pill);
            }

            // Build System Tray
            let dictate_item =
                MenuItem::with_id(app, "dictate", "Start / Stop Dictation", true, None::<&str>)?;
            let edit_item = MenuItem::with_id(
                app,
                "voice_edit",
                "Speak-to-Edit Selected Text",
                true,
                None::<&str>,
            )?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let settings_item =
                MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
            let history_item =
                MenuItem::with_id(app, "history", "Transcription History…", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit VoxType", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &dictate_item,
                    &edit_item,
                    &sep1,
                    &settings_item,
                    &history_item,
                    &sep2,
                    &quit_item,
                ],
            )?;

            let tray_state = app_state.clone();
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("VoxType — AI Voice Dictation")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "dictate" => toggle_recording(app, tray_state.clone(), false),
                    "voice_edit" => toggle_recording(app, tray_state.clone(), true),
                    "settings" => open_settings_window(app, "general"),
                    "history" => open_settings_window(app, "history"),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        open_settings_window(tray.app_handle(), "general");
                    }
                })
                .build(app)?;

            // Hide Settings window to tray instead of exiting when X is clicked
            if let Some(main_win) = app.get_webview_window("main") {
                let win_clone = main_win.clone();
                main_win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
            }

            // Start native global hotkey hook
            let (dictate_hk, edit_hk, needs_key) = {
                let cfg = app_state.config.lock();
                (
                    cfg.dictate_hotkey.clone(),
                    cfg.edit_hotkey.clone(),
                    cfg.resolved_api_key().is_empty(),
                )
            };

            let hk_handle = handle.clone();
            let hk_manager = GlobalHotkeyManager::start(&dictate_hk, &edit_hk, move |ev| {
                handle_hotkey_event(&hk_handle, ev);
            });
            *app_state.hotkeys.lock() = Some(hk_manager);

            // Show Settings window on launch (unless --background is passed)
            let start_hidden = std::env::args().any(|a| a == "--background");
            if needs_key {
                open_settings_window(&handle, "ai");
            } else if !start_hidden {
                open_settings_window(&handle, "general");
            }

            Ok(())
        })
        .run(context)
        .expect("error while running VoxType");
}
