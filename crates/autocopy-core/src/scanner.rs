use crate::models::{DateGroup, MediaCategory, MediaFile, ScanSummary};
use chrono::{DateTime, Local};
use std::collections::BTreeMap;
use std::path::Path;
use walkdir::WalkDir;

pub fn classify_extension(ext: &str) -> Option<MediaCategory> {
    match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "heic" | "heif" | "webp" | "tif" | "tiff" => {
            Some(MediaCategory::Photo)
        }
        "arw" | "cr2" | "cr3" | "nef" | "nrw" | "dng" | "raf" | "orf" | "rw2" | "pef" | "srw" => {
            Some(MediaCategory::Raw)
        }
        "mp4" | "mov" | "mts" | "m2ts" | "mxf" | "avi" | "mkv" | "3gp" => {
            Some(MediaCategory::Video)
        }
        _ => None,
    }
}

pub fn is_ignored_relative_path(rel_path: &Path) -> bool {
    let parts: Vec<String> = rel_path
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .map(|s| s.to_ascii_lowercase())
        .collect();

    if parts.is_empty() {
        return false;
    }

    for part in &parts {
        if part.starts_with('.')
            || part == "system volume information"
            || part == "$recycle.bin"
            || part == "desktop.ini"
            || part == "thumbs.db"
        {
            return true;
        }
    }

    // Ignore Sony Alpha proxy videos (PRIVATE/M4ROOT/SUB/) and thumbnails (PRIVATE/M4ROOT/THMBNL/)
    for window in parts.windows(2) {
        if window[0] == "m4root" && (window[1] == "sub" || window[1] == "thmbnl") {
            return true;
        }
    }

    false
}

