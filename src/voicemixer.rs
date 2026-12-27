//! VoiceMixer tab backend: VoiceMeeter Remote API (dynamic DLL) and
//! Windows endpoint volume. Logic ported from the user's VoiceMixer.

use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct StripState {
    pub label: String,
    pub is_bus: bool,
    pub idx: i32,
    pub gain: f32,
    pub mute: bool,
    pub a1: bool,
    pub b1: bool,
}

#[derive(Debug, Clone, Default)]
pub struct VmSnapshot {
    pub dll_found: bool,
    pub connected: bool,
    pub strips: Vec<StripState>,
    pub output_volume: u32,
    pub apps: Vec<AppVolume>,
    pub input_volume: u32,
    pub log: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AppVolume {
    pub name: String,
    pub pid: u32,
    pub volume: u32,
    pub mute: bool,
    pub bound: bool,
}

pub struct VoiceMixer {
    inner: Mutex<Inner>,
}

struct Inner {
    snapshot: VmSnapshot,
    bound_apps: std::collections::HashMap<String, f32>,
    #[allow(dead_code)]
    last_master: Option<u32>,
    #[cfg(windows)]
    bridge: Option<win::Bridge>,
}

impl Default for VoiceMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceMixer {
    pub fn new() -> Self {
        let mut inner = Inner {
            snapshot: VmSnapshot::default(),
            bound_apps: load_bound(),
            last_master: None,
            #[cfg(windows)]
            bridge: None,
        };
        #[cfg(windows)]
        {
            let (bridge, log) = win::Bridge::new();
            inner.snapshot.dll_found = bridge.dll_found;
            inner.snapshot.connected = bridge.connected;
            inner.snapshot.log = log;
            inner.bridge = Some(bridge);
        }
        #[cfg(not(windows))]
        {
            inner.snapshot.log = vec!["VoiceMixer hanya tersedia di Windows.".to_string()];
        }
        let mixer = Self {
            inner: Mutex::new(inner),
        };
        mixer.refresh();
        mixer
    }

    #[allow(unused_mut)]
    pub fn refresh(&self) -> VmSnapshot {
        let mut inner = self.inner.lock().unwrap();
        #[cfg(windows)]
        {
            if let Some(bridge) = &inner.bridge {
                let (found, connected, strips) =
                    (bridge.dll_found, bridge.connected, bridge.strips());
                inner.snapshot.dll_found = found;
                inner.snapshot.connected = connected;
                inner.snapshot.strips = strips;
            }
            inner.snapshot.output_volume = win::endpoint_volume(false, None);
            inner.snapshot.input_volume = win::endpoint_volume(true, None);
            let master = inner.snapshot.output_volume;
            if let Some(prev) = inner.last_master {
                if prev.abs_diff(master) >= 2 {
                    let bound = inner.bound_apps.clone();
                    for app in win::app_volumes() {
                        if let Some(offset) = bound.get(&app.name) {
                            let target = (master as f32 + offset).clamp(0.0, 100.0);
                            if (app.volume as f32 - target).abs() < 1.0 {
                                continue;
                            }
                            win::set_app_volume_f32(app.pid, target / 100.0);
                            let name = &app.name;
                            crate::config::log_line(&format!(
                            "VoiceMixer bind: {name} -> {target:.1}% (master {master}%, selisih {offset:.1})"
                        ));
                        }
                    }
                }
            }
            inner.last_master = Some(master);
            let bound = inner.bound_apps.clone();
            inner.snapshot.apps = win::app_volumes()
                .into_iter()
                .map(|mut app| {
                    app.bound = bound.contains_key(&app.name);
                    app
                })
                .collect();
        }
        let mut snapshot = inner.snapshot.clone();
        let app_log = crate::config::read_log();
        let tail: Vec<String> = app_log
            .lines()
            .rev()
            .take(30)
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        snapshot.log.extend(tail);
        snapshot
    }

    #[allow(unused_mut, unused_variables)]
    pub fn reconnect(&self) {
        let mut inner = self.inner.lock().unwrap();
        #[cfg(windows)]
        {
            let (bridge, log) = win::Bridge::new();
            inner.snapshot.dll_found = bridge.dll_found;
            inner.snapshot.connected = bridge.connected;
            inner.snapshot.log.extend(log);
            inner.bridge = Some(bridge);
        }
    }

