//! Windows toast shown after a successful capture.
use std::path::Path;
use windows::{
    core::*,
    Data::Xml::Dom::XmlDocument,
    Foundation::Uri,
    UI::Notifications::{ToastNotification, ToastNotificationManager},
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};
pub const APP_ID: &str = "Skadi.Fadely";

/// Unpackaged apps need a registered AppUserModelID before toasts appear.
pub fn register() {
    let exe = std::env::current_exe().unwrap_or_default();
    let icon = exe.with_file_name("Fadely-blue.ico");
    let key = format!(r"Software\Classes\AppUserModelId\{APP_ID}");
    if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(key) {
        let _ = k.set_value("DisplayName", &"Fadely");
        if icon.exists() {
            let _ = k.set_value("IconUri", &icon.display().to_string());
        }
    }
    unsafe {
        let id = crate::wide(APP_ID);
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
/// Clicking opens the image through a file: URI (protocol activation needs no COM server).
pub fn captured(image: &Path, secs: u32) -> Result<()> {
    let when = crate::settings::lifetime_label(secs);
    let src = escape(&image.display().to_string());
    let uri = escape(
        &Uri::CreateUri(&HSTRING::from(image.as_os_str()))?
            .AbsoluteUri()?
            .to_string(),
    );
    show(&format!(
        r#"<toast duration="short" activationType="protocol" launch="{uri}"><visual><binding template="ToastGeneric"><text>截图已复制到剪贴板</text><text>文件将在 {when}后自动删除，点击查看图片</text><image placement="hero" src="{src}"/></binding></visual><audio src="ms-winsoundevent:Notification.Default"/></toast>"#
    ))
}
pub fn started(key: &str) -> Result<()> {
    let key = escape(key);
    show(&format!(
        r#"<toast duration="short"><visual><binding template="ToastGeneric"><text>Fadely 已在后台运行</text><text>按 {key} 截图，托盘图标可打开设置</text></binding></visual><audio silent="true"/></toast>"#
    ))
}
fn show(xml: &str) -> Result<()> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
}
