use std::sync::{Condvar, Mutex};

pub(crate) struct InvokeResult<R> {
    pub result: Mutex<Option<R>>,
    pub cv: Condvar,
}

impl<R> InvokeResult<R> {
    pub fn new() -> Self {
        Self {
            result: Mutex::new(None),
            cv: Condvar::new(),
        }
    }
}