    pub fn set_gain(&self, is_bus: bool, idx: i32, gain: f32) {
        self.set_param(
            &format!("{}[{}].Gain", if is_bus { "Bus" } else { "Strip" }, idx),
            gain,
        );
    }

    pub fn set_flag(&self, is_bus: bool, idx: i32, param: &str, value: bool) {
        self.set_param(
            &format!(
                "{}[{}].{}",
                if is_bus { "Bus" } else { "Strip" },
                idx,
                param
            ),
            if value { 1.0 } else { 0.0 },
        );
    }

    #[allow(unused_variables)]
    fn set_param(&self, target: &str, value: f32) {
        let inner = self.inner.lock().unwrap();
        #[cfg(windows)]
        if let Some(bridge) = &inner.bridge {
            bridge.set_param(target, value);
        }
        #[cfg(not(windows))]
        let _ = (target, value);
    }

    pub fn set_output_volume(&self, volume: u32) {
        #[cfg(windows)]
        {
            let mut inner = self.inner.lock().unwrap();
            for app in win::app_volumes() {
                if let Some(offset) = inner.bound_apps.get(&app.name).copied() {
                    let target = (volume as f32 + offset).clamp(0.0, 100.0);
                    crate::config::log_line(&format!(
                        "VoiceMixer bind: {} -> {:.1}% (master {}%, selisih {:.1})",
                        app.name, target, volume, offset
                    ));
                    win::set_app_volume_f32(app.pid, target / 100.0);
                }
            }
            inner.last_master = Some(volume);
            win::endpoint_volume(false, Some(volume));
        }
        #[cfg(not(windows))]
        let _ = volume;
    }

    pub fn set_input_volume(&self, volume: u32) {
        #[cfg(windows)]
        win::endpoint_volume(true, Some(volume));
        #[cfg(not(windows))]
        let _ = volume;
    }

    pub fn set_app_volume(&self, pid: u32, volume: u32) {
        #[cfg(windows)]
        {
            win::set_app_volume(pid, Some(volume), None);
            let mut inner = self.inner.lock().unwrap();
            if let Some(master) = inner.last_master {
                if master > 0 {
                    let names: Vec<String> = win::app_volumes()
                        .into_iter()
                        .filter(|app| app.pid == pid && inner.bound_apps.contains_key(&app.name))
                        .map(|app| app.name)
                        .collect();
                    for name in names {
                        inner.bound_apps.insert(name, volume as f32 - master as f32);
                    }
                    save_bound(&inner.bound_apps);
                }
            }
        }
        #[cfg(not(windows))]
        let _ = (pid, volume);
    }

    pub fn set_app_mute(&self, pid: u32, mute: bool) {
        #[cfg(windows)]
        win::set_app_volume(pid, None, Some(mute));
        #[cfg(not(windows))]
        let _ = (pid, mute);
    }

    pub fn set_app_bound(&self, name: &str, bound: bool) {
        let mut inner = self.inner.lock().unwrap();
        if bound {
            #[cfg(windows)]
            {
                let master = inner.last_master.unwrap_or(0);
                let offset = win::app_volumes()
                    .into_iter()
                    .find(|app| app.name == name)
                    .map(|app| app.volume as f32 - master as f32)
                    .unwrap_or(0.0);
                inner.bound_apps.insert(name.to_string(), offset);
            }
            #[cfg(not(windows))]
            inner.bound_apps.insert(name.to_string(), 0.0);
        } else {
            inner.bound_apps.remove(name);
        }
        save_bound(&inner.bound_apps);
    }

    pub fn launch_banana(&self) {
        #[cfg(windows)]
        {
            for candidate in [
                r"C:\Program Files (x86)\VB\Voicemeeter\voicemeeterpro.exe",
                r"C:\Program Files\VB\Voicemeeter\voicemeeterpro.exe",
                r"C:\Program Files (x86)\VB\Voicemeeter\voicemeeter8x64.exe",
                r"C:\Program Files\VB\Voicemeeter\voicemeeter8x64.exe",
            ] {
                if std::path::Path::new(candidate).exists() {
                    let _ = std::process::Command::new(candidate).spawn();
                    crate::config::log_line("VoiceMixer: menjalankan VoiceMeeter Banana.");
                    return;
                }
            }
            crate::config::log_line("VoiceMixer: executable VoiceMeeter tidak ditemukan.");
        }
    }

