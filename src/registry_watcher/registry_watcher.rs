#![allow(dead_code)]

use crate::auto_handle::AutoHandle;
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use crate::thread_state::{CurrentState, ThreadState};
use std::sync::Arc;
use std::thread;
use std::thread::JoinHandle;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{WAIT_EVENT, WAIT_OBJECT_0, WAIT_FAILED, WIN32_ERROR};
use windows::Win32::System::Registry::HKEY as WIN_REG_HANDLE;
use windows::Win32::System::Registry::{RegNotifyChangeKeyValue, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME};
use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects};
use winreg::{RegKey, HKEY};

const WAIT_OBJECT_1 : WAIT_EVENT = WAIT_EVENT(WAIT_OBJECT_0.0 + 1) ;
const WAIT_INFINITY : u32 = 0xFFFFFFFF;

pub type RegistryEventHandler = Arc<dyn Fn() + Send + Sync>;

pub struct RegistryWatcher {
    wait_handle:Arc<AutoHandle>,
    cancellation_handle: Arc<AutoHandle>,
    thread : Option<JoinHandle<()>>,
    event_handler : RegistryEventHandler,
}

impl RegistryWatcher {
    pub fn new(
        root_key: HKEY,
        reg_key_path : &str,
        watch_subtree: bool,
        event_handler: RegistryEventHandler
    ) -> Result<RegistryWatcher, String> {
        let cancellation_handle = create_event_handle(false, true)?;
        let cancellation_handle_arc = Arc::new(cancellation_handle);
        let cancellation_handle_arc_clone = cancellation_handle_arc.clone();

        let wait_handle = create_event_handle(false, false)?;
        let wait_handle_arc = Arc::new(wait_handle);
        let wait_handle_arc_clone = wait_handle_arc.clone();

        let thread_state_arc: Arc<ThreadState<String>> = Arc::new(ThreadState::new());
        let thread_state_arc_clone = thread_state_arc.clone();

        let root_key_addr = root_key.addr();
        let reg_key_path_string = reg_key_path.to_string();

        let event_handler_clone = event_handler.clone();

        let thread = thread::spawn(move || {
            watcher_thread(event_handler_clone,
                           root_key_addr,
                           reg_key_path_string,
                           watch_subtree,
                           wait_handle_arc_clone,
                           cancellation_handle_arc_clone,
                           thread_state_arc_clone)
        });

        let mut state_mutex = thread_state_arc.state.lock().unwrap();
        while let CurrentState::Initializing = *state_mutex {
            state_mutex = thread_state_arc.cv.wait(state_mutex).unwrap();
        }

        if let CurrentState::Failed(err) = &*state_mutex {
            return Err(err.clone());
        }

        Ok(RegistryWatcher{
            event_handler,
            wait_handle: wait_handle_arc,
            cancellation_handle: cancellation_handle_arc,
            thread: Some(thread)
        })
    }
    pub fn get_wait_handle(&self) -> Arc<AutoHandle> {
        self.wait_handle.clone()
    }
}

fn create_event_handle(init_state: bool, is_manual_reset : bool) -> Result<AutoHandle, String> {
    let Ok(handle_raw) = (unsafe {CreateEventW(None, is_manual_reset, init_state, PCWSTR::null())}) else {
        return Err(get_last_error_formatted());
    };

    Ok(AutoHandle::new(handle_raw))
}

fn open_reg_path(root_key: HKEY, reg_key_path : &str,) -> Result<RegKey, String> {
    let reg_root = RegKey::predef(root_key);
    let Ok(reg_key) = reg_root.open_subkey(reg_key_path) else {
        return Err(get_last_error_formatted());
    };

    Ok(reg_key)
}

fn watcher_thread(
    event_handler: RegistryEventHandler,
    root_key: usize,
    reg_key_path : String,
    watch_subtree: bool,
    wait_handle: Arc<AutoHandle>,
    cancellation_handle:Arc<AutoHandle>,
    state: Arc<ThreadState<String>>)
{
    let reg_key = match open_reg_path(root_key as _, reg_key_path.as_str()) {
        Ok(key) => key,
        Err(err) => {
            *state.state.lock().unwrap() = CurrentState::Failed(err);
            state.cv.notify_one();
            return;
        }
    };

    let events = [
        wait_handle.handle(),
        cancellation_handle.handle(),
    ];

    if register_notification(state.clone(), &reg_key, &*wait_handle, watch_subtree).is_err() {
        return;
    }

    *state.state.lock().unwrap() = CurrentState::Ready;
    state.cv.notify_one();

    loop {
        let trigger = unsafe { WaitForMultipleObjects(&events, false, WAIT_INFINITY) };
        match trigger {
            WAIT_OBJECT_0 => {
                if register_notification(state.clone(), &reg_key, &*wait_handle, watch_subtree).is_err() {
                    return;
                }
                event_handler();
                continue;
            }
            WAIT_OBJECT_1 => {
                break;
            }
            WAIT_FAILED => {
                let err = get_last_error_formatted();
                *state.state.lock().unwrap() = CurrentState::Failed(err);
                state.cv.notify_one();
                break;
            }
            _ => {}
        }
    }
}

fn register_notification(thread_state: Arc<ThreadState<String>>, reg_key: &RegKey, wait_handle: &AutoHandle, watch_subtree: bool) -> Result<(), ()> {
    let reg_key_handle = WIN_REG_HANDLE(reg_key.raw_handle());
    let notify_filter = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET;
    if (unsafe { RegNotifyChangeKeyValue(reg_key_handle, watch_subtree, notify_filter, Some(wait_handle.get()), true) }) != WIN32_ERROR(0) {
        let err = get_last_error_formatted();
        *thread_state.state.lock().unwrap() = CurrentState::Failed(err.clone());
        thread_state.cv.notify_one();

        return Err(());
    };

    Ok(())
}