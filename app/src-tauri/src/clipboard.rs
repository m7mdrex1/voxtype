use std::thread;
use std::time::Duration;
#[cfg(target_os = "windows")]
use std::time::Instant;
#[cfg(not(target_os = "windows"))]
use uuid::Uuid;

use crate::platform::PlatformInfo;

#[cfg(target_os = "windows")]
pub const VOXTYPE_CLIPBOARD_INPUT: usize = 0x5654_4342;

pub fn get_clipboard_text(platform: &PlatformInfo) -> String {
    #[cfg(target_os = "linux")]
    if platform.display_server == "wayland" && platform.has_wl_clipboard {
        if let Ok(out) = std::process::Command::new("wl-paste").output() {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout).into_owned();
            }
        }
    }

    let _ = platform;
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.get_text())
        .unwrap_or_default()
}

pub fn set_clipboard_text(platform: &PlatformInfo, text: &str) -> bool {
    #[cfg(target_os = "linux")]
    if platform.display_server == "wayland" && platform.has_wl_clipboard {
        use std::io::Write;
        if let Ok(mut child) = std::process::Command::new("wl-copy")
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if child.wait().map(|s| s.success()).unwrap_or(false) {
                return true;
            }
        }
    }

    let _ = platform;
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text.to_string()))
        .is_ok()
}

/// Wait briefly for physical Shift/Alt/Ctrl keys from the user's hotkey to lift so
/// simulated Ctrl+C / Ctrl+V never collides into Ctrl+Shift+C (DevTools) or Ctrl+Shift+V.
#[cfg(target_os = "windows")]
fn wait_for_modifiers_released(max_wait_ms: u64) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };

    let deadline = Instant::now() + Duration::from_millis(max_wait_ms);
    while Instant::now() < deadline {
        let down = unsafe {
            (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_LWIN as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_RWIN as i32) as u16 & 0x8000) != 0
        };
        if !down {
            return true;
        }
        thread::sleep(Duration::from_millis(12));
    }
    false
}

#[cfg(not(target_os = "windows"))]
fn wait_for_modifiers_released(_max_wait_ms: u64) -> bool {
    true
}

pub fn foreground_window() -> Option<isize> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        let hwnd = unsafe { GetForegroundWindow() };
        (!hwnd.is_null()).then_some(hwnd as isize)
    }
    #[cfg(not(target_os = "windows"))]
    None
}

#[cfg(target_os = "windows")]
fn send_native_edit_command(ch: char) -> Option<bool> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetGUIThreadInfo, GetWindowLongW, SendMessageTimeoutW, ES_READONLY,
        GUITHREADINFO, GWL_STYLE, SMTO_ABORTIFHUNG, SMTO_ERRORONEXIT, WM_COPY, WM_PASTE,
    };

    let mut info: GUITHREADINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    let mut name = [0; 128];
    let length = unsafe {
        if GetGUIThreadInfo(0, &mut info) == 0 || info.hwndFocus.is_null() {
            return None;
        }
        GetClassNameW(info.hwndFocus, name.as_mut_ptr(), name.len() as i32)
    };
    let name = String::from_utf16_lossy(&name[..length.max(0) as usize]).to_ascii_lowercase();
    if name != "edit" && !name.starts_with("richedit") && !name.starts_with("windowsforms10.edit.")
    {
        return None;
    }
    let message = if ch.eq_ignore_ascii_case(&'c') {
        WM_COPY
    } else {
        let style = unsafe { GetWindowLongW(info.hwndFocus, GWL_STYLE) };
        if style & ES_READONLY != 0 {
            return Some(false);
        }
        WM_PASTE
    };
    let mut result = 0;
    Some(unsafe {
        SendMessageTimeoutW(
            info.hwndFocus,
            message,
            0,
            0,
            SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
            150,
            &mut result,
        ) != 0
    })
}

#[cfg(target_os = "windows")]
fn send_ctrl_key_native(vk_char: u16) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_LCONTROL,
    };

    let make_key = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: VOXTYPE_CLIPBOARD_INPUT,
            },
        },
    };

    let inputs = [
        make_key(VK_LCONTROL, false),
        make_key(vk_char, false),
        make_key(vk_char, true),
        make_key(VK_LCONTROL, true),
    ];

    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        ) == inputs.len() as u32
    }
}

