use crate::models::{
    CopyPlan, MediaCategory, MediaFile, PlanAction, PlanRequest, PlannedItem, SubfolderPreview,
};
use crate::win_drives;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn sanitize_event_name(raw: &str) -> Result<String, String> {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            cleaned.push(' ');
        } else {
            cleaned.push(ch);
        }
    }

    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches(|c: char| c == ' ' || c == '.');
    if trimmed.is_empty() {
        return Err("Nama acara tidak valid atau kosong.".to_string());
    }

    let (head, tail_opt) = match trimmed.split_once('.') {
        Some((h, t)) => (h, Some(t)),
        None => (trimmed, None),
    };
    let clean_head = head.trim_end_matches(' ');
    let upper_stem = clean_head.to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&upper_stem.as_str()) {
        return match tail_opt {
            Some(rest) if !rest.is_empty() => Ok(format!("{clean_head}_.{rest}")),
            _ => Ok(format!("{clean_head}_")),
        };
    }

    Ok(trimmed.to_string())
}

fn normalize_path_for_prefix_check(path: &Path) -> PathBuf {
    let mut existing = path.to_path_buf();
    let mut tail = Vec::new();
    while !existing.exists() {
        if let Some(name) = existing.file_name() {
            tail.push(name.to_os_string());
        } else {
            break;
        }
        if !existing.pop() {
            break;
        }
    }

    let base = fs::canonicalize(&existing).unwrap_or(existing);
    let mut combined = strip_verbatim_prefix(&base);
    for seg in tail.into_iter().rev() {
        combined.push(seg);
    }

    let mut clean = PathBuf::new();
    for comp in combined.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            other => clean.push(other.as_os_str()),
        }
    }
    clean
}

fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn is_same_or_inside(parent: &Path, child: &Path) -> bool {
    let parent_norm = normalize_path_for_prefix_check(parent)
        .to_string_lossy()
        .to_lowercase();
    let child_norm = normalize_path_for_prefix_check(child)
        .to_string_lossy()
        .to_lowercase();

    let parent_clean = parent_norm.trim_end_matches(['\\', '/']);
    let child_clean = child_norm.trim_end_matches(['\\', '/']);

    if parent_clean.is_empty() || child_clean.is_empty() {
        return false;
    }
    if child_clean == parent_clean {
        return true;
    }
    if let Some(rest) = child_clean.strip_prefix(parent_clean) {
        return rest.starts_with('\\') || rest.starts_with('/');
    }
    false
}

fn paths_overlap(a: &Path, b: &Path) -> bool {
    is_same_or_inside(a, b) || is_same_or_inside(b, a)
}

pub fn find_unique_suffixed_path(
    dir: &Path,
    file_name: &str,
    reserved_lower: &HashSet<String>,
) -> PathBuf {
    let path_obj = Path::new(file_name);
    let stem = path_obj
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = path_obj.extension().and_then(|e| e.to_str());

    let mut idx = 2u32;
    loop {
        let candidate_name = match ext {
            Some(e) if !e.is_empty() => format!("{stem}_{idx}.{e}"),
            _ => format!("{stem}_{idx}"),
        };
        let candidate = dir.join(&candidate_name);
        let key = candidate.to_string_lossy().to_ascii_lowercase();
        if !reserved_lower.contains(&key) && !candidate.exists() {
            return candidate;
        }
        idx += 1;
    }
}

