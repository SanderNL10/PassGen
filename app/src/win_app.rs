use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegCloseKey, RegCreateKeyW, RegDeleteTreeW,
    RegSetValueExW,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowThreadProcessId, ICON_BIG, ICON_SMALL, IMAGE_ICON,
    IsWindowVisible, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SW_SHOWNORMAL, SendMessageW,
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_SETICON,
};
use windows_sys::core::GUID;

pub const APP_USER_MODEL_ID: &str = "SanderNL10.PassGen";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

static CLSID_SHELL_LINK: GUID = GUID::from_u128(0x0002_1401_0000_0000_C000_0000_0000_0046);
static IID_ISHELL_LINK_W: GUID = GUID::from_u128(0x0002_14F9_0000_0000_C000_0000_0000_0046);
static IID_IPERSIST_FILE: GUID = GUID::from_u128(0x0000_010B_0000_0000_C000_0000_0000_0046);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Opens a web page in the default browser.
#[allow(unsafe_code)]
pub fn open_url(url: &str) {
    let (op, target) = (wide("open"), wide(url));
    // SAFETY: Both strings are null-terminated and outlive the call.
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[allow(unsafe_code)]
pub fn set_app_user_model_id() {
    let id = wide(APP_USER_MODEL_ID);
    // SAFETY: `id` is a valid null-terminated UTF-16 string.
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
}

/// Applies Windows 11 DWM rounded corners + subtle obsidian border (or Windows 10 rounded region)
/// and sets the embedded `.exe` icon on visible windows belonging to this process.
#[allow(unsafe_code)]
pub fn apply_rounded_corners_to_own_windows() {
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let my_pid = lparam as u32;
        let mut pid: u32 = 0;
        // SAFETY: Standard Win32 window enumeration callback for our own process's windows.
        unsafe {
            GetWindowThreadProcessId(hwnd, &raw mut pid);
            if pid == my_pid && IsWindowVisible(hwnd) != 0 {
                let pref = DWMWCP_ROUND;
                let hr = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&raw const pref).cast(),
                    u32::try_from(size_of::<i32>()).unwrap_or(4),
                );
                if hr == 0 {
                    // COLORREF 0x00BBGGRR: #28282c -> 0x002c2828
                    let border_color: u32 = 0x002C_2828;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_BORDER_COLOR as u32,
                        (&raw const border_color).cast(),
                        u32::try_from(size_of::<u32>()).unwrap_or(4),
                    );
                } else {
                    let mut rc = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    if GetWindowRect(hwnd, &raw mut rc) != 0 {
                        let w = (rc.right - rc.left).max(1);
                        let h = (rc.bottom - rc.top).max(1);
                        let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
                        let diam = ((16 * dpi) + 48) / 96;
                        let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, diam, diam);
                        if !rgn.is_null() {
                            SetWindowRgn(hwnd, rgn, 1);
                        }
                    }
                }

                let hinstance = GetModuleHandleW(ptr::null());
                let icon_res = ptr::without_provenance::<u16>(1);
                let icon_small = LoadImageW(hinstance, icon_res, IMAGE_ICON, 16, 16, LR_SHARED);
                if !icon_small.is_null() {
                    let _ =
                        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icon_small as isize);
                }
                let icon_big = LoadImageW(
                    hinstance,
                    icon_res,
                    IMAGE_ICON,
                    0,
                    0,
                    LR_DEFAULTSIZE | LR_SHARED,
                );
                if !icon_big.is_null() {
                    let _ = SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon_big as isize);
                }
            }
        }
        1
    }

    // SAFETY: `EnumWindows` invokes `cb` synchronously with our current process ID.
    #[allow(clippy::cast_possible_wrap)]
    unsafe {
        let pid = GetCurrentProcessId();
        let _ = EnumWindows(Some(cb), pid as LPARAM);
    }
}

/// Leaves this process's windows out of screenshots, recordings and screen sharing.
#[allow(unsafe_code)]
pub fn set_hidden_from_capture(hidden: bool) {
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let mut pid: u32 = 0;
        // SAFETY: `hwnd` comes from `EnumWindows`; only our own windows are changed.
        unsafe {
            GetWindowThreadProcessId(hwnd, &raw mut pid);
            if pid == GetCurrentProcessId() && IsWindowVisible(hwnd) != 0 {
                let affinity = if lparam == 0 {
                    WDA_NONE
                } else {
                    WDA_EXCLUDEFROMCAPTURE
                };
                SetWindowDisplayAffinity(hwnd, affinity);
            }
        }
        1
    }
    // SAFETY: `EnumWindows` calls `cb` synchronously.
    unsafe {
        EnumWindows(Some(cb), LPARAM::from(hidden));
    }
}

