//! One `PassGen` per session: a second start shows the running window and exits.

use std::ptr;
use std::time::{Duration, Instant};

#[cfg(not(test))]
use windows_sys::Win32::Foundation::BOOL;
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT,
    WAIT_ABANDONED, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW,
    FindWindowExW, HWND_MESSAGE, MSGFLT_ALLOW, RegisterClassW, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_APP, WNDCLASSW,
};
#[cfg(not(test))]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
    SetForegroundWindow, ShowWindow,
};

pub const NAME: &str = "Local\\PassGen-SingleInstance";
/// Carries no data: all it can do is show the window.
const WM_SHOW: u32 = WM_APP + 1;

/// False when another copy showed its window, so this one should exit. Anything that goes
/// wrong returns true: a second window beats none.
pub fn claim(name: &str, patience: Duration) -> bool {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let start = Instant::now();
    let mut mutex: HANDLE = ptr::null_mut();
    loop {
        if mutex.is_null() {
            // SAFETY: `name` is a null-terminated UTF-16 string. The handle is never closed, so
            // Windows frees the mutex when the process ends, also after a crash.
            let (handle, error) = unsafe {
                let handle = CreateMutexW(ptr::null(), 1, name.as_ptr());
                (handle, GetLastError())
            };
            if !handle.is_null() && error != ERROR_ALREADY_EXISTS {
                listen(&name);
                return true;
            }
            // Access denied means an elevated copy owns it.
            if handle.is_null() && error != ERROR_ACCESS_DENIED {
                return true;
            }
            mutex = handle;
        }
        if show_running(&name) {
            return false;
        }
        // No answer: the other copy is starting or closing.
        if mutex.is_null() {
            std::thread::sleep(Duration::from_millis(100));
        // SAFETY: `mutex` is a handle returned by `CreateMutexW`.
        } else if matches!(
            unsafe { WaitForSingleObject(mutex, 100) },
            WAIT_OBJECT_0 | WAIT_ABANDONED
        ) {
            listen(&name);
            return true;
        }
        if start.elapsed() >= patience {
            return true;
        }
    }
}

/// Hidden window that receives `WM_SHOW`; the UI event loop on this thread dispatches it.
fn listen(name: &[u16]) {
    // SAFETY: `name` outlives both calls, the class keeps its own copy, and `proc` matches the
    // window procedure signature.
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(proc);
        class.hInstance = instance;
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&raw const class);
        let hwnd = CreateWindowExW(
            0,
            name.as_ptr(),
            ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        if !hwnd.is_null() {
            // Lets a normal start reach a copy that runs as administrator.
            ChangeWindowMessageFilterEx(hwnd, WM_SHOW, MSGFLT_ALLOW, ptr::null_mut());
        }
    }
}

/// True when a running copy answered that its window is now showing.
fn show_running(name: &[u16]) -> bool {
    // SAFETY: `name` is null-terminated and `reply` is a valid out pointer.
    unsafe {
        let hwnd = FindWindowExW(HWND_MESSAGE, ptr::null_mut(), name.as_ptr(), ptr::null());
        if hwnd.is_null() {
            return false;
        }
        let mut pid = 0;
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, &raw mut pid);
        AllowSetForegroundWindow(pid);
        let mut reply = 0;
        SendMessageTimeoutW(hwnd, WM_SHOW, 0, 0, SMTO_ABORTIFHUNG, 500, &raw mut reply) != 0
            && reply == 1
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_SHOW {
        return LRESULT::from(raise());
    }
    // SAFETY: forwards the arguments Windows passed in.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Restores and fronts the main window. False once it is hidden for closing.
#[cfg(not(test))]
fn raise() -> bool {
    unsafe extern "system" fn find(hwnd: HWND, found: LPARAM) -> BOOL {
        let mut pid = 0;
        let mut title = [0u16; 16];
        // SAFETY: `hwnd` comes from `EnumWindows`, `found` points at the caller's `HWND`, and
        // the title length passed matches the buffer.
        unsafe {
            GetWindowThreadProcessId(hwnd, &raw mut pid);
            let len = GetWindowTextW(hwnd, title.as_mut_ptr(), 16);
            let len = usize::try_from(len).unwrap_or(0).min(title.len());
            if pid == std::process::id()
                && IsWindowVisible(hwnd) != 0
                && String::from_utf16_lossy(&title[..len]) == "PassGen"
            {
                *(found as *mut HWND) = hwnd;
                return 0;
            }
        }
        1
    }

    let mut hwnd: HWND = ptr::null_mut();
    // SAFETY: `EnumWindows` calls `find` synchronously while `hwnd` is alive.
    unsafe {
        EnumWindows(Some(find), (&raw mut hwnd) as LPARAM);
        if hwnd.is_null() {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
    true
}

#[cfg(test)]
const fn raise() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW};

    #[test]
    fn second_claim_defers_to_a_live_copy_only() {
        let name = format!("Local\\PassGen-test-{}", std::process::id());
        let (ready_tx, ready) = mpsc::channel();
        let (stop, stop_rx) = mpsc::channel::<()>();
        let held = name.clone();
        let first = std::thread::spawn(move || {
            ready_tx.send(claim(&held, Duration::ZERO)).ok();
            while stop_rx.try_recv() == Err(mpsc::TryRecvError::Empty) {
                // SAFETY: `msg` is a valid out buffer; peeking delivers sent messages.
                unsafe {
                    let mut msg: MSG = std::mem::zeroed();
                    PeekMessageW(&raw mut msg, ptr::null_mut(), 0, 0, PM_REMOVE);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            // Exits owning the mutex, like a crash.
        });
        assert_eq!(ready.recv(), Ok(true));
        assert!(!claim(&name, Duration::from_secs(2)));
        stop.send(()).ok();
        assert!(first.join().is_ok());
        assert!(claim(&name, Duration::from_secs(2)));
    }
}
