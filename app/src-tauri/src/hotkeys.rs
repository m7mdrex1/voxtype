use parking_lot::Mutex;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    DictatePress,
    DictateRelease,
    EditPress,
    EditRelease,
    LeftAltPress,
    LeftAltRelease,
    LeftAltInterrupted,
    Cancel,
}

pub fn parse_hotkey(combo: &str) -> HashSet<String> {
    combo
        .split('+')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .map(|s| match s.as_str() {
            "control" => "ctrl".to_string(),
            "win" | "super" | "meta" => "cmd".to_string(),
            "return" => "enter".to_string(),
            "escape" => "esc".to_string(),
            other => other.to_string(),
        })
        .collect()
}

pub fn validate_hotkeys(dictate: &str, edit: &str) -> Result<(), String> {
    let dictate = parse_hotkey(dictate);
    let edit = parse_hotkey(edit);
    for (keys, allow_left_alt) in [(&dictate, true), (&edit, false)] {
        if allow_left_alt && keys.len() == 1 && keys.contains("left_alt") {
            continue;
        }
        let (mods, main): (Vec<_>, Vec<_>) = keys
            .iter()
            .map(String::as_str)
            .partition(|key| matches!(*key, "ctrl" | "alt" | "shift" | "cmd"));
        let [key] = main.as_slice() else {
            return Err("Each shortcut needs one supported key.".into());
        };
        let function_key = key
            .strip_prefix('f')
            .is_some_and(|n| matches!(n.parse::<u8>(), Ok(1..=12)));
        let supported = key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric()
            || matches!(*key, "space" | "enter" | "tab" | "backspace" | "delete")
            || function_key;
        if !supported || (mods.is_empty() && !function_key) {
            return Err("Use a modifier plus a supported key, or F1–F12.".into());
        }
    }
    if dictate == edit {
        return Err("Dictation and Voice Edit need different shortcuts.".into());
    }
    Ok(())
}

struct HookState {
    dictate_keys: HashSet<String>,
    edit_keys: HashSet<String>,
    pressed: HashSet<String>,
    dictate_active: bool,
    edit_active: bool,
    left_alt_solo: bool,
    callback: Arc<dyn Fn(HotkeyEvent) + Send + Sync>,
}

impl HookState {
    fn contains_combo(&self, keys: &HashSet<String>) -> bool {
        keys.iter().all(|key| {
            self.pressed.contains(key) || (key == "alt" && self.pressed.contains("left_alt"))
        })
    }

    fn matches_combo(&self, keys: &HashSet<String>) -> bool {
        let both_alts = self.pressed.contains("alt") && self.pressed.contains("left_alt");
        !keys.is_empty()
            && keys.len() == self.pressed.len() - usize::from(both_alts)
            && self.contains_combo(keys)
    }
}

pub struct GlobalHotkeyManager {
    state: Arc<Mutex<HookState>>,
    suspended: Arc<AtomicBool>,
}

impl GlobalHotkeyManager {
    pub fn start<F>(dictate_hotkey: &str, edit_hotkey: &str, callback: F) -> Self
    where
        F: Fn(HotkeyEvent) + Send + Sync + 'static,
    {
        // Dispatch hotkey callbacks on a dedicated worker thread so the OS keyboard hook
        // returns immediately (< 10 microseconds) and never blocks or gets unhooked by Windows.
        let (ev_tx, ev_rx) = std::sync::mpsc::channel::<HotkeyEvent>();
        let cb_arc: Arc<dyn Fn(HotkeyEvent) + Send + Sync> = Arc::new(callback);
        std::thread::Builder::new()
            .name("voxtype-hotkey-dispatch".into())
            .spawn(move || {
                while let Ok(ev) = ev_rx.recv() {
                    cb_arc(ev);
                }
            })
            .expect("failed to spawn hotkey dispatch thread");

        let state = Arc::new(Mutex::new(HookState {
            dictate_keys: parse_hotkey(dictate_hotkey),
            edit_keys: parse_hotkey(edit_hotkey),
            pressed: HashSet::new(),
            dictate_active: false,
            edit_active: false,
            left_alt_solo: false,
            callback: Arc::new(move |ev| {
                let _ = ev_tx.send(ev);
            }),
        }));
        let suspended = Arc::new(AtomicBool::new(false));

        #[cfg(target_os = "windows")]
        win32_hook::spawn(state.clone(), suspended.clone());

        #[cfg(not(target_os = "windows"))]
        rdev_hook::spawn(state.clone(), suspended.clone());

        Self { state, suspended }
    }

    pub fn update_hotkeys(&self, dictate_hotkey: &str, edit_hotkey: &str) {
        let mut st = self.state.lock();
        st.dictate_keys = parse_hotkey(dictate_hotkey);
        st.edit_keys = parse_hotkey(edit_hotkey);
        st.dictate_active = false;
        st.edit_active = false;
        st.left_alt_solo = false;
    }

    pub fn set_suspended(&self, val: bool) {
        self.suspended.store(val, Ordering::SeqCst);
        if val {
            let mut st = self.state.lock();
            st.pressed.clear();
            st.dictate_active = false;
            st.edit_active = false;
            st.left_alt_solo = false;
        }
    }
}

fn handle_key_event(
    state: &Arc<Mutex<HookState>>,
    suspended: &AtomicBool,
    token: &str,
    is_down: bool,
) {
    if suspended.load(Ordering::SeqCst) {
        return;
    }

    let mut events: Vec<HotkeyEvent> = Vec::new();
    let cb = {
        let mut st = state.lock();
        if is_down {
            if !st.pressed.insert(token.to_string()) {
                return;
            }
            if token == "esc" {
                events.push(HotkeyEvent::Cancel);
            }

            if token != "left_alt" && st.left_alt_solo {
                st.left_alt_solo = false;
                events.push(HotkeyEvent::LeftAltInterrupted);
            }
            if token == "left_alt"
                && st.pressed.len() == 1
                && st.dictate_keys.len() == 1
                && st.dictate_keys.contains("left_alt")
            {
                st.left_alt_solo = true;
                events.push(HotkeyEvent::LeftAltPress);
            } else if !st.edit_active && st.matches_combo(&st.edit_keys) {
                st.edit_active = true;
                events.push(HotkeyEvent::EditPress);
            } else if !st.dictate_active && st.matches_combo(&st.dictate_keys) {
                st.dictate_active = true;
                events.push(HotkeyEvent::DictatePress);
            }
        } else {
            st.pressed.remove(token);

            if token == "left_alt" && st.left_alt_solo {
                st.left_alt_solo = false;
                events.push(HotkeyEvent::LeftAltRelease);
            }
            if st.edit_active && !st.contains_combo(&st.edit_keys) {
                st.edit_active = false;
                events.push(HotkeyEvent::EditRelease);
            }
            if st.dictate_active && !st.contains_combo(&st.dictate_keys) {
                st.dictate_active = false;
                events.push(HotkeyEvent::DictateRelease);
            }
        }
        st.callback.clone()
    };

    for ev in events {
        cb(ev);
    }
}

