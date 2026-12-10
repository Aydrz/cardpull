use crate::models::{CopyOptions, CopyPlan, CopyProgress, CopyResult, PlanAction};
use crate::planner::find_unique_suffixed_path;
use crate::win_drives;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const COPY_BUFFER_SIZE: usize = 4 * 1024 * 1024;

enum HashReadError {
    Cancelled,
    Io(String),
}

fn sha256_file(path: &Path, cancel_flag: &AtomicBool) -> Result<[u8; 32], HashReadError> {
    let mut file = File::open(path)
        .map_err(|e| HashReadError::Io(format!("Gagal membuka {}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            return Err(HashReadError::Cancelled);
        }
        let n = file
            .read(&mut buf)
            .map_err(|e| HashReadError::Io(format!("Gagal membaca {}: {e}", path.display())))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    Ok(out)
}

enum SingleCopyOutcome {
    Copied(u64),
    Cancelled,
    Failed(String),
}

fn copy_one_atomic<F>(
    src: &Path,
    dest: &Path,
    verify_hash: bool,
    cancel_flag: &AtomicBool,
    mut on_chunk: F,
) -> SingleCopyOutcome
where
    F: FnMut(u64),
{
    let mut reader = match File::open(src) {
        Ok(f) => f,
        Err(e) => {
            return SingleCopyOutcome::Failed(format!("Gagal membaca {}: {e}", src.display()));
        }
    };

    if let Some(parent) = dest.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            return SingleCopyOutcome::Failed(format!(
                "Gagal membuat folder {}: {e}",
                parent.display()
            ));
        }
    }

    let mut tmp_os = dest.as_os_str().to_os_string();
    tmp_os.push(".autocopy.tmp");
    let tmp_path = PathBuf::from(tmp_os);

    let mut writer = match File::create(&tmp_path) {
        Ok(f) => f,
        Err(e) => {
            return SingleCopyOutcome::Failed(format!(
                "Gagal membuat berkas sementara {}: {e}",
                tmp_path.display()
            ));
        }
    };

    let mut buf = vec![0u8; COPY_BUFFER_SIZE];
    let mut hasher = Sha256::new();
    let mut written_total = 0u64;

    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            drop(writer);
            let _ = fs::remove_file(&tmp_path);
            return SingleCopyOutcome::Cancelled;
        }

        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(writer);
                let _ = fs::remove_file(&tmp_path);
                return SingleCopyOutcome::Failed(format!(
                    "Gagal membaca {}: {e}",
                    src.display()
                ));
            }
        };

        if verify_hash {
            hasher.update(&buf[..n]);
        }

        if let Err(e) = writer.write_all(&buf[..n]) {
            drop(writer);
            let _ = fs::remove_file(&tmp_path);
            return SingleCopyOutcome::Failed(format!(
                "Gagal menulis {}: {e}",
                dest.display()
            ));
        }

        written_total = written_total.saturating_add(n as u64);
        on_chunk(n as u64);
    }

    if let Err(e) = writer.flush().and_then(|_| writer.sync_data()) {
        drop(writer);
        let _ = fs::remove_file(&tmp_path);
        return SingleCopyOutcome::Failed(format!("Gagal sinkronisasi {}: {e}", dest.display()));
    }
    drop(writer);

    let tmp_len = match fs::metadata(&tmp_path) {
        Ok(m) => m.len(),
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            return SingleCopyOutcome::Failed(format!(
                "Gagal memeriksa ukuran hasil {}: {e}",
                dest.display()
            ));
        }
    };
    if tmp_len != written_total {
        let _ = fs::remove_file(&tmp_path);
        return SingleCopyOutcome::Failed(format!(
            "Ukuran salinan tidak cocok untuk {}",
            dest.display()
        ));
    }

    if verify_hash {
        let src_digest = hasher.finalize();
        match sha256_file(&tmp_path, cancel_flag) {
            Ok(dst_digest) => {
                if dst_digest.as_slice() != src_digest.as_slice() {
                    let _ = fs::remove_file(&tmp_path);
                    return SingleCopyOutcome::Failed(format!(
                        "Verifikasi SHA-256 tidak cocok untuk {}",
                        dest.display()
                    ));
                }
            }
            Err(HashReadError::Cancelled) => {
                let _ = fs::remove_file(&tmp_path);
                return SingleCopyOutcome::Cancelled;
            }
            Err(HashReadError::Io(e)) => {
                let _ = fs::remove_file(&tmp_path);
                return SingleCopyOutcome::Failed(e);
            }
        }
    }

    if dest.exists() {
        let _ = fs::remove_file(&tmp_path);
        return SingleCopyOutcome::Failed(format!(
            "Berkas tujuan sudah muncul sebelum rename: {}",
            dest.display()
        ));
    }

    if let Err(e) = fs::rename(&tmp_path, dest) {
        let _ = fs::remove_file(&tmp_path);
        return SingleCopyOutcome::Failed(format!(
            "Gagal memfinalisasi {}: {e}",
            dest.display()
        ));
    }

    SingleCopyOutcome::Copied(written_total)
}

