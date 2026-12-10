pub mod commands;
pub mod state;
pub mod watcher;

use state::AppState;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use watcher::{
    show_and_focus_main_window, spawn_drive_watcher, WATCHER_WINDOW_CLASS, WM_APP_FOCUS_EXISTING,
};

#[cfg(windows)]
fn acquire_single_instance_or_focus() -> Option<*mut core::ffi::c_void> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};

    let mutex_name: Vec<u16> = OsStr::new("Local\\AutoCopySingleInstanceMutex")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe { CreateMutexW(null(), 1, mutex_name.as_ptr()) };
    if handle.is_null() {
        return None;
    }
    let last_err = unsafe { GetLastError() };
    if last_err == ERROR_ALREADY_EXISTS {
        let class_w: Vec<u16> = OsStr::new(WATCHER_WINDOW_CLASS)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let hwnd = FindWindowW(class_w.as_ptr(), null());
            if !hwnd.is_null() {
                PostMessageW(hwnd, WM_APP_FOCUS_EXISTING, 0, 0);
            }
            CloseHandle(handle);
        }
        return None;
    }
    Some(handle)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    let _instance_mutex = match acquire_single_instance_or_focus() {
        Some(h) => h,
        None => return,
    };

    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let app_state = AppState::init();

    tauri::Builder::default()
        .manage(app_state)
        .setup(move |app| {
            let window =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                    .title("Auto Copy")
                    .inner_size(940.0, 640.0)
                    .min_inner_size(780.0, 560.0)
                    .resizable(true)
                    .visible(!start_minimized)
                    .build()?;

            let win_clone = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = win_clone.hide();
                }
            });

            let show_item = MenuItem::with_id(app, "show", "Buka Auto Copy", true, None::<&str>)?;
            let pause_item = MenuItem::with_id(app, "pause", "Jeda Deteksi", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;

            {
                let state = app.state::<AppState>();
                if let Ok(mut guard) = state.tray_pause_item.lock() {
                    *guard = Some(pause_item.clone());
                };
            }

            let menu = Menu::with_items(app, &[&show_item, &pause_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Auto Copy - Siaga SD Card")
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_and_focus_main_window(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_and_focus_main_window(app),
                    "pause" => {
                        let state = app.state::<AppState>();
                        let next = !state.watcher_paused.load(Ordering::SeqCst);
                        state.watcher_paused.store(next, Ordering::SeqCst);
                        if let Ok(guard) = state.tray_pause_item.lock() {
                            if let Some(item) = guard.as_ref() {
                                let label = if next {
                                    "Lanjutkan Deteksi"
                                } else {
                                    "Jeda Deteksi"
                                };
                                let _ = item.set_text(label);
                            }
                        }
                        let _ = app.emit("watcher-state-changed", next);
                    }
                    "quit" => {
                        let state = app.state::<AppState>();
                        state.watcher_stop.store(true, Ordering::SeqCst);
                        if state.copy_in_progress.load(Ordering::SeqCst) {
                            state.cancel_flag.store(true, Ordering::SeqCst);
                            let busy = state.copy_in_progress.clone();
                            let app_handle = app.clone();
                            thread::spawn(move || {
                                let deadline = Instant::now() + Duration::from_secs(5);
                                while busy.load(Ordering::SeqCst) && Instant::now() < deadline {
                                    thread::sleep(Duration::from_millis(50));
                                }
                                app_handle.exit(0);
                            });
                        } else {
                            app.exit(0);
                        }
                    }
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder.build(app)?;

            spawn_drive_watcher(app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_removable_drives,
            commands::scan_source,
            commands::build_copy_plan,
            commands::start_copy,
            commands::cancel_copy,
            commands::eject_drive,
            commands::open_folder,
            commands::pick_destination_folder,
            commands::pick_source_folder,
            commands::get_config,
            commands::save_config_cmd,
            commands::get_history,
            commands::clear_history,
            commands::get_watcher_paused,
            commands::set_watcher_paused,
            commands::set_autostart,
        ])
        .build(tauri::generate_context!())
        .expect("gagal membangun aplikasi Auto Copy")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = app_handle.try_state::<AppState>() {
                    state.watcher_stop.store(true, Ordering::SeqCst);
                }
            }
        });
}
