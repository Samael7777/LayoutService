#![allow(dead_code)]

use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use std::iter::once;
use std::string::{String, ToString};
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::Sleep;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetKeyboardLayout, LoadKeyboardLayoutW, HKL, KLF_NOTELLSHELL,
    KLF_SETFORPROCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, SendMessageW, GUITHREADINFO, WM_INPUTLANGCHANGEREQUEST};

#[inline]
pub fn get_focused_window() -> Result<HWND, String> {
    unsafe {
        let foreground: HWND = GetForegroundWindow();
        if foreground.is_invalid() {
            return Err(String::from("Can't get foreground window"));
        }

        let thread_id = GetWindowThreadProcessId(foreground, None);
        let mut gui_thread_info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as _,
            ..Default::default()
        };

        if GetGUIThreadInfo(thread_id, &mut gui_thread_info).is_ok()
            && !gui_thread_info.hwndFocus.is_invalid()
        {
            return Ok(gui_thread_info.hwndFocus);
        }

        Ok(foreground)
    }
}

#[inline]
pub fn get_focused_window_layout() -> Result<HKL, String> {
    unsafe {
        let foreground = get_focused_window()?;
        let thread_id = GetWindowThreadProcessId(foreground, None);
        let hkl = GetKeyboardLayout(thread_id);
        if hkl.is_invalid() {
            return Err(get_last_error_formatted());
        }

        Ok(hkl)
    }
}

#[inline]
pub fn set_focused_window_layout(kl_id: u32) -> Result<(), String> {
    let Some(hkl) = get_hkl(kl_id) else {
        return Err(String::from("Can't get HKL from KLID"));
    };
    activate_keyboard_layout(hkl)?;
    let mut tries = 0;
    while tries <= 10 {
        if get_focused_window_layout()? == hkl {
            break;
        }

        let Ok(focused) = get_focused_window() else {
            return Err("Can't get hWnd of focused window".to_string());
        };
        send_change_lang_request(hkl, focused);
        tries += 1;
    }
    Ok(())
}

#[inline]
fn send_change_lang_request(hkl: HKL, wnd: HWND) {
    unsafe {
        SendMessageW(
            wnd as _,
            WM_INPUTLANGCHANGEREQUEST,
            Option::from(WPARAM(0)),
            Option::from(LPARAM(hkl.0 as _)),
        );
        Sleep(Duration::from_millis(10).as_millis() as u32); //Ожидание стабилизации изменений
    };
}

#[inline]
fn activate_keyboard_layout(hkl: HKL) -> Result<HKL, String> {
    unsafe { ActivateKeyboardLayout(hkl, KLF_SETFORPROCESS) }
        .map_err(|_| "Can't activate keyboard layout".to_string())
}

#[inline]
pub fn get_hkl(kl_id: u32) -> Option<HKL> {
    let klid_str = format!("{0:08X}", kl_id);
    let encoded: Vec<u16> = klid_str.encode_utf16().chain(once(0)).collect();
    let ptr = PCWSTR::from_raw(encoded.as_ptr());
    if let Ok(hkl) = unsafe { LoadKeyboardLayoutW(ptr, KLF_NOTELLSHELL) } {
        return Some(hkl);
    };

    None
}