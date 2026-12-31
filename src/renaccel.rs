//! RenAccel module: RawAccel mouse curve profiles, ported from the
//! user's RenAccel. Applies profiles by writing RawAccel settings.json
//! and running writer.exe.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub name: String,
    pub mode: String,
    pub gain: bool,
    pub sens_mult: f64,
    pub yx_ratio: f64,
    pub rotation: f64,
    pub dpi: i32,
    pub poll: i32,
    pub acceleration: f64,
    pub decay_rate: f64,
    pub gamma: f64,
    pub motivity: f64,
    pub exponent_classic: f64,
    pub scale: f64,
    pub exponent_power: f64,
    pub limit: f64,
    pub sync_speed: f64,
    pub smooth: f64,
    pub input_offset: f64,
    pub output_offset: f64,
    pub cap_x: f64,
    pub cap_y: f64,
    pub cap_mode: String,
    pub range_x: f64,
    pub range_y: f64,
    pub domain_x: f64,
    pub domain_y: f64,
    pub lut: Vec<[f64; 2]>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Profil Baru".into(),
            mode: "natural".into(),
            gain: true,
            sens_mult: 1.0,
            yx_ratio: 1.0,
            rotation: 0.0,
            dpi: 1600,
            poll: 1000,
            acceleration: 0.005,
            decay_rate: 0.12,
            gamma: 1.0,
            motivity: 1.6,
            exponent_classic: 2.0,
            scale: 1.0,
            exponent_power: 0.05,
            limit: 1.5,
            sync_speed: 5.0,
            smooth: 0.5,
            input_offset: 5.0,
            output_offset: 0.0,
            cap_x: 15.0,
            cap_y: 1.5,
            cap_mode: "output".into(),
            range_x: 1.0,
            range_y: 1.0,
            domain_x: 1.0,
            domain_y: 1.0,
            lut: vec![[0.0, 1.0], [30.0, 1.5]],
        }
    }
}

fn default_valo_sens() -> f64 {
    0.569
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Store {
    pub active: String,
    pub raw_accel_dir: String,
    pub auto_switch: bool,
    #[serde(default = "default_true")]
    pub apply_on_start: bool,
    #[serde(default = "default_valo_sens")]
    pub valo_sens: f64,
    pub game_profile: String,
    pub desktop_profile: String,
    pub profiles: Vec<Profile>,
}

impl Default for Store {
    fn default() -> Self {
        fn make(
            name: &str,
            mode: &str,
            sens: f64,
            decay: f64,
            limit: f64,
            mot: f64,
            io: f64,
        ) -> Profile {
            Profile {
                name: name.into(),
                mode: mode.into(),
                sens_mult: sens,
                decay_rate: decay,
                limit,
                motivity: mot,
                input_offset: io,
                ..Profile::default()
            }
        }
        Self {
            active: "Valorant — Gede (Natural)".into(),
            raw_accel_dir: String::new(),
            auto_switch: false,
            apply_on_start: true,
            valo_sens: 0.569,
            game_profile: "Valorant — Gede (Natural)".into(),
            desktop_profile: "Datar — Tanpa Accel".into(),
            profiles: vec![
                make(
                    "Valorant — Gede (Natural)",
                    "natural",
                    1.0,
                    0.12,
                    1.5,
                    1.6,
                    5.0,
                ),
                make(
                    "Valorant — Lembut (Natural)",
                    "natural",
                    0.925,
                    0.1,
                    1.5,
                    1.35,
                    7.5,
                ),
                make(
                    "Valorant — Synchronous",
                    "synchronous",
                    1.0,
                    0.1,
                    1.6,
                    1.5,
                    0.0,
                ),
                make("Datar — Tanpa Accel", "noaccel", 1.0, 0.1, 1.5, 1.5, 0.0),
            ],
        }
    }
}

pub fn store_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FerraTune").join("renaccel-profiles.json"))
}

pub fn load_store() -> Store {
    if let Some(path) = store_path() {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(store) = serde_json::from_str::<Store>(&raw) {
                if !store.profiles.is_empty() {
                    return store;
                }
            }
        }
    }
    Store::default()
}

