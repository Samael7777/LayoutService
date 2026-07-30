use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, GetWindowLongPtrW, PostQuitMessage, SetWindowLongPtrW, CREATESTRUCTW, GWLP_USERDATA, WM_DESTROY, WM_NCCREATE};
use crate::constants::WM_INVOKE;
use crate::message_window::message_window::{InvokeCallback, MessageHandler};

pub(crate) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as _);

        return LRESULT(1);
    }

    if msg == WM_INVOKE {
        let callback = Box::from_raw(lparam.0 as *mut InvokeCallback);
        (*callback)(hwnd);

        return LRESULT(1);
    }

    //TODO: разобраться с результатом хендлера
    let mut result: Option<LRESULT> = None;
    let handler_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if (handler_ptr) != 0 {
        let handler = &*(handler_ptr as *const MessageHandler);
        result = handler(msg, wparam, lparam);
    }

    if msg == WM_DESTROY {
        PostQuitMessage(0);

        return LRESULT(1);
    }

    if result.is_some() {
        return result.unwrap();
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}