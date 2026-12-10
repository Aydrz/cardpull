use cardpull_core::config::default_app_data_dir;
use cardpull_core::models::ScanSummary;
use cardpull_core::win_drives::DriveWatcherTracker;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tauri::menu::MenuItem;
use tauri::Wry;

pub struct AppState {
    pub config_path: PathBuf,
    pub history_path: PathBuf,
    pub config_lock: Arc<Mutex<()>>,
    pub history_lock: Arc<Mutex<()>>,
    pub watcher_paused: Arc<AtomicBool>,
    pub copy_in_progress: Arc<AtomicBool>,
    pub cancel_flag: Arc<AtomicBool>,
    pub watcher_stop: Arc<AtomicBool>,
    pub tracker: Arc<Mutex<DriveWatcherTracker>>,
    pub last_scan: Arc<Mutex<Option<ScanSummary>>>,
    pub tray_pause_item: Arc<Mutex<Option<MenuItem<Wry>>>>,
}

impl AppState {
    pub fn init() -> Self {
        let base_dir = default_app_data_dir();
        Self {
            config_path: base_dir.join("config.json"),
            history_path: base_dir.join("history.json"),
            config_lock: Arc::new(Mutex::new(())),
            history_lock: Arc::new(Mutex::new(())),
            watcher_paused: Arc::new(AtomicBool::new(false)),
            copy_in_progress: Arc::new(AtomicBool::new(false)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            watcher_stop: Arc::new(AtomicBool::new(false)),
            tracker: Arc::new(Mutex::new(DriveWatcherTracker::default())),
            last_scan: Arc::new(Mutex::new(None)),
            tray_pause_item: Arc::new(Mutex::new(None)),
        }
    }
}
