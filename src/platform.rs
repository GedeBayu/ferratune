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
