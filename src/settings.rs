use std::io;
use windows_sys::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};
use winreg::{enums::*, RegKey};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PREF: &str = r"Software\Fadely";
fn user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}
pub fn startup() -> bool {
    user()
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>("Fadely"))
        .is_ok()
}
pub fn set_startup(enabled: bool) -> io::Result<()> {
    let (key, _) = user().create_subkey(RUN)?;
    if enabled {
        key.set_value(
            "Fadely",
            &format!("\"{}\"", std::env::current_exe()?.display()),
        )
    } else {
        key.delete_value("Fadely")
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Key {
    mods: u32,
    vk: u32,
}
impl Key {
    pub fn load() -> Self {
        let val = user()
            .open_subkey(PREF)
            .and_then(|k| k.get_value::<u32, _>("Shortcut"))
            .unwrap_or_default();
        let key = Self {
            mods: val >> 16,
            vk: val & 65535,
        };
        if key.valid() {
            key
        } else {
            Self {
                mods: MOD_SHIFT,
                vk: 83,
            }
        }
    }
    fn valid(self) -> bool {
        self.mods < 16
            && ((112..=123).contains(&self.vk)
                || self.mods != 0 && matches!(self.vk,48..=57|65..=90))
    }
    pub fn save(self) -> io::Result<()> {
        user()
            .create_subkey(PREF)?
            .0
            .set_value("Shortcut", &(self.mods << 16 | self.vk))
    }
    pub fn pressed(vk: u32) -> Option<Self> {
        let mut mods = 0;
        for (code, flag) in [
            (VK_SHIFT, MOD_SHIFT),
            (VK_MENU, MOD_ALT),
            (VK_CONTROL, MOD_CONTROL),
            (VK_LWIN, MOD_WIN),
            (VK_RWIN, MOD_WIN),
        ] {
            if unsafe { GetKeyState(code as i32) } < 0 {
                mods |= flag;
            }
        }
        let key = Self { mods, vk };
        key.valid().then_some(key)
    }
    pub fn label(self) -> String {
        let mut names = Vec::new();
        for (m, n) in [
            (MOD_WIN, "Win"),
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
        ] {
            if self.mods & m != 0 {
                names.push(n.to_string())
            }
        }
        names.push(if self.vk >= 112 {
            format!("F{}", self.vk - 111)
        } else {
            (self.vk as u8 as char).to_string()
        });
        names.join(" + ")
    }
    pub fn register(self, hwnd: HWND, id: i32) -> bool {
        unsafe { RegisterHotKey(hwnd, id, self.mods | MOD_NOREPEAT, self.vk) != 0 }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys() {
        assert_eq!(
            Key {
                mods: MOD_SHIFT,
                vk: 83
            }
            .label(),
            "Shift + S"
        );
        assert!(!Key { mods: 0, vk: 65 }.valid());
        assert!(Key { mods: 0, vk: 120 }.valid());
        assert!(!Key { mods: 17, vk: 83 }.valid());
    }
}