pub fn build_copy_plan_with_free_space(
    files: &[MediaFile],
    req: &PlanRequest,
    free_space_bytes: Option<u64>,
) -> Result<CopyPlan, String> {
    if req.destination_root.trim().is_empty() {
        return Err("Folder tujuan belum dipilih.".to_string());
    }

    let sanitized_event = sanitize_event_name(&req.event_name)?;
    let source_path = Path::new(&req.source_path);
    let dest_root = Path::new(&req.destination_root);
    let target_root = dest_root.join(&sanitized_event);

    if is_same_or_inside(source_path, dest_root) || paths_overlap(source_path, &target_root) {
        return Err(
            "Folder tujuan tidak boleh sama, berada di dalam folder sumber, atau saling tumpang tindih."
                .to_string(),
        );
    }

    let date_filter: HashSet<&str> = req.selected_dates.iter().map(|s| s.as_str()).collect();

    let mut reserved_lower: HashSet<String> = HashSet::new();
    let mut items = Vec::new();
    let mut subfolder_stats: HashMap<&'static str, (usize, u64)> = HashMap::new();
    let mut new_count = 0usize;
    let mut potential_skip_count = 0usize;
    let mut rename_count = 0usize;
    let mut bytes_to_copy = 0u64;
    let mut total_selected_bytes = 0u64;

    for file in files {
        let cat_enabled = match file.category {
            MediaCategory::Photo => req.include_photo,
            MediaCategory::Raw => req.include_raw,
            MediaCategory::Video => req.include_video,
        };
        if !cat_enabled {
            continue;
        }
        if !date_filter.contains(file.modified_date.as_str()) {
            continue;
        }

        let subfolder: &'static str = match file.category {
            MediaCategory::Photo => "Foto",
            MediaCategory::Video => "Video",
            MediaCategory::Raw => {
                if req.separate_raw {
                    "RAW"
                } else {
                    "Foto"
                }
            }
        };

        let sub_dir = target_root.join(subfolder);
        let base_dest = sub_dir.join(&file.file_name);
        let base_key = base_dest.to_string_lossy().to_ascii_lowercase();

        let (final_dest, action) = if reserved_lower.contains(&base_key) {
            let suffixed = find_unique_suffixed_path(&sub_dir, &file.file_name, &reserved_lower);
            (suffixed, PlanAction::RenameConflict)
        } else if base_dest.exists() {
            let same_size = fs::metadata(&base_dest)
                .map(|m| m.is_file() && m.len() == file.size_bytes)
                .unwrap_or(false);
            if same_size {
                (base_dest, PlanAction::PotentialSkip)
            } else {
                let suffixed =
                    find_unique_suffixed_path(&sub_dir, &file.file_name, &reserved_lower);
                (suffixed, PlanAction::RenameConflict)
            }
        } else {
            (base_dest, PlanAction::CopyNew)
        };

        reserved_lower.insert(final_dest.to_string_lossy().to_ascii_lowercase());

        total_selected_bytes = total_selected_bytes.saturating_add(file.size_bytes);
        match action {
            PlanAction::CopyNew => {
                new_count += 1;
                bytes_to_copy = bytes_to_copy.saturating_add(file.size_bytes);
            }
            PlanAction::PotentialSkip => {
                potential_skip_count += 1;
            }
            PlanAction::RenameConflict => {
                rename_count += 1;
                bytes_to_copy = bytes_to_copy.saturating_add(file.size_bytes);
            }
        }

        let stat = subfolder_stats.entry(subfolder).or_insert((0, 0));
        stat.0 += 1;
        stat.1 = stat.1.saturating_add(file.size_bytes);

        items.push(PlannedItem {
            source_path: file.source_path.clone(),
            destination_path: final_dest.to_string_lossy().to_string(),
            subfolder: subfolder.to_string(),
            category: file.category,
            size_bytes: file.size_bytes,
            action,
        });
    }

    let mut subfolders = Vec::new();
    for name in ["Foto", "Video", "RAW"] {
        if let Some((file_count, total_bytes)) = subfolder_stats.get(name) {
            if *file_count > 0 {
                subfolders.push(SubfolderPreview {
                    name: name.to_string(),
                    file_count: *file_count,
                    total_bytes: *total_bytes,
                });
            }
        }
    }

    let enough_space = free_space_bytes
        .map(|avail| avail >= bytes_to_copy)
        .unwrap_or(true);

    Ok(CopyPlan {
        sanitized_event,
        target_root: target_root.to_string_lossy().to_string(),
        items,
        subfolders,
        new_count,
        potential_skip_count,
        rename_count,
        bytes_to_copy,
        total_selected_bytes,
        available_dest_bytes: free_space_bytes,
        enough_space,
    })
}

