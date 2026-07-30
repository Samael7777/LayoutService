#![allow(dead_code)]

use crate::constants::WM_INVOKE;
use crate::message_window::invoke_result::InvokeResult;
use crate::message_window::window_thread_proc::window_thread_proc;
pub(crate) use crate::thread_state::{CurrentState, ThreadState};
use indexmap::IndexMap;
use std::boxed::Box;
use std::sync::atomic::Ordering::{Acquire, Release};
use std::sync::atomic::{AtomicU64, AtomicUsize};
use std::sync::Arc;
use std::sync::Mutex;
use std::thread;
use std::thread::JoinHandle;
use windows::Win32::Foundation::{
    GetLastError, HWND, LPARAM, LRESULT, WIN32_ERROR, WPARAM,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, PostMessageW};

pub type MessageHandler = Arc<dyn Fn(u32, WPARAM, LPARAM) -> Option<LRESULT> + Send + Sync>;
pub(crate) type InvokeCallback = Box<dyn FnOnce(HWND) + Send>;

pub struct MessageWindow {
    hwnd: Arc<AtomicUsize>,
    thread_state: Arc<ThreadState<WIN32_ERROR>>,
    thread: Option<JoinHandle<()>>,
    handlers: Arc<Mutex<IndexMap<u64, MessageHandler>>>,
    next_id: Arc<AtomicU64>,
}

impl MessageWindow {
    pub fn new() -> Result<Self, WIN32_ERROR> {
        let hwnd = Arc::new(AtomicUsize::new(0));
        let hwnd_clone = hwnd.clone();
        let thread_state = Arc::new(ThreadState::new());
        let thread_state_clone = thread_state.clone();
        let handlers: Arc<Mutex<IndexMap<u64, MessageHandler>>> =
            Arc::new(Mutex::new(IndexMap::new()));
        let handlers_clone = handlers.clone();
        let next_id: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));

        //TODO: разобраться с результатом каждого хендлера
        let main_message_handler: MessageHandler = Arc::new(move |msg, wparam, lparam| {
            let handlers = handlers_clone.lock().unwrap();
            for (_, handler) in handlers.iter() {
                if let Some(_) = handler(msg, wparam, lparam) {
                    break;
                }
            }
            None
        });

        let thread = thread::spawn(move || unsafe {
            window_thread_proc(main_message_handler, hwnd_clone, thread_state_clone)
        });

        let thread_state_clone = thread_state.clone();
        let mut state_mutex = thread_state_clone.state.lock().unwrap();
        while let CurrentState::Initializing = *state_mutex {
            state_mutex = thread_state.cv.wait(state_mutex).unwrap();
        }

        if let CurrentState::Failed(err) = *state_mutex {
            return Err(err);
        }

        Ok(Self {
            hwnd,
            thread_state,
            thread: Some(thread),
            handlers,
            next_id,
        })
    }

    pub fn get_handle(&self) -> HWND {
        let mut state_mutex = self.thread_state.state.lock().unwrap();
        while let CurrentState::Initializing = *state_mutex {
            state_mutex = self.thread_state.cv.wait(state_mutex).unwrap();
        }

        HWND(self.hwnd.load(Acquire) as _)
    }

    pub fn add_message_handler(&self, handler: MessageHandler) -> u64 {
        let mut handlers = self.handlers.lock().unwrap();
        let next_id = self.next_id.fetch_add(1, Release);
        handlers.insert(next_id, handler);

        next_id
    }

    pub fn remove_message_handler(&self, id: u64) -> Result<u64, String> {
        let mut handlers = self.handlers.lock().unwrap();
        if handlers.contains_key(&id) {
            handlers.shift_remove(&id);
            return Ok(id);
        }

        Err(String::from("Key is not exists"))
    }

    pub fn invoke(&self, f: impl FnOnce(HWND) + Send + 'static) -> Result<(), WIN32_ERROR> {
        let hwnd = self.get_handle();

        let callback: InvokeCallback = Box::new(f);
        let ptr = Box::into_raw(Box::new(callback));
        let res = unsafe { PostMessageW(Some(hwnd), WM_INVOKE, WPARAM(0), LPARAM(ptr as _)) };

        if res.is_err() {
            unsafe {
                drop(Box::from_raw(ptr));
            }
            return Err(unsafe { GetLastError() });
        }

        Ok(())
    }

    /// Синхронный вызов с ожиданием результата
    pub fn invoke_sync<R>(
        &self,
        f: impl FnOnce(HWND) -> R + Send + 'static,
    ) -> Result<R, WIN32_ERROR>
    where
        R: Send + 'static,
    {
        let hwnd = self.get_handle();
        let result: Arc<InvokeResult<R>> = Arc::new(InvokeResult::new());
        let result_clone = result.clone();
        let callback: InvokeCallback = Box::new(move |hwnd| {
            let value = f(hwnd);
            result_clone.result.lock().unwrap().replace(value);
            result_clone.cv.notify_one();
        });

        let ptr = Box::into_raw(Box::new(callback));
        let res = unsafe { PostMessageW(Some(hwnd), WM_INVOKE, WPARAM(0), LPARAM(ptr as _)) };
        if res.is_err() {
            unsafe {
                drop(Box::from_raw(ptr));
            }
            return Err(unsafe { GetLastError() });
        }

        let mut result_mutex = result.result.lock().unwrap();
        while result_mutex.is_none() {
            result_mutex = result.cv.wait(result_mutex).unwrap();
        }

        let result = result_mutex.take().unwrap();
        Ok(result)
    }
}



impl Drop for MessageWindow {
    fn drop(&mut self) {
        if self.hwnd.load(Acquire) != 0 {
            _ = self.invoke(|h_wnd|{ unsafe {
                _ = DestroyWindow(h_wnd);
            }});
        }
        if let Some(thread) = self.thread.take() {
            thread.join().unwrap();
        }
    }
}
