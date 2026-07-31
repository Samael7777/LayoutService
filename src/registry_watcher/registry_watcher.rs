#![allow(dead_code)]

use crate::auto_handle::AutoHandle;
use crate::create_event_handle::create_event_handle;
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use std::sync::Arc;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{WAIT_EVENT, WAIT_OBJECT_0, WIN32_ERROR};
use windows::Win32::System::Registry::{RegOpenKeyExW, HKEY as WIN_REG_HANDLE, HKEY, KEY_NOTIFY};
use windows::Win32::System::Registry::{RegNotifyChangeKeyValue, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME};
use crate::auto_reg_key::AutoRegKey;

const WAIT_OBJECT_1: WAIT_EVENT = WAIT_EVENT(WAIT_OBJECT_0.0 + 1);

pub type RegistryEventHandler = Arc<dyn Fn()->Result<(), String> + Send + Sync>;

pub struct RegistryWatcher {
    reg_key: Arc<AutoRegKey>,
    watch_subtree: bool,
    wait_handle: Arc<AutoHandle>,
    event_handler: RegistryEventHandler,
}

impl RegistryWatcher {
    pub fn new(
        root_key: HKEY,
        reg_key_path : &str,
        watch_subtree: bool,
        event_handler: RegistryEventHandler
    ) -> Result<RegistryWatcher, String> {
        let reg_key = Arc::new(open_reg_path(root_key as _, reg_key_path)?);
        let wait_handle = Arc::new(create_event_handle(false, false)?);

        Ok(RegistryWatcher{
            reg_key,
            watch_subtree,
            event_handler,
            wait_handle,
        })
    }
    pub fn get_wait_handle(&self) -> Arc<AutoHandle> {
        self.wait_handle.clone()
    }

    pub fn execute_handler(&self) -> Result<(), String> {
        (self.event_handler)()
    }
    pub fn register_notification(&self) -> Result<(), String> {
        let reg_key_handle = WIN_REG_HANDLE(self.reg_key.handle().0);
        let notify_filter = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET;
        if (unsafe { RegNotifyChangeKeyValue(
            reg_key_handle, self.watch_subtree,
            notify_filter,
            Some(self.wait_handle.handle()),
            true)
        }) != WIN32_ERROR(0) {
            return Err(get_last_error_formatted());
        };

        Ok(())
    }

}

fn open_reg_path(root_key: HKEY, reg_key_path: &str) -> Result<AutoRegKey, String> {
    let path_w: Vec<u16> = reg_key_path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut opened = HKEY::default();
    unsafe {
        RegOpenKeyExW(root_key, PCWSTR::from_raw(path_w.as_ptr()), None, KEY_NOTIFY, &mut opened)
            .ok()
            .map_err(|_| get_last_error_formatted())?;
    }
    Ok(AutoRegKey(opened))
}