pub fn build_copy_plan(files: &[MediaFile], req: &PlanRequest) -> Result<CopyPlan, String> {
    let free = win_drives::get_disk_free_bytes(Path::new(&req.destination_root));
    build_copy_plan_with_free_space(files, req, free)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{MediaCategory, PlanAction};
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    fn sample_file(src: &str, name: &str, cat: MediaCategory, size: u64, date: &str) -> MediaFile {
        let ext = Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        MediaFile {
            source_path: src.to_string(),
            file_name: name.to_string(),
            extension: ext,
            category: cat,
            size_bytes: size,
            modified_date: date.to_string(),
            modified_unix: 1_700_000_000,
        }
    }

    #[test]
    fn sanitizes_illegal_chars_and_windows_reserved_names() {
        assert_eq!(
            sanitize_event_name("  Rapat / DPRD : 01  ").unwrap(),
            "Rapat DPRD 01"
        );
        assert_eq!(sanitize_event_name("CON").unwrap(), "CON_");
        assert_eq!(sanitize_event_name("nul.").unwrap(), "nul_");
        assert_eq!(sanitize_event_name("CON.backup").unwrap(), "CON_.backup");
        assert_eq!(sanitize_event_name("NUL.01").unwrap(), "NUL_.01");
        assert_eq!(sanitize_event_name("CON .tim").unwrap(), "CON_.tim");
        assert_eq!(sanitize_event_name("Wisuda...").unwrap(), "Wisuda");
        assert!(sanitize_event_name("   ///:::*   ").is_err());
    }

    #[test]
    fn empty_selected_dates_produces_zero_items() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let files = vec![sample_file(
            &src.path().join("A.JPG").to_string_lossy(),
            "A.JPG",
            MediaCategory::Photo,
            100,
            "2026-11-28",
        )];
        let req = PlanRequest {
            source_path: src.path().to_string_lossy().to_string(),
            destination_root: dest.path().to_string_lossy().to_string(),
            event_name: "Acara Utama".to_string(),
            selected_dates: vec![],
            include_photo: true,
            include_raw: true,
            include_video: true,
            separate_raw: true,
        };
        let plan = build_copy_plan_with_free_space(&files, &req, Some(10_000)).unwrap();
        assert!(plan.items.is_empty());
        assert!(plan.subfolders.is_empty());
        assert_eq!(plan.bytes_to_copy, 0);
    }

    #[test]
    fn rejects_target_root_overlapping_source_directory() {
        let base = tempdir().unwrap();
        let nested_src = base.path().join("Acara Utama").join("Foto");
        fs::create_dir_all(&nested_src).unwrap();
        let files = vec![sample_file(
            &nested_src.join("DSC0001.JPG").to_string_lossy(),
            "DSC0001.JPG",
            MediaCategory::Photo,
            100,
            "2026-11-28",
        )];
        let req = PlanRequest {
            source_path: nested_src.to_string_lossy().to_string(),
            destination_root: base.path().to_string_lossy().to_string(),
            event_name: "Acara Utama".to_string(),
            selected_dates: vec!["2026-11-28".to_string()],
            include_photo: true,
            include_raw: true,
            include_video: true,
            separate_raw: true,
        };
        let err = build_copy_plan_with_free_space(&files, &req, Some(10_000)).unwrap_err();
        assert!(err.contains("saling tumpang tindih") || err.contains("di dalam folder sumber"));
    }

    #[test]
    fn builds_option_a_structure_with_separate_and_merged_raw_and_omits_empty_folders() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let files = vec![
            sample_file(
                &src.path().join("A.JPG").to_string_lossy(),
                "A.JPG",
                MediaCategory::Photo,
                100,
                "2026-11-28",
            ),
            sample_file(
                &src.path().join("A.ARW").to_string_lossy(),
                "A.ARW",
                MediaCategory::Raw,
                500,
                "2026-11-28",
            ),
        ];

        let req_sep = PlanRequest {
            source_path: src.path().to_string_lossy().to_string(),
            destination_root: dest.path().to_string_lossy().to_string(),
            event_name: "Acara Utama".to_string(),
            selected_dates: vec!["2026-11-28".to_string()],
            include_photo: true,
            include_raw: true,
            include_video: true,
            separate_raw: true,
        };
        let plan_sep = build_copy_plan_with_free_space(&files, &req_sep, Some(10_000)).unwrap();
        assert_eq!(plan_sep.subfolders.len(), 2);
        assert!(plan_sep
            .subfolders
            .iter()
            .any(|s| s.name == "Foto" && s.file_count == 1));
        assert!(plan_sep
            .subfolders
            .iter()
            .any(|s| s.name == "RAW" && s.file_count == 1));
        assert!(!plan_sep.subfolders.iter().any(|s| s.name == "Video"));

        let mut req_merged = req_sep.clone();
        req_merged.separate_raw = false;
        let plan_merged =
            build_copy_plan_with_free_space(&files, &req_merged, Some(10_000)).unwrap();
        assert_eq!(plan_merged.subfolders.len(), 1);
        assert_eq!(plan_merged.subfolders[0].name, "Foto");
        assert_eq!(plan_merged.subfolders[0].file_count, 2);
    }

    #[test]
    fn detects_potential_skip_for_same_size_and_renames_suffix_for_different_size() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let foto_dir = dest.path().join("Acara Utama").join("Foto");
        fs::create_dir_all(&foto_dir).unwrap();
        fs::write(foto_dir.join("DSC0001.JPG"), vec![0u8; 100]).unwrap();
        fs::write(foto_dir.join("DSC0002.JPG"), vec![0u8; 50]).unwrap();

        let files = vec![
            sample_file(
                &src.path().join("DSC0001.JPG").to_string_lossy(),
                "DSC0001.JPG",
                MediaCategory::Photo,
                100,
                "2026-11-28",
            ),
            sample_file(
                &src.path().join("DSC0002.JPG").to_string_lossy(),
                "DSC0002.JPG",
                MediaCategory::Photo,
                200,
                "2026-11-28",
            ),
        ];
        let req = PlanRequest {
            source_path: src.path().to_string_lossy().to_string(),
            destination_root: dest.path().to_string_lossy().to_string(),
            event_name: "Acara Utama".to_string(),
            selected_dates: vec!["2026-11-28".to_string()],
            include_photo: true,
            include_raw: true,
            include_video: true,
            separate_raw: true,
        };
        let plan = build_copy_plan_with_free_space(&files, &req, Some(250)).unwrap();
        assert_eq!(plan.potential_skip_count, 1);
        assert_eq!(plan.rename_count, 1);
        assert_eq!(plan.bytes_to_copy, 200);
        assert!(plan.enough_space);
        assert_eq!(plan.items[0].action, PlanAction::PotentialSkip);
        assert_eq!(plan.items[1].action, PlanAction::RenameConflict);
        assert!(plan.items[1].destination_path.ends_with("DSC0002_2.JPG"));
    }

    #[test]
    fn prevents_in_batch_case_insensitive_filename_collisions_from_multiple_camera_folders() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let files = vec![
            sample_file(
                &src.path().join("100MSDCF/DSC0001.JPG").to_string_lossy(),
                "DSC0001.JPG",
                MediaCategory::Photo,
                100,
                "2026-11-28",
            ),
            sample_file(
                &src.path().join("101MSDCF/dsc0001.jpg").to_string_lossy(),
                "dsc0001.jpg",
                MediaCategory::Photo,
                120,
                "2026-11-28",
            ),
        ];
        let req = PlanRequest {
            source_path: src.path().to_string_lossy().to_string(),
            destination_root: dest.path().to_string_lossy().to_string(),
            event_name: "Acara Utama".to_string(),
            selected_dates: vec!["2026-11-28".to_string()],
            include_photo: true,
            include_raw: true,
            include_video: true,
            separate_raw: true,
        };
        let plan = build_copy_plan_with_free_space(&files, &req, Some(10_000)).unwrap();
        assert_ne!(
            plan.items[0].destination_path.to_lowercase(),
            plan.items[1].destination_path.to_lowercase()
        );
        assert!(plan.items[1]
            .destination_path
            .to_lowercase()
            .ends_with("dsc0001_2.jpg"));
    }

    #[test]
    fn rejects_destination_inside_source_directory() {
        let src = tempdir().unwrap();
        let nested_dest = src.path().join("Hasil");
        let files = vec![sample_file(
            &src.path().join("DSC0001.JPG").to_string_lossy(),
            "DSC0001.JPG",
            MediaCategory::Photo,
            100,
            "2026-11-28",
        )];
        let req = PlanRequest {
            source_path: src.path().to_string_lossy().to_string(),
            destination_root: nested_dest.to_string_lossy().to_string(),
            event_name: "Acara Utama".to_string(),
            selected_dates: vec!["2026-11-28".to_string()],
            include_photo: true,
            include_raw: true,
            include_video: true,
            separate_raw: true,
        };
        let err = build_copy_plan_with_free_space(&files, &req, Some(10_000)).unwrap_err();
        assert!(err.contains("di dalam folder sumber"));
    }

    #[test]
    fn computes_disk_space_gating_excluding_potential_skip_bytes() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let files = vec![sample_file(
            &src.path().join("CLIP.MP4").to_string_lossy(),
            "CLIP.MP4",
            MediaCategory::Video,
            5_000,
            "2026-11-28",
        )];
        let req = PlanRequest {
            source_path: src.path().to_string_lossy().to_string(),
            destination_root: dest.path().to_string_lossy().to_string(),
            event_name: "Acara Utama".to_string(),
            selected_dates: vec!["2026-11-28".to_string()],
            include_photo: true,
            include_raw: true,
            include_video: true,
            separate_raw: true,
        };
        let plan = build_copy_plan_with_free_space(&files, &req, Some(1_000)).unwrap();
        assert!(!plan.enough_space);
    }
}
