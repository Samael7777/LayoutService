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
mod reg_watchers_thread;
mod create_event_handle;
mod auto_reg_key;
mod panic_handler;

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
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::SetEvent;
use windows::Win32::UI::WindowsAndMessaging::WM_QUIT;
use crate::create_event_handle::create_event_handle;
use crate::panic_handler::install_panic_handler;
use crate::reg_watchers_thread::reg_watchers_thread;
use crate::thread_state::ThreadState;

fn main() {
    install_panic_handler();
    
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

    let settings_arc_clone = settings_arc.clone();
    let user_layouts_changed_handle_arc : RegistryEventHandler = Arc::new(move || {
        user_layouts_changed_handler(settings_arc_clone.clone())
    });
    
    let Ok(settings_watcher) = create_watcher(SETTINGS_REG_KEY, settings_changed_handler_arc) else {
        return;
    };
        
    let Ok(system_watcher_modern) = create_watcher(LANG_PROFILE_KEY, user_layouts_changed_handle_arc.clone()) else {
        return;
    };

    let Ok(system_watcher_legacy) = create_watcher(LANG_PROFILE_LEGACY_KEY, user_layouts_changed_handle_arc.clone()) else {
        return;
    };
    
    let cancellation_event = Arc::new(match create_event_handle(false, true) {
        Ok(handle) => handle,
        Err(err) => {
            log_error(format!("Failed to create cancellation event: {}", err).as_str());
            return;
        }
    });

    let cancellation_event_clone = cancellation_event.clone();
    let thread_state = Arc::new(ThreadState::<String>::new());
    let thread_state_clone = thread_state.clone();
    let watchers_thread = thread::spawn(move || {
        _ = reg_watchers_thread(
            settings_watcher,
            &[system_watcher_modern, system_watcher_legacy],
            thread_state_clone,
            cancellation_event_clone,
        );
    });


    main_awaiter_arc.wait();

    if (unsafe { SetEvent(cancellation_event.handle()) }).is_err() {
        let err = format!("Failed to set cancellation event: {:?}", get_last_error_formatted());
        log_error(err.as_str());
    } else {
        watchers_thread.join().unwrap();
    }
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

fn user_layouts_changed_handler(settings_arc: Arc<Mutex<Settings>>) -> Result<(), String> {
    let mut settings = settings_arc.lock().unwrap();
    if settings.load().is_err(){
        let err = format!("Failed to load settings: {:?}", get_last_error_formatted());
        log_error(err.as_str());

        return Err(err);
    }
    
    Ok(())
}

fn create_watcher(key: &str, handler: RegistryEventHandler) -> Result<Arc<RegistryWatcher>, ()> {
    Ok(Arc::new(match RegistryWatcher::new(
        HKEY_CURRENT_USER,
        key,
        true,
        handler
    ) {
        Ok(watcher) => watcher,
        Err(err) => {
            log_error(format!("Failed to create watcher to {}: {}",key, err).as_str());
            return Err(());
        }
    }))
}
