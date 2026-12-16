use crate::lifetime::Queue;
use std::path::PathBuf;
use windows::{
    core::*,
    ApplicationModel::DataTransfer::{Clipboard, SharedStorageAccessManager},
    Foundation::{IPropertyValue, Uri},
    System::{LaunchUriResult, Launcher, LauncherOptions},
    Win32::{Foundation::HWND, UI::Shell::IInitializeWithWindow},
};
use windows_future::IAsyncOperation;
fn copy_png(bytes: &[u8]) -> Result<()> {
    use windows::{ApplicationModel::DataTransfer::DataPackage, Storage::Streams::*};
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
    writer.WriteBytes(bytes)?;
    if writer.StoreAsync()?.join()? as usize != bytes.len() {
        return Err(Error::from_hresult(windows::Win32::Foundation::E_FAIL));
    }
    writer.DetachStream()?;
    stream.Seek(0)?;
    let data = DataPackage::new()?;
    data.SetBitmap(&RandomAccessStreamReference::CreateFromStream(&stream)?)?;
    Clipboard::SetContent(&data)?;
    Clipboard::Flush()?;
    Ok(())
}

pub struct Capture {
    op: IAsyncOperation<LaunchUriResult>,
    id: String,
}
impl Capture {
    pub fn start(hwnd: HWND) -> Result<Self> {
        let id = format!("{:?}", GUID::new()?);
        let url=format!("ms-screenclip://capture/image?rectangle&enabledModes=SnippingAllModes&api-version=1.2&user-agent=Fadely&x-request-correlation-id={id}");
        let uri = Uri::CreateUri(&HSTRING::from(url))?;
        let options = LauncherOptions::new()?;
        options
            .SetTargetApplicationPackageFamilyName(h!("Microsoft.ScreenSketch_8wekyb3d8bbwe"))?;
        unsafe {
            options.cast::<IInitializeWithWindow>()?.Initialize(hwnd)?;
        }
        let op = Launcher::LaunchUriForResultsAsync(&uri, &options)?;
        Ok(Self { op, id })
    }
    pub fn ready(&self) -> bool {
        !matches!(self.op.Status(),Ok(s) if s.0==0)
    }
    pub fn cancel(&self) {
        let _ = self.op.Cancel();
    }
    fn image(&self) -> Result<Option<Vec<u8>>> {
        let result = self.op.join()?;
        let values = result.Result()?;
        let value = |k: &str| values.Lookup(&HSTRING::from(k))?.cast::<IPropertyValue>();
        let code = value("code")?;
        let status = code
            .GetString()
            .map(|s| s.to_string())
            .or_else(|_| code.GetInt32().map(|i| i.to_string()))?;
        if status == "499" {
            return Ok(None);
        }
        let fail = || Error::from_hresult(windows::Win32::Foundation::E_FAIL);
        if status != "200"
            || !value("x-request-correlation-id")?
                .GetString()?
                .to_string()
                .eq_ignore_ascii_case(&self.id)
        {
            return Err(fail());
        }
        let file = SharedStorageAccessManager::RedeemTokenForFileAsync(
            &value("file-access-token")?.GetString()?,
        )?
        .join()?;
        let path = PathBuf::from(file.Path()?.to_os_string());
        let bytes = std::fs::read(&path)?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(fail());
        }
        let temp =
            crate::local().join(r"Packages\Microsoft.ScreenSketch_8wekyb3d8bbwe\TempState\Snips");
        if path.parent() == Some(temp.as_path()) && path.extension().is_some_and(|s| s == "png") {
            let _ = std::fs::remove_file(&path);
        }
        Ok(Some(bytes))
    }
    pub fn finish(self, queue: &mut Queue) -> std::result::Result<(), &'static str> {
        let Some(bytes) = self.image().map_err(|_| {
            "截图工具未返回可用图片。请关闭其他截图操作后重试，并确认 Windows 截图工具已更新。"
        })?
        else {
            return Ok(());
        };
        let saved = queue.add(&bytes);
        let copied = copy_png(&bytes);
        match (saved, copied) {
            (Ok(path), Ok(_)) => {
                if crate::settings::notify() {
                    let _ = crate::notify::captured(&path, crate::settings::lifetime());
                }
                Ok(())
            }
            (Ok(_), Err(_)) => {
                Err("图片已保存到截图文件夹，剪贴板写入失败。文件仍会按时自动删除。")
            }
            (Err(_), Ok(_)) => Err("图片已复制，但临时文件创建或登记失败。请检查截图文件夹。"),
            _ => Err("无法保存截图或写入剪贴板，请检查截图目录和剪贴板。"),
        }
    }
}
