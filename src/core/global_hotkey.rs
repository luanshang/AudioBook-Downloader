//! Windows 原生系统级全局快捷键管理器（基于 `user32.dll` `RegisterHotKey`）。
//!
//! 即使窗口处于后台或最小化状态，也能响应用户自定义的全局快捷键（上一集 / 下一集 / 播放暂停）。
//! 默认全部为空（不注册），仅当用户在「设置 → 快捷键」中手动绑定后才注册对应热键。

use crate::core::logger;
use cpui::Waker;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalHotkeyAction {
    PlayPause,
    PrevTrack,
    NextTrack,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlobalHotkeyBindings {
    pub play_pause: String,
    pub prev_track: String,
    pub next_track: String,
}

/// 将设置中的快捷键字符串（如 `Ctrl+Alt+Space`、`Ctrl+Shift+Left`、`Alt+F9`）解析为 `(fsModifiers, vk)`。
pub fn parse_win32_hotkey(code: &str) -> Option<(u32, u32)> {
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_WIN: u32 = 0x0008;
    const MOD_NOREPEAT: u32 = 0x4000;

    let trimmed = code.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut mods: u32 = MOD_NOREPEAT;
    let mut key_part: Option<&str> = None;
    for raw_part in trimmed.split('+') {
        let p = raw_part.trim();
        if p.is_empty() {
            continue;
        }
        match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "cmd" | "super" => mods |= MOD_WIN,
            _ => key_part = Some(p),
        }
    }
    let key = key_part?;
    let vk: u32 = match key.to_ascii_lowercase().as_str() {
        "space" => 0x20,
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "backspace" => 0x08,
        "escape" | "esc" => 0x1B,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "," => 0xBC,
        "." => 0xBE,
        "/" => 0xBF,
        ";" => 0xBA,
        "'" => 0xDE,
        "[" => 0xDB,
        "]" => 0xDD,
        "-" => 0xBD,
        "=" => 0xBB,
        "`" => 0xC0,
        "\\" => 0xDC,
        "f1" => 0x70,
        "f2" => 0x71,
        "f3" => 0x72,
        "f4" => 0x73,
        "f5" => 0x74,
        "f6" => 0x75,
        "f7" => 0x76,
        "f8" => 0x77,
        "f9" => 0x78,
        "f10" => 0x79,
        "f11" => 0x7A,
        "f12" => 0x7B,
        other if other.len() == 1 => {
            let b = other.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_alphanumeric() {
                b as u32
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some((mods, vk))
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win32_impl {
    use super::*;
    use std::ffi::c_void;
    use std::thread;

    const WM_HOTKEY: u32 = 0x0312;
    const WM_QUIT: u32 = 0x0012;
    const WM_SYNC_HOTKEYS: u32 = 0x8001; // WM_APP + 1

    const ID_PLAY_PAUSE: i32 = 1;
    const ID_PREV_TRACK: i32 = 2;
    const ID_NEXT_TRACK: i32 = 3;

    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Msg {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: Point,
        l_private: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterHotKey(hwnd: *mut c_void, id: i32, fs_modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: *mut c_void, id: i32) -> i32;
        fn PeekMessageW(
            lp_msg: *mut Msg,
            hwnd: *mut c_void,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
            w_remove_msg: u32,
        ) -> i32;
        fn GetMessageW(
            lp_msg: *mut Msg,
            hwnd: *mut c_void,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
        ) -> i32;
        fn PostThreadMessageW(
            id_thread: u32,
            msg: u32,
            w_param: usize,
            l_param: isize,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    pub struct GlobalHotkeyManager {
        rx: Receiver<GlobalHotkeyAction>,
        thread_id: u32,
        desired: Arc<Mutex<GlobalHotkeyBindings>>,
        waker: Arc<Mutex<Option<Waker>>>,
        last_error: Arc<Mutex<Option<String>>>,
    }

    impl GlobalHotkeyManager {
        pub fn new() -> Self {
            let (tx, rx): (Sender<GlobalHotkeyAction>, Receiver<GlobalHotkeyAction>) = channel();
            let (tid_tx, tid_rx) = channel::<u32>();
            let desired = Arc::new(Mutex::new(GlobalHotkeyBindings::default()));
            let waker: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
            let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

            let desired_bg = Arc::clone(&desired);
            let waker_bg = Arc::clone(&waker);
            let err_bg = Arc::clone(&last_error);

            thread::spawn(move || unsafe {
                // 强制创建当前线程的消息队列，再通知主线程 thread_id
                let mut msg = Msg::default();
                PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 0);
                let tid = GetCurrentThreadId();
                let _ = tid_tx.send(tid);

                let apply_bindings = |b: &GlobalHotkeyBindings| {
                    UnregisterHotKey(std::ptr::null_mut(), ID_PLAY_PAUSE);
                    UnregisterHotKey(std::ptr::null_mut(), ID_PREV_TRACK);
                    UnregisterHotKey(std::ptr::null_mut(), ID_NEXT_TRACK);

                    let mut failed = Vec::new();
                    for (id, label, code) in [
                        (ID_PLAY_PAUSE, "全局播放/暂停", b.play_pause.as_str()),
                        (ID_PREV_TRACK, "全局上一集", b.prev_track.as_str()),
                        (ID_NEXT_TRACK, "全局下一集", b.next_track.as_str()),
                    ] {
                        if let Some((mods, vk)) = parse_win32_hotkey(code) {
                            let ok = RegisterHotKey(std::ptr::null_mut(), id, mods, vk);
                            if ok == 0 {
                                failed.push(format!("{label}({code})"));
                            }
                        }
                    }
                    if let Ok(mut slot) = err_bg.lock() {
                        *slot = if failed.is_empty() {
                            None
                        } else {
                            let msg_txt = format!("全局快捷键可能与其他软件冲突：{}", failed.join("、"));
                            logger::warn("global_hotkey", &msg_txt);
                            Some(msg_txt)
                        };
                    }
                };

                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    if msg.message == WM_SYNC_HOTKEYS {
                        if let Ok(b) = desired_bg.lock() {
                            apply_bindings(&b);
                        }
                    } else if msg.message == WM_HOTKEY {
                        let action = match msg.w_param as i32 {
                            ID_PLAY_PAUSE => Some(GlobalHotkeyAction::PlayPause),
                            ID_PREV_TRACK => Some(GlobalHotkeyAction::PrevTrack),
                            ID_NEXT_TRACK => Some(GlobalHotkeyAction::NextTrack),
                            _ => None,
                        };
                        if let Some(act) = action {
                            let _ = tx.send(act);
                            if let Ok(w) = waker_bg.lock() {
                                if let Some(waker) = w.as_ref() {
                                    waker.wake();
                                }
                            }
                        }
                    }
                }

                UnregisterHotKey(std::ptr::null_mut(), ID_PLAY_PAUSE);
                UnregisterHotKey(std::ptr::null_mut(), ID_PREV_TRACK);
                UnregisterHotKey(std::ptr::null_mut(), ID_NEXT_TRACK);
            });

            let thread_id = tid_rx.recv().unwrap_or(0);
            Self {
                rx,
                thread_id,
                desired,
                waker,
                last_error,
            }
        }

        pub fn set_waker(&self, waker: Waker) {
            if let Ok(mut slot) = self.waker.lock() {
                *slot = Some(waker);
            }
        }

        pub fn sync(&self, bindings: GlobalHotkeyBindings) {
            if let Ok(mut slot) = self.desired.lock() {
                if *slot == bindings {
                    return;
                }
                *slot = bindings;
            }
            if self.thread_id != 0 {
                unsafe {
                    PostThreadMessageW(self.thread_id, WM_SYNC_HOTKEYS, 0, 0);
                }
            }
        }

        pub fn drain(&self) -> Vec<GlobalHotkeyAction> {
            let mut out = Vec::new();
            while let Ok(act) = self.rx.try_recv() {
                out.push(act);
            }
            out
        }

        pub fn take_error(&self) -> Option<String> {
            self.last_error.lock().ok().and_then(|mut s| s.take())
        }
    }

    impl Drop for GlobalHotkeyManager {
        fn drop(&mut self) {
            if self.thread_id != 0 {
                unsafe {
                    PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod win32_impl {
    use super::*;

    pub struct GlobalHotkeyManager;

    impl GlobalHotkeyManager {
        pub fn new() -> Self {
            Self
        }
        pub fn set_waker(&self, _waker: Waker) {}
        pub fn sync(&self, _bindings: GlobalHotkeyBindings) {}
        pub fn drain(&self) -> Vec<GlobalHotkeyAction> {
            Vec::new()
        }
        pub fn take_error(&self) -> Option<String> {
            None
        }
    }
}

pub use win32_impl::GlobalHotkeyManager;
