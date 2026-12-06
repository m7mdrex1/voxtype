use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

use crate::platform::PlatformInfo;

pub fn get_clipboard_text(platform: &PlatformInfo) -> String {
    #[cfg(target_os = "linux")]
    if platform.display_server == "wayland" && platform.has_wl_clipboard {
        if let Ok(out) = std::process::Command::new("wl-paste")
            .arg("--no-newline")
            .output()
        {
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
pub fn wait_for_modifiers_released(max_wait_ms: u64) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
    };

    let deadline = Instant::now() + Duration::from_millis(max_wait_ms);
    while Instant::now() < deadline {
        let down = unsafe {
            (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0
        };
        if !down {
            return;
        }
        thread::sleep(Duration::from_millis(12));
    }
}

#[cfg(not(target_os = "windows"))]
pub fn wait_for_modifiers_released(_max_wait_ms: u64) {}

#[cfg(target_os = "windows")]
fn send_ctrl_key_native(vk_char: u16) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL,
        VK_LMENU, VK_LSHIFT, VK_MENU, VK_RMENU, VK_RSHIFT, VK_SHIFT,
    };

    wait_for_modifiers_released(180);

    let make_key = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };

    let inputs = [
        make_key(VK_SHIFT, true),
        make_key(VK_LSHIFT, true),
        make_key(VK_RSHIFT, true),
        make_key(VK_MENU, true),
        make_key(VK_LMENU, true),
        make_key(VK_RMENU, true),
        make_key(VK_CONTROL, false),
        make_key(vk_char, false),
        make_key(vk_char, true),
        make_key(VK_CONTROL, true),
    ];

    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

fn send_shortcut(platform: &PlatformInfo, ch: char) {
    #[cfg(target_os = "windows")]
    {
        let _ = platform;
        let vk = ch.to_ascii_uppercase() as u16;
        send_ctrl_key_native(vk);
    }

    #[cfg(target_os = "linux")]
    {
        let key_str = ch.to_ascii_lowercase().to_string();
        if platform.display_server == "wayland" {
            if platform.has_wtype {
                let _ = std::process::Command::new("wtype")
                    .args(["-M", "ctrl", "-k", &key_str, "-m", "ctrl"])
                    .status();
                return;
            }
            if platform.has_ydotool {
                let code = if ch.eq_ignore_ascii_case(&'c') {
                    "46"
                } else {
                    "47"
                };
                let _ = std::process::Command::new("ydotool")
                    .args([
                        "key",
                        "29:1",
                        &format!("{code}:1"),
                        &format!("{code}:0"),
                        "29:0",
                    ])
                    .status();
                return;
            }
        }
        if platform.has_xdotool {
            let _ = std::process::Command::new("xdotool")
                .args(["key", "--clearmodifiers", &format!("ctrl+{key_str}")])
                .status();
        }
    }

    #[cfg(target_os = "macos")]
    {
        let _ = platform;
        let script = format!(
            "tell application \"System Events\" to keystroke \"{}\" using command down",
            ch.to_ascii_lowercase()
        );
        let _ = std::process::Command::new("osascript")
            .args(["-e", &script])
            .status();
    }
}

/// Captures currently highlighted text in the active window using a unique sentinel,
/// restoring the user's original clipboard immediately afterward.
pub fn capture_selected_text(platform: &PlatformInfo) -> String {
    let previous = get_clipboard_text(platform);
    let sentinel = format!("__VOXTYPE_SEL_{}__", Uuid::new_v4().simple());
    if !set_clipboard_text(platform, &sentinel) {
        return String::new();
    }

    send_shortcut(platform, 'c');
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
pub fn paste_text(platform: &PlatformInfo, text: &str, restore_clipboard: bool) -> bool {
    if text.is_empty() {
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
    send_shortcut(platform, 'v');

    if restore_clipboard {
        thread::sleep(Duration::from_millis(150));
        set_clipboard_text(platform, &previous);
    }

    true
}
