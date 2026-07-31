use std::sync::{Condvar, Mutex};

#[derive(Clone, Debug)]
pub enum CurrentState<R> {
    Initializing,
    Ready,
    Failed(R),
    Cancelled,
}

pub struct ThreadState<R> {
    pub state: Mutex<CurrentState<R>>,
    pub cv: Condvar,
}

impl<R> ThreadState<R> {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(CurrentState::Initializing),
            cv: Condvar::new(),
        }
    }
}