fn compute_speed_and_eta(
    start: Instant,
    copied_bytes: u64,
    total_bytes: u64,
) -> (f64, Option<u64>) {
    let elapsed = start.elapsed().as_secs_f64();
    if elapsed < 0.05 || copied_bytes == 0 {
        return (0.0, None);
    }
    let bytes_per_sec = copied_bytes as f64 / elapsed;
    let speed_mb = bytes_per_sec / (1024.0 * 1024.0);
    let remaining = total_bytes.saturating_sub(copied_bytes);
    let eta = if bytes_per_sec > 1.0 {
        Some((remaining as f64 / bytes_per_sec).ceil() as u64)
    } else {
        None
    };
    (speed_mb, eta)
}

pub fn execute_copy_plan<F>(
    plan: &CopyPlan,
    opts: &CopyOptions,
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> CopyResult
where
    F: FnMut(CopyProgress),
{
    let start = Instant::now();
    let total_files = plan.items.len();
    let mut dynamic_total_bytes = plan.bytes_to_copy;
    let mut committed_bytes = 0u64;
    let mut processed_files = 0usize;
    let mut copied_count = 0usize;
    let mut skipped_count = 0usize;
    let mut renamed_count = 0usize;
    let mut failed_count = 0usize;
    let mut cancelled = false;
    let mut errors = Vec::new();

    let mut reserved_lower: HashSet<String> = plan
        .items
        .iter()
        .map(|i| i.destination_path.to_ascii_lowercase())
        .collect();

    for item in &plan.items {
        if cancel_flag.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }

        let src_path = Path::new(&item.source_path);
        let mut dest_path = PathBuf::from(&item.destination_path);
        let display_name = src_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&item.source_path)
            .to_string();

        let (speed, eta) = compute_speed_and_eta(start, committed_bytes, dynamic_total_bytes);
        on_progress(CopyProgress {
            current_file: display_name.clone(),
            processed_files,
            total_files,
            copied_bytes: committed_bytes,
            total_bytes: dynamic_total_bytes,
            speed_mb_per_sec: speed,
            eta_seconds: eta,
        });

        let mut item_is_rename = item.action == PlanAction::RenameConflict;

        if item.action == PlanAction::PotentialSkip {
            if !opts.verify_hash {
                skipped_count += 1;
                processed_files += 1;
                let (speed, eta) =
                    compute_speed_and_eta(start, committed_bytes, dynamic_total_bytes);
                on_progress(CopyProgress {
                    current_file: display_name,
                    processed_files,
                    total_files,
                    copied_bytes: committed_bytes,
                    total_bytes: dynamic_total_bytes,
                    speed_mb_per_sec: speed,
                    eta_seconds: eta,
                });
                continue;
            }

            let src_hash = match sha256_file(src_path, cancel_flag) {
                Ok(h) => h,
                Err(HashReadError::Cancelled) => {
                    cancelled = true;
                    break;
                }
                Err(HashReadError::Io(e)) => {
                    failed_count += 1;
                    errors.push(e);
                    processed_files += 1;
                    continue;
                }
            };
            let dst_hash = match sha256_file(&dest_path, cancel_flag) {
                Ok(h) => h,
                Err(HashReadError::Cancelled) => {
                    cancelled = true;
                    break;
                }
                Err(HashReadError::Io(_)) => [0u8; 32],
            };

            if src_hash == dst_hash && dest_path.exists() {
                skipped_count += 1;
                processed_files += 1;
                let (speed, eta) =
                    compute_speed_and_eta(start, committed_bytes, dynamic_total_bytes);
                on_progress(CopyProgress {
                    current_file: display_name,
                    processed_files,
                    total_files,
                    copied_bytes: committed_bytes,
                    total_bytes: dynamic_total_bytes,
                    speed_mb_per_sec: speed,
                    eta_seconds: eta,
                });
                continue;
            }

            // Same size but different content: copy safely under a unique _2/_3 name
            if let Some(avail) = dest_path
                .parent()
                .and_then(win_drives::get_disk_free_bytes)
            {
                if avail < item.size_bytes {
                    failed_count += 1;
                    errors.push(format!(
                        "Ruang penyimpanan tujuan tidak cukup untuk {display_name}"
                    ));
                    processed_files += 1;
                    continue;
                }
            }
            if let Some(parent) = dest_path.parent() {
                let unique = find_unique_suffixed_path(parent, &display_name, &reserved_lower);
                reserved_lower.insert(unique.to_string_lossy().to_lowercase());
                dest_path = unique;
                item_is_rename = true;
                dynamic_total_bytes = dynamic_total_bytes.saturating_add(item.size_bytes);
            }
        }

        let mut in_flight_bytes = 0u64;
        let mut last_emit = Instant::now();
        let mut first_chunk = true;
        let outcome = copy_one_atomic(
            src_path,
            &dest_path,
            opts.verify_hash,
            cancel_flag,
            |delta| {
                in_flight_bytes = in_flight_bytes.saturating_add(delta);
                let live_bytes = committed_bytes.saturating_add(in_flight_bytes);
                if first_chunk || last_emit.elapsed().as_millis() >= 80 {
                    first_chunk = false;
                    last_emit = Instant::now();
                    let (speed, eta) =
                        compute_speed_and_eta(start, live_bytes, dynamic_total_bytes);
                    on_progress(CopyProgress {
                        current_file: display_name.clone(),
                        processed_files,
                        total_files,
                        copied_bytes: live_bytes,
                        total_bytes: dynamic_total_bytes,
                        speed_mb_per_sec: speed,
                        eta_seconds: eta,
                    });
                }
            },
        );

        match outcome {
            SingleCopyOutcome::Copied(written) => {
                committed_bytes = committed_bytes.saturating_add(written);
                copied_count += 1;
                if item_is_rename {
                    renamed_count += 1;
                }
                processed_files += 1;
                let (speed, eta) =
                    compute_speed_and_eta(start, committed_bytes, dynamic_total_bytes);
                on_progress(CopyProgress {
                    current_file: display_name,
                    processed_files,
                    total_files,
                    copied_bytes: committed_bytes,
                    total_bytes: dynamic_total_bytes,
                    speed_mb_per_sec: speed,
                    eta_seconds: eta,
                });
            }
            SingleCopyOutcome::Cancelled => {
                cancelled = true;
                break;
            }
            SingleCopyOutcome::Failed(err_msg) => {
                failed_count += 1;
                errors.push(err_msg);
                processed_files += 1;
            }
        }
    }

    let (speed, _) = compute_speed_and_eta(start, committed_bytes, dynamic_total_bytes);
    on_progress(CopyProgress {
        current_file: String::new(),
        processed_files,
        total_files,
        copied_bytes: committed_bytes,
        total_bytes: dynamic_total_bytes,
        speed_mb_per_sec: speed,
        eta_seconds: Some(0),
    });

    CopyResult {
        copied_count,
        skipped_count,
        renamed_count,
        failed_count,
        cancelled,
        total_copied_bytes: committed_bytes,
        target_root: plan.target_root.clone(),
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{MediaCategory, MediaFile, PlanRequest};
    use crate::planner::build_copy_plan_with_free_space;
    use std::fs;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tempfile::tempdir;

    #[test]
    fn copies_files_atomically_and_verifies_sha256_leaving_source_intact() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let photo_src = src.path().join("DSC0001.JPG");
        let video_src = src.path().join("C0001.MP4");
        fs::write(&photo_src, b"photo-payload-12345").unwrap();
        fs::write(&video_src, b"video-payload-9876543210").unwrap();

        let files = vec![
            MediaFile {
                source_path: photo_src.to_string_lossy().to_string(),
                file_name: "DSC0001.JPG".to_string(),
                extension: "jpg".to_string(),
                category: MediaCategory::Photo,
                size_bytes: 19,
                modified_date: "2026-11-28".to_string(),
                modified_unix: 1_700_000_000,
            },
            MediaFile {
                source_path: video_src.to_string_lossy().to_string(),
                file_name: "C0001.MP4".to_string(),
                extension: "mp4".to_string(),
                category: MediaCategory::Video,
                size_bytes: 24,
                modified_date: "2026-11-28".to_string(),
                modified_unix: 1_700_000_000,
            },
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
        let plan = build_copy_plan_with_free_space(&files, &req, Some(100_000)).unwrap();
        let cancel = AtomicBool::new(false);
        let mut updates = 0usize;
        let res = execute_copy_plan(&plan, &CopyOptions { verify_hash: true }, &cancel, |_| {
            updates += 1;
        });

        assert_eq!(res.copied_count, 2);
        assert_eq!(res.failed_count, 0);
        assert!(!res.cancelled);
        assert!(updates >= 2);
        assert!(photo_src.exists());
        assert_eq!(
            fs::read(dest.path().join("Acara Utama/Foto/DSC0001.JPG")).unwrap(),
            b"photo-payload-12345"
        );
        assert_eq!(
            fs::read(dest.path().join("Acara Utama/Video/C0001.MP4")).unwrap(),
            b"video-payload-9876543210"
        );
    }

    #[test]
    fn skips_identical_hash_existing_file_and_renames_same_size_different_hash_file() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let foto_dir = dest.path().join("Acara Utama/Foto");
        fs::create_dir_all(&foto_dir).unwrap();

        let src_same = src.path().join("SAME.JPG");
        let src_diff = src.path().join("DIFF.JPG");
        fs::write(&src_same, b"exact-10-b").unwrap();
        fs::write(&src_diff, b"new-10-byt").unwrap();

        fs::write(foto_dir.join("SAME.JPG"), b"exact-10-b").unwrap();
        fs::write(foto_dir.join("DIFF.JPG"), b"old-10-byt").unwrap();

        let files = vec![
            MediaFile {
                source_path: src_same.to_string_lossy().to_string(),
                file_name: "SAME.JPG".to_string(),
                extension: "jpg".to_string(),
                category: MediaCategory::Photo,
                size_bytes: 10,
                modified_date: "2026-11-28".to_string(),
                modified_unix: 1_700_000_000,
            },
            MediaFile {
                source_path: src_diff.to_string_lossy().to_string(),
                file_name: "DIFF.JPG".to_string(),
                extension: "jpg".to_string(),
                category: MediaCategory::Photo,
                size_bytes: 10,
                modified_date: "2026-11-28".to_string(),
                modified_unix: 1_700_000_000,
            },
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
        let plan = build_copy_plan_with_free_space(&files, &req, Some(100_000)).unwrap();
        let cancel = AtomicBool::new(false);
        let res = execute_copy_plan(&plan, &CopyOptions { verify_hash: true }, &cancel, |_| {});

        assert_eq!(res.skipped_count, 1);
        assert_eq!(res.copied_count, 1);
        assert_eq!(res.renamed_count, 1);
        assert_eq!(fs::read(foto_dir.join("DIFF.JPG")).unwrap(), b"old-10-byt");
        assert_eq!(
            fs::read(foto_dir.join("DIFF_2.JPG")).unwrap(),
            b"new-10-byt"
        );
    }

    #[test]
    fn removes_partial_tmp_file_on_mid_file_cancellation_and_excludes_aborted_bytes() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let f1 = src.path().join("ONE.JPG");
        let f2 = src.path().join("BIG.MP4");
        fs::write(&f1, vec![1u8; 1024]).unwrap();
        // 9 MiB spans multiple 4 MiB chunks so cancel triggers mid-file
        let big_size = 9 * 1024 * 1024usize;
        fs::write(&f2, vec![2u8; big_size]).unwrap();

        let files = vec![
            MediaFile {
                source_path: f1.to_string_lossy().to_string(),
                file_name: "ONE.JPG".to_string(),
                extension: "jpg".to_string(),
                category: MediaCategory::Photo,
                size_bytes: 1024,
                modified_date: "2026-11-28".to_string(),
                modified_unix: 1_700_000_000,
            },
            MediaFile {
                source_path: f2.to_string_lossy().to_string(),
                file_name: "BIG.MP4".to_string(),
                extension: "mp4".to_string(),
                category: MediaCategory::Video,
                size_bytes: big_size as u64,
                modified_date: "2026-11-28".to_string(),
                modified_unix: 1_700_000_001,
            },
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
        let plan = build_copy_plan_with_free_space(&files, &req, Some(100_000_000)).unwrap();
        let cancel = AtomicBool::new(false);
        let res = execute_copy_plan(&plan, &CopyOptions { verify_hash: true }, &cancel, |p| {
            if p.current_file == "BIG.MP4" && p.copied_bytes > 1024 {
                cancel.store(true, Ordering::SeqCst);
            }
        });

        assert!(res.cancelled);
        assert_eq!(res.copied_count, 1);
        // Only the committed file ONE.JPG (1024 bytes) should be counted, never aborted BIG.MP4 chunks
        assert_eq!(res.total_copied_bytes, 1024);
        assert!(dest.path().join("Acara Utama/Foto/ONE.JPG").exists());
        assert!(!dest.path().join("Acara Utama/Video/BIG.MP4").exists());
        assert!(!dest.path().join("Acara Utama/Video/BIG.MP4.autocopy.tmp").exists());
    }

    #[test]
    fn records_error_when_source_file_disappears_mid_copy_without_crashing() {
        let src = tempdir().unwrap();
        let dest = tempdir().unwrap();
        let missing = src.path().join("MISSING.JPG");
        let valid = src.path().join("VALID.JPG");
        fs::write(&valid, b"ok-bytes").unwrap();

        let files = vec![
            MediaFile {
                source_path: missing.to_string_lossy().to_string(),
                file_name: "MISSING.JPG".to_string(),
                extension: "jpg".to_string(),
                category: MediaCategory::Photo,
                size_bytes: 100,
                modified_date: "2026-11-28".to_string(),
                modified_unix: 1_700_000_000,
            },
            MediaFile {
                source_path: valid.to_string_lossy().to_string(),
                file_name: "VALID.JPG".to_string(),
                extension: "jpg".to_string(),
                category: MediaCategory::Photo,
                size_bytes: 8,
                modified_date: "2026-11-28".to_string(),
                modified_unix: 1_700_000_000,
            },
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
        let plan = build_copy_plan_with_free_space(&files, &req, Some(100_000)).unwrap();
        let cancel = AtomicBool::new(false);
        let res = execute_copy_plan(&plan, &CopyOptions { verify_hash: true }, &cancel, |_| {});

        assert_eq!(res.failed_count, 1);
        assert_eq!(res.copied_count, 1);
        assert_eq!(res.errors.len(), 1);
        assert!(dest.path().join("Acara Utama/Foto/VALID.JPG").exists());
    }
}
