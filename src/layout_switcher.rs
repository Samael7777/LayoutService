#![allow(dead_code)]

use crate::layout_tools::get_focused_window_layout;
use crate::settings::Settings;
use std::sync::{Arc, Mutex};

pub struct LayoutSwitcher {
    settings: Arc<Mutex<Settings>>,
}

impl LayoutSwitcher {
    pub fn new(settings: Arc<Mutex<Settings>>) -> Self {
        LayoutSwitcher { settings }
    }

    pub fn get_next_layout(&self) -> Option<u32> {
        let layouts = self.settings.lock().unwrap().layouts.clone();
        if layouts.is_empty() {
            return None;
        }
        let Ok(current_hkl) = get_focused_window_layout() else {
            return Some(*layouts.get_index(0).unwrap().0);
        };

        for (i, (_, hkl)) in layouts.iter().enumerate() {
            if (current_hkl.0 as usize) == *hkl && (i + 1) < layouts.len() {
                if let Some((new_layout, _)) = layouts.get_index(i + 1) {
                    return Some(*new_layout);
                }
            }
        }

        Some(*layouts.get_index(0).unwrap().0)
    }
}
