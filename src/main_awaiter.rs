use std::sync::{Condvar, Mutex};

pub struct MainAwaiter {
    done: Mutex<bool>,
    cv: Condvar,
}

impl MainAwaiter {
    pub fn new() -> Self {
        Self {
            done: Mutex::new(false),
            cv: Condvar::new(),
        }
    }

    pub fn wait(&self) {
        let done = self.cv.wait_while(
            self.done.lock().unwrap(),
            |done| !*done,
        ).unwrap();

        drop(done);
    }

    pub fn signal(&self) {
        *self.done.lock().unwrap() = true;
        self.cv.notify_all();
    }
}