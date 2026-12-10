use crate::models::DriveInfo;
use std::collections::{HashMap, HashSet};

pub fn normalize_drive_letter(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    let ch = trimmed
        .chars()
        .next()
        .ok_or_else(|| "Huruf drive kosong.".to_string())?;
    if !ch.is_ascii_alphabetic() {
        return Err(format!("Huruf drive tidak valid: {input}"));
    }
    let rest = &trimmed[ch.len_utf8()..];
    if !rest.is_empty() && rest != ":" && rest != ":\\" && rest != ":/" {
        return Err(format!("Format drive tidak valid: {input}"));
    }
    Ok(ch.to_ascii_uppercase().to_string())
}

#[derive(Debug, Default)]
pub struct DriveWatcherTracker {
    pub active: HashMap<String, u32>,
    pub suppressed: HashSet<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct DriveDiff {
    pub arrived: Vec<DriveInfo>,
    pub removed_letters: Vec<String>,
}

impl DriveWatcherTracker {
    pub fn mark_ejected(&mut self, letter: &str) {
        if let Ok(norm) = normalize_drive_letter(letter) {
            self.suppressed.insert(norm.clone());
            self.active.remove(&norm);
        }
    }

    pub fn clear_suppression(&mut self, letter: &str) {
        if let Ok(norm) = normalize_drive_letter(letter) {
            self.suppressed.remove(&norm);
        }
    }

    pub fn reconcile(&mut self, current: &[DriveInfo], present_drive_mask: u32) -> DriveDiff {
        let mut diff = DriveDiff::default();

        // Release ejected suppression once the logical drive bit disappears (reader unplugged)
        let mut cleared_suppressed = Vec::new();
        for letter in &self.suppressed {
            if let Some(bit_idx) = letter.as_bytes().first().map(|b| b.saturating_sub(b'A')) {
                if bit_idx < 26 && (present_drive_mask & (1u32 << bit_idx)) == 0 {
                    cleared_suppressed.push(letter.clone());
                }
            }
        }
        for letter in cleared_suppressed {
            self.suppressed.remove(&letter);
            diff.removed_letters.push(letter);
        }

        let mut seen_current = HashSet::new();
        for drv in current {
            let norm = match normalize_drive_letter(&drv.letter) {
                Ok(n) => n,
                Err(_) => continue,
            };
            if self.suppressed.contains(&norm) {
                continue;
            }
            seen_current.insert(norm.clone());
            let changed = match self.active.get(&norm) {
                Some(&prev_serial) => prev_serial != drv.volume_serial,
                None => true,
            };
            if changed {
                self.active.insert(norm, drv.volume_serial);
                diff.arrived.push(drv.clone());
            }
        }

        let stale: Vec<String> = self
            .active
            .keys()
            .filter(|k| !seen_current.contains(*k))
            .cloned()
            .collect();
        for letter in stale {
            self.active.remove(&letter);
            if !diff.removed_letters.contains(&letter) {
                diff.removed_letters.push(letter);
            }
        }

        diff
    }
}

#[cfg(windows)]
mod win_impl {
    use super::{normalize_drive_letter, DriveInfo};
    use std::collections::HashSet;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Parent, CM_Request_Device_EjectW, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
        CR_SUCCESS, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, PNP_VetoTypeUnknown,
        SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
    };
    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SetThreadErrorMode, SEM_FAILCRITICALERRORS,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{
        FSCTL_DISMOUNT_VOLUME, FSCTL_LOCK_VOLUME, FSCTL_UNLOCK_VOLUME, GUID_DEVINTERFACE_DISK,
        IOCTL_STORAGE_EJECT_MEDIA, IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_MEDIA_REMOVAL,
        PREVENT_MEDIA_REMOVAL, STORAGE_DEVICE_NUMBER,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };

    const DRIVE_REMOVABLE_TYPE: u32 = 2;
    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APP_RUN_VALUE: &str = "CardPull";

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn get_logical_drives_mask() -> u32 {
        unsafe { GetLogicalDrives() }
    }

