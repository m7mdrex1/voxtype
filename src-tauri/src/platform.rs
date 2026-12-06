use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
use std::env;
#[cfg(unix)]
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformInfo {
    pub os_kind: String,
    pub display_server: String,
    pub summary: String,
    pub has_wl_clipboard: bool,
    pub has_wtype: bool,
    pub has_ydotool: bool,
    pub has_xclip: bool,
    pub has_xdotool: bool,
    pub missing_linux_tools: Vec<String>,
}

#[cfg(target_os = "linux")]
fn which_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn detect_platform() -> PlatformInfo {
    #[cfg(target_os = "windows")]
    {
        PlatformInfo {
            os_kind: "windows".into(),
            display_server: "win32".into(),
            summary: "Windows (Native Win32)".into(),
            has_wl_clipboard: false,
            has_wtype: false,
            has_ydotool: false,
            has_xclip: false,
            has_xdotool: false,
            missing_linux_tools: vec![],
        }
    }

    #[cfg(target_os = "linux")]
    {
        let session = env::var("XDG_SESSION_TYPE")
            .unwrap_or_default()
            .to_lowercase();
        let wayland_env = env::var("WAYLAND_DISPLAY").unwrap_or_default();
        let x11_env = env::var("DISPLAY").unwrap_or_default();

        let display_server = if session == "wayland" || !wayland_env.is_empty() {
            "wayland"
        } else if session == "x11" || !x11_env.is_empty() {
            "x11"
        } else {
            "unknown"
        };

        let has_wl_clipboard = which_exists("wl-copy") && which_exists("wl-paste");
        let has_wtype = which_exists("wtype");
        let has_ydotool = which_exists("ydotool");
        let has_xclip = which_exists("xclip") || which_exists("xsel");
        let has_xdotool = which_exists("xdotool");

        let mut missing = Vec::new();
        if display_server == "wayland" {
            if !has_wl_clipboard {
                missing.push("wl-clipboard (wl-copy / wl-paste)".into());
            }
            if !has_wtype && !has_ydotool {
                missing.push("wtype or ydotool".into());
            }
        } else if display_server == "x11" {
            if !has_xclip {
                missing.push("xclip or xsel".into());
            }
            if !has_xdotool {
                missing.push("xdotool".into());
            }
        }

        PlatformInfo {
            os_kind: "linux".into(),
            display_server: display_server.into(),
            summary: format!("Linux ({})", display_server),
            has_wl_clipboard,
            has_wtype,
            has_ydotool,
            has_xclip,
            has_xdotool,
            missing_linux_tools: missing,
        }
    }

    #[cfg(target_os = "macos")]
    {
        PlatformInfo {
            os_kind: "macos".into(),
            display_server: "cocoa".into(),
            summary: "macOS (Cocoa)".into(),
            has_wl_clipboard: false,
            has_wtype: false,
            has_ydotool: false,
            has_xclip: false,
            has_xdotool: false,
            missing_linux_tools: vec![],
        }
    }
}
