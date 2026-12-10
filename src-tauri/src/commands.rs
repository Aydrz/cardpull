use crate::state::AppState;
use autocopy_core::config::{
    append_history, clear_history as core_clear_history, load_config, load_history, save_config,
};
use autocopy_core::copier::execute_copy_plan;
use autocopy_core::models::{
    AppConfig, CopyOptions, CopyPlan, CopyResult, DriveInfo, HistoryEntry, PlanRequest,
    ScanSummary,
};
use autocopy_core::planner::build_copy_plan as core_build_copy_plan;
use autocopy_core::scanner::scan_source as core_scan_source;
use autocopy_core::win_drives::{
    eject_removable_drive, get_windows_autostart, list_removable_drives as core_list_drives,
    normalize_drive_letter, set_windows_autostart,
};
use chrono::Local;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::thread;
use tauri::{AppHandle, Emitter, State};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[tauri::command]
pub async fn list_removable_drives(state: State<'_, AppState>) -> Result<Vec<DriveInfo>, String> {
    let suppressed = state
        .tracker
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .suppressed
        .clone();
    tauri::async_runtime::spawn_blocking(move || core_list_drives(&suppressed))
        .await
        .map_err(|e| format!("Gagal memeriksa daftar drive: {e}"))
}

#[tauri::command]
pub async fn scan_source(
    source_path: String,
    state: State<'_, AppState>,
) -> Result<ScanSummary, String> {
    let last_scan = state.last_scan.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let summary = core_scan_source(Path::new(&source_path))?;
        let mut cache = last_scan.lock().unwrap_or_else(|e| e.into_inner());
        *cache = Some(summary.clone());
        Ok(summary)
    })
    .await
    .map_err(|e| format!("Gagal memindai sumber: {e}"))?
}

#[tauri::command]
pub async fn build_copy_plan(
    request: PlanRequest,
    state: State<'_, AppState>,
) -> Result<CopyPlan, String> {
    let last_scan = state.last_scan.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cached_files = {
            let cache = last_scan.lock().unwrap_or_else(|e| e.into_inner());
            cache
                .as_ref()
                .filter(|s| s.source_path.eq_ignore_ascii_case(&request.source_path))
                .map(|s| s.files.clone())
        };
        let files = match cached_files {
            Some(f) => f,
            None => {
                let scanned = core_scan_source(Path::new(&request.source_path))?;
                let mut cache = last_scan.lock().unwrap_or_else(|e| e.into_inner());
                *cache = Some(scanned.clone());
                scanned.files
            }
        };
        core_build_copy_plan(&files, &request)
    })
    .await
    .map_err(|e| format!("Gagal membuat pratinjau: {e}"))?
}

#[tauri::command]
pub async fn start_copy(
    app: AppHandle,
    state: State<'_, AppState>,
    request: PlanRequest,
    source_label: String,
) -> Result<(), String> {
    if state
        .copy_in_progress
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Proses salin sedang berjalan.".to_string());
    }

    state.cancel_flag.store(false, Ordering::SeqCst);

    let last_scan = state.last_scan.clone();
    let req_clone = request.clone();
    let plan_res = tauri::async_runtime::spawn_blocking(move || {
        let cached_files = {
            let cache = last_scan.lock().unwrap_or_else(|e| e.into_inner());
            cache
                .as_ref()
                .filter(|s| s.source_path.eq_ignore_ascii_case(&req_clone.source_path))
                .map(|s| s.files.clone())
        };
        let files = match cached_files {
            Some(f) => f,
            None => {
                let scanned = core_scan_source(Path::new(&req_clone.source_path))?;
                let mut cache = last_scan.lock().unwrap_or_else(|e| e.into_inner());
                *cache = Some(scanned.clone());
                scanned.files
            }
        };
        core_build_copy_plan(&files, &req_clone)
    })
    .await
    .map_err(|e| format!("Gagal menyiapkan rencana salin: {e}"));

    let plan = match plan_res {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => {
            state.copy_in_progress.store(false, Ordering::SeqCst);
            return Err(e);
        }
        Err(e) => {
            state.copy_in_progress.store(false, Ordering::SeqCst);
            return Err(e);
        }
    };

    if plan.items.is_empty() {
        state.copy_in_progress.store(false, Ordering::SeqCst);
        return Err("Tidak ada berkas terpilih untuk disalin.".to_string());
    }
    if !plan.enough_space {
        state.copy_in_progress.store(false, Ordering::SeqCst);
        return Err("Ruang penyimpanan di folder tujuan tidak mencukupi.".to_string());
    }

    let cfg_path = state.config_path.clone();
    let hist_path = state.history_path.clone();
    let cfg_lock = state.config_lock.clone();
    let hist_lock = state.history_lock.clone();
    let cancel_flag = state.cancel_flag.clone();
    let copy_in_progress = state.copy_in_progress.clone();
    let dest_root_for_recent = request.destination_root.clone();
    let verify_hash = {
        let _g = cfg_lock.lock().unwrap_or_else(|e| e.into_inner());
        load_config(&cfg_path).verify_hash
    };

    thread::spawn(move || {
        let app_for_progress = app.clone();
        let result: CopyResult = execute_copy_plan(
            &plan,
            &CopyOptions { verify_hash },
            &cancel_flag,
            move |progress| {
                let _ = app_for_progress.emit("copy-progress", &progress);
            },
        );

        {
            let _g = cfg_lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut cfg = load_config(&cfg_path);
            cfg.recent_destinations.insert(0, dest_root_for_recent);
            let _ = save_config(&cfg_path, &cfg);
        }

        let status = if result.cancelled {
            "dibatalkan"
        } else if result.failed_count > 0 {
            "sebagian_gagal"
        } else {
            "selesai"
        };

        let now = Local::now();
        let entry = HistoryEntry {
            id: format!("copy-{}", now.timestamp_millis()),
            timestamp_iso: now.to_rfc3339(),
            source_label,
            event_name: plan.sanitized_event.clone(),
            target_root: result.target_root.clone(),
            copied_count: result.copied_count,
            skipped_count: result.skipped_count,
            failed_count: result.failed_count,
            total_bytes: result.total_copied_bytes,
            status: status.to_string(),
        };
        {
            let _g = hist_lock.lock().unwrap_or_else(|e| e.into_inner());
            let _ = append_history(&hist_path, entry, 50);
        }

        copy_in_progress.store(false, Ordering::SeqCst);
        let _ = app.emit("copy-finished", &result);
    });

    Ok(())
}

#[tauri::command]
pub fn cancel_copy(state: State<'_, AppState>) {
    state.cancel_flag.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn eject_drive(
    app: AppHandle,
    drive_letter: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let norm = normalize_drive_letter(&drive_letter)?;
    let tracker = state.tracker.clone();
    {
        let mut guard = tracker.lock().unwrap_or_else(|e| e.into_inner());
        guard.mark_ejected(&norm);
    }

    let letter_for_task = norm.clone();
    let res = tauri::async_runtime::spawn_blocking(move || eject_removable_drive(&letter_for_task))
        .await
        .map_err(|e| format!("Gagal menjalankan lepas aman: {e}"))?;

    match res {
        Ok(()) => {
            let _ = app.emit("drive-removed", vec![norm]);
            Ok(())
        }
        Err(e) => {
            let mut guard = tracker.lock().unwrap_or_else(|e| e.into_inner());
            guard.clear_suppression(&norm);
            Err(e)
        }
    }
}

#[tauri::command]
pub fn open_folder(path: String) -> Result<(), String> {
    if !Path::new(&path).is_dir() {
        return Err(format!("Folder tidak ditemukan: {path}"));
    }
    let mut cmd = Command::new("explorer.exe");
    cmd.arg(&path);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map_err(|e| format!("Gagal membuka Explorer: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn pick_destination_folder() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Pilih Folder Tujuan")
            .pick_folder()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub async fn pick_source_folder() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Pilih Folder Sumber atau SD Card")
            .pick_folder()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    let _g = state.config_lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut cfg = load_config(&state.config_path);
    cfg.autostart = get_windows_autostart();
    cfg
}

#[tauri::command]
pub fn save_config_cmd(config: AppConfig, state: State<'_, AppState>) -> Result<AppConfig, String> {
    let _g = state.config_lock.lock().unwrap_or_else(|e| e.into_inner());
    save_config(&state.config_path, &config)?;
    Ok(load_config(&state.config_path))
}

#[tauri::command]
pub fn get_history(state: State<'_, AppState>) -> Vec<HistoryEntry> {
    let _g = state.history_lock.lock().unwrap_or_else(|e| e.into_inner());
    load_history(&state.history_path)
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    let _g = state.history_lock.lock().unwrap_or_else(|e| e.into_inner());
    core_clear_history(&state.history_path)
}

#[tauri::command]
pub fn get_watcher_paused(state: State<'_, AppState>) -> bool {
    state.watcher_paused.load(Ordering::SeqCst)
}

#[tauri::command]
pub fn set_watcher_paused(
    app: AppHandle,
    state: State<'_, AppState>,
    paused: bool,
) -> Result<bool, String> {
    state.watcher_paused.store(paused, Ordering::SeqCst);
    if let Ok(guard) = state.tray_pause_item.lock() {
        if let Some(item) = guard.as_ref() {
            let label = if paused {
                "Lanjutkan Deteksi"
            } else {
                "Jeda Deteksi"
            };
            let _ = item.set_text(label);
        }
    }
    let _ = app.emit("watcher-state-changed", paused);
    Ok(paused)
}

#[tauri::command]
pub fn set_autostart(enabled: bool, state: State<'_, AppState>) -> Result<bool, String> {
    let exe_path =
        std::env::current_exe().map_err(|e| format!("Gagal membaca lokasi aplikasi: {e}"))?;
    set_windows_autostart(enabled, &exe_path)?;
    let _g = state.config_lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut cfg = load_config(&state.config_path);
    cfg.autostart = enabled;
    save_config(&state.config_path, &cfg)?;
    Ok(enabled)
}