    pub fn get_disk_free_bytes(path: &Path) -> Option<u64> {
        let mut probe = path.to_path_buf();
        while !probe.exists() {
            if !probe.pop() {
                break;
            }
        }
        let target = if probe.as_os_str().is_empty() {
            path
        } else {
            probe.as_path()
        };
        let wide: Vec<u16> = target
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut free_avail: u64 = 0;
        let mut total: u64 = 0;
        let mut total_free: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_avail,
                &mut total,
                &mut total_free,
            )
        };
        if ok != 0 {
            Some(free_avail)
        } else {
            None
        }
    }

    pub fn list_removable_drives(suppressed_letters: &HashSet<String>) -> Vec<DriveInfo> {
        let mut old_mode: u32 = 0;
        let _ = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, &mut old_mode) };

        let mask = unsafe { GetLogicalDrives() };
        let mut drives = Vec::new();

        for i in 0..26u8 {
            if (mask & (1u32 << i)) == 0 {
                continue;
            }
            let letter = ((b'A' + i) as char).to_string();
            if suppressed_letters.contains(&letter) {
                continue;
            }
            let root = format!("{letter}:\\");
            let root_w = to_wide_null(&root);

            let dtype = unsafe { GetDriveTypeW(root_w.as_ptr()) };
            if dtype != DRIVE_REMOVABLE_TYPE {
                continue;
            }

            let mut vol_name = [0u16; 261];
            let mut serial: u32 = 0;
            let mut max_comp: u32 = 0;
            let mut flags: u32 = 0;
            let ok = unsafe {
                GetVolumeInformationW(
                    root_w.as_ptr(),
                    vol_name.as_mut_ptr(),
                    vol_name.len() as u32,
                    &mut serial,
                    &mut max_comp,
                    &mut flags,
                    null_mut(),
                    0,
                )
            };
            if ok == 0 {
                continue;
            }

            let end = vol_name.iter().position(|&c| c == 0).unwrap_or(vol_name.len());
            let label = String::from_utf16_lossy(&vol_name[..end]).trim().to_string();
            let label = if label.is_empty() {
                format!("SD Card ({letter}:)")
            } else {
                label
            };

            let mut free_avail: u64 = 0;
            let mut total_bytes: u64 = 0;
            let mut total_free: u64 = 0;
            let _ = unsafe {
                GetDiskFreeSpaceExW(
                    root_w.as_ptr(),
                    &mut free_avail,
                    &mut total_bytes,
                    &mut total_free,
                )
            };

            drives.push(DriveInfo {
                letter,
                root_path: root,
                label,
                volume_serial: serial,
                total_bytes,
                free_bytes: free_avail,
            });
        }

        let _ = unsafe { SetThreadErrorMode(old_mode, null_mut()) };
        drives
    }

    fn query_device_number_from_path(device_path_w: &[u16]) -> Option<STORAGE_DEVICE_NUMBER> {
        // Opening with desired_access = 0 works without admin privileges for IOCTL_STORAGE_GET_DEVICE_NUMBER
        let handle = unsafe {
            CreateFileW(
                device_path_w.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut sdn: STORAGE_DEVICE_NUMBER = unsafe { std::mem::zeroed() };
        let mut bytes_returned: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_GET_DEVICE_NUMBER,
                null(),
                0,
                &mut sdn as *mut _ as *mut _,
                std::mem::size_of::<STORAGE_DEVICE_NUMBER>() as u32,
                &mut bytes_returned,
                null_mut(),
            )
        };
        unsafe { CloseHandle(handle) };
        if ok != 0 {
            Some(sdn)
        } else {
            None
        }
    }

    fn try_media_ioctl_eject(letter: &str) -> bool {
        let vol_path = format!("\\\\.\\{letter}:");
        let wide = to_wide_null(&vol_path);

        // Try RW first; if non-elevated blocks RW, retry with GENERIC_READ
        let mut handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            handle = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    GENERIC_READ,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                )
            };
        }
        if handle == INVALID_HANDLE_VALUE {
            return false;
        }

        let mut bytes_returned: u32 = 0;
        let locked = unsafe {
            DeviceIoControl(
                handle,
                FSCTL_LOCK_VOLUME,
                null(),
                0,
                null_mut(),
                0,
                &mut bytes_returned,
                null_mut(),
            )
        } != 0;

        if !locked {
            unsafe { CloseHandle(handle) };
            return false;
        }

        let dismounted = unsafe {
            DeviceIoControl(
                handle,
                FSCTL_DISMOUNT_VOLUME,
                null(),
                0,
                null_mut(),
                0,
                &mut bytes_returned,
                null_mut(),
            )
        } != 0;

        let prevent = PREVENT_MEDIA_REMOVAL {
            PreventMediaRemoval: false,
        };
        let _ = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_MEDIA_REMOVAL,
                &prevent as *const _ as *const _,
                std::mem::size_of::<PREVENT_MEDIA_REMOVAL>() as u32,
                null_mut(),
                0,
                &mut bytes_returned,
                null_mut(),
            )
        };

        let ejected = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_EJECT_MEDIA,
                null(),
                0,
                null_mut(),
                0,
                &mut bytes_returned,
                null_mut(),
            )
        } != 0;

        let _ = unsafe {
            DeviceIoControl(
                handle,
                FSCTL_UNLOCK_VOLUME,
                null(),
                0,
                null_mut(),
                0,
                &mut bytes_returned,
                null_mut(),
            )
        };

        unsafe { CloseHandle(handle) };
        dismounted && ejected
    }

    fn find_disk_devinst_for_device_number(target: &STORAGE_DEVICE_NUMBER) -> Option<u32> {
        let hdev = unsafe {
            SetupDiGetClassDevsW(
                &GUID_DEVINTERFACE_DISK,
                null(),
                null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            )
        };
        if hdev == INVALID_HANDLE_VALUE as isize {
            return None;
        }

        let mut found: Option<u32> = None;
        let mut idx: u32 = 0;
        loop {
            let mut iface_data: SP_DEVICE_INTERFACE_DATA = unsafe { std::mem::zeroed() };
            iface_data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            let ok = unsafe {
                SetupDiEnumDeviceInterfaces(
                    hdev,
                    null(),
                    &GUID_DEVINTERFACE_DISK,
                    idx,
                    &mut iface_data,
                )
            };
            if ok == 0 {
                break;
            }
            idx += 1;

            let mut required_size: u32 = 0;
            unsafe {
                SetupDiGetDeviceInterfaceDetailW(
                    hdev,
                    &iface_data,
                    null_mut(),
                    0,
                    &mut required_size,
                    null_mut(),
                );
            }
            if required_size == 0 {
                continue;
            }

            let mut buf = vec![0u8; required_size as usize];
            let detail_ptr = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            unsafe {
                (*detail_ptr).cbSize =
                    std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            }
            let mut dev_info: SP_DEVINFO_DATA = unsafe { std::mem::zeroed() };
            dev_info.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;

            let detail_ok = unsafe {
                SetupDiGetDeviceInterfaceDetailW(
                    hdev,
                    &iface_data,
                    detail_ptr,
                    required_size,
                    null_mut(),
                    &mut dev_info,
                )
            };
            if detail_ok == 0 {
                continue;
            }

            let path_ptr = unsafe { std::ptr::addr_of!((*detail_ptr).DevicePath) as *const u16 };
            let max_u16 = (required_size as usize).saturating_sub(4) / 2;
            let mut path_w = Vec::with_capacity(max_u16);
            for offset in 0..max_u16 {
                let ch = unsafe { *path_ptr.add(offset) };
                path_w.push(ch);
                if ch == 0 {
                    break;
                }
            }

            if let Some(sdn) = query_device_number_from_path(&path_w) {
                if sdn.DeviceType == target.DeviceType && sdn.DeviceNumber == target.DeviceNumber {
                    found = Some(dev_info.DevInst);
                    break;
                }
            }
        }

        unsafe { SetupDiDestroyDeviceInfoList(hdev) };
        found
    }

    fn try_cfgmgr_device_eject(letter: &str) -> Result<(), String> {
        let vol_path = format!("\\\\.\\{letter}:");
        let wide = to_wide_null(&vol_path);
        let sdn = query_device_number_from_path(&wide).ok_or_else(|| {
            format!("Drive {letter}: tidak ditemukan atau sudah dilepas.")
        })?;

        let disk_devinst = find_disk_devinst_for_device_number(&sdn).ok_or_else(|| {
            format!("Perangkat penyimpanan untuk drive {letter}: tidak ditemukan.")
        })?;

        let mut parent_devinst: u32 = 0;
        let parent_cr = unsafe { CM_Get_Parent(&mut parent_devinst, disk_devinst, 0) };
        let target_devinst = if parent_cr == CR_SUCCESS {
            parent_devinst
        } else {
            disk_devinst
        };

        let mut veto_type = PNP_VetoTypeUnknown;
        let mut veto_name = [0u16; 260];
        let cr = unsafe {
            CM_Request_Device_EjectW(
                target_devinst,
                &mut veto_type,
                veto_name.as_mut_ptr(),
                veto_name.len() as u32,
                0,
            )
        };

        if cr == CR_SUCCESS && veto_type == PNP_VetoTypeUnknown {
            Ok(())
        } else {
            let end = veto_name
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(veto_name.len());
            let reason = String::from_utf16_lossy(&veto_name[..end]).trim().to_string();
            if reason.is_empty() {
                Err(format!(
                    "Drive {letter}: masih dipakai aplikasi lain. Tutup jendela Explorer lalu coba lagi."
                ))
            } else {
                Err(format!(
                    "Drive {letter}: masih digunakan oleh {reason}. Tutup aplikasi terkait lalu coba lagi."
                ))
            }
        }
    }

    pub fn eject_removable_drive(drive_letter: &str) -> Result<(), String> {
        let letter = normalize_drive_letter(drive_letter)?;

        // Media-level IOCTL keeps plugged-in USB card readers alive for the next card.
        if try_media_ioctl_eject(&letter) {
            return Ok(());
        }

        // Locale-independent fallback when the drive rejects raw volume eject.
        try_cfgmgr_device_eject(&letter)
    }

    pub fn set_windows_autostart(enabled: bool, exe_path: &Path) -> Result<(), String> {
        let subkey_w = to_wide_null(RUN_SUBKEY);
        let name_w = to_wide_null(APP_RUN_VALUE);
        let mut hkey: HKEY = null_mut();

        let open_res = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                KEY_WRITE,
                &mut hkey,
            )
        };
        if open_res != 0 {
            return Err(format!("Gagal membuka registry startup (kode {open_res})."));
        }

        let result = if enabled {
            let cmd = format!("\"{}\" --minimized", exe_path.display());
            let val_w = to_wide_null(&cmd);
            let byte_len = (val_w.len() * std::mem::size_of::<u16>()) as u32;
            let rc = unsafe {
                RegSetValueExW(
                    hkey,
                    name_w.as_ptr(),
                    0,
                    REG_SZ,
                    val_w.as_ptr() as *const u8,
                    byte_len,
                )
            };
            if rc == 0 {
                Ok(())
            } else {
                Err(format!("Gagal menyimpan startup Windows (kode {rc})."))
            }
        } else {
            let rc = unsafe { RegDeleteValueW(hkey, name_w.as_ptr()) };
            if rc == 0 || rc == 2 {
                Ok(())
            } else {
                Err(format!("Gagal menghapus startup Windows (kode {rc})."))
            }
        };

        unsafe { RegCloseKey(hkey) };
        result
    }

    pub fn get_windows_autostart() -> bool {
        let subkey_w = to_wide_null(RUN_SUBKEY);
        let name_w = to_wide_null(APP_RUN_VALUE);
        let mut hkey: HKEY = null_mut();
        let open_res = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if open_res != 0 {
            return false;
        }
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                name_w.as_ptr(),
                null_mut(),
                &mut ty,
                null_mut(),
                &mut size,
            )
        };
        unsafe { RegCloseKey(hkey) };
        rc == 0 && size > 0
    }
}

