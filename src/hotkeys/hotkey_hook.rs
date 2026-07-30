#![allow(dead_code)]

use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use crate::hotkeys::hotkey::{Hotkey, Modifiers};
use std::string::String;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Acquire;
use std::sync::Arc;
use std::sync::Mutex;
use std::vec::Vec;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY;
use crate::message_window::message_window::{MessageHandler, MessageWindow};

pub type HotkeyHandler = Arc<dyn Fn(i32, Hotkey) -> Option<bool> + Send + Sync>;

pub struct HotkeyHook {
    msg_window: Arc<MessageWindow>,
    hotkeys: Arc<Mutex<Vec<(Hotkey, i32)>>>,
    handler_id: Arc<AtomicU64>,
}

impl HotkeyHook {
    pub fn new(msg_window: Arc<MessageWindow>, handler: HotkeyHandler) -> Result<Self, u32> {
        let hotkeys = Arc::new(Mutex::new(Vec::new()));
        let message_handler: MessageHandler = Arc::new(move |msg, wparam, lparam| {
            if msg != WM_HOTKEY {
                return None;
            }

            let hotkey_id: i32 = wparam.0 as _;
            let hotkey_data: u32 = lparam.0 as _;
            let modifiers = Modifiers::from_bits_truncate(hotkey_data & 0xFFFF);
            let key = VIRTUAL_KEY((hotkey_data >> 16) as u16);
            let hotkey = Hotkey { modifiers, key };

            //todo hotkey handling
            handler(hotkey_id, hotkey);
            None
        });

        let handler_id = msg_window.add_message_handler(message_handler);
        Ok(Self {
            msg_window,
            hotkeys,
            handler_id: Arc::new(AtomicU64::new(handler_id)),
        })
    }

    pub fn get_registered_hotkeys(&self) -> &Arc<Mutex<Vec<(Hotkey, i32)>>> {
        &self.hotkeys
    }

    pub fn add_hotkey(&mut self, key: Hotkey) -> Result<i32, String> {
        let mut hotkeys = self.hotkeys.lock().unwrap();
        if let Some(&(_, id)) = hotkeys.iter().find(|(k, _)| *k == key) {
            return Ok(id);
        }

        let mut id = 1i32;
        while hotkeys.iter().any(|&(_, v_id)| v_id == id) {
            id += 1;
        }

        register_hotkey(&self.msg_window, id, key)?;
        hotkeys.push((key, id));
        
        Ok(id)
    }

    pub fn remove_hotkey(&mut self, id: i32) -> Result<(), String> {
        let mut hotkeys = self.hotkeys.lock().unwrap();
        let unregister_result = unregister_hotkey(&self.msg_window, id);
        if unregister_result.is_ok() {
            hotkeys.retain(|&(_, v_id)| v_id != id);
            Ok(())
        } else {
            Err(get_last_error_formatted())
        }
    }
}

impl Drop for HotkeyHook {
    fn drop(&mut self) {
        let handler_id = self.handler_id.load(Acquire);
        _ = self.msg_window.remove_message_handler(handler_id);

        self.hotkeys
            .lock()
            .unwrap()
            .iter()
            .for_each(|&(_, id)| _ = unregister_hotkey(&self.msg_window, id));
    }
}

fn register_hotkey(window: &MessageWindow, id: i32, hotkey: Hotkey) -> Result<(), String> {
    window.invoke_sync(move |hwnd| unsafe {
        let key = hotkey.key.0 as u32;
        let modifiers = HOT_KEY_MODIFIERS(hotkey.modifiers.bits());
        RegisterHotKey(
            Some(hwnd),
            id,
            modifiers,
            key,
        ).map_err(|_| get_last_error_formatted())
    }).unwrap_or_else(|_| Err(get_last_error_formatted()))
}

fn unregister_hotkey(window: &MessageWindow, id: i32) -> Result<(), String> {
    window.invoke_sync(move |hwnd| unsafe {
        UnregisterHotKey(Some(hwnd), id)
            .map_err(|_| get_last_error_formatted())
    }).unwrap_or_else(|_| Err(get_last_error_formatted()))
}