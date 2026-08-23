use std::sync::{Condvar, Mutex};

#[derive(Clone, Debug)]
pub enum CurrentState<R> {
    NotInitialized,
    Initializing,
    Running,
    Failed(R),
    Cancelled,
    Stopped,
}

pub struct ThreadState<R> {
    pub state: Mutex<CurrentState<R>>,
    pub cv: Condvar,
}

impl<R> ThreadState<R> {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(CurrentState::NotInitialized),
            cv: Condvar::new(),
        }
    }

    pub fn set_state(&self, state: CurrentState<R>) {
        *self.state.lock().unwrap() = state;
        self.cv.notify_one();
    }

    pub fn wait_init(&self) {
        let mut state_mutex = self.state.lock().unwrap();

        while let CurrentState::Initializing = *state_mutex {
            state_mutex = self.cv.wait(state_mutex).unwrap();
        }
    }
}

impl<R> Default for ThreadState<R> {
    fn default() -> Self {
        Self::new()
    }
}