#[must_use]
pub fn start_menu_shortcut_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("PassGen.lnk"),
    )
}

#[must_use]
pub fn is_dev_or_test_binary(exe: &Path) -> bool {
    let lower = exe.to_string_lossy().to_ascii_lowercase();
    lower.contains("\\target\\") || lower.contains("\\deps\\")
}

// Minimal COM vtables for IShellLinkW and IPersistFile (zero external crates).
#[repr(C)]
struct IUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct IShellLinkWVtbl {
    base: IUnknownVtbl,
    get_path: *const c_void,
    get_id_list: *const c_void,
    set_id_list: *const c_void,
    get_description: *const c_void,
    set_description: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    get_working_directory: *const c_void,
    set_working_directory: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    get_arguments: *const c_void,
    set_arguments: *const c_void,
    get_hotkey: *const c_void,
    set_hotkey: *const c_void,
    get_show_cmd: *const c_void,
    set_show_cmd: *const c_void,
    get_icon_location: *const c_void,
    set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
    set_relative_path: *const c_void,
    resolve: *const c_void,
    set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
}

#[repr(C)]
struct IPersistFileVtbl {
    base: IUnknownVtbl,
    get_class_id: *const c_void,
    is_dirty: *const c_void,
    load: *const c_void,
    save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
    save_completed: *const c_void,
    get_cur_file: *const c_void,
}

#[allow(unsafe_code)]
fn create_shortcut_lnk(lnk_path: &Path, target_exe: &Path, work_dir: &Path) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    // SAFETY: Standard Win32 COM IShellLinkW + IPersistFile creation and release.
    unsafe {
        let hr_init = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let did_init = hr_init == 0 || hr_init == 1;

        let mut link_ptr: *mut c_void = ptr::null_mut();
        let hr = CoCreateInstance(
            &raw const CLSID_SHELL_LINK,
            ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &raw const IID_ISHELL_LINK_W,
            &raw mut link_ptr,
        );
        if hr < 0 || link_ptr.is_null() {
            if did_init {
                CoUninitialize();
            }
            return Err(format!("CoCreateInstance(ShellLink) failed: 0x{hr:08x}"));
        }

        let vtbl = &*(*link_ptr.cast::<*const IShellLinkWVtbl>());
        let target_w = wide(&target_exe.to_string_lossy());
        let dir_w = wide(&work_dir.to_string_lossy());
        let desc_w = wide("PassGen — Minimalist Cryptographic Password Generator");

        (vtbl.set_path)(link_ptr, target_w.as_ptr());
        (vtbl.set_working_directory)(link_ptr, dir_w.as_ptr());
        (vtbl.set_description)(link_ptr, desc_w.as_ptr());
        (vtbl.set_icon_location)(link_ptr, target_w.as_ptr(), 0);

        let mut pf_ptr: *mut c_void = ptr::null_mut();
        let hr_qi =
            (vtbl.base.query_interface)(link_ptr, &raw const IID_IPERSIST_FILE, &raw mut pf_ptr);
        let save_res = if hr_qi >= 0 && !pf_ptr.is_null() {
            let pf_vtbl = &*(*pf_ptr.cast::<*const IPersistFileVtbl>());
            let lnk_w = wide(&lnk_path.to_string_lossy());
            let hr_save = (pf_vtbl.save)(pf_ptr, lnk_w.as_ptr(), 1);
            (pf_vtbl.base.release)(pf_ptr);
            if hr_save >= 0 {
                Ok(())
            } else {
                Err(format!("IPersistFile::Save failed: 0x{hr_save:08x}"))
            }
        } else {
            Err(format!(
                "QueryInterface(IPersistFile) failed: 0x{hr_qi:08x}"
            ))
        };

        (vtbl.base.release)(link_ptr);
        if did_init {
            CoUninitialize();
        }
        save_res
    }
}

#[allow(unsafe_code)]
fn reg_set_sz(hkey: HKEY, name: Option<&str>, value: &str) {
    let val_w = wide(value);
    let name_w = name.map(wide);
    let name_ptr = name_w.as_ref().map_or(ptr::null(), Vec::as_ptr);
    let byte_len = u32::try_from(val_w.len().saturating_mul(2)).unwrap_or(u32::MAX);
    // SAFETY: `hkey` is an open registry key and `val_w` is null-terminated UTF-16.
    unsafe {
        RegSetValueExW(
            hkey,
            name_ptr,
            0,
            REG_SZ,
            val_w.as_ptr().cast::<u8>(),
            byte_len,
        );
    }
}

