#![allow(dead_code)]
use bitflags::bitflags;
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Default, Eq, Hash)]
    pub struct Modifiers :u32{
        const Alt       = 0x0001;
        const Ctrl      = 0x0002;
        const Shift     = 0x0004;
        const Win       = 0x0008;
        const NoRepeat  = 0x4000;
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Hotkey {
    pub modifiers: Modifiers,
    pub key: VIRTUAL_KEY,
}

impl Hotkey {
    pub fn new(modifiers: Modifiers, key: VIRTUAL_KEY) -> Hotkey {
        Hotkey { modifiers, key }
    }
    pub fn from_modifiers(modifiers: Modifiers) -> Hotkey {
        Hotkey::new(modifiers, VIRTUAL_KEY::default())
    }
    pub fn from_key(key: VIRTUAL_KEY) -> Hotkey {
        Hotkey::new(Modifiers::empty(), key)
    }
    pub fn from_packed(packed: u32) -> Option<Self> {
        let key = (packed & 0x0000FFFF) as u16;
        let modifiers = (packed & 0xFFFF0000) >> 16;

        Some(Hotkey::new(
            Modifiers::from_bits(modifiers)?,
            VIRTUAL_KEY(key),
        ))
    }
    pub fn pack_to_u32(&self) -> u32 {
        (self.modifiers.bits() & 0x0000FFFF) << 16 | (self.key.0 & 0x0000FFFF) as u32
    }
    
    pub fn is_empty(&self) -> bool {
        self.key.0 == 0 && self.modifiers.is_empty()
    }
}