#[cfg(not(windows))]
mod win_impl {
    use super::DriveInfo;
    use std::collections::HashSet;
    use std::path::Path;

    pub fn get_logical_drives_mask() -> u32 {
        0
    }
    pub fn get_disk_free_bytes(_path: &Path) -> Option<u64> {
        None
    }
    pub fn list_removable_drives(_suppressed_letters: &HashSet<String>) -> Vec<DriveInfo> {
        Vec::new()
    }
    pub fn eject_removable_drive(_drive_letter: &str) -> Result<(), String> {
        Err("Fitur lepas aman hanya tersedia di Windows.".to_string())
    }
    pub fn set_windows_autostart(_enabled: bool, _exe_path: &Path) -> Result<(), String> {
        Ok(())
    }
    pub fn get_windows_autostart() -> bool {
        false
    }
}

pub use win_impl::{
    eject_removable_drive, get_disk_free_bytes, get_logical_drives_mask, get_windows_autostart,
    list_removable_drives, set_windows_autostart,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(letter: &str, serial: u32) -> DriveInfo {
        DriveInfo {
            letter: letter.to_string(),
            root_path: format!("{letter}:\\"),
            label: "SONY_SD".to_string(),
            volume_serial: serial,
            total_bytes: 64_000_000_000,
            free_bytes: 32_000_000_000,
        }
    }

    #[test]
    fn normalizes_drive_letters_cleanly() {
        assert_eq!(normalize_drive_letter("e").unwrap(), "E");
        assert_eq!(normalize_drive_letter("F:\\").unwrap(), "F");
        assert!(normalize_drive_letter("12").is_err());
    }

    #[test]
    fn watcher_tracker_detects_arrival_suppresses_same_serial_and_clears_on_removal() {
        let mut tracker = DriveWatcherTracker::default();
        let e_bit = 1u32 << (b'E' - b'A');

        let diff1 = tracker.reconcile(&[drive("E", 111)], e_bit);
        assert_eq!(diff1.arrived.len(), 1);
        assert!(diff1.removed_letters.is_empty());

        let diff2 = tracker.reconcile(&[drive("E", 111)], e_bit);
        assert!(diff2.arrived.is_empty());

        let diff3 = tracker.reconcile(&[drive("E", 222)], e_bit);
        assert_eq!(diff3.arrived.len(), 1);
        assert_eq!(diff3.arrived[0].volume_serial, 222);

        tracker.mark_ejected("E");
        assert!(tracker.suppressed.contains("E"));
        let diff4 = tracker.reconcile(&[], e_bit);
        assert!(tracker.suppressed.contains("E"));
        assert!(diff4.arrived.is_empty());

        // Simulates DBT_DEVICEARRIVAL clearing suppression when next SD card enters plugged-in reader
        tracker.clear_suppression("E");
        let diff_reinsert = tracker.reconcile(&[drive("E", 333)], e_bit);
        assert_eq!(diff_reinsert.arrived.len(), 1);
        assert_eq!(diff_reinsert.arrived[0].volume_serial, 333);

        // And unplugging reader clears suppression via logical mask bit disappearance
        tracker.mark_ejected("E");
        let diff5 = tracker.reconcile(&[], 0);
        assert!(!tracker.suppressed.contains("E"));
        assert!(diff5.removed_letters.contains(&"E".to_string()));
    }
}
