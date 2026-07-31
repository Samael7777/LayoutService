use crate::auto_handle::AutoHandle;
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use crate::registry_watcher::registry_watcher::RegistryWatcher;
use crate::thread_state::{CurrentState, ThreadState};
use std::sync::Arc;
use windows::Win32::Foundation::{HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::WaitForMultipleObjects;
use crate::log_error::log_error;

const WAIT_INFINITY: u32 = 0xFFFFFFFF;

pub fn reg_watchers_thread(
    settings_watcher: Arc<RegistryWatcher>,
    system_watchers: &[Arc<RegistryWatcher>],
    thread_state: Arc<ThreadState<String>>,
    cancellation_event: Arc<AutoHandle>,
) {

    let mut watchers : Vec<Arc<RegistryWatcher>> = vec![settings_watcher];
    watchers.extend_from_slice(system_watchers);

    let mut event_handles :Vec<HANDLE> = watchers.iter()
        .map(|w|{w.get_wait_handle().handle()})
        .collect();
    event_handles.push(cancellation_event.handle());

    if let Err(err) = register_notifications(&watchers) {
        log_error(err.as_str());
        set_thread_state(thread_state.clone(), CurrentState::Failed(err));
        return;
    }

    set_thread_state(thread_state.clone(), CurrentState::Ready);

    let cancel_index = event_handles.len() - 1;
    loop {
        let trigger = unsafe { WaitForMultipleObjects(&event_handles, false, WAIT_INFINITY) };
        match trigger {
            w if w.0 == WAIT_OBJECT_0.0 + cancel_index as u32 => {
                set_thread_state(thread_state.clone(), CurrentState::Cancelled);
                return;
            }
            w if w.0 >= WAIT_OBJECT_0.0 && w.0 < WAIT_OBJECT_0.0 + cancel_index as u32 => {
                let index = (w.0 - WAIT_OBJECT_0.0) as usize;

                if let Err(err) = watchers[index].register_notification() {
                    log_error(err.as_str());
                    set_thread_state(thread_state.clone(), CurrentState::Failed(err));
                    return;
                }
                if let Err(err ) = watchers[index].execute_handler(){
                    log_error(err.as_str());
                    set_thread_state(thread_state.clone(), CurrentState::Failed(err));
                    return;
                }
            }
            WAIT_FAILED => {
                let err = get_last_error_formatted();
                log_error(err.as_str());
                set_thread_state(thread_state.clone(), CurrentState::Failed(err));
                break;
            }
            _ => {}
        }
    }
}

fn register_notifications(watchers: &[Arc<RegistryWatcher>]) -> Result<(), String> {
    watchers.iter().try_for_each(|w| w.register_notification())
}

fn set_thread_state(thread_state: Arc<ThreadState<String>>, new_state: CurrentState<String>) {
    *thread_state.state.lock().unwrap() = new_state;
    thread_state.cv.notify_one();
}