    pub fn show_window(&self) {
        // VBVMR SetParameterFloat "Command.Show" = 1 shows the GUI.
        self.set_param("Command.Show", 1.0);
    }
}

#[cfg(windows)]
mod win {
    use super::{AppVolume, StripState};
    use std::ffi::{c_char, c_float, c_long, CString};
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Foundation::FreeLibrary;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2,
        IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type FnLogin = unsafe extern "C" fn() -> c_long;
    type FnLogout = unsafe extern "C" fn() -> c_long;
    type FnSetParamFloat = unsafe extern "C" fn(*const c_char, c_float) -> c_long;
    type FnGetParamFloat = unsafe extern "C" fn(*const c_char, *mut c_float) -> c_long;

    pub struct Bridge {
        hmod: isize,
        pub dll_found: bool,
        pub connected: bool,
        logout: Option<FnLogout>,
        set_param_float: Option<FnSetParamFloat>,
        get_param_float: Option<FnGetParamFloat>,
    }

    unsafe impl Send for Bridge {}

    impl Bridge {
        pub fn new() -> (Self, Vec<String>) {
            let mut log = Vec::new();
            let mut bridge = Self {
                hmod: 0,
                dll_found: false,
                connected: false,
                logout: None,
                set_param_float: None,
                get_param_float: None,
            };
            let dll = [
                r"C:\Program Files (x86)\VB\Voicemeeter\VoicemeeterRemote64.dll",
                r"C:\Program Files\VB\Voicemeeter\VoicemeeterRemote64.dll",
            ]
            .iter()
            .map(std::path::PathBuf::from)
            .find(|p| p.exists());
            let Some(dll) = dll else {
                log.push("DLL VoiceMeeter tidak ditemukan.".to_string());
                return (bridge, log);
            };
            bridge.dll_found = true;
            log.push(format!("Cari DLL VoiceMeeter: {} -> ADA", dll.display()));
            unsafe {
                let wide: Vec<u16> = dll
                    .to_string_lossy()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                if let Ok(h) = LoadLibraryW(PCWSTR(wide.as_ptr())) {
                    bridge.hmod = h.0 as isize;
                    let sym = |name: &str| {
                        let c = CString::new(name).unwrap();
                        GetProcAddress(h, windows::core::PCSTR(c.as_ptr() as *const u8))
                    };
                    let login: Option<FnLogin> = sym("VBVMR_Login").map(|f| std::mem::transmute(f));
                    bridge.logout = sym("VBVMR_Logout").map(|f| std::mem::transmute(f));
                    bridge.set_param_float =
                        sym("VBVMR_SetParameterFloat").map(|f| std::mem::transmute(f));
                    bridge.get_param_float =
                        sym("VBVMR_GetParameterFloat").map(|f| std::mem::transmute(f));
                    log.push(format!("DLL VoiceMeeter termuat: {}", dll.display()));
                    if let Some(login) = login {
                        let rc = login();
                        bridge.connected = rc == 0 || rc == 1;
                        log.push(format!("VoiceMeeter: VBVMR_Login -> {rc}"));
                    }
                } else {
                    log.push("Gagal memuat DLL VoiceMeeter.".to_string());
                }
            }
            (bridge, log)
        }

        pub fn set_param(&self, target: &str, value: f32) {
            if let (Some(f), Ok(c)) = (self.set_param_float, CString::new(target)) {
                unsafe {
                    f(c.as_ptr(), value);
                }
            }
        }

        fn get_param(&self, target: &str) -> f32 {
            if let (Some(f), Ok(c)) = (self.get_param_float, CString::new(target)) {
                let mut v = 0.0f32;
                unsafe {
                    if f(c.as_ptr(), &mut v) == 0 {
                        return v;
                    }
                }
            }
            0.0
        }

        pub fn strips(&self) -> Vec<StripState> {
            let defs = [
                ("Mic — Input 1", false, 0),
                ("Musik — VAIO", false, 3),
                ("Bus B1 — ke Discord", true, 4),
            ];
            defs.iter()
                .map(|(label, is_bus, idx)| {
                    let prefix = if *is_bus { "Bus" } else { "Strip" };
                    StripState {
                        label: label.to_string(),
                        is_bus: *is_bus,
                        idx: *idx,
                        gain: self.get_param(&format!("{prefix}[{idx}].Gain")),
                        mute: self.get_param(&format!("{prefix}[{idx}].Mute")) > 0.5,
                        a1: !is_bus && self.get_param(&format!("Strip[{idx}].A1")) > 0.5,
                        b1: !is_bus && self.get_param(&format!("Strip[{idx}].B1")) > 0.5,
                    }
                })
                .collect()
        }
    }

