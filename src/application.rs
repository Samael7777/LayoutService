use crate::constants::{LANG_PROFILE_KEY, LANG_PROFILE_LEGACY_KEY, SETTINGS_REG_KEY};
use crate::create_event_handle::create_event_handle;
use crate::external_tools::get_last_error_formatted::{format_win32_error, get_last_error_formatted};
use crate::keyboard_ll_hook::{KeyboardHookHandler, KeyboardLLHook};
use crate::layout_switcher::LayoutSwitcher;
use crate::layout_tools::set_focused_window_layout;
use crate::log_error::Logger;
use crate::main_awaiter::MainAwaiter;
use crate::message_window::message_window::{MessageHandler, MessageWindow};
use crate::reg_watchers_thread::reg_watchers_thread;
use crate::registry_watcher::registry_watcher::{RegistryEventHandler, RegistryWatcher};
use crate::settings::Settings;
use crate::settings_changed_handler::settings_changed_handler;
use crate::thread_state::ThreadState;
use std::sync::{Arc, Mutex};
use std::thread;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::SetEvent;
use windows::Win32::UI::WindowsAndMessaging::WM_QUIT;

pub struct Application {
    main_awaiter: Arc<MainAwaiter>,
    logger: Arc<Mutex<dyn Logger + 'static>>,
    settings: Arc<Mutex<Settings>>,
    switcher: Arc<LayoutSwitcher>,
    message_window: Arc<MessageWindow>,
}

impl Application {
    pub fn new(logger: Arc<Mutex<dyn Logger + Send + Sync + 'static>>) -> Result<Application, ()> {
        let main_awaiter =  Arc::new(MainAwaiter::new());
        let settings = load_settings()
            .map_err(|err| {logger.lock().unwrap().log_error(err.as_str())})?;
        let switcher = Arc::new(LayoutSwitcher::new(settings.clone()));
        let message_window = create_message_window()
            .map_err(|err| {logger.lock().unwrap().log_error(err.as_str())})?;

        Ok(Application{
            main_awaiter,
            logger,
            settings,
            switcher,
            message_window,
        })
    }

    pub fn run(self) {
        let main_awaiter_arc_clone = self.main_awaiter.clone();
        let quit_handler: MessageHandler = Arc::new(move |msg, _, _| {
            if msg != WM_QUIT {
                return None;
            }
            main_awaiter_arc_clone.signal();

            None
        });
        self.message_window.add_message_handler(quit_handler);

        let switcher_clone = self.switcher.clone();
        let logger = self.logger.clone();
        let hotkey_handler: KeyboardHookHandler = Arc::new(move |combo| {
            //TODO for test!!!!!!
            let test_combo = [0xA4, 0xA0]; //Alt + Shift
            if combo_matches(combo, &test_combo) {
                if let Some(new_layout) = switcher_clone.get_next_layout() {
                    if let Err(err) = set_focused_window_layout(new_layout) {
                        logger.lock().unwrap().log_error(err.as_str());
                        return;
                    }
                }
            }
        });

        if let Err(err) = KeyboardLLHook::start(hotkey_handler) {
            self.logger.lock().unwrap().log_error(err.as_str());
        }

        let settings_arc_clone = self.settings.clone();
        let settings_changed_handler_arc : RegistryEventHandler = Arc::new(move || {
            settings_changed_handler(settings_arc_clone.clone())
        });

        let settings_arc_clone = self.settings.clone();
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
                self.logger.lock().unwrap().log_error(format!("Failed to create cancellation event: {}", err).as_str());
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


        self.main_awaiter.wait();

        if (unsafe { SetEvent(cancellation_event.handle()) }).is_err() {
            let err = format!("Failed to set cancellation event: {:?}", get_last_error_formatted());
            self.logger.lock().unwrap().log_error(err.as_str());
        } else {
            watchers_thread.join().unwrap();
        }

        _ = KeyboardLLHook::stop().map_err(|err|{
            self.logger.lock().unwrap().log_error(err.as_str());
        });
    }
}

fn combo_matches(pressed: &[u32], target: &[u32]) -> bool {
    pressed.len() == target.len() && target.iter().all(|k| pressed.contains(k))
}

fn create_message_window() -> Result<Arc<MessageWindow>, String> {
    let msg_window = MessageWindow::new().map_err(|err| {
        let msg = format_win32_error(err);
        msg
    })?;

    Ok(Arc::new(msg_window))
}

fn load_settings() -> Result<Arc<Mutex<Settings>>, String> {
    let mut settings = Settings::default();
    if settings.load().is_err() {
        let err = format!("Failed to load settings: {:?}", get_last_error_formatted());

        return Err(err);
    }

    Ok(Arc::new(Mutex::new(settings)))
}

fn user_layouts_changed_handler(settings_arc: Arc<Mutex<Settings>>) -> Result<(), String> {
    let mut settings = settings_arc.lock().unwrap();
    if settings.load().is_err() {
        let err = format!("Failed to load settings: {:?}", get_last_error_formatted());
        return Err(err);
    }

    Ok(())
}

fn create_watcher(key: &str, handler: RegistryEventHandler) -> Result<Arc<RegistryWatcher>, String> {
    Ok(Arc::new(match RegistryWatcher::new(
        HKEY_CURRENT_USER,
        key,
        true,
        handler
    ) {
        Ok(watcher) => watcher,
        Err(err) => {
            let msg = format!("Failed to create watcher to {0}: {1}",key, err);
            return Err(msg);
        }
    }))
}
