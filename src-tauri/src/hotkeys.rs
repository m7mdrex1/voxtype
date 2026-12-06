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

struct HookState {
    dictate_keys: HashSet<String>,
    edit_keys: HashSet<String>,
    pressed: HashSet<String>,
    dictate_active: bool,
    edit_active: bool,
    callback: Arc<dyn Fn(HotkeyEvent) + Send + Sync>,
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
    }

    pub fn set_suspended(&self, val: bool) {
        self.suspended.store(val, Ordering::SeqCst);
        if val {
            let mut st = self.state.lock();
            st.pressed.clear();
            st.dictate_active = false;
            st.edit_active = false;
        }
    }
}

fn handle_key_event(state: &Arc<Mutex<HookState>>, suspended: &AtomicBool, token: &str, is_down: bool) {
    if suspended.load(Ordering::SeqCst) {
        return;
    }

    let mut events: Vec<HotkeyEvent> = Vec::new();
    let cb = {
        let mut st = state.lock();
        if is_down {
            if token == "esc" {
                events.push(HotkeyEvent::Cancel);
            }
            st.pressed.insert(token.to_string());

            if !st.edit_keys.is_empty()
                && !st.edit_active
                && st.edit_keys.is_subset(&st.pressed)
            {
                st.edit_active = true;
                events.push(HotkeyEvent::EditPress);
            } else if !st.dictate_keys.is_empty()
                && !st.dictate_active
                && st.dictate_keys.is_subset(&st.pressed)
            {
                st.dictate_active = true;
                events.push(HotkeyEvent::DictatePress);
            }
        } else {
            st.pressed.remove(token);

            if st.edit_active && !st.edit_keys.is_subset(&st.pressed) {
                st.edit_active = false;
                events.push(HotkeyEvent::EditRelease);
            }
            if st.dictate_active && !st.dictate_keys.is_subset(&st.pressed) {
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
        KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    struct GlobalCtx {
        state: Arc<Mutex<HookState>>,
        suspended: Arc<AtomicBool>,
    }

    static CTX: OnceLock<GlobalCtx> = OnceLock::new();

    fn vk_to_token(vk: u32) -> Option<String> {
        let s = match vk {
            0x11 | 0xA2 | 0xA3 => "ctrl",
            0x10 | 0xA0 | 0xA1 => "shift",
            0x12 | 0xA4 | 0xA5 => "alt",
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
            0x30..=0x39 => return Some(((vk as u8) as char).to_string()),
            0x41..=0x5A => return Some(((vk as u8) as char).to_ascii_lowercase().to_string()),
            0x70..=0x83 => return Some(format!("f{}", vk - 0x6F)),
            _ => return None,
        };
        Some(s.to_string())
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
            if is_down || is_up {
                if let Some(token) = vk_to_token(kb.vkCode) {
                    if let Some(ctx) = CTX.get() {
                        handle_key_event(&ctx.state, &ctx.suspended, &token, is_down);
                    }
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
            Key::Alt | Key::AltGr => "alt",
            Key::MetaLeft | Key::MetaRight => "cmd",
            Key::Space => "space",
            Key::Return => "enter",
            Key::Tab => "tab",
            Key::Escape => "esc",
            Key::Backspace => "backspace",
            Key::Delete => "delete",
            Key::KeyA => "a", Key::KeyB => "b", Key::KeyC => "c", Key::KeyD => "d",
            Key::KeyE => "e", Key::KeyF => "f", Key::KeyG => "g", Key::KeyH => "h",
            Key::KeyI => "i", Key::KeyJ => "j", Key::KeyK => "k", Key::KeyL => "l",
            Key::KeyM => "m", Key::KeyN => "n", Key::KeyO => "o", Key::KeyP => "p",
            Key::KeyQ => "q", Key::KeyR => "r", Key::KeyS => "s", Key::KeyT => "t",
            Key::KeyU => "u", Key::KeyV => "v", Key::KeyW => "w", Key::KeyX => "x",
            Key::KeyY => "y", Key::KeyZ => "z",
            Key::F1 => "f1", Key::F2 => "f2", Key::F3 => "f3", Key::F4 => "f4",
            Key::F5 => "f5", Key::F6 => "f6", Key::F7 => "f7", Key::F8 => "f8",
            Key::F9 => "f9", Key::F10 => "f10", Key::F11 => "f11", Key::F12 => "f12",
            _ => return None,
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
}
