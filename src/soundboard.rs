//! Native Soundboard (stage 1): pads from the owner's own audio files,
//! played to a chosen output device — normally a VoiceMeeter input, so
//! game/Discord hear it through the owner's existing routing. FerraTune
//! installs no virtual audio driver of its own.

use serde::{Deserialize, Serialize};
use std::io::BufReader;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundPad {
    pub name: String,
    pub path: String,
    /// Windows virtual-key code, 0 = no hotkey.
    #[serde(default)]
    pub hotkey_vk: u32,
    #[serde(default = "default_volume")]
    pub volume: f32,
}

fn default_volume() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundboardStore {
    pub pads: Vec<SoundPad>,
    /// Output device name; empty = system default.
    #[serde(default)]
    pub output_device: String,
    /// Also play on the default device so the owner hears it.
    #[serde(default)]
    pub monitor: bool,
}

fn store_path() -> Option<std::path::PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FerraTune").join("soundboard.json"))
}

pub fn load_store() -> SoundboardStore {
    store_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_store(store: &SoundboardStore) {
    if let Some(path) = store_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string_pretty(store) {
            let _ = std::fs::write(path, s);
        }
    }
}

/// Names of output devices the owner can route pads to.
pub fn output_devices() -> Vec<String> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    let host = rodio::cpal::default_host();
    let mut names = Vec::new();
    if let Ok(devices) = host.output_devices() {
        for device in devices {
            if let Ok(name) = device.name() {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    names
}

static PLAY_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Stop every pad currently playing.
pub fn stop_all() {
    PLAY_GENERATION.fetch_add(1, Ordering::SeqCst);
}

fn play_on_device(pad: &SoundPad, device_name: &str, generation: u64) -> Result<(), String> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    let file = std::fs::File::open(&pad.path)
        .map_err(|e| format!("Tidak bisa membuka {}: {e}", pad.path))?;
    let source = rodio::Decoder::new(BufReader::new(file))
        .map_err(|e| format!("Format audio tidak didukung: {e}"))?;
    let host = rodio::cpal::default_host();
    let device = if device_name.is_empty() {
        host.default_output_device()
    } else {
        host.output_devices()
            .ok()
            .and_then(|mut ds| ds.find(|d| d.name().map(|n| n == device_name).unwrap_or(false)))
            .or_else(|| host.default_output_device())
    }
    .ok_or_else(|| "Tidak ada perangkat output audio.".to_string())?;
    let (_stream, handle) = rodio::OutputStream::try_from_device(&device)
        .map_err(|e| format!("Perangkat output gagal dibuka: {e}"))?;
    let sink =
        rodio::Sink::try_new(&handle).map_err(|e| format!("Perangkat output gagal dibuka: {e}"))?;
    sink.set_volume(pad.volume.clamp(0.0, 1.5));
    sink.append(source);
    while !sink.empty() {
        if PLAY_GENERATION.load(Ordering::SeqCst) != generation {
            sink.stop();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(())
}

/// Play a pad on the chosen output (and the default device when monitor
/// is on). Errors are logged, never silent.
pub fn play_pad(pad: SoundPad, output_device: String, monitor: bool) {
    // One pad at a time: starting a pad stops whatever is playing,
    // so pressing the same pad again restarts it from the beginning
    // instead of stacking copies on top of each other.
    let generation = PLAY_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let pad_main = pad.clone();
    let device_main = output_device.clone();
    std::thread::spawn(move || {
        if let Err(e) = play_on_device(&pad_main, &device_main, generation) {
            crate::config::log_line(&format!("Soundboard: {e}"));
        }
    });
    if monitor && !output_device.is_empty() {
        std::thread::spawn(move || {
            if let Err(e) = play_on_device(&pad, "", generation) {
                crate::config::log_line(&format!("Soundboard monitor: {e}"));
            }
        });
    }
}

/// Global hotkeys: poll pad keys, edge-triggered, so pads fire from
/// inside a game. Reads the store fresh each cycle so edits apply
/// without restart.
#[cfg(windows)]
pub fn spawn_hotkey_watcher() {
    crate::config::log_line("Soundboard: pemantau hotkey global aktif.");
    std::thread::spawn(|| {
        let mut was_down: std::collections::HashMap<u32, bool> = std::collections::HashMap::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(30));
            let store = load_store();
            for pad in &store.pads {
                if pad.hotkey_vk == 0 {
                    continue;
                }
                // Top-row digits and numpad digits count as the same
                // hotkey, whichever one the owner presses.
                let alt_vk = match pad.hotkey_vk {
                    0x30..=0x39 => Some(pad.hotkey_vk + 0x30),
                    0x60..=0x69 => Some(pad.hotkey_vk - 0x30),
                    _ => None,
                };
                let key_down = |vk: u32| unsafe {
                    windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) < 0
                };
                let down = key_down(pad.hotkey_vk) || alt_vk.map(key_down).unwrap_or(false);
                let prev = was_down.insert(pad.hotkey_vk, down).unwrap_or(false);
                if down && !prev {
                    crate::config::log_line(&format!("Soundboard: hotkey pad '{}'.", pad.name));
                    play_pad(pad.clone(), store.output_device.clone(), store.monitor);
                }
            }
        }
    });
}

#[cfg(not(windows))]
pub fn spawn_hotkey_watcher() {}

pub fn vk_name(vk: u32) -> String {
    match vk {
        0 => "Belum ada".to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x30..=0x39 => format!("{} (angka/numpad)", vk - 0x30),
        0x60..=0x69 => format!("{} (angka/numpad)", vk - 0x60),
        _ => {
            if let Some(c) = char::from_u32(vk) {
                if c.is_ascii_alphanumeric() {
                    return c.to_string();
                }
            }
            format!("VK {vk:#04x}")
        }
    }
}
