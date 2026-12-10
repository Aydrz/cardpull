use crate::state::AppState;
use cardpull_core::config::load_config;
use cardpull_core::win_drives::{get_logical_drives_mask, list_removable_drives};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub const WATCHER_WINDOW_CLASS: &str = "CardPullDeviceWatcherWnd";
pub const WM_APP_FOCUS_EXISTING: u32 = 0x8000 + 1;

pub fn show_and_focus_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

pub fn spawn_drive_watcher(app: AppHandle) {
    let wake_pair = Arc::new((Mutex::new(false), Condvar::new()));

    #[cfg(windows)]
    spawn_win32_device_listener(app.clone(), wake_pair.clone());

    thread::spawn(move || {
        let mut initialized = false;
        let (lock, cvar) = &*wake_pair;

        loop {
            let state = app.state::<AppState>();
            if state.watcher_stop.load(Ordering::SeqCst) {
                break;
            }

            let suppressed = {
                let guard = state.tracker.lock().unwrap_or_else(|e| e.into_inner());
                guard.suppressed.clone()
            };
            let current = list_removable_drives(&suppressed);
            let mask = get_logical_drives_mask();

            let diff = {
                let mut guard = state.tracker.lock().unwrap_or_else(|e| e.into_inner());
                guard.reconcile(&current, mask)
            };

            if initialized {
                if !diff.removed_letters.is_empty() {
                    let _ = app.emit("drive-removed", &diff.removed_letters);
                }
                if !diff.arrived.is_empty() {
                    let cfg = {
                        let _g = state.config_lock.lock().unwrap_or_else(|e| e.into_inner());
                        load_config(&state.config_path)
                    };
                    let paused = state.watcher_paused.load(Ordering::SeqCst);
                    let busy = state.copy_in_progress.load(Ordering::SeqCst);

                    for drv in &diff.arrived {
                        let _ = app.emit("drive-arrived", drv);
                    }
                    if cfg.auto_popup && !paused && !busy {
                        show_and_focus_main_window(&app);
                    }
                }
            } else {
                initialized = true;
            }

            let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let (mut flag, _) = cvar
                .wait_timeout_while(guard, Duration::from_millis(1200), |woken| !*woken)
                .unwrap_or_else(|e| e.into_inner());
            *flag = false;
        }
    });
}

#[cfg(windows)]
fn spawn_win32_device_listener(app: AppHandle, wake_pair: Arc<(Mutex<bool>, Condvar)>) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        TranslateMessage, MSG, WM_DEVICECHANGE, WNDCLASSW, WS_OVERLAPPED,
    };

    const DBT_DEVICEARRIVAL: usize = 0x8000;
    const DBT_DEVICEREMOVECOMPLETE: usize = 0x8004;
    const DBT_DEVNODES_CHANGED: usize = 0x0007;
    const DBT_DEVTYP_VOLUME: u32 = 0x0000_0002;

    #[repr(C)]
    struct DevBroadcastHdr {
        dbch_size: u32,
        dbch_devicetype: u32,
        dbch_reserved: u32,
    }

    #[repr(C)]
    struct DevBroadcastVolume {
        dbcv_size: u32,
        dbcv_devicetype: u32,
        dbcv_reserved: u32,
        dbcv_unitmask: u32,
        dbcv_flags: u16,
    }

    struct ListenerContext {
        app: AppHandle,
        wake: Arc<(Mutex<bool>, Condvar)>,
    }

    static CTX: OnceLock<ListenerContext> = OnceLock::new();
    let _ = CTX.set(ListenerContext {
        app,
        wake: wake_pair,
    });

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_APP_FOCUS_EXISTING {
            if let Some(ctx) = CTX.get() {
                show_and_focus_main_window(&ctx.app);
            }
            return 0;
        }
        if msg == WM_DEVICECHANGE {
            if let Some(ctx) = CTX.get() {
                // Only clear ejected suppression when new media/volume arrives, avoiding remount during eject
                if wparam == DBT_DEVICEARRIVAL && lparam != 0 {
                    let hdr = &*(lparam as *const DevBroadcastHdr);
                    if hdr.dbch_devicetype == DBT_DEVTYP_VOLUME
                        && hdr.dbch_size as usize >= std::mem::size_of::<DevBroadcastVolume>()
                    {
                        let vol = &*(lparam as *const DevBroadcastVolume);
                        let state = ctx.app.state::<AppState>();
                        let mut guard = state.tracker.lock().unwrap_or_else(|e| e.into_inner());
                        for i in 0..26u8 {
                            if (vol.dbcv_unitmask & (1u32 << i)) != 0 {
                                let letter = ((b'A' + i) as char).to_string();
                                guard.clear_suppression(&letter);
                            }
                        }
                    }
                }
                if wparam == DBT_DEVICEARRIVAL
                    || wparam == DBT_DEVICEREMOVECOMPLETE
                    || wparam == DBT_DEVNODES_CHANGED
                {
                    let (lock, cvar) = &*ctx.wake;
                    if let Ok(mut flag) = lock.lock() {
                        *flag = true;
                        cvar.notify_all();
                    }
                }
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    thread::spawn(move || unsafe {
        let class_name: Vec<u16> = OsStr::new(WATCHER_WINDOW_CLASS)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let hinstance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);
        // Hidden top-level window (NOT HWND_MESSAGE) so Windows delivers WM_DEVICECHANGE broadcasts
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, hwnd, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}
