use crate::models::{AppConfig, HistoryEntry};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_app_data_dir() -> PathBuf {
    if let Ok(appdata) = env::var("APPDATA") {
        let trimmed = appdata.trim();
        if !trimmed.is_empty() {
            let target = PathBuf::from(trimmed).join("CardPull");
            let legacy = PathBuf::from(trimmed).join("AutoCopy");
            migrate_legacy_files_if_needed(&legacy, &target);
            return target;
        }
    }
    PathBuf::from(".cardpull-data")
}

fn migrate_legacy_files_if_needed(legacy_dir: &Path, target_dir: &Path) {
    if !legacy_dir.exists() {
        return;
    }
    for name in ["config.json", "history.json"] {
        let src = legacy_dir.join(name);
        let dst = target_dir.join(name);
        if src.exists() && !dst.exists() {
            if fs::create_dir_all(target_dir).is_ok() {
                let _ = fs::copy(&src, &dst);
            }
        }
    }
}

fn write_json_atomic<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Gagal membuat folder konfigurasi: {e}"))?;
    }
    let json = serde_json::to_string_pretty(value)
        .map_err(|e| format!("Gagal menyusun JSON konfigurasi: {e}"))?;

    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);

    fs::write(&tmp_path, json.as_bytes())
        .map_err(|e| format!("Gagal menulis berkas sementara konfigurasi: {e}"))?;
    fs::rename(&tmp_path, path)
        .map_err(|e| format!("Gagal menyimpan konfigurasi: {e}"))?;
    Ok(())
}

fn dedupe_preserve_order(items: &[String], max_len: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in items {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_string());
            if out.len() >= max_len {
                break;
            }
        }
    }
    out
}

pub fn load_config(path: &Path) -> AppConfig {
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return AppConfig::default(),
    };
    serde_json::from_str::<AppConfig>(&raw).unwrap_or_default()
}

pub fn save_config(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    let mut normalized = cfg.clone();
    normalized.favorite_events = dedupe_preserve_order(&cfg.favorite_events, 30);
    normalized.recent_destinations = dedupe_preserve_order(&cfg.recent_destinations, 5);
    if normalized.theme != "dark" && normalized.theme != "light" {
        normalized.theme = "light".to_string();
    }
    write_json_atomic(path, &normalized)
}

pub fn load_history(path: &Path) -> Vec<HistoryEntry> {
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    serde_json::from_str::<Vec<HistoryEntry>>(&raw).unwrap_or_default()
}

pub fn append_history(
    path: &Path,
    entry: HistoryEntry,
    max_entries: usize,
) -> Result<Vec<HistoryEntry>, String> {
    let mut items = load_history(path);
    items.insert(0, entry);
    if max_entries > 0 && items.len() > max_entries {
        items.truncate(max_entries);
    }
    write_json_atomic(path, &items)?;
    Ok(items)
}

pub fn clear_history(path: &Path) -> Result<(), String> {
    let empty: Vec<HistoryEntry> = Vec::new();
    write_json_atomic(path, &empty)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn config_roundtrips_and_sanitizes_favorites_and_recent_destinations() {
        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join("config.json");
        let cfg = AppConfig {
            favorite_events: vec![
                "Rapat Paripurna".into(),
                "rapat paripurna".into(),
                "Wisuda".into(),
            ],
            recent_destinations: vec![
                "D:\\Liputan".into(),
                "D:\\Liputan".into(),
                "Y:\\Arsip".into(),
            ],
            separate_raw: false,
            verify_hash: true,
            auto_popup: true,
            autostart: false,
            theme: "dark".into(),
        };
        save_config(&cfg_path, &cfg).unwrap();
        let loaded = load_config(&cfg_path);
        assert_eq!(loaded.favorite_events, vec!["Rapat Paripurna", "Wisuda"]);
        assert_eq!(loaded.recent_destinations, vec!["D:\\Liputan", "Y:\\Arsip"]);
        assert_eq!(loaded.theme, "dark");
    }

    #[test]
    fn loads_legacy_reporter_keys_into_event_fields() {
        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join("config.json");
        let hist_path = dir.path().join("history.json");
        fs::write(
            &cfg_path,
            r#"{"favorite_reporters":["Rapat DPRD"],"recent_destinations":[],"separate_raw":true,"verify_hash":true,"auto_popup":true,"autostart":false,"theme":"light"}"#,
        )
        .unwrap();
        fs::write(
            &hist_path,
            r#"[{"id":"h1","timestamp_iso":"2026-11-28T13:00:00+08:00","source_label":"SD","reporter_name":"Rapat DPRD","target_root":"D:\\Liputan\\Rapat DPRD","copied_count":2,"skipped_count":0,"failed_count":0,"total_bytes":512,"status":"selesai"}]"#,
        )
        .unwrap();

        let loaded_cfg = load_config(&cfg_path);
        assert_eq!(loaded_cfg.favorite_events, vec!["Rapat DPRD"]);
        let loaded_hist = load_history(&hist_path);
        assert_eq!(loaded_hist.len(), 1);
        assert_eq!(loaded_hist[0].event_name, "Rapat DPRD");
    }

    #[test]
    fn history_appends_newest_first_caps_at_limit_and_clears() {
        let dir = tempdir().unwrap();
        let hist_path = dir.path().join("history.json");
        for i in 0..55 {
            let entry = HistoryEntry {
                id: format!("id-{i}"),
                timestamp_iso: "2026-11-28T13:00:00+08:00".into(),
                source_label: "SONY_SD".into(),
                event_name: "Rapat Paripurna".into(),
                target_root: "D:\\Liputan\\Rapat Paripurna".into(),
                copied_count: 10,
                skipped_count: 0,
                failed_count: 0,
                total_bytes: 1024,
                status: "selesai".into(),
            };
            append_history(&hist_path, entry, 50).unwrap();
        }
        let entries = load_history(&hist_path);
        assert_eq!(entries.len(), 50);
        assert_eq!(entries[0].id, "id-54");

        clear_history(&hist_path).unwrap();
        assert!(load_history(&hist_path).is_empty());
    }

    #[test]
    fn migrates_legacy_autocopy_data_dir_once_without_overwriting_existing() {
        let dir = tempdir().unwrap();
        let legacy = dir.path().join("AutoCopy");
        let target = dir.path().join("CardPull");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("config.json"), r#"{"theme":"dark"}"#).unwrap();
        fs::write(legacy.join("history.json"), "[]").unwrap();

        migrate_legacy_files_if_needed(&legacy, &target);
        assert_eq!(
            fs::read_to_string(target.join("config.json")).unwrap(),
            r#"{"theme":"dark"}"#
        );
        assert!(target.join("history.json").exists());

        fs::write(target.join("config.json"), r#"{"theme":"light"}"#).unwrap();
        migrate_legacy_files_if_needed(&legacy, &target);
        assert_eq!(
            fs::read_to_string(target.join("config.json")).unwrap(),
            r#"{"theme":"light"}"#
        );
    }
}
