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
            &format!("\"{}\" --startup", std::env::current_exe()?.display()),
        )
    } else {
        key.delete_value("Fadely")
    }
}
/// Seconds a capture file is kept; cycled from the tray.
pub const LIFETIMES: [u32; 6] = [15, 30, 60, 120, 300, 600];
pub(crate) fn preference(name: &str) -> Option<u32> {
    user().open_subkey(PREF).ok()?.get_value(name).ok()
}
pub(crate) fn save(name: &str, value: u32) -> io::Result<()> {
    user().create_subkey(PREF)?.0.set_value(name, &value)
}
pub fn lifetime() -> u32 {
    preference("Lifetime")
        .filter(|v| LIFETIMES.contains(v))
        .unwrap_or(60)
}
pub fn set_lifetime(secs: u32) -> io::Result<()> {
    save("Lifetime", secs)
}
pub fn set_flag(name: &str, on: bool) -> io::Result<()> {
    save(name, on as u32)
}
/// Show a toast after each successful capture.
pub fn notify() -> bool {
    preference("Notify").unwrap_or(1) != 0
}
/// Keep the notification-area icon hidden; reopen the menu by launching Fadely again.
pub fn hidden() -> bool {
    preference("HideTray").unwrap_or(0) != 0
}
pub fn lifetime_label(secs: u32) -> String {
    if !crate::lang::chinese() {
        return match secs {
            1 => "1 second".into(),
            0..60 => format!("{secs} seconds"),
            60 => "1 minute".into(),
            _ => format!("{} minutes", secs / 60),
        };
    }
    if secs < 60 {
        format!("{secs} 秒")
    } else {
        format!("{} 分钟", secs / 60)
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Key {
    mods: u32,
    vk: u32,
}
impl Key {
    pub fn load() -> Self {
        let val = preference("Shortcut").unwrap_or_default();
        let key = Self {
            mods: val >> 16,
            vk: val & 65535,
        };
        if key.valid() {
            key
        } else {
            Self {
                mods: MOD_CONTROL | MOD_SHIFT,
                vk: 83,
            }
        }
    }
    fn valid(self) -> bool {
        let modifier = matches!(self.vk, 16..=18 | 91 | 92 | 160..=165);
        self.mods < 16
            && (8..=254).contains(&self.vk)
            && !modifier
            && !matches!(self.vk, 27 | 229 | 231 | 255)
            && (self.mods != 0 || matches!(self.vk, 19 | 44 | 145 | 112..=135))
    }
    pub fn save(self) -> io::Result<()> {
        save("Shortcut", self.mods << 16 | self.vk)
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
        names.push(match self.vk {
            48..=57 | 65..=90 => (self.vk as u8 as char).to_string(),
            112..=135 => format!("F{}", self.vk - 111),
            44 => "PrintScreen".into(),
            19 => "Pause".into(),
            v => unsafe {
                let extended = matches!(v, 33..=40 | 45 | 46 | 111 | 144);
                let scan = MapVirtualKeyW(v, MAPVK_VK_TO_VSC) as i32;
                let mut buf = [0u16; 32];
                let lp = scan << 16 | (extended as i32) << 24;
                let n = GetKeyNameTextW(lp, buf.as_mut_ptr(), 32);
                if n > 0 {
                    String::from_utf16_lossy(&buf[..n as usize])
                } else {
                    format!("Key {v}")
                }
            },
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
                mods: MOD_CONTROL | MOD_SHIFT,
                vk: 83
            }
            .label(),
            "Ctrl + Shift + S"
        );
        assert!(!Key { mods: 0, vk: 65 }.valid());
        assert!(Key { mods: 0, vk: 44 }.valid());
        assert!(Key {
            mods: MOD_CONTROL,
            vk: 192
        }
        .valid());
        assert!(!Key {
            mods: MOD_CONTROL,
            vk: 16
        }
        .valid());
        assert!(!Key {
            mods: MOD_SHIFT,
            vk: 229
        }
        .valid());
        assert!(Key { mods: 0, vk: 120 }.valid());
        assert!(!Key { mods: 17, vk: 83 }.valid());
    }
}
