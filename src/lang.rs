use crate::settings;
use std::sync::{
    atomic::{AtomicU32, Ordering},
    OnceLock,
};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

fn is_chinese(id: u16) -> bool {
    // LANGID stores the primary language in the low ten bits.
    id & 0x03ff == 0x04
}

// Persist 0 = system, 1 = simplified Chinese, 2 = English.
fn preference() -> &'static AtomicU32 {
    static LANGUAGE: OnceLock<AtomicU32> = OnceLock::new();
    LANGUAGE.get_or_init(|| {
        AtomicU32::new(
            settings::preference("Language")
                .filter(|v| *v <= 2)
                .unwrap_or(0),
        )
    })
}

pub fn chinese() -> bool {
    match preference().load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => is_chinese(unsafe { GetUserDefaultUILanguage() }),
    }
}

pub fn label() -> &'static str {
    match preference().load(Ordering::Relaxed) {
        1 => "简体中文",
        2 => "English",
        _ => tr("跟随系统", "System default"),
    }
}

pub fn cycle() -> std::io::Result<()> {
    let next = (preference().load(Ordering::Relaxed) + 1) % 3;
    settings::save("Language", next)?;
    preference().store(next, Ordering::Relaxed);
    Ok(())
}

pub fn tr(zh: &'static str, en: &'static str) -> &'static str {
    if chinese() {
        zh
    } else {
        en
    }
}

#[test]
fn display_languages() {
    for id in [0x0804, 0x0404, 0x0c04, 0x1004, 0x1404] {
        assert!(is_chinese(id));
    }
    for id in [0, 0x0409, 0x0411, 0x0407] {
        assert!(!is_chinese(id));
    }
}
