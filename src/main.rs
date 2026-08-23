#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};
use crate::application::{Application};
use crate::log_error::FileLogger;
use crate::panic_handler::install_panic_handler;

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
mod keyboard_ll_hook;
mod application;
mod log_tools;

fn main() {
    let logger = Arc::new(Mutex::new(FileLogger::new("log.txt")));
    install_panic_handler();

    let Ok(app) = Application::new(logger.clone()) else {
        return;
    };
    app.run();
}


