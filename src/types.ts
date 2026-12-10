export type MediaCategory = "photo" | "raw" | "video";

export interface MediaFile {
  source_path: string;
  file_name: string;
  extension: string;
  category: MediaCategory;
  size_bytes: number;
  modified_date: string;
  modified_unix: number;
}

export interface DateGroup {
  date: string;
  photo_count: number;
  raw_count: number;
  video_count: number;
  total_bytes: number;
}

export interface ScanSummary {
  source_path: string;
  files: MediaFile[];
  date_groups: DateGroup[];
  photo_count: number;
  raw_count: number;
  video_count: number;
  photo_bytes: number;
  raw_bytes: number;
  video_bytes: number;
  total_bytes: number;
}

export type PlanAction = "copy_new" | "potential_skip" | "rename_conflict";

export interface PlannedItem {
  source_path: string;
  destination_path: string;
  subfolder: string;
  category: MediaCategory;
  size_bytes: number;
  action: PlanAction;
}

export interface SubfolderPreview {
  name: string;
  file_count: number;
  total_bytes: number;
}

export interface PlanRequest {
  source_path: string;
  destination_root: string;
  event_name: string;
  selected_dates: string[];
  include_photo: boolean;
  include_raw: boolean;
  include_video: boolean;
  separate_raw: boolean;
}

export interface CopyPlan {
  sanitized_event: string;
  target_root: string;
  items: PlannedItem[];
  subfolders: SubfolderPreview[];
  new_count: number;
  potential_skip_count: number;
  rename_count: number;
  bytes_to_copy: number;
  total_selected_bytes: number;
  available_dest_bytes: number | null;
  enough_space: boolean;
}

export interface CopyProgress {
  current_file: string;
  processed_files: number;
  total_files: number;
  copied_bytes: number;
  total_bytes: number;
  speed_mb_per_sec: number;
  eta_seconds: number | null;
}

export interface CopyResult {
  copied_count: number;
  skipped_count: number;
  renamed_count: number;
  failed_count: number;
  cancelled: boolean;
  total_copied_bytes: number;
  target_root: string;
  errors: string[];
}

export interface AppConfig {
  favorite_events: string[];
  recent_destinations: string[];
  separate_raw: boolean;
  verify_hash: boolean;
  auto_popup: boolean;
  autostart: boolean;
  theme: "light" | "dark";
}

export interface HistoryEntry {
  id: string;
  timestamp_iso: string;
  source_label: string;
  event_name: string;
  target_root: string;
  copied_count: number;
  skipped_count: number;
  failed_count: number;
  total_bytes: number;
  status: string;
}

export interface DriveInfo {
  letter: string;
  root_path: string;
  label: string;
  volume_serial: number;
  total_bytes: number;
  free_bytes: number;
}
