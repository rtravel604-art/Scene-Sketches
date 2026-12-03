//! Platform helpers. On Windows: real pen pressure (WM_POINTER), every pointer
//! sample between frames (smooth strokes on tablets), and quiet window placement
//! for the --screenshot check.

#[derive(Clone, Copy, Debug)]
pub struct PenSample {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
}

#[cfg(windows)]
mod imp {
    use super::PenSample;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::UI::Input::Pointer::{GetPointerPenInfo, GetPointerType, POINTER_PEN_INFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    static ORIG: AtomicIsize = AtomicIsize::new(0);
    static HWND_V: AtomicIsize = AtomicIsize::new(0);
    static PRESSURE: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0
    static IS_PEN: AtomicBool = AtomicBool::new(false);
    static SAMPLES: Mutex<Vec<PenSample>> = Mutex::new(Vec::new());
    static PREV_FG: AtomicIsize = AtomicIsize::new(0);

    const PT_PEN: u32 = 3;

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match msg {
                WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP => {
                    let id = (wp & 0xFFFF) as u32;
                    let mut t: i32 = 0;
                    if GetPointerType(id, &mut t as *mut i32 as *mut _) != 0 && t as u32 == PT_PEN {
                        let mut info: POINTER_PEN_INFO = std::mem::zeroed();
                        if GetPointerPenInfo(id, &mut info) != 0 {
                            let p = (info.pressure as f32 / 1024.0).clamp(0.0, 1.0);
                            PRESSURE.store(p.to_bits(), Ordering::Relaxed);
                            IS_PEN.store(true, Ordering::Relaxed);
                        }
                    } else {
                        IS_PEN.store(false, Ordering::Relaxed);
                        PRESSURE.store(1.0f32.to_bits(), Ordering::Relaxed);
                    }
                }
                WM_MOUSEMOVE | WM_LBUTTONDOWN => {
                    let x = (lp & 0xFFFF) as i16 as f32;
                    let y = ((lp >> 16) & 0xFFFF) as i16 as f32;
                    let pressure = if IS_PEN.load(Ordering::Relaxed) { f32::from_bits(PRESSURE.load(Ordering::Relaxed)) } else { 1.0 };
                    if let Ok(mut s) = SAMPLES.lock() {
                        if s.len() < 4096 {
                            s.push(PenSample { x, y, pressure });
                        }
                    }
                }
                _ => {}
            }
            let orig = ORIG.load(Ordering::Relaxed);
            let f: WNDPROC = std::mem::transmute(orig);
            CallWindowProcW(f, hwnd, msg, wp, lp)
        }
    }

    pub fn remember_foreground() {
        unsafe {
            PREV_FG.store(GetForegroundWindow() as isize, Ordering::Relaxed);
        }
    }

    fn find_window() -> HWND {
        let h = HWND_V.load(Ordering::Relaxed);
        if h != 0 {
            return h as HWND;
        }
        let class: Vec<u16> = "MINIQUADAPP\0".encode_utf16().collect();
        let title: Vec<u16> = format!("{}\0", crate::APP_TITLE).encode_utf16().collect();
        let h = unsafe { FindWindowW(class.as_ptr(), title.as_ptr()) };
        HWND_V.store(h as isize, Ordering::Relaxed);
        h
    }

    pub fn install() -> bool {
        let h = find_window();
        if h.is_null() {
            return false;
        }
        if ORIG.load(Ordering::Relaxed) != 0 {
            return true;
        }
        unsafe {
            let old = SetWindowLongPtrW(h, GWLP_WNDPROC, proc as usize as isize);
            ORIG.store(old, Ordering::Relaxed);
        }
        true
    }

    /// Pointer samples since the last call, in window client pixels scaled to `screen` size.
    pub fn take_samples(screen_w: f32, screen_h: f32) -> Vec<PenSample> {
        let mut v = match SAMPLES.lock() {
            Ok(mut s) => std::mem::take(&mut *s),
            Err(_) => vec![],
        };
        let h = find_window();
        if !h.is_null() {
            let mut r: RECT = unsafe { std::mem::zeroed() };
            unsafe {
                GetClientRect(h, &mut r);
            }
            let cw = (r.right - r.left).max(1) as f32;
            let ch = (r.bottom - r.top).max(1) as f32;
            let sx = screen_w / cw;
            let sy = screen_h / ch;
            if (sx - 1.0).abs() > 0.01 || (sy - 1.0).abs() > 0.01 {
                for s in v.iter_mut() {
                    s.x *= sx;
                    s.y *= sy;
                }
            }
        }
        v
    }

    pub fn pen_active() -> bool {
        IS_PEN.load(Ordering::Relaxed)
    }

    pub fn current_pressure() -> f32 {
        if IS_PEN.load(Ordering::Relaxed) { f32::from_bits(PRESSURE.load(Ordering::Relaxed)) } else { 1.0 }
    }

    /// Send the window behind the others and give focus back to whoever had it.
    pub fn send_to_back() {
        let h = find_window();
        if h.is_null() {
            return;
        }
        unsafe {
            SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let prev = PREV_FG.load(Ordering::Relaxed);
            if prev != 0 && prev as HWND != h {
                SetForegroundWindow(prev as HWND);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::PenSample;
    pub fn remember_foreground() {}
    pub fn install() -> bool {
        false
    }
    pub fn take_samples(_w: f32, _h: f32) -> Vec<PenSample> {
        vec![]
    }
    pub fn pen_active() -> bool {
        false
    }
    pub fn current_pressure() -> f32 {
        1.0
    }
    pub fn send_to_back() {}
}

pub use imp::*;
