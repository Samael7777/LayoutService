#![allow(dead_code)]

use crate::constants::{HOTKEY_REG_KEY, LAYOUTS_REG_KEY, SETTINGS_REG_KEY};
use crate::external_tools::get_user_layouts::get_user_layouts;
use crate::layout_tools::get_hkl;
use indexmap::IndexMap;
use std::borrow::Cow;
use std::io::{Error, ErrorKind};
use winreg::enums::{RegType, HKEY_CURRENT_USER};
use winreg::{RegKey, RegValue};

#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub layouts: IndexMap<u32, usize>,
    pub hotkey: Vec<u32>,
}

impl Settings {
    pub fn is_empty(&self) -> bool {
        self.layouts.is_empty() && self.hotkey.is_empty()
    }

    pub fn load(&mut self) -> std::io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let settings_key = hkcu.open_subkey(SETTINGS_REG_KEY)?;

        self.layouts.clear();
        self.hotkey.clear();

        let loaded_layouts = read_vec_u32(&settings_key, LAYOUTS_REG_KEY)?;
        let user_layouts =
            get_user_layouts().map_err(|e| Error::new(ErrorKind::Other, e))?;
        for layout in loaded_layouts {
            if user_layouts.contains(&layout) {
                if let Some(hkl) = get_hkl(layout) {
                    self.layouts.insert(layout, hkl.0 as usize);
                }
            }
        }

        let loaded_hotkey = read_vec_u32(&settings_key, HOTKEY_REG_KEY)?;
        self.hotkey.extend_from_slice(&loaded_hotkey);

        Ok(())
    }

    pub fn save(&self) -> std::io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (settings_key, _) = hkcu.create_subkey(SETTINGS_REG_KEY)?;
        let layouts: Vec<u32> = self.layouts.keys().cloned().collect();
        let hotkey: Vec<u32> = self.hotkey.clone();
        write_vec_u32(&settings_key, LAYOUTS_REG_KEY, &layouts)?;
        write_vec_u32(&settings_key, HOTKEY_REG_KEY, &hotkey)?;

        Ok(())
    }
}

fn read_vec_u32(key: &RegKey, name: &str) -> std::io::Result<Vec<u32>> {
    let value = key.get_raw_value(name)?;

    if value.vtype != RegType::REG_BINARY {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "Registry value is not REG_BINARY",
        ));
    }

    if value.bytes.len() % 4 != 0 {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "Invalid REG_BINARY length",
        ));
    }

    Ok(value
        .bytes
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect())
}

fn write_vec_u32(key: &RegKey, name: &str, vec: &[u32]) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(vec.len() * 4);

    for &item in vec {
        bytes.extend_from_slice(&item.to_le_bytes());
    }

    let reg_value = RegValue {
        vtype: RegType::REG_BINARY,
        bytes: Cow::Owned(bytes),
    };

    key.set_raw_value(name, &reg_value)
}