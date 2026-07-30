#![allow(dead_code)]
use windows::Win32::Foundation::{CloseHandle, HANDLE};

/// RAII-обёртка над Win32 kernel-объектом, закрываемым через CloseHandle
/// (файлы, события, мьютексы, процессы, потоки и т.п.). НЕ используйте для
/// HWND/GDI-хендлов - у них другая семантика владения и thread-affinity.
pub struct AutoHandle(pub HANDLE);

impl AutoHandle {
    pub fn new(handle: HANDLE) -> Self {
        Self(handle)
    }

    pub fn get(&self) -> HANDLE {
        self.0
    }

    pub fn into_inner(self) -> HANDLE {
        let h = self.0;
        std::mem::forget(self);
        h
    }

    pub fn handle(&self) -> HANDLE {
        self.0
    }

    pub fn is_invalid(&self) -> bool {
        self.0.is_invalid()
    }
}

unsafe impl Send for AutoHandle {}
unsafe impl Sync for AutoHandle {}

impl Drop for AutoHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}