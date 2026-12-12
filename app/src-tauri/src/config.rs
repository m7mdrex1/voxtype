use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_MODEL: &str = "gemini-3.5-flash-lite";

pub const DEFAULT_LANGUAGE_PRESET: &str = "Multilingual (Arabic / Iraqi + English Tech)";
pub const DEFAULT_LANGUAGE_INSTRUCTION: &str =
    "Support multilingual speech naturally, including Arabic (including Iraqi Arabic) \
     mixed with English technical terms. Keep English words, frameworks, libraries, \
     and technical terms in English script, and keep Arabic words in clean Arabic script.";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub gemini_api_key: String,
    pub model_name: String,
    pub dictate_hotkey: String,
    #[serde(default)]
    pub shortcut_defaults_version: u8,
    pub edit_hotkey: String,
    pub trigger_mode: String, // "toggle" (default) or "hold"
    pub auto_detect_selection: bool,
    pub input_device_name: Option<String>,
    pub restore_clipboard: bool,
    pub tone_mode: String, // "natural" | "professional" | "coding" | "verbatim"
    pub language_preset: String,
    pub language_instruction: String,
    pub custom_dictionary: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            gemini_api_key: String::new(),
            model_name: DEFAULT_MODEL.to_string(),
            dictate_hotkey: "left_alt".to_string(),
            shortcut_defaults_version: 1,
            edit_hotkey: "ctrl+shift+e".to_string(),
            trigger_mode: "toggle".to_string(),
            auto_detect_selection: true,
            input_device_name: None,
            restore_clipboard: true,
            tone_mode: "natural".to_string(),
            language_preset: DEFAULT_LANGUAGE_PRESET.to_string(),
            language_instruction: DEFAULT_LANGUAGE_INSTRUCTION.to_string(),
            custom_dictionary: Vec::new(),
        }
    }
}

impl AppConfig {
    fn migrate_hotkeys(&mut self) {
        if self.shortcut_defaults_version == 0 {
            if self.dictate_hotkey.eq_ignore_ascii_case("ctrl+shift+space") {
                self.dictate_hotkey = Self::default().dictate_hotkey;
            }
            self.shortcut_defaults_version = 1;
        }
    }

    pub fn resolved_api_key(&self) -> String {
        let trimmed = self.gemini_api_key.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        env::var("GEMINI_API_KEY")
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    pub fn effective_language_instruction(&self) -> String {
        let trimmed = self.language_instruction.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        DEFAULT_LANGUAGE_INSTRUCTION.to_string()
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(dir) = env::var_os("VOXTYPE_DATA_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
    {
        return dir;
    }
    let base = dirs::data_local_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("VoxType");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config() -> AppConfig {
    let _ = dotenvy::dotenv();
    let path = config_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    let mut cfg: AppConfig = serde_json::from_str(&raw).unwrap_or_default();
    cfg.migrate_hotkeys();
    if cfg.trigger_mode != "toggle" && cfg.trigger_mode != "hold" {
        cfg.trigger_mode = "toggle".into();
    }
    if cfg.model_name.trim().is_empty() || cfg.model_name == "gemini-2.5-flash" {
        cfg.model_name = DEFAULT_MODEL.to_string();
    }
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<PathBuf, String> {
    let path = config_path();
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    write_local_data(&path, &json).map_err(|e| format!("Couldn’t save settings: {e}"))?;
    Ok(path)
}

pub fn write_local_data(path: &std::path::Path, json: &str) -> std::io::Result<()> {
    use std::io::Write;

    let parent = path
        .parent()
        .expect("VoxType data files have a parent directory");
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    let result = file
        .write_all(json.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_uses_toggle_and_fast_flash_lite() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.trigger_mode, "toggle");
        assert_eq!(cfg.model_name, "gemini-3.5-flash-lite");
        assert!(cfg.auto_detect_selection);
        assert_eq!(cfg.dictate_hotkey, "left_alt");
    }

    #[test]
    fn migrates_only_the_old_default_and_keeps_explicit_choices() {
        for (stored, expected) in [
            (r#"{"dictate_hotkey":"ctrl+shift+space"}"#, "left_alt"),
            (r#"{"dictate_hotkey":"ctrl+q"}"#, "ctrl+q"),
            (
                r#"{"dictate_hotkey":"ctrl+shift+space","shortcut_defaults_version":1}"#,
                "ctrl+shift+space",
            ),
        ] {
            let mut cfg: AppConfig = serde_json::from_str(stored).unwrap();
            cfg.migrate_hotkeys();
            assert_eq!(cfg.dictate_hotkey, expected);
        }
    }
}
