use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::state::AppEvent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeySpec {
    pub hotkey: String,
    pub side: usize,
    pub toggle_mode: bool,
    pub enabled: bool,
}

impl Default for HotkeySpec {
    fn default() -> Self {
        Self {
            hotkey: "Alt".into(),
            side: 1,
            toggle_mode: false,
            enabled: true,
        }
    }
}

pub struct KeepAwakeGuard {
    active: bool,
    #[cfg(not(windows))]
    child: Option<std::process::Child>,
}

impl KeepAwakeGuard {
    pub fn new() -> Self {
        Self {
            active: false,
            #[cfg(not(windows))]
            child: None,
        }
    }

    pub fn sync(&mut self, enable: bool) {
        if enable == self.active {
            return;
        }
        self.active = enable;
        #[cfg(target_os = "windows")]
        {
            unsafe extern "system" {
                fn SetThreadExecutionState(es_flags: u32) -> u32;
            }
            const ES_CONTINUOUS: u32 = 0x8000_0000;
            const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
            let flags = if enable {
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED
            } else {
                ES_CONTINUOUS
            };
            unsafe {
                SetThreadExecutionState(flags);
            }
        }
        #[cfg(target_os = "linux")]
        {
            if enable {
                if self.child.is_none() {
                    self.child = std::process::Command::new("systemd-inhibit")
                        .args([
                            "--what=idle",
                            "--who=Dictator",
                            "--why=Active agent",
                            "--mode=block",
                            "sleep",
                            "86400",
                        ])
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                        .ok();
                }
            } else if let Some(mut child) = self.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl Drop for KeepAwakeGuard {
    fn drop(&mut self) {
        self.sync(false);
    }
}

pub fn spawn_hotkey_watcher(
    spec: Arc<Mutex<HotkeySpec>>,
    tx: mpsc::Sender<AppEvent>,
) -> Option<JoinHandle<()>> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("DISPLAY").is_none() {
            return None;
        }
    }
    Some(std::thread::spawn(move || run_hotkey_loop(spec, tx)))
}

#[derive(Default, Clone, Copy)]
pub struct HotkeyKeyState {
    pub alt_l: bool,
    pub alt_r: bool,
    pub ctrl: bool,
    pub space: bool,
    pub f8: bool,
    pub super_l: bool,
    pub super_r: bool,
    pub esc: bool,
}

impl HotkeySpec {
    pub fn matches(&self, keys: HotkeyKeyState) -> bool {
        let side_match = |left: bool, right: bool| match self.side {
            0 => left,
            2 => right,
            _ => left || right,
        };
        match self.hotkey.as_str() {
            "Alt" => side_match(keys.alt_l, keys.alt_r),
            "Ctrl+Space" => keys.ctrl && keys.space,
            "F8" => keys.f8,
            "Super" => side_match(keys.super_l, keys.super_r),
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct HotkeyTracker {
    was_down: bool,
    was_esc: bool,
    hold_active: bool,
}

impl HotkeyTracker {
    pub fn reset(&mut self) {
        self.was_down = false;
        self.was_esc = false;
        self.hold_active = false;
    }

    pub fn step_with_cancel(
        &mut self,
        down: bool,
        esc: bool,
        toggle_mode: bool,
        tx: &mpsc::Sender<AppEvent>,
    ) -> bool {
        let mut send_ok = true;
        if toggle_mode && esc && !self.was_esc {
            send_ok = tx.send(AppEvent::HotkeyDictationCancel).is_ok();
        }
        self.was_esc = esc;
        if !send_ok {
            self.was_down = down;
            return false;
        }
        self.step(down, toggle_mode, tx)
    }

    fn step(&mut self, down: bool, toggle_mode: bool, tx: &mpsc::Sender<AppEvent>) -> bool {
        let send_ok = if toggle_mode {
            if down && !self.was_down {
                tx.send(AppEvent::HotkeyDictationToggle).is_ok()
            } else {
                true
            }
        } else if down && !self.was_down {
            self.hold_active = true;
            tx.send(AppEvent::HotkeyDictationSet(true)).is_ok()
        } else if !down && self.was_down && self.hold_active {
            self.hold_active = false;
            tx.send(AppEvent::HotkeyDictationSet(false)).is_ok()
        } else {
            true
        };
        self.was_down = down;
        send_ok
    }
}

#[cfg(target_os = "windows")]
fn run_hotkey_loop(spec: Arc<Mutex<HotkeySpec>>, tx: mpsc::Sender<AppEvent>) {
    unsafe extern "system" {
        fn GetAsyncKeyState(vkey: i32) -> i16;
    }
    let key_down = |vk: i32| -> bool { (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0 };
    let mut tracker = HotkeyTracker::default();
    loop {
        std::thread::sleep(Duration::from_millis(24));
        let cur = spec.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if !cur.enabled {
            tracker.reset();
            continue;
        }
        let keys = HotkeyKeyState {
            alt_l: key_down(0xA4),
            alt_r: key_down(0xA5),
            ctrl: key_down(0x11),
            space: key_down(0x20),
            f8: key_down(0x77),
            super_l: key_down(0x5B),
            super_r: key_down(0x5C),
            esc: key_down(0x1B),
        };
        if !tracker.step_with_cancel(cur.matches(keys), keys.esc, cur.toggle_mode, &tx) {
            break;
        }
    }
}

#[cfg(target_os = "linux")]
fn run_hotkey_loop(spec: Arc<Mutex<HotkeySpec>>, tx: mpsc::Sender<AppEvent>) {
    use std::ffi::c_void;
    use std::os::raw::{c_int, c_ulong};

    type XOpenDisplay = unsafe extern "C" fn(*const i8) -> *mut c_void;
    type XCloseDisplay = unsafe extern "C" fn(*mut c_void) -> c_int;
    type XQueryKeymap = unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int;
    type XKeysymToKeycode = unsafe extern "C" fn(*mut c_void, c_ulong) -> u8;

    let Ok(lib) = (unsafe { libloading::Library::new("libX11.so.6") }) else {
        return;
    };
    let (Ok(x_open), Ok(x_close), Ok(x_keymap), Ok(x_sym2code)) = (unsafe {
        (
            lib.get::<XOpenDisplay>(b"XOpenDisplay\0"),
            lib.get::<XCloseDisplay>(b"XCloseDisplay\0"),
            lib.get::<XQueryKeymap>(b"XQueryKeymap\0"),
            lib.get::<XKeysymToKeycode>(b"XKeysymToKeycode\0"),
        )
    }) else {
        return;
    };

    let dpy = unsafe { x_open(std::ptr::null()) };
    if dpy.is_null() {
        return;
    }

    let alt_l = unsafe { x_sym2code(dpy, 0xFFE9) };
    let alt_r = unsafe { x_sym2code(dpy, 0xFFEA) };
    let ctrl_l = unsafe { x_sym2code(dpy, 0xFFE3) };
    let ctrl_r = unsafe { x_sym2code(dpy, 0xFFE4) };
    let space = unsafe { x_sym2code(dpy, 0x0020) };
    let f8 = unsafe { x_sym2code(dpy, 0xFFC5) };
    let super_l = unsafe { x_sym2code(dpy, 0xFFEB) };
    let super_r = unsafe { x_sym2code(dpy, 0xFFEC) };
    let esc_code = unsafe { x_sym2code(dpy, 0xFF1B) };

    let key_bit = |map: &[u8; 32], code: u8| -> bool {
        if code == 0 {
            return false;
        }
        let byte = (code as usize) / 8;
        let bit = (code as usize) % 8;
        (map[byte] & (1 << bit)) != 0
    };

    let mut raw_keys = [0u8; 32];
    let mut tracker = HotkeyTracker::default();
    loop {
        std::thread::sleep(Duration::from_millis(24));
        let cur = spec.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if !cur.enabled {
            tracker.reset();
            continue;
        }
        unsafe {
            x_keymap(dpy, raw_keys.as_mut_ptr());
        }
        let keys = HotkeyKeyState {
            alt_l: key_bit(&raw_keys, alt_l),
            alt_r: key_bit(&raw_keys, alt_r),
            ctrl: key_bit(&raw_keys, ctrl_l) || key_bit(&raw_keys, ctrl_r),
            space: key_bit(&raw_keys, space),
            f8: key_bit(&raw_keys, f8),
            super_l: key_bit(&raw_keys, super_l),
            super_r: key_bit(&raw_keys, super_r),
            esc: key_bit(&raw_keys, esc_code),
        };
        if !tracker.step_with_cancel(cur.matches(keys), keys.esc, cur.toggle_mode, &tx) {
            break;
        }
    }
    unsafe {
        let _ = x_close(dpy);
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn run_hotkey_loop(_spec: Arc<Mutex<HotkeySpec>>, _tx: mpsc::Sender<AppEvent>) {}

pub fn apply_dictation_output(text: &str, copy_only: bool, restore_clipboard: bool) {
    if text.trim().is_empty() {
        return;
    }
    let text_owned = text.to_string();
    std::thread::spawn(move || {
        let prev = if restore_clipboard && !copy_only {
            read_os_clipboard()
        } else {
            None
        };
        write_os_clipboard(&text_owned);
        if !copy_only {
            std::thread::sleep(Duration::from_millis(35));
            trigger_os_paste();
            if restore_clipboard
                && let Some(old) = prev
            {
                std::thread::sleep(Duration::from_millis(320));
                write_os_clipboard(&old);
            }
        }
    });
}

#[cfg(target_os = "linux")]
fn read_os_clipboard() -> Option<String> {
    for (prog, args) in [
        ("wl-paste", &["-n"][..]),
        ("xclip", &["-o", "-selection", "clipboard"][..]),
        ("xsel", &["-ob"][..]),
    ] {
        if let Ok(out) = std::process::Command::new(prog).args(args).output()
            && out.status.success()
        {
            return Some(String::from_utf8_lossy(&out.stdout).into_owned());
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn write_os_clipboard(text: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    for (prog, args) in [
        ("wl-copy", &[][..]),
        ("xclip", &["-selection", "clipboard"][..]),
        ("xsel", &["-ib"][..]),
    ] {
        if let Ok(mut child) = Command::new(prog)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
            return;
        }
    }
}

#[cfg(target_os = "linux")]
fn trigger_os_paste() {
    for (prog, args) in [
        ("wtype", &["-M", "ctrl", "v", "-m", "ctrl"][..]),
        ("xdotool", &["key", "--clearmodifiers", "ctrl+v"][..]),
    ] {
        if let Ok(out) = std::process::Command::new(prog).args(args).status()
            && out.success()
        {
            return;
        }
    }
}

#[cfg(target_os = "windows")]
fn open_clipboard_retry(open_fn: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32) -> bool {
    for _ in 0..5 {
        if unsafe { open_fn(std::ptr::null_mut()) } != 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    false
}

#[cfg(target_os = "windows")]
fn read_os_clipboard() -> Option<String> {
    use std::ffi::c_void;
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn GetClipboardData(fmt: u32) -> *mut c_void;
        fn CloseClipboard() -> i32;
        fn GlobalLock(hmem: *mut c_void) -> *mut u16;
        fn GlobalUnlock(hmem: *mut c_void) -> i32;
    }
    unsafe {
        if !open_clipboard_retry(OpenClipboard) {
            return None;
        }
        let handle = GetClipboardData(13);
        let res = if handle.is_null() {
            None
        } else {
            let ptr = GlobalLock(handle);
            if ptr.is_null() {
                None
            } else {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 65536 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                GlobalUnlock(handle);
                Some(s)
            }
        };
        CloseClipboard();
        res
    }
}

#[cfg(target_os = "windows")]
fn write_os_clipboard(text: &str) {
    use std::ffi::c_void;
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(fmt: u32, hmem: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(hmem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(hmem: *mut c_void) -> i32;
        fn GlobalFree(hmem: *mut c_void) -> *mut c_void;
    }
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    let bytes_len = wide.len() * 2;
    unsafe {
        if !open_clipboard_retry(OpenClipboard) {
            return;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(0x0042, bytes_len);
        if !hmem.is_null() {
            let dst = GlobalLock(hmem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                GlobalUnlock(hmem);
                if SetClipboardData(13, hmem).is_null() {
                    GlobalFree(hmem);
                }
            } else {
                GlobalFree(hmem);
            }
        }
        CloseClipboard();
    }
}

#[cfg(target_os = "windows")]
fn trigger_os_paste() {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeybdInput {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    union InputUnion {
        ki: KeybdInput,
        _mi: MouseInput,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Input {
        kind: u32,
        u: InputUnion,
    }
    unsafe extern "system" {
        fn SendInput(count: u32, inputs: *const Input, cb_size: i32) -> u32;
    }
    let make_key = |vk: u16, up: bool| Input {
        kind: 1,
        u: InputUnion {
            ki: KeybdInput {
                w_vk: vk,
                w_scan: 0,
                dw_flags: if up { 0x0002 } else { 0 },
                time: 0,
                dw_extra_info: 0,
            },
        },
    };
    let seq = [
        make_key(0x11, false),
        make_key(0x56, false),
        make_key(0x56, true),
        make_key(0x11, true),
    ];
    unsafe {
        SendInput(seq.len() as u32, seq.as_ptr(), std::mem::size_of::<Input>() as i32);
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn read_os_clipboard() -> Option<String> {
    None
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn write_os_clipboard(_text: &str) {}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn trigger_os_paste() {}

pub fn spawn_windows_tray(_tx: mpsc::Sender<AppEvent>) -> bool {
    #[cfg(target_os = "windows")]
    {
        return windows_tray_impl::start(_tx);
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[cfg(target_os = "windows")]
mod windows_tray_impl {
    use std::ffi::c_void;
    use std::sync::{mpsc, OnceLock};

    use crate::state::AppEvent;

    static TRAY_TX: OnceLock<mpsc::Sender<AppEvent>> = OnceLock::new();
    const WM_TRAY: u32 = 0x0401;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Msg {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: Point,
    }
    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }
    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        hwnd: *mut c_void,
        uid: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: *mut c_void,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: [u8; 16],
        h_balloon_icon: *mut c_void,
    }

    unsafe extern "system" {
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, wp: usize, lp: isize) -> isize;
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        wp: usize,
        lp: isize,
    ) -> isize {
        if msg == WM_TRAY {
            let ev = (lp as u32) & 0xFFFF;
            if ev == 0x0202 || ev == 0x0203 {
                if let Some(tx) = TRAY_TX.get() {
                    let _ = tx.send(AppEvent::TrayRestoreWindow);
                }
            } else if ev == 0x0205
                && let Ok(user32) = unsafe { libloading::Library::new("user32.dll") }
            {
                type CreatePopupMenu = unsafe extern "system" fn() -> *mut c_void;
                type AppendMenuW = unsafe extern "system" fn(*mut c_void, u32, usize, *const u16) -> i32;
                type TrackPopupMenu = unsafe extern "system" fn(*mut c_void, u32, i32, i32, i32, *mut c_void, *const c_void) -> i32;
                type DestroyMenu = unsafe extern "system" fn(*mut c_void) -> i32;
                type GetCursorPos = unsafe extern "system" fn(*mut Point) -> i32;
                type SetForegroundWindow = unsafe extern "system" fn(*mut c_void) -> i32;

                if let (Ok(cpm), Ok(am), Ok(tpm), Ok(dm), Ok(gcp), Ok(sfw)) = unsafe {
                    (
                        user32.get::<CreatePopupMenu>(b"CreatePopupMenu\0"),
                        user32.get::<AppendMenuW>(b"AppendMenuW\0"),
                        user32.get::<TrackPopupMenu>(b"TrackPopupMenu\0"),
                        user32.get::<DestroyMenu>(b"DestroyMenu\0"),
                        user32.get::<GetCursorPos>(b"GetCursorPos\0"),
                        user32.get::<SetForegroundWindow>(b"SetForegroundWindow\0"),
                    )
                } {
                    let menu = unsafe { cpm() };
                    if !menu.is_null() {
                        let open_s: Vec<u16> = "Open Dictator\0".encode_utf16().collect();
                        let dict_s: Vec<u16> = "Toggle Dictation\0".encode_utf16().collect();
                        let quit_s: Vec<u16> = "Quit Dictator\0".encode_utf16().collect();
                        unsafe {
                            am(menu, 0, 1001, open_s.as_ptr());
                            am(menu, 0, 1002, dict_s.as_ptr());
                            am(menu, 0x0800, 0, std::ptr::null());
                            am(menu, 0, 1003, quit_s.as_ptr());
                            let mut pt = Point { x: 0, y: 0 };
                            gcp(&mut pt);
                            sfw(hwnd);
                            let picked = tpm(menu, 0x0100 | 0x0002, pt.x, pt.y, 0, hwnd, std::ptr::null());
                            dm(menu);
                            if let Some(tx) = TRAY_TX.get() {
                                match picked {
                                    1001 => {
                                        let _ = tx.send(AppEvent::TrayRestoreWindow);
                                    }
                                    1002 => {
                                        let _ = tx.send(AppEvent::HotkeyDictationToggle);
                                    }
                                    1003 => {
                                        let _ = tx.send(AppEvent::TrayQuit);
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            return 0;
        }
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }

    pub fn start(tx: mpsc::Sender<AppEvent>) -> bool {
        let _ = TRAY_TX.set(tx);
        std::thread::spawn(|| unsafe {
            let (Ok(user32), Ok(shell32), Ok(kernel32)) = (
                libloading::Library::new("user32.dll"),
                libloading::Library::new("shell32.dll"),
                libloading::Library::new("kernel32.dll"),
            ) else {
                return;
            };
            type GetMod = unsafe extern "system" fn(*const u16) -> *mut c_void;
            type RegCls = unsafe extern "system" fn(*const WndClassW) -> u16;
            type CWin = unsafe extern "system" fn(u32, *const u16, *const u16, u32, i32, i32, i32, i32, *mut c_void, *mut c_void, *mut c_void, *mut c_void) -> *mut c_void;
            type LoadIco = unsafe extern "system" fn(*mut c_void, *const u16) -> *mut c_void;
            type Notify = unsafe extern "system" fn(u32, *const NotifyIconDataW) -> i32;
            type GetMsg = unsafe extern "system" fn(*mut Msg, *mut c_void, u32, u32) -> i32;
            type TransMsg = unsafe extern "system" fn(*const Msg) -> i32;
            type DispMsg = unsafe extern "system" fn(*const Msg) -> isize;

            let (Ok(gm), Ok(rc), Ok(cw), Ok(li), Ok(sni), Ok(gmsg), Ok(tm), Ok(dm)) = (
                kernel32.get::<GetMod>(b"GetModuleHandleW\0"),
                user32.get::<RegCls>(b"RegisterClassW\0"),
                user32.get::<CWin>(b"CreateWindowExW\0"),
                user32.get::<LoadIco>(b"LoadIconW\0"),
                shell32.get::<Notify>(b"Shell_NotifyIconW\0"),
                user32.get::<GetMsg>(b"GetMessageW\0"),
                user32.get::<TransMsg>(b"TranslateMessage\0"),
                user32.get::<DispMsg>(b"DispatchMessageW\0"),
            ) else {
                return;
            };

            let hinst = gm(std::ptr::null());
            let cls_name: Vec<u16> = "DictatorTrayClass\0".encode_utf16().collect();
            let wc = WndClassW {
                style: 0,
                lpfn_wnd_proc: wnd_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: hinst,
                h_icon: std::ptr::null_mut(),
                h_cursor: std::ptr::null_mut(),
                hbr_background: std::ptr::null_mut(),
                lpsz_menu_name: std::ptr::null(),
                lpsz_class_name: cls_name.as_ptr(),
            };
            rc(&wc);
            let hwnd = cw(
                0,
                cls_name.as_ptr(),
                cls_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null_mut(),
            );
            if hwnd.is_null() {
                return;
            }
            let hicon = li(std::ptr::null_mut(), 32512usize as *const u16);
            let mut tip = [0u16; 128];
            let label: Vec<u16> = "Dictator Desktop".encode_utf16().collect();
            let copy_len = label.len().min(127);
            tip[..copy_len].copy_from_slice(&label[..copy_len]);
            let nid = NotifyIconDataW {
                cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
                hwnd,
                uid: 1,
                u_flags: 1 | 2 | 4,
                u_callback_message: WM_TRAY,
                h_icon: hicon,
                sz_tip: tip,
                dw_state: 0,
                dw_state_mask: 0,
                sz_info: [0; 256],
                u_version: 0,
                sz_info_title: [0; 64],
                dw_info_flags: 0,
                guid_item: [0; 16],
                h_balloon_icon: std::ptr::null_mut(),
            };
            sni(0, &nid);
            let mut msg: Msg = std::mem::zeroed();
            while gmsg(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                tm(&msg);
                dm(&msg);
            }
            sni(2, &nid);
        });
        true
    }
}

pub fn play_dictation_tone(
    tone: dictator_dictation::DictationTone,
    enabled: bool,
    volume_pct: u8,
) {
    if !enabled || volume_pct == 0 {
        return;
    }
    let wav = dictator_dictation::synthesize_tone_wav(tone, volume_pct);
    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        {
            use std::ffi::c_void;
            type PlaySoundW = unsafe extern "system" fn(*const u8, *mut c_void, u32) -> i32;
            if let Ok(lib) = unsafe { libloading::Library::new("winmm.dll") }
                && let Ok(play) = unsafe { lib.get::<PlaySoundW>(b"PlaySoundW\0") }
            {
                unsafe {
                    let _ = play(wav.as_ptr(), std::ptr::null_mut(), 0x0004 | 0x0008);
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let tmp = std::env::temp_dir().join(format!("dictator-tone-{ts}.wav"));
            if std::fs::write(&tmp, &wav).is_ok() {
                let played = ["pw-play", "paplay", "aplay"].iter().any(|cmd| {
                    std::process::Command::new(cmd)
                        .arg(&tmp)
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false)
                });
                let _ = played;
                let _ = std::fs::remove_file(&tmp);
            }
        }
    });
}

pub fn dictation_paste_status() -> (&'static str, bool) {
    #[cfg(target_os = "windows")]
    {
        ("Win32 SendInput + Clipboard ready", true)
    }
    #[cfg(target_os = "linux")]
    {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let has_cmd = |name: &str| {
            std::env::var_os("PATH")
                .map(|p| std::env::split_paths(&p).any(|dir| dir.join(name).is_file()))
                .unwrap_or(false)
        };
        if wayland {
            if has_cmd("wl-copy") && has_cmd("wtype") {
                ("Wayland wl-copy + wtype ready", true)
            } else if has_cmd("wl-copy") {
                ("wl-copy ready (install wtype for Ctrl+V)", true)
            } else {
                ("Install wl-clipboard & wtype for Wayland paste", false)
            }
        } else if (has_cmd("xclip") || has_cmd("xsel")) && has_cmd("xdotool") {
            ("X11 xclip/xdotool ready", true)
        } else if has_cmd("xclip") || has_cmd("xsel") {
            ("Clipboard ready (install xdotool for Ctrl+V)", true)
        } else {
            ("Install xclip & xdotool for X11 paste", false)
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        ("Clipboard mode", true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_matches_sides_and_chords() {
        let left_alt = HotkeySpec {
            hotkey: "Alt".into(),
            side: 0,
            ..Default::default()
        };
        assert!(left_alt.matches(HotkeyKeyState {
            alt_l: true,
            ..Default::default()
        }));
        assert!(!left_alt.matches(HotkeyKeyState {
            alt_r: true,
            ..Default::default()
        }));

        let chord = HotkeySpec {
            hotkey: "Ctrl+Space".into(),
            ..Default::default()
        };
        assert!(!chord.matches(HotkeyKeyState {
            ctrl: true,
            ..Default::default()
        }));
        assert!(chord.matches(HotkeyKeyState {
            ctrl: true,
            space: true,
            ..Default::default()
        }));
    }

    #[test]
    fn hotkey_tracker_handles_hold_and_toggle_modes() {
        let (tx, rx) = mpsc::channel();
        let mut tracker = HotkeyTracker::default();
        assert!(tracker.step_with_cancel(true, false, false, &tx));
        assert!(tracker.step_with_cancel(true, false, false, &tx));
        assert!(tracker.step_with_cancel(false, false, false, &tx));
        assert!(tracker.step_with_cancel(true, false, true, &tx));
        assert!(tracker.step_with_cancel(false, true, true, &tx));
        let events: Vec<AppEvent> = rx.try_iter().collect();
        assert!(matches!(events.first(), Some(AppEvent::HotkeyDictationSet(true))));
        assert!(matches!(events.get(1), Some(AppEvent::HotkeyDictationSet(false))));
        assert!(matches!(events.get(2), Some(AppEvent::HotkeyDictationToggle)));
        assert!(matches!(events.get(3), Some(AppEvent::HotkeyDictationCancel)));
        assert_eq!(events.len(), 4);
    }
}
