//! Compares the running version with the latest GitHub release.
use crate::lang::tr;
use windows::{core::*, Foundation::Uri, System::Launcher, Web::Http::HttpClient};
const API: &str = "https://api.github.com/repos/Skadi2333215/Fadely/releases/latest";
const PAGE: &str = "https://github.com/Skadi2333215/Fadely/releases/latest";

fn latest() -> Result<String> {
    let client = HttpClient::new()?;
    let headers = client.DefaultRequestHeaders()?;
    headers.UserAgent()?.TryParseAdd(h!("Fadely"))?;
    headers
        .Accept()?
        .TryParseAdd(h!("application/vnd.github+json"))?;
    let body = client
        .GetStringAsync(&Uri::CreateUri(&HSTRING::from(API))?)?
        .join()?;
    tag(&body.to_string()).ok_or_else(|| Error::from_hresult(windows::Win32::Foundation::E_FAIL))
}
fn tag(json: &str) -> Option<String> {
    let rest = &json[json.find("\"tag_name\"")? + 10..];
    let rest = &rest[rest.find('"')? + 1..];
    Some(rest[..rest.find('"')?].trim_start_matches('v').to_string())
}
fn parse(v: &str) -> Vec<u32> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}
pub fn check() {
    let current = env!("CARGO_PKG_VERSION");
    match latest() {
        Err(_) => crate::warn(tr(
            "无法连接 GitHub 检查更新，请稍后再试。",
            "Could not reach GitHub to check for updates. Try again later.",
        )),
        Ok(v) if parse(&v) > parse(current) => {
            crate::message(
                tr("检查更新", "Check for updates"),
                &if crate::lang::chinese() {
                    format!("发现新版本 v{v}（当前 v{current}）。\n点击“知道了”后将打开下载页面。")
                } else {
                    format!("Version {v} is available. You have v{current}.\nClick OK to open the download page.")
                },
            );
            if let Ok(uri) = Uri::CreateUri(&HSTRING::from(PAGE)) {
                let _ = Launcher::LaunchUriAsync(&uri);
            }
        }
        Ok(_) => crate::message(
            tr("检查更新", "Check for updates"),
            &if crate::lang::chinese() {
                format!("已是最新版本 v{current}。")
            } else {
                format!("Fadely v{current} is up to date.")
            },
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert_eq!(
            tag(r#"{"url":"x","tag_name":"v1.2.0","name":"y"}"#).unwrap(),
            "1.2.0"
        );
        assert!(parse("1.10.0") > parse("1.9.3"));
    }
}
