use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::AppHandle;
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSettings {
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub domains: String,
    #[serde(default = "default_true")]
    pub strict_domain: bool,
    #[serde(default = "default_true")]
    pub strip_www: bool,
    #[serde(default)]
    pub dedupe_lines: bool,
    #[serde(default = "default_extensions_csv")]
    pub file_extensions: String,
    #[serde(default)]
    pub match_mode: String,
    #[serde(default = "default_lang")]
    pub language: String,
}

fn default_extensions_csv() -> String {
    "txt".into()
}

fn default_lang() -> String {
    "en".into()
}

fn default_true() -> bool {
    true
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            folder: String::new(),
            domains: String::new(),
            strict_domain: true,
            strip_www: true,
            dedupe_lines: false,
            file_extensions: default_extensions_csv(),
            match_mode: "domains".into(),
            language: default_lang(),
        }
    }
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("settings.json"))
}

#[tauri::command]
pub fn load_settings(app: AppHandle) -> Result<UiSettings, String> {
    let path = settings_path(&app)?;
    if !path.is_file() {
        return Ok(UiSettings::default());
    }
    let data = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&data).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: UiSettings) -> Result<(), String> {
    let path = settings_path(&app)?;
    let data = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, data).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Normalize path from drag-drop: use folder, or parent if a file was dropped.
#[tauri::command]
pub fn normalize_drop_path(path: String) -> Result<String, String> {
    let p = PathBuf::from(path.trim());
    if p.is_dir() {
        return Ok(p.to_string_lossy().into_owned());
    }
    if p.is_file() {
        return p
            .parent()
            .map(|x| x.to_string_lossy().into_owned())
            .ok_or_else(|| "Could not get parent folder".to_string());
    }
    Err("Dropped path is not an existing file or folder".into())
}

#[tauri::command]
pub fn write_text_file(path: String, contents: String) -> Result<(), String> {
    std::fs::write(path.trim(), contents).map_err(|e| e.to_string())
}
