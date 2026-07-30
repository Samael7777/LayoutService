#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod external_tools;
mod layout_switcher;
mod layout_tools;
mod message_window;
mod settings;
mod hotkeys;
mod registry_watcher;
mod thread_state;
mod auto_handle;
mod log_error;
mod constants;
mod main_awaiter;
mod settings_changed_handler;

use crate::constants::{LANG_PROFILE_KEY, LANG_PROFILE_LEGACY_KEY, SETTINGS_REG_KEY};
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use crate::hotkeys::hotkey_hook::{HotkeyHandler, HotkeyHook};
use crate::layout_switcher::LayoutSwitcher;
use crate::layout_tools::set_focused_window_layout;
use crate::log_error::log_error;
use crate::main_awaiter::MainAwaiter;
use crate::message_window::message_window::{MessageHandler, MessageWindow};
use crate::registry_watcher::registry_watcher::{RegistryEventHandler, RegistryWatcher};
use crate::settings::Settings;
use crate::settings_changed_handler::settings_changed_handler;
use std::sync::atomic::AtomicI32;
use std::sync::atomic::Ordering::Release;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use windows::Win32::UI::WindowsAndMessaging::WM_QUIT;
use winreg::enums::HKEY_CURRENT_USER;

fn main() {
    let main_awaiter_arc = Arc::new(MainAwaiter::new());
    let main_awaiter_arc_clone = main_awaiter_arc.clone();

    let quit_handler: MessageHandler = Arc::new(move |msg, _, _| {
        if msg != WM_QUIT {
            return None;
        }
        main_awaiter_arc_clone.signal();

        None
    });

    let Ok(settings_arc) = load_settings() else {
        return;
    };

    let switcher_arc = Arc::new(LayoutSwitcher::new(settings_arc.clone()));
    let (tx, rx) = mpsc::channel::<()>();

    thread::spawn(move || {
        for _ in rx {
            if let Some(new_layout) = switcher_arc.get_next_layout() {
                _ = set_focused_window_layout(new_layout);
            }

        }
    });

    let hk_handler: HotkeyHandler = Arc::new(move |_, _| {
        let _ = tx.send(());

        None
    });

    let msg_window = Arc::new(MessageWindow::new().unwrap());
    msg_window.add_message_handler(quit_handler);

    let mut hotkey_hook = HotkeyHook::new(msg_window.clone(), hk_handler).unwrap();

    let hotkey = settings_arc.lock().unwrap().hotkey.clone();
    let hotkey_id = AtomicI32::new(0);
    match  hotkey_hook.add_hotkey(hotkey) {
        Ok(id) => { hotkey_id.store(id, Release); }
        Err(error) => {
            log_error(format!("Hook set failed: {}", error).as_str());
            return;
        }
    }

    let hotkey_hook_arc = Arc::new(Mutex::new(hotkey_hook));
    let hotkey_id_arc = Arc::new(hotkey_id);
    let settings_arc_clone = settings_arc.clone();
    let settings_changed_handler_arc : RegistryEventHandler = Arc::new(move || {
        settings_changed_handler(settings_arc_clone.clone(), hotkey_hook_arc.clone(), hotkey_id_arc.clone())
    });

    if let Err(error) = RegistryWatcher::new(
        HKEY_CURRENT_USER,
        SETTINGS_REG_KEY,
        true,
        settings_changed_handler_arc
    ) {
        log_error(format!("Failed to Watch settings: {}", error).as_str());
    }

    let settings_arc_clone = settings_arc.clone();
    let user_layouts_changed_handle_arc : RegistryEventHandler = Arc::new(move || {
        user_layouts_changed_handler(settings_arc_clone.clone())
    });

    if let Err(error) = RegistryWatcher::new(
        HKEY_CURRENT_USER,
        LANG_PROFILE_KEY,
        true,
        user_layouts_changed_handle_arc.clone()
    ) {
        log_error(format!("Failed to Watch settings: {}", error).as_str());
    }

    if let Err(error) = RegistryWatcher::new(
        HKEY_CURRENT_USER,
        LANG_PROFILE_LEGACY_KEY,
        true,
        user_layouts_changed_handle_arc.clone()
    ) {
        log_error(format!("Failed to Watch settings: {}", error).as_str());
    }

    println!("HWND: 0x{:08X}", msg_window.get_handle().0 as usize);

    main_awaiter_arc.wait();
}

fn load_settings() -> Result<Arc<Mutex<Settings>>, ()> {
    let mut settings = Settings::default();
    if settings.load().is_err() {
        let err = format!("Failed to load settings: {:?}", get_last_error_formatted());
        log_error(err.as_str());

        return Err(());
    }

    Ok(Arc::new(Mutex::new(settings)))
}

fn user_layouts_changed_handler(settings_arc: Arc<Mutex<Settings>>) {
    let mut settings = settings_arc.lock().unwrap();
    if settings.load().is_err(){
        let err = format!("Failed to load settings: {:?}", get_last_error_formatted());
        log_error(err.as_str());

        return;
    }
}
