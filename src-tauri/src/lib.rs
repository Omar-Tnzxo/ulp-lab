pub mod extract;
mod settings;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{AppHandle, Emitter, Manager, State};

use extract::{DedupeSummary, ExtractionSummary, ScanOptions};

fn validate_folder(folder: &PathBuf) -> Result<(), String> {
    let s = folder.as_os_str();
    if s.is_empty() {
        return Err("Folder path is empty".into());
    }
    if !folder.exists() {
        return Err("Folder does not exist".into());
    }
    if !folder.is_dir() {
        return Err("Path is not a directory".into());
    }
    Ok(())
}

#[tauri::command]
async fn run_extraction(
    app: AppHandle,
    folder: String,
    domains: String,
    options: ScanOptions,
) -> Result<ExtractionSummary, String> {
    let folder = PathBuf::from(folder.trim());
    validate_folder(&folder)?;

    let cancel = app.state::<Arc<AtomicBool>>();
    cancel.store(false, Ordering::SeqCst);

    let queries = domains;

    let cancel_clone = Arc::clone(&cancel);
    let app_clone = app.clone();
    let options = options;

    let throttle = Arc::new(Mutex::new(Instant::now()));

    tokio::task::spawn_blocking(move || {
        extract::run_scan(
            &folder,
            &queries,
            cancel_clone.as_ref(),
            |msg| {
                let force = msg.starts_with("Done") || msg.starts_with("Stopped");
                if !force {
                    let mut last = throttle.lock().unwrap();
                    if last.elapsed().as_millis() < 90 {
                        return;
                    }
                    *last = Instant::now();
                }
                let _ = app_clone.emit("extract-progress", msg);
            },
            &options,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_scan(cancel: State<'_, Arc<AtomicBool>>) {
    cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn dedupe_results(folder: String) -> Result<DedupeSummary, String> {
    let folder = PathBuf::from(folder.trim());
    validate_folder(&folder)?;
    tokio::task::spawn_blocking(move || {
        let results = folder.join("results");
        if !results.is_dir() {
            return Err(
                "No results folder found. Run a scan first or check the selected folder.".into(),
            );
        }
        extract::dedupe_txt_files_in_dir(&results)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Arc::new(AtomicBool::new(false)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            run_extraction,
            cancel_scan,
            dedupe_results,
            settings::load_settings,
            settings::save_settings,
            settings::app_version,
            settings::normalize_drop_path,
            settings::write_text_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
