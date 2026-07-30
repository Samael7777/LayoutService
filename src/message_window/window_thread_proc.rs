use crate::message_window::message_window::{MessageHandler, ThreadState};
use crate::message_window::wnd_proc::wnd_proc;
use crate::thread_state::CurrentState;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::Release;
use std::sync::Arc;
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, HINSTANCE, HWND, WIN32_ERROR};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DispatchMessageW, GetMessageW, GetWindowLongPtrW, RegisterClassW, TranslateMessage, GWLP_USERDATA, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW};
use crate::constants::MESSAGE_WND_NAME;

pub(crate) unsafe fn window_thread_proc(
    handler: MessageHandler,
    hwnd: Arc<AtomicUsize>,
    state: Arc<ThreadState<WIN32_ERROR>>,
) {
    let class_name = w!("MessageWindowClass");
    let module_handle = GetModuleHandleW(None).unwrap();

    let wc = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: HINSTANCE::from(module_handle),
        lpszClassName: class_name,
        ..Default::default()
    };

    if RegisterClassW(&wc) == 0 {
        *state.state.lock().unwrap() = CurrentState::Failed(GetLastError());
        state.cv.notify_one();
        return;
    }

    // храним handler в Box, передаём указатель в окно
    let handler_box = Box::new(handler);
    let hwnd_res = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        class_name,
        MESSAGE_WND_NAME,
        WINDOW_STYLE::default(),
        0,
        0,
        0,
        0,
        Some(HWND_MESSAGE),
        None,
        Some(HINSTANCE::from(module_handle)),
        Some(Box::into_raw(handler_box) as *mut _),
    );

    if hwnd_res.is_err() {
        *state.state.lock().unwrap() = CurrentState::Failed(GetLastError());
        state.cv.notify_one();
        return;
    }

    let hwnd_raw = hwnd_res.ok().unwrap();
    hwnd.store(hwnd_raw.0 as _, Release);

    *state.state.lock().unwrap() = CurrentState::Ready;
    state.cv.notify_one();

    let mut msg = MSG::default();
    message_loop(&mut msg);

    free_message_handler(hwnd_raw);    
}

#[inline]
unsafe fn message_loop(msg: &mut MSG){
    loop {
        match GetMessageW(msg, None, 0, 0).0 {
            -1 => break,
            0 => break,
            _ => {
                _ = TranslateMessage(msg);
                _ = DispatchMessageW(msg);
            }
        }
    }
}

#[inline]
unsafe fn free_message_handler(hwnd : HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if ptr != 0 {
        drop(Box::from_raw(ptr as *mut MessageHandler));
    }
}