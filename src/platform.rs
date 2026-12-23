//! Thin platform wrappers. Everything here is read-only in milestone 1.

#[derive(Debug, Clone, Default)]
pub struct GpuInfo {
    pub name: String,
    pub vram_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct RamModule {
    pub capacity_bytes: u64,
    pub speed_mhz: u32,
}

/// Whether this process is actually elevated (UAC token), not merely
/// whether the user belongs to the Administrators group.
#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut core::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

/// Best dedicated GPU via DXGI adapter enumeration (name + VRAM).
/// Usage percentage is not exposed here; the UI says so honestly.
#[cfg(windows)]
pub fn gpu_info() -> Option<GpuInfo> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut best: Option<GpuInfo> = None;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            if let Ok(desc) = adapter.GetDesc1() {
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let name = String::from_utf16_lossy(
                    &desc.Description[..desc
                        .Description
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(desc.Description.len())],
                );
                let info = GpuInfo {
                    name,
                    vram_bytes: desc.DedicatedVideoMemory as u64,
                };
                if best
                    .as_ref()
                    .map(|b| info.vram_bytes > b.vram_bytes)
                    .unwrap_or(true)
                {
                    best = Some(info);
                }
            }
        }
        best
    }
}

#[cfg(not(windows))]
pub fn gpu_info() -> Option<GpuInfo> {
    None
}

/// Installed RAM modules (for the single/dual-channel recommendation).
/// Read once at startup through CIM; hidden window, no shell shown.
#[cfg(windows)]
pub fn ram_modules() -> Vec<RamModule> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance Win32_PhysicalMemory | ForEach-Object { \"$($_.Capacity),$($_.Speed)\" }",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.trim().split(',');
            let capacity_bytes = parts.next()?.parse().ok()?;
            let speed_mhz = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            Some(RamModule {
                capacity_bytes,
                speed_mhz,
            })
        })
        .collect()
}

#[cfg(not(windows))]
pub fn ram_modules() -> Vec<RamModule> {
    Vec::new()
}

/// (bytes, item count) currently in the Recycle Bin, all drives.
#[cfg(windows)]
pub fn recycle_bin_size() -> (u64, usize) {
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    unsafe {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        if SHQueryRecycleBinW(None, &mut info).is_ok() {
            (info.i64Size.max(0) as u64, info.i64NumItems.max(0) as usize)
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
pub fn recycle_bin_size() -> (u64, usize) {
    (0, 0)
}

#[cfg(windows)]
pub fn empty_recycle_bin() -> bool {
    use windows::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };
    unsafe {
        SHEmptyRecycleBinW(
            None,
            None,
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
        .is_ok()
    }
}

#[cfg(not(windows))]
pub fn empty_recycle_bin() -> bool {
    false
}

/// Run this exe elevated (UAC prompt) with the given arguments and wait.
/// Returns false when the user declines UAC or spawning fails.
#[cfg(windows)]
pub fn run_elevated(args: &str) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = HSTRING::from("runas");
    let file = HSTRING::from(exe.to_string_lossy().as_ref());
    let params = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info).is_err() || info.hProcess.is_invalid() {
            return false;
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        code == 0
    }
}

#[cfg(not(windows))]
pub fn run_elevated(_args: &str) -> bool {
    false
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Recycle Bin size for one drive root like "E:\\" (None = all drives).
#[cfg(windows)]
pub fn recycle_bin_size_drive(root: Option<&str>) -> (u64, usize) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    unsafe {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        let w = root.map(wide);
        let ptr = w
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null());
        if SHQueryRecycleBinW(ptr, &mut info).is_ok() {
            (info.i64Size.max(0) as u64, info.i64NumItems.max(0) as usize)
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
pub fn recycle_bin_size_drive(_root: Option<&str>) -> (u64, usize) {
    (0, 0)
}

#[cfg(windows)]
pub fn empty_recycle_bin_drive(root: &str) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };
    let w = wide(root);
    unsafe {
        SHEmptyRecycleBinW(
            None,
            PCWSTR(w.as_ptr()),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
        .is_ok()
    }
}

#[cfg(not(windows))]
pub fn empty_recycle_bin_drive(_root: &str) -> bool {
    false
}

/// Move a file to the Recycle Bin (reversible), never permanent delete.
#[cfg(windows)]
pub fn move_to_recycle_bin(path: &std::path::Path) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
        SHFILEOPSTRUCTW,
    };
    // pFrom must be double-null terminated.
    let mut from: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    from.push(0);
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}

#[cfg(not(windows))]
pub fn move_to_recycle_bin(_path: &std::path::Path) -> bool {
    false
}

pub const APP_USER_MODEL_ID: &str = "GedeBayu.FerraTune";

/// Register a toast identity so notifications say "FerraTune" instead of
/// the default Windows PowerShell identity.
#[cfg(windows)]
pub fn ensure_toast_identity() {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_USER_MODEL_ID));
        let path = HSTRING::from(format!(
            "Software\\Classes\\AppUserModelId\\{APP_USER_MODEL_ID}"
        ));
        let mut key = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        ) != ERROR_SUCCESS
        {
            return;
        }
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        for (name, value) in [("DisplayName", "FerraTune"), ("IconUri", exe.as_str())] {
            let hname = HSTRING::from(name);
            let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
            let bytes: Vec<u8> = wide.iter().flat_map(|u| u.to_le_bytes()).collect();
            let _ = RegSetValueExW(key, PCWSTR(hname.as_ptr()), None, REG_SZ, Some(&bytes));
        }
        let _ = RegCloseKey(key);
    }
}

#[cfg(not(windows))]
pub fn ensure_toast_identity() {}

/// Native fallback to bring the main window back from the tray.
#[cfg(windows)]
pub fn show_main_window() {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };
    unsafe {
        if let Ok(hwnd) = FindWindowW(None, &HSTRING::from("FerraTune")) {
            if !hwnd.is_invalid() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn show_main_window() {}
