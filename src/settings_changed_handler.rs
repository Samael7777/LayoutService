use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicI32;
use std::sync::atomic::Ordering::{Acquire, Release};
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use crate::hotkeys::hotkey_hook::HotkeyHook;
use crate::log_error::log_error;
use crate::settings::Settings;

pub fn settings_changed_handler (
    settings_arc: Arc<Mutex<Settings>>,
    hotkey_hook_arc: Arc<Mutex<HotkeyHook>>,
    hotkey_id_arc: Arc<AtomicI32> ) -> Result<(), String>
{
    let mut settings = settings_arc.lock().unwrap();
    let hotkey_old = settings.hotkey.clone();
    if settings.load().is_err(){
        let err = format!("Failed to load settings: {:?}", get_last_error_formatted());
        log_error(err.as_str());
        return Err(err);
    }

    if hotkey_old == settings.hotkey {
        return Ok(());
    }
    let mut hotkey_hook = hotkey_hook_arc.lock().unwrap();
    if let Err(err) =hotkey_hook.remove_hotkey(hotkey_id_arc.load(Acquire)) {
        settings.hotkey = hotkey_old;
        log_error(err.as_str());
        return Err(err);
    }

    if settings.hotkey.is_empty() {
        return Ok(());
    }

    match hotkey_hook.add_hotkey(settings.hotkey) {
        Ok(id) => { 
            hotkey_id_arc.store(id, Release);
            Ok(())
        },
        Err(err) => {
            log_error(err.as_str());
            Err(err)
        }
    }
}