pub fn save_store(store: &Store) {
    if let Some(path) = store_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(raw) = serde_json::to_string_pretty(store) {
            let _ = std::fs::write(path, raw);
        }
    }
}

pub fn detect_rawaccel_dir(configured: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !configured.trim().is_empty() {
        candidates.push(PathBuf::from(configured.trim()));
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        candidates.push(PathBuf::from(&up).join("Desktop").join("RawAccel"));
        candidates.push(PathBuf::from(&up).join("Downloads").join("RawAccel"));
    }
    candidates.push(PathBuf::from("C:\\Program Files\\RawAccel"));
    candidates.push(PathBuf::from("C:\\RawAccel"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("RawAccel"));
            candidates.push(dir.to_path_buf());
        }
    }
    candidates
        .into_iter()
        .find(|d| d.join("writer.exe").exists())
}

fn build_settings_json(p: &Profile, existing: Option<&std::path::Path>) -> String {
    let lut_points: Vec<Value> = if p.mode == "lut" {
        p.lut
            .iter()
            .map(|pt| json!({ "x": pt[0], "y": pt[1] }))
            .collect()
    } else {
        Vec::new()
    };
    let mode = if p.mode == "synchronous" {
        "motivity"
    } else {
        p.mode.as_str()
    };
    let accel_block = json!({
        "mode": mode,
        "Gain / Velocity": p.gain,
        "inputOffset": p.input_offset,
        "outputOffset": p.output_offset,
        "acceleration": p.acceleration,
        "decayRate": p.decay_rate,
        "growthRate": if p.gamma > 0.0 { p.gamma } else { 1.0 },
        "gamma": if p.gamma > 0.0 { p.gamma } else { 1.0 },
        "motivity": p.motivity,
        "exponentClassic": p.exponent_classic,
        "scale": p.scale,
        "exponentPower": p.exponent_power,
        "limit": p.limit,
        "midpoint": if p.sync_speed > 0.0 { p.sync_speed } else { 5.0 },
        "synchronousSpeed": if p.sync_speed > 0.0 { p.sync_speed } else { 5.0 },
        "syncSpeed": if p.sync_speed > 0.0 { p.sync_speed } else { 5.0 },
        "smooth": p.smooth,
        "Cap / Jump": { "x": p.cap_x, "y": p.cap_y },
        "Cap mode": p.cap_mode,
        "data": lut_points
    });
    let profile_obj = json!({
        "name": "default",
        "Whole/combined accel (set false for 'by component' mode)": true,
        "lpNorm": 2.0,
        "Stretches domain for horizontal vs vertical inputs": {
            "x": p.domain_x, "y": p.domain_y
        },
        "Stretches accel range for horizontal vs vertical inputs": {
            "x": p.range_x, "y": p.range_y
        },
        "Whole or horizontal accel parameters": accel_block,
        "Vertical accel parameters": accel_block,
        "Sensitivity multiplier": p.sens_mult,
        "Y/X sensitivity ratio (vertical sens multiplier)": p.yx_ratio,
        "L/R sensitivity ratio (left sens multiplier)": 1.0,
        "U/D sensitivity ratio (up sens multiplier)": 1.0,
        "Degrees of rotation": p.rotation,
        "Degrees of angle snapping": 0.0,
        "Input Speed Cap": 0.0,
        "Input speed calculation parameters": {
            "Whole/combined accel (set false for 'by component' mode)": true,
            "lpNorm": 2.0,
            "Time in ms after which an input is weighted at half its original value.": 0.0,
            "Time in ms after which scale is weighted at half its original value.": 0.0,
            "Time in ms after which an output is weighted at half its original value.": 0.0
        },
        "Stretches domain by these factors": {"x": p.domain_x, "y": p.domain_y},
        "Stretches accel range by these factors": {"x": p.range_x, "y": p.range_y},
        "Output DPI": p.dpi,
        "Y/X output DPI ratio (vertical/horizontal sensitivity ratio)": p.yx_ratio,
        "L/R output DPI ratio (left/right sensitivity ratio)": 1.0,
        "U/D output DPI ratio (up/down sensitivity ratio)": 1.0,
        "Y/X output DPI ratio (vertical sens multiplier)": p.yx_ratio,
        "L/R output DPI ratio (left sens multiplier)": 1.0,
        "U/D output DPI ratio (up sens multiplier)": 1.0,
        "Y/X output DPI ratio": p.yx_ratio,
        "L/R output DPI ratio": 1.0,
        "U/D output DPI ratio": 1.0,
        "By Component": false,
        "Lock XY": true,
        "Stretches": {"Domain": {"x": p.domain_x, "y": p.domain_y}, "Range": {"x": p.range_x, "y": p.range_y}}
    });
    if let Some(path) = existing {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(mut root) = serde_json::from_str::<Value>(&raw) {
                if let Some(obj) = root.as_object_mut() {
                    if let Some(ddc) = obj
                        .get_mut("defaultDeviceConfig")
                        .and_then(|v| v.as_object_mut())
                    {
                        if ddc.contains_key("DPI") {
                            ddc.insert("DPI".into(), json!(p.dpi));
                        } else if ddc.contains_key("DPI (normalizes input speed)") {
                            ddc.insert("DPI (normalizes input speed)".into(), json!(p.dpi));
                        }
                        if ddc.contains_key("Polling rate") {
                            ddc.insert("Polling rate".into(), json!(p.poll));
                        } else if ddc.contains_key("Polling rate Hz (keep at 0 for automatic)") {
                            ddc.insert(
                                "Polling rate Hz (keep at 0 for automatic)".into(),
                                json!(p.poll),
                            );
                        }
                    }
                    // Merge into the existing profile so newer RawAccel
                    // required properties are preserved.
                    let merged = match obj
                        .get("profiles")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_object())
                    {
                        Some(existing_profile) => {
                            let mut merged = existing_profile.clone();
                            if let Some(new_obj) = profile_obj.as_object() {
                                for (key, value) in new_obj {
                                    match (
                                        merged.get(key).and_then(|v| v.as_object()),
                                        value.as_object(),
                                    ) {
                                        (Some(old_block), Some(new_block)) => {
                                            let mut block = old_block.clone();
                                            for (k, v) in new_block {
                                                block.insert(k.clone(), v.clone());
                                            }
                                            merged.insert(key.clone(), Value::Object(block));
                                        }
                                        _ => {
                                            merged.insert(key.clone(), value.clone());
                                        }
                                    }
                                }
                            }
                            Value::Object(merged)
                        }
                        None => profile_obj.clone(),
                    };
                    obj.insert("profiles".into(), json!([merged]));
                    if let Ok(pretty) = serde_json::to_string_pretty(&root) {
                        return pretty;
                    }
                }
            }
        }
    }
    let fresh = json!({
        "### Generated by FerraTune RenAccel ###": "",
        "version": "1.6.1",
        "defaultDeviceConfig": {
            "disable": false,
            "DPI (normalizes sens to 1000dpi and converts input speed unit: counts/ms -> in/s)": p.dpi,
            "Polling rate Hz (keep at 0 for automatic adjustment)": p.poll
        },
        "devices": [],
        "profiles": [profile_obj]
    });
    serde_json::to_string_pretty(&fresh).unwrap_or_default()
}