fn send_shortcut(platform: &PlatformInfo, ch: char) -> bool {
    #[cfg(target_os = "windows")]
    {
        let _ = platform;
        let vk = ch.to_ascii_uppercase() as u16;
        send_native_edit_command(ch).unwrap_or_else(|| send_ctrl_key_native(vk))
    }

    #[cfg(target_os = "linux")]
    {
        let key_str = ch.to_ascii_lowercase().to_string();
        if platform.display_server == "wayland" {
            if platform.has_wtype {
                if std::process::Command::new("wtype")
                    .args(["-M", "ctrl", "-k", &key_str, "-m", "ctrl"])
                    .status()
                    .is_ok_and(|status| status.success())
                {
                    return true;
                }
            }
            if platform.has_ydotool {
                let code = if ch.eq_ignore_ascii_case(&'c') {
                    "46"
                } else {
                    "47"
                };
                return std::process::Command::new("ydotool")
                    .args([
                        "key",
                        "29:1",
                        &format!("{code}:1"),
                        &format!("{code}:0"),
                        "29:0",
                    ])
                    .status()
                    .is_ok_and(|status| status.success());
            }
        }
        if platform.has_xdotool {
            return std::process::Command::new("xdotool")
                .args(["key", "--clearmodifiers", &format!("ctrl+{key_str}")])
                .status()
                .is_ok_and(|status| status.success());
        }
        false
    }

    #[cfg(target_os = "macos")]
    {
        let _ = platform;
        let script = format!(
            "tell application \"System Events\" to keystroke \"{}\" using command down",
            ch.to_ascii_lowercase()
        );
        std::process::Command::new("osascript")
            .args(["-e", &script])
            .status()
            .is_ok_and(|status| status.success())
    }
}

#[cfg(target_os = "windows")]
pub fn capture_selected_text(platform: &PlatformInfo, target: Option<isize>) -> String {
    use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;

    if !wait_for_modifiers_released(450) || target.is_none() || foreground_window() != target {
        return String::new();
    }
    let before = unsafe { GetClipboardSequenceNumber() };
    let previous = get_clipboard_text(platform);
    if !send_shortcut(platform, 'c') {
        return String::new();
    }
    let deadline = Instant::now() + Duration::from_millis(120);
    while Instant::now() < deadline {
        let after = unsafe { GetClipboardSequenceNumber() };
        if after != before {
            let copied = get_clipboard_text(platform);
            if !previous.is_empty() && after == unsafe { GetClipboardSequenceNumber() } {
                set_clipboard_text(platform, &previous);
            }
            return copied;
        }
        thread::sleep(Duration::from_millis(12));
    }
    String::new()
}

/// Captures highlighted text on platforms without a clipboard sequence counter.
#[cfg(not(target_os = "windows"))]
pub fn capture_selected_text(platform: &PlatformInfo, _target: Option<isize>) -> String {
    let previous = get_clipboard_text(platform);
    let sentinel = format!("__VOXTYPE_SEL_{}__", Uuid::new_v4().simple());
    if !set_clipboard_text(platform, &sentinel) {
        return String::new();
    }

    if !send_shortcut(platform, 'c') {
        set_clipboard_text(platform, &previous);
        return String::new();
    }
    thread::sleep(Duration::from_millis(75));

    let copied = get_clipboard_text(platform);
    set_clipboard_text(platform, &previous);

    if copied.is_empty() || copied == sentinel {
        String::new()
    } else {
        copied
    }
}

/// Pastes text at the active cursor position and optionally restores the prior clipboard.
pub fn paste_text(
    platform: &PlatformInfo,
    text: &str,
    restore_clipboard: bool,
    target: Option<isize>,
) -> bool {
    if text.is_empty() {
        return false;
    }

    if !wait_for_modifiers_released(450) || foreground_window() != target {
        return false;
    }

    let previous = if restore_clipboard {
        get_clipboard_text(platform)
    } else {
        String::new()
    };

    if !set_clipboard_text(platform, text) {
        return false;
    }

    thread::sleep(Duration::from_millis(25));
    let pasted = foreground_window() == target && send_shortcut(platform, 'v');

    if restore_clipboard {
        thread::sleep(Duration::from_millis(150));
        if get_clipboard_text(platform) == text {
            set_clipboard_text(platform, &previous);
        }
    }

    pasted
}