#[cfg(target_os = "windows")]
mod win32_hook {
    use super::*;
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
        KBDLLHOOKSTRUCT, LLKHF_EXTENDED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
        WM_SYSKEYUP,
    };

    struct GlobalCtx {
        state: Arc<Mutex<HookState>>,
        suspended: Arc<AtomicBool>,
    }

    static CTX: OnceLock<GlobalCtx> = OnceLock::new();

    fn vk_to_token(vk: u32, extended: bool) -> String {
        let s = match vk {
            0x11 | 0xA2 | 0xA3 => "ctrl",
            0x10 | 0xA0 | 0xA1 => "shift",
            0x12 if !extended => "left_alt",
            0xA4 => "left_alt",
            0x12 | 0xA5 => "alt",
            0x5B | 0x5C => "cmd",
            0x20 => "space",
            0x0D => "enter",
            0x09 => "tab",
            0x1B => "esc",
            0x08 => "backspace",
            0x2E => "delete",
            0x2D => "insert",
            0x24 => "home",
            0x23 => "end",
            0x21 => "page_up",
            0x22 => "page_down",
            0x26 => "up",
            0x28 => "down",
            0x25 => "left",
            0x27 => "right",
            0x13 => "pause",
            0x14 => "caps_lock",
            0x30..=0x39 => return ((vk as u8) as char).to_string(),
            0x41..=0x5A => return ((vk as u8) as char).to_ascii_lowercase().to_string(),
            0x70..=0x83 => return format!("f{}", vk - 0x6F),
            _ => return format!("vk_{vk}"),
        };
        s.to_string()
    }

    unsafe extern "system" fn ll_keyboard_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 {
            let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
            let is_down = wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN;
            let is_up = wparam as u32 == WM_KEYUP || wparam as u32 == WM_SYSKEYUP;
            // Skip VoxType's copy/paste keys while accepting accessibility keyboard input.
            if (is_down || is_up) && kb.dwExtraInfo != crate::clipboard::VOXTYPE_CLIPBOARD_INPUT {
                if let Some(ctx) = CTX.get() {
                    let token = vk_to_token(kb.vkCode, kb.flags & LLKHF_EXTENDED != 0);
                    handle_key_event(&ctx.state, &ctx.suspended, &token, is_down);
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    pub fn spawn(state: Arc<Mutex<HookState>>, suspended: Arc<AtomicBool>) {
        let _ = CTX.set(GlobalCtx { state, suspended });
        std::thread::Builder::new()
            .name("voxtype-win32-hotkey".into())
            .spawn(|| unsafe {
                let hmod = GetModuleHandleW(std::ptr::null());
                let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0);
                if hook.is_null() {
                    eprintln!("[voxtype] Failed to install Win32 WH_KEYBOARD_LL hook");
                    return;
                }
                if std::env::var("VOXTYPE_DEBUG").is_ok() {
                    eprintln!("[voxtype] Win32 WH_KEYBOARD_LL hook installed successfully");
                }
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            })
            .expect("failed to spawn Win32 hotkey thread");
    }
}

#[cfg(not(target_os = "windows"))]
mod rdev_hook {
    use super::*;
    use rdev::{Event, EventType, Key};

    fn rdev_key_to_token(key: Key) -> Option<String> {
        let s = match key {
            Key::ControlLeft | Key::ControlRight => "ctrl",
            Key::ShiftLeft | Key::ShiftRight => "shift",
            Key::Alt => "left_alt",
            Key::AltGr => "alt",
            Key::MetaLeft | Key::MetaRight => "cmd",
            Key::Space => "space",
            Key::Return => "enter",
            Key::Tab => "tab",
            Key::Escape => "esc",
            Key::Backspace => "backspace",
            Key::Delete => "delete",
            Key::Num0 => "0",
            Key::Num1 => "1",
            Key::Num2 => "2",
            Key::Num3 => "3",
            Key::Num4 => "4",
            Key::Num5 => "5",
            Key::Num6 => "6",
            Key::Num7 => "7",
            Key::Num8 => "8",
            Key::Num9 => "9",
            Key::KeyA => "a",
            Key::KeyB => "b",
            Key::KeyC => "c",
            Key::KeyD => "d",
            Key::KeyE => "e",
            Key::KeyF => "f",
            Key::KeyG => "g",
            Key::KeyH => "h",
            Key::KeyI => "i",
            Key::KeyJ => "j",
            Key::KeyK => "k",
            Key::KeyL => "l",
            Key::KeyM => "m",
            Key::KeyN => "n",
            Key::KeyO => "o",
            Key::KeyP => "p",
            Key::KeyQ => "q",
            Key::KeyR => "r",
            Key::KeyS => "s",
            Key::KeyT => "t",
            Key::KeyU => "u",
            Key::KeyV => "v",
            Key::KeyW => "w",
            Key::KeyX => "x",
            Key::KeyY => "y",
            Key::KeyZ => "z",
            Key::F1 => "f1",
            Key::F2 => "f2",
            Key::F3 => "f3",
            Key::F4 => "f4",
            Key::F5 => "f5",
            Key::F6 => "f6",
            Key::F7 => "f7",
            Key::F8 => "f8",
            Key::F9 => "f9",
            Key::F10 => "f10",
            Key::F11 => "f11",
            Key::F12 => "f12",
            _ => return Some(format!("{key:?}")),
        };
        Some(s.to_string())
    }

    pub fn spawn(state: Arc<Mutex<HookState>>, suspended: Arc<AtomicBool>) {
        std::thread::Builder::new()
            .name("voxtype-rdev-hotkey".into())
            .spawn(move || {
                let _ = rdev::listen(move |event: Event| match event.event_type {
                    EventType::KeyPress(k) => {
                        if let Some(tok) = rdev_key_to_token(k) {
                            handle_key_event(&state, &suspended, &tok, true);
                        }
                    }
                    EventType::KeyRelease(k) => {
                        if let Some(tok) = rdev_key_to_token(k) {
                            handle_key_event(&state, &suspended, &tok, false);
                        }
                    }
                    _ => {}
                });
            })
            .expect("failed to spawn hotkey listener thread");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hotkey_combos_cleanly() {
        let set = parse_hotkey("Ctrl + Shift + Space");
        assert!(set.contains("ctrl"));
        assert!(set.contains("shift"));
        assert!(set.contains("space"));
        assert_eq!(set.len(), 3);
    }

    #[test]
    fn validates_distinct_recordable_shortcuts() {
        assert!(validate_hotkeys("ctrl+shift+space", "alt+4").is_ok());
        assert!(validate_hotkeys("F4", "alt+F12").is_ok());
        assert!(validate_hotkeys("ctrl+e", "e+control").is_err());
        assert!(validate_hotkeys("ctrl+esc", "alt+e").is_err());
        assert!(validate_hotkeys("x", "alt+e").is_err());
        assert!(validate_hotkeys("left_alt", "alt+e").is_ok());
        assert!(validate_hotkeys("ctrl+e", "left_alt").is_err());
    }

    #[test]
    fn left_alt_solo_and_chords_emit_distinct_events() {
        let (tx, rx) = std::sync::mpsc::channel();
        let state = Arc::new(Mutex::new(HookState {
            dictate_keys: parse_hotkey("left_alt"),
            edit_keys: parse_hotkey("alt+e"),
            pressed: HashSet::new(),
            dictate_active: false,
            edit_active: false,
            left_alt_solo: false,
            callback: Arc::new(move |ev| tx.send(ev).unwrap()),
        }));
        let suspended = AtomicBool::new(false);
        for (key, down) in [
            ("alt", true),
            ("alt", false),
            ("left_alt", true),
            ("left_alt", true),
            ("left_alt", false),
            ("left_alt", true),
            ("tab", true),
            ("tab", false),
            ("left_alt", false),
            ("left_alt", true),
            ("e", true),
            ("e", false),
            ("left_alt", false),
        ] {
            handle_key_event(&state, &suspended, key, down);
        }
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            [
                HotkeyEvent::LeftAltPress,
                HotkeyEvent::LeftAltRelease,
                HotkeyEvent::LeftAltPress,
                HotkeyEvent::LeftAltInterrupted,
                HotkeyEvent::LeftAltPress,
                HotkeyEvent::LeftAltInterrupted,
                HotkeyEvent::EditPress,
                HotkeyEvent::EditRelease,
            ]
        );
    }
}