/// Apply a profile by name. Returns (ok, message).
pub fn apply_profile(name: &str) -> (bool, String) {
    let mut store = load_store();
    let Some(profile) = store.profiles.iter().find(|p| p.name == name).cloned() else {
        return (false, format!("Profil '{name}' tidak ditemukan."));
    };
    store.active = name.to_string();
    save_store(&store);
    let Some(raw_dir) = detect_rawaccel_dir(&store.raw_accel_dir) else {
        return (
            false,
            "Folder RawAccel (writer.exe) belum ditemukan. Isi foldernya di tab RenAccel.".into(),
        );
    };
    let settings_path = raw_dir.join("settings.json");
    if settings_path.exists() {
        let _ = std::fs::copy(
            &settings_path,
            raw_dir.join("settings.ferratune-backup.json"),
        );
    }
    let json_text = build_settings_json(&profile, Some(&settings_path));
    {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        static LAST_SENT: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);
        let mut hasher = DefaultHasher::new();
        json_text.hash(&mut hasher);
        let hash = hasher.finish();
        let mut last = LAST_SENT.lock().unwrap();
        if *last == Some(hash) {
            return (
                true,
                format!(
                    "Profil '{}' sudah diterapkan, tidak dikirim ulang.",
                    profile.name
                ),
            );
        }
        *last = Some(hash);
    }
    if let Err(e) = std::fs::write(&settings_path, &json_text) {
        return (false, format!("Gagal menulis settings.json: {e}"));
    }
    let mut cmd = std::process::Command::new(raw_dir.join("writer.exe"));
    cmd.arg(&settings_path).current_dir(&raw_dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let profile_name = profile.name.clone();
    let profile_mode = profile.mode.clone();
    std::thread::spawn(move || match cmd.output() {
        Ok(out) if !out.status.success() => {
            crate::config::log_line(&format!(
                "RenAccel writer gagal (kode {:?}): {} {}",
                out.status.code(),
                String::from_utf8_lossy(&out.stdout).trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(_) => {
            crate::config::log_line(&format!(
                "RenAccel profil '{}' diterapkan (mode {}).",
                profile_name, profile_mode
            ));
        }
        Err(e) => {
            crate::config::log_line(&format!("RenAccel gagal menjalankan writer.exe: {e}"));
        }
    });
    (
        true,
        format!("Profil '{}' dikirim ke RawAccel.", profile.name),
    )
}

/// Curve multiplier at input speed x (counts/ms), same formulas as the
/// RenAccel web editor.
pub fn eval_curve(p: &Profile, x: f64) -> f64 {
    let sens = if p.sens_mult == 0.0 { 1.0 } else { p.sens_mult };
    if p.mode == "noaccel" {
        return sens;
    }
    let u = (x - p.input_offset).max(0.0);
    let mut mult = 1.0;
    match p.mode.as_str() {
        "natural" => {
            let lim = p.limit.max(1.0);
            let dec = p.decay_rate.max(0.0001);
            mult = 1.0 + (lim - 1.0) * (1.0 - (-dec * u).exp());
        }
        "synchronous" => {
            let ss = p.sync_speed.max(0.01);
            let mot = p.motivity.max(1.001);
            let gam = p.gamma.max(0.01);
            let sm = p.smooth.max(0.001);
            if x <= 0.001 {
                mult = 1.0 / mot;
            } else {
                let log_r = (x / ss).ln();
                let t = (gam * log_r / mot.ln()).tanh();
                mult = mot.powf(t / (sm + 0.5).clamp(0.25, 2.0));
            }
        }
        "classic" => {
            let exp = p.exponent_classic.max(1.01);
            mult = 1.0 + (p.acceleration * u).powf(exp - 1.0);
            if p.cap_mode == "output" && p.cap_y > 0.0 {
                mult = mult.min(p.cap_y);
            }
        }
        "power" => {
            mult = if u <= 0.0 {
                1.0
            } else {
                (p.scale * u).powf(p.exponent_power).max(0.1)
            };
            if p.cap_mode == "output" && p.cap_y > 0.0 {
                mult = mult.min(p.cap_y);
            }
        }
        "jump" => {
            let sm = p.smooth.max(0.001);
            let cap_x = p.cap_x.max(0.1);
            let k = 1.0 / (1.0 + (-(x - cap_x) / (sm * 4.0).max(0.2)).exp());
            mult = 1.0 + (p.cap_y - 1.0) * k;
        }
        _ => {}
    }
    ((mult + p.output_offset) * sens).max(0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_basics() {
        let mut p = Profile {
            mode: "noaccel".into(),
            ..Profile::default()
        };
        assert_eq!(eval_curve(&p, 10.0), 1.0);
        p.mode = "natural".into();
        assert!(eval_curve(&p, 40.0) > eval_curve(&p, 6.0));
        assert!(eval_curve(&p, 100.0) <= 1.51);
    }
}