pub fn scan_source(root: &Path) -> Result<ScanSummary, String> {
    if !root.exists() {
        return Err(format!(
            "Folder sumber tidak ditemukan: {}",
            root.display()
        ));
    }
    if !root.is_dir() {
        return Err(format!(
            "Jalur sumber bukan folder yang valid: {}",
            root.display()
        ));
    }

    let mut files = Vec::new();
    let mut date_map: BTreeMap<String, DateGroup> = BTreeMap::new();
    let mut photo_count = 0usize;
    let mut raw_count = 0usize;
    let mut video_count = 0usize;
    let mut photo_bytes = 0u64;
    let mut raw_bytes = 0u64;
    let mut video_bytes = 0u64;

    let walker = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            match entry.path().strip_prefix(root) {
                Ok(rel) => !is_ignored_relative_path(rel),
                Err(_) => true,
            }
        });

    for entry_res in walker {
        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if let Ok(rel) = path.strip_prefix(root) {
            if is_ignored_relative_path(rel) {
                continue;
            }
        }

        let ext = match path.extension().and_then(|e| e.to_str()) {
            Some(e) => e.to_ascii_lowercase(),
            None => continue,
        };
        let category = match classify_extension(&ext) {
            Some(cat) => cat,
            None => continue,
        };

        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let size_bytes = meta.len();
        let (modified_date, modified_unix) = match meta.modified() {
            Ok(sys_time) => {
                let local_dt: DateTime<Local> = DateTime::from(sys_time);
                (
                    local_dt.format("%Y-%m-%d").to_string(),
                    local_dt.timestamp(),
                )
            }
            Err(_) => ("1970-01-01".to_string(), 0),
        };

        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        match category {
            MediaCategory::Photo => {
                photo_count += 1;
                photo_bytes = photo_bytes.saturating_add(size_bytes);
            }
            MediaCategory::Raw => {
                raw_count += 1;
                raw_bytes = raw_bytes.saturating_add(size_bytes);
            }
            MediaCategory::Video => {
                video_count += 1;
                video_bytes = video_bytes.saturating_add(size_bytes);
            }
        }

        let group = date_map
            .entry(modified_date.clone())
            .or_insert_with(|| DateGroup {
                date: modified_date.clone(),
                photo_count: 0,
                raw_count: 0,
                video_count: 0,
                total_bytes: 0,
            });
        match category {
            MediaCategory::Photo => group.photo_count += 1,
            MediaCategory::Raw => group.raw_count += 1,
            MediaCategory::Video => group.video_count += 1,
        }
        group.total_bytes = group.total_bytes.saturating_add(size_bytes);

        files.push(MediaFile {
            source_path: path.to_string_lossy().to_string(),
            file_name,
            extension: ext,
            category,
            size_bytes,
            modified_date,
            modified_unix,
        });
    }

    files.sort_by(|a, b| {
        a.modified_unix
            .cmp(&b.modified_unix)
            .then_with(|| a.source_path.cmp(&b.source_path))
    });

    let date_groups: Vec<DateGroup> = date_map.into_values().rev().collect();
    let total_bytes = photo_bytes
        .saturating_add(raw_bytes)
        .saturating_add(video_bytes);

    Ok(ScanSummary {
        source_path: root.to_string_lossy().to_string(),
        files,
        date_groups,
        photo_count,
        raw_count,
        video_count,
        photo_bytes,
        raw_bytes,
        video_bytes,
        total_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn classifies_photo_raw_and_video_extensions_case_insensitively() {
        assert_eq!(classify_extension("JPG"), Some(MediaCategory::Photo));
        assert_eq!(classify_extension("heic"), Some(MediaCategory::Photo));
        assert_eq!(classify_extension("ARW"), Some(MediaCategory::Raw));
        assert_eq!(classify_extension("cr3"), Some(MediaCategory::Raw));
        assert_eq!(classify_extension("MP4"), Some(MediaCategory::Video));
        assert_eq!(classify_extension("mts"), Some(MediaCategory::Video));
        assert_eq!(classify_extension("xml"), None);
        assert_eq!(classify_extension("lrv"), None);
        assert_eq!(classify_extension("thm"), None);
    }

    #[test]
    fn ignores_sidecars_hidden_and_sony_proxy_thumbnail_folders() {
        assert!(is_ignored_relative_path(Path::new(
            "PRIVATE/M4ROOT/SUB/C0001S01.MP4"
        )));
        assert!(is_ignored_relative_path(Path::new(
            "PRIVATE/M4ROOT/THMBNL/C0001T01.JPG"
        )));
        assert!(is_ignored_relative_path(Path::new(
            "DCIM/.thumbnails/thumb.jpg"
        )));
        assert!(is_ignored_relative_path(Path::new(
            "DCIM/100MSDCF/._DSC0001.JPG"
        )));
        assert!(is_ignored_relative_path(Path::new(
            "System Volume Information/WPSettings.dat"
        )));
        assert!(is_ignored_relative_path(Path::new("desktop.ini")));
        assert!(!is_ignored_relative_path(Path::new(
            "PRIVATE/M4ROOT/CLIP/C0001.MP4"
        )));
        assert!(!is_ignored_relative_path(Path::new(
            "DCIM/100MSDCF/DSC0001.ARW"
        )));
    }

    #[test]
    fn scans_camera_card_and_filters_proxies_and_sidecars() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        fs::create_dir_all(root.join("DCIM/100MSDCF")).unwrap();
        fs::create_dir_all(root.join("PRIVATE/M4ROOT/CLIP")).unwrap();
        fs::create_dir_all(root.join("PRIVATE/M4ROOT/SUB")).unwrap();
        fs::create_dir_all(root.join("PRIVATE/M4ROOT/THMBNL")).unwrap();
        fs::create_dir_all(root.join("DCIM/.thumbnails")).unwrap();

        fs::write(root.join("DCIM/100MSDCF/DSC0001.JPG"), b"jpg-bytes").unwrap();
        fs::write(root.join("DCIM/100MSDCF/DSC0001.ARW"), b"arw-raw-bytes").unwrap();
        fs::write(root.join("DCIM/100MSDCF/._DSC0001.JPG"), b"macos-junk").unwrap();
        fs::write(
            root.join("PRIVATE/M4ROOT/CLIP/C0001.MP4"),
            b"master-video-bytes",
        )
        .unwrap();
        fs::write(root.join("PRIVATE/M4ROOT/CLIP/C0001M01.XML"), b"<xml/>").unwrap();
        fs::write(root.join("PRIVATE/M4ROOT/SUB/C0001S01.MP4"), b"proxy-720p").unwrap();
        fs::write(root.join("PRIVATE/M4ROOT/THMBNL/C0001T01.JPG"), b"thumb").unwrap();
        fs::write(root.join("DCIM/.thumbnails/preview.jpg"), b"thumb2").unwrap();

        let summary = scan_source(root).expect("scan should succeed");
        assert_eq!(summary.photo_count, 1);
        assert_eq!(summary.raw_count, 1);
        assert_eq!(summary.video_count, 1);
        assert_eq!(summary.files.len(), 3);
        assert_eq!(summary.date_groups.len(), 1);
        assert_eq!(
            summary.total_bytes,
            (b"jpg-bytes".len() + b"arw-raw-bytes".len() + b"master-video-bytes".len()) as u64
        );
    }

    #[test]
    fn returns_error_for_nonexistent_source_path() {
        let missing = Path::new("Z:\\__definitely_nonexistent_cardpull_path__");
        let err = scan_source(missing).unwrap_err();
        assert!(err.contains("tidak ditemukan"));
    }
}