    impl Drop for Bridge {
        fn drop(&mut self) {
            unsafe {
                if let Some(logout) = self.logout {
                    logout();
                }
                if self.hmod != 0 {
                    let _ = FreeLibrary(windows::Win32::Foundation::HMODULE(
                        self.hmod as *mut core::ffi::c_void,
                    ));
                }
            }
        }
    }

    pub fn endpoint_volume(input: bool, set: Option<u32>) -> u32 {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL);
            let Ok(enumerator) = enumerator else {
                return 0;
            };
            let flow = if input { eCapture } else { eRender };
            let Ok(device) = enumerator.GetDefaultAudioEndpoint(flow, eConsole) else {
                return 0;
            };
            let Ok(volume) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else {
                return 0;
            };
            if let Some(v) = set {
                let _ = volume.SetMasterVolumeLevelScalar(v as f32 / 100.0, std::ptr::null());
            }
            volume
                .GetMasterVolumeLevelScalar()
                .map(|v| (v * 100.0).round() as u32)
                .unwrap_or(0)
        }
    }
    fn session_volumes() -> Vec<(u32, ISimpleAudioVolume)> {
        let mut out = Vec::new();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return out;
            };
            let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
                return out;
            };
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                return out;
            };
            let Ok(sessions) = manager.GetSessionEnumerator() else {
                return out;
            };
            let count = sessions.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(control) = sessions.GetSession(i) else {
                    continue;
                };
                let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let pid = control2.GetProcessId().unwrap_or(0);
                if pid == 0 {
                    continue;
                }
                if let Ok(volume) = control.cast::<ISimpleAudioVolume>() {
                    out.push((pid, volume));
                }
            }
        }
        out
    }

    pub fn app_volumes() -> Vec<AppVolume> {
        let mut system = sysinfo::System::new();
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let mut apps: Vec<AppVolume> = Vec::new();
        for (pid, volume) in session_volumes() {
            let name = system
                .process(sysinfo::Pid::from_u32(pid))
                .map(|p| p.name().to_string_lossy().to_string())
                .unwrap_or_else(|| format!("PID {pid}"));
            let level = unsafe { volume.GetMasterVolume().unwrap_or(0.0) };
            let mute = unsafe { volume.GetMute().map(|b| b.as_bool()).unwrap_or(false) };
            if let Some(existing) = apps.iter_mut().find(|a: &&mut AppVolume| a.pid == pid) {
                existing.volume = (level * 100.0).round() as u32;
                continue;
            }
            apps.push(AppVolume {
                name,
                pid,
                volume: (level * 100.0).round() as u32,
                mute,
                bound: false,
            });
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        apps
    }

    pub fn set_app_volume_f32(pid: u32, scalar: f32) {
        for (session_pid, session_volume) in session_volumes() {
            if session_pid == pid {
                unsafe {
                    let _ =
                        session_volume.SetMasterVolume(scalar.clamp(0.0, 1.0), std::ptr::null());
                }
            }
        }
    }

    pub fn set_app_volume(pid: u32, volume: Option<u32>, mute: Option<bool>) {
        for (session_pid, session_volume) in session_volumes() {
            if session_pid != pid {
                continue;
            }
            unsafe {
                if let Some(v) = volume {
                    let _ = session_volume.SetMasterVolume(v as f32 / 100.0, std::ptr::null());
                }
                if let Some(m) = mute {
                    let _ = session_volume.SetMute(m, std::ptr::null());
                }
            }
        }
    }
}

fn bound_path() -> Option<std::path::PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FerraTune").join("voicemixer-bind.json"))
}

fn load_bound() -> std::collections::HashMap<String, f32> {
    let Some(text) = bound_path().and_then(|p| std::fs::read_to_string(p).ok()) else {
        return Default::default();
    };
    if let Ok(map) = serde_json::from_str(&text) {
        return map;
    }
    // Format lama: daftar nama saja; rasio dianggap 1 sampai diikat ulang.
    serde_json::from_str::<std::collections::HashSet<String>>(&text)
        .map(|set| set.into_iter().map(|name| (name, 0.0)).collect())
        .unwrap_or_default()
}

fn save_bound(bound: &std::collections::HashMap<String, f32>) {
    if let Some(path) = bound_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string(bound) {
            let _ = std::fs::write(path, text);
        }
    }
}
