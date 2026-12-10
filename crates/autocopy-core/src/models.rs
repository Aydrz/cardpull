use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaCategory {
    Photo,
    Raw,
    Video,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaFile {
    pub source_path: String,
    pub file_name: String,
    pub extension: String,
    pub category: MediaCategory,
    pub size_bytes: u64,
    pub modified_date: String,
    pub modified_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateGroup {
    pub date: String,
    pub photo_count: usize,
    pub raw_count: usize,
    pub video_count: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanSummary {
    pub source_path: String,
    pub files: Vec<MediaFile>,
    pub date_groups: Vec<DateGroup>,
    pub photo_count: usize,
    pub raw_count: usize,
    pub video_count: usize,
    pub photo_bytes: u64,
    pub raw_bytes: u64,
    pub video_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanAction {
    CopyNew,
    PotentialSkip,
    RenameConflict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedItem {
    pub source_path: String,
    pub destination_path: String,
    pub subfolder: String,
    pub category: MediaCategory,
    pub size_bytes: u64,
    pub action: PlanAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubfolderPreview {
    pub name: String,
    pub file_count: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanRequest {
    pub source_path: String,
    pub destination_root: String,
    #[serde(alias = "reporter_name")]
    pub event_name: String,
    pub selected_dates: Vec<String>,
    pub include_photo: bool,
    pub include_raw: bool,
    pub include_video: bool,
    pub separate_raw: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyPlan {
    #[serde(alias = "sanitized_reporter")]
    pub sanitized_event: String,
    pub target_root: String,
    pub items: Vec<PlannedItem>,
    pub subfolders: Vec<SubfolderPreview>,
    pub new_count: usize,
    pub potential_skip_count: usize,
    pub rename_count: usize,
    pub bytes_to_copy: u64,
    pub total_selected_bytes: u64,
    pub available_dest_bytes: Option<u64>,
    pub enough_space: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyOptions {
    pub verify_hash: bool,
}

impl Default for CopyOptions {
    fn default() -> Self {
        Self { verify_hash: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CopyProgress {
    pub current_file: String,
    pub processed_files: usize,
    pub total_files: usize,
    pub copied_bytes: u64,
    pub total_bytes: u64,
    pub speed_mb_per_sec: f64,
    pub eta_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyResult {
    pub copied_count: usize,
    pub skipped_count: usize,
    pub renamed_count: usize,
    pub failed_count: usize,
    pub cancelled: bool,
    pub total_copied_bytes: u64,
    pub target_root: String,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default, alias = "favorite_reporters")]
    pub favorite_events: Vec<String>,
    #[serde(default)]
    pub recent_destinations: Vec<String>,
    pub separate_raw: bool,
    pub verify_hash: bool,
    pub auto_popup: bool,
    pub autostart: bool,
    pub theme: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            favorite_events: Vec::new(),
            recent_destinations: Vec::new(),
            separate_raw: true,
            verify_hash: true,
            auto_popup: true,
            autostart: false,
            theme: "light".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp_iso: String,
    pub source_label: String,
    #[serde(default, alias = "reporter_name")]
    pub event_name: String,
    pub target_root: String,
    pub copied_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub total_bytes: u64,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveInfo {
    pub letter: String,
    pub root_path: String,
    pub label: String,
    pub volume_serial: u32,
    pub total_bytes: u64,
    pub free_bytes: u64,
}