#[allow(unsafe_code)]
fn reg_set_dword(hkey: HKEY, name: &str, value: u32) {
    let name_w = wide(name);
    let byte_len = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: `hkey` is an open registry key and `value` is a stack `u32`.
    unsafe {
        RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_DWORD,
            (&raw const value).cast::<u8>(),
            byte_len,
        );
    }
}

#[allow(unsafe_code)]
fn reg_open_or_create(subkey: &str) -> Result<HKEY, String> {
    let sub_w = wide(subkey);
    let mut hkey: HKEY = ptr::null_mut();
    // SAFETY: Creates/opens an HKCU subkey owned by the current user.
    let res = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, sub_w.as_ptr(), &raw mut hkey) };
    if res != 0 || hkey.is_null() {
        return Err(format!("Registry create failed ({subkey}): {res}"));
    }
    Ok(hkey)
}

/// Registers Passgen as a per-user Windows 10/11 app:
/// - Start Menu shortcut (`Passgen.lnk`)
/// - `App Paths\Passgen.exe` (`Win+R` -> `passgen`)
/// - `Uninstall\Passgen` (Windows Settings > Installed Apps)
///
/// # Errors
/// Returns an error string if the Start Menu shortcut cannot be created.
#[allow(unsafe_code)]
pub fn register_windows_app(exe_path: &Path) -> Result<(), String> {
    let work_dir = exe_path.parent().unwrap_or_else(|| Path::new("."));
    let lnk = start_menu_shortcut_path().ok_or_else(|| "APPDATA not set".to_owned())?;
    create_shortcut_lnk(&lnk, exe_path, work_dir)?;

    let exe_str = exe_path.to_string_lossy().into_owned();
    let dir_str = work_dir.to_string_lossy().into_owned();
    let size_kb = fs::metadata(exe_path)
        .ok()
        .and_then(|m| u32::try_from((m.len() / 1024).max(1)).ok())
        .unwrap_or(4000);

    if let Ok(hk) =
        reg_open_or_create(r"Software\Microsoft\Windows\CurrentVersion\App Paths\PassGen.exe")
    {
        reg_set_sz(hk, None, &exe_str);
        reg_set_sz(hk, Some("Path"), &dir_str);
        unsafe { RegCloseKey(hk) };
    }

    if let Ok(hk) =
        reg_open_or_create(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PassGen")
    {
        reg_set_sz(hk, Some("DisplayName"), "PassGen");
        reg_set_sz(hk, Some("DisplayVersion"), CURRENT_VERSION);
        reg_set_sz(hk, Some("Publisher"), "SanderNL10");
        reg_set_sz(hk, Some("DisplayIcon"), &format!("{exe_str},0"));
        reg_set_sz(hk, Some("InstallLocation"), &dir_str);
        reg_set_sz(
            hk,
            Some("UninstallString"),
            &format!("\"{exe_str}\" --uninstall"),
        );
        reg_set_sz(
            hk,
            Some("URLInfoAbout"),
            "https://github.com/SanderNL10/passgen",
        );
        reg_set_dword(hk, "EstimatedSize", size_kb);
        reg_set_dword(hk, "NoModify", 1);
        reg_set_dword(hk, "NoRepair", 1);
        unsafe { RegCloseKey(hk) };
    }

    Ok(())
}

/// Removes Start Menu shortcut and per-user Windows App / Installed Apps registry entries.
#[allow(unsafe_code)]
pub fn unregister_windows_app() {
    if let Some(lnk) = start_menu_shortcut_path()
        && lnk.exists()
    {
        let _ = fs::remove_file(lnk);
    }
    for sub in [
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PassGen",
        r"Software\Microsoft\Windows\CurrentVersion\App Paths\PassGen.exe",
    ] {
        let sub_w = wide(sub);
        unsafe {
            RegDeleteTreeW(HKEY_CURRENT_USER, sub_w.as_ptr());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_dev_and_test_binaries() {
        assert!(is_dev_or_test_binary(Path::new(
            r"C:\repo\app\target\debug\deps\Passgen-abc.exe"
        )));
        assert!(is_dev_or_test_binary(Path::new(
            r"C:\repo\app\target\debug\Passgen.exe"
        )));
        assert!(is_dev_or_test_binary(Path::new(
            r"C:\repo\app\target\release\Passgen.exe"
        )));
        assert!(is_dev_or_test_binary(Path::new(
            r"C:\repo\app\target\release-fast\Passgen.exe"
        )));
        assert!(!is_dev_or_test_binary(Path::new(
            r"C:\Users\Sander\Downloads\code\Password Generator\Passgen.exe"
        )));
    }
}
