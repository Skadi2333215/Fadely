use crate::lang::tr;
use crate::lifetime::Queue;
use std::{
    fs::File,
    io::{Read, Seek},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
};
use windows::Storage::Streams::*;
use windows::{
    core::*,
    ApplicationModel::DataTransfer::{Clipboard, SharedStorageAccessManager},
    Foundation::{IPropertyValue, Uri},
    System::{LaunchUriResult, Launcher, LauncherOptions},
    Win32::{Foundation::HWND, UI::Shell::IInitializeWithWindow},
};
use windows_future::IAsyncOperation;
fn png_stream(file: &mut File) -> Result<InMemoryRandomAccessStream> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
    file.rewind()?;
    let mut buf = vec![0; 128 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.WriteBytes(&buf[..n])?;
        if writer.StoreAsync()?.join()? as usize != n {
            return Err(Error::from_hresult(windows::Win32::Foundation::E_FAIL));
        }
    }
    writer.DetachStream()?;
    stream.Seek(0)?;
    Ok(stream)
}
fn copy_png(file: &mut File) -> Result<()> {
    use windows::ApplicationModel::DataTransfer::DataPackage;
    let stream = png_stream(file)?;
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
    pub fn notify_when_ready(&self, window: usize) -> bool {
        self.op
            .SetCompleted(&windows_future::AsyncOperationCompletedHandler::<
                LaunchUriResult,
            >::new(move |_, _| {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        window as _,
                        crate::CAPTURE_DONE,
                        0,
                        0,
                    );
                }
                Ok(())
            }))
            .is_ok()
    }
    pub fn ready(&self) -> bool {
        !matches!(self.op.Status(),Ok(s) if s.0==0)
    }
    pub fn cancel(&self) {
        let _ = self.op.Cancel();
    }
    fn image(&self) -> Result<Option<(File, PathBuf)>> {
        let result = self.op.GetResults()?;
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
        // 保存和复制期间禁止写入或替换，确保两份截图内容一致。
        // Block writes and replacement so the saved file and clipboard get the same image.
        let mut file = File::options().read(true).share_mode(1).open(&path)?;
        let mut header = [0; 8];
        file.read_exact(&mut header)?;
        file.rewind()?;
        if &header != b"\x89PNG\r\n\x1a\n" {
            return Err(fail());
        }
        Ok(Some((file, path)))
    }
    pub fn finish(self, queue: &mut Queue) -> std::result::Result<(), &'static str> {
        let Some((mut file, path)) = self.image().map_err(|_| {
            tr("截图工具未返回可用图片。请关闭其他截图操作后重试，并确认 Windows 截图工具已更新。", "Snipping Tool returned no image. Close any other captures and try again. Check for Snipping Tool updates.")
        })?
        else {
            return Ok(());
        };
        let saved = queue.add(&mut file);
        let copied = copy_png(&mut file);
        drop(file);
        if saved.is_ok() || copied.is_ok() {
            let temp = crate::local()
                .join(r"Packages\Microsoft.ScreenSketch_8wekyb3d8bbwe\TempState\Snips");
            if path.parent() == Some(temp.as_path()) && path.extension().is_some_and(|s| s == "png")
            {
                let _ = std::fs::remove_file(&path);
            }
        }
        match (saved, copied) {
            (Ok(path), Ok(_)) => {
                if crate::settings::notify() {
                    let _ = crate::notify::captured(&path, crate::settings::lifetime());
                }
                Ok(())
            }
            (Ok(_), Err(_)) => {
                Err(tr("图片已保存到截图文件夹，剪贴板写入失败。文件仍会按时自动删除。", "Saved to Screenshots, but copying failed. The file will still be deleted on schedule."))
            }
            (Err(_), Ok(_)) => Err(tr("图片已复制，但临时文件创建或登记失败。请检查截图文件夹。", "Copied to the clipboard, but the temporary file could not be created or tracked. Check the Screenshots folder.")),
            _ => Err(tr("无法保存截图或写入剪贴板，请检查截图目录和剪贴板。", "Could not save or copy the screenshot. Check the Screenshots folder and clipboard.")),
        }
    }
}

#[cfg(test)]
#[test]
fn stream_survives_source_removal() -> Result<()> {
    use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED};
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    {
        let path = std::env::temp_dir().join(format!("Fadely-{:?}.test", GUID::new()?));
        let bytes: Vec<u8> = (0..400_003).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &bytes)?;
        let stream = png_stream(&mut File::open(&path)?)?;
        std::fs::remove_file(path)?;
        assert_eq!(stream.Size()?, bytes.len() as u64);
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        assert_eq!(
            reader.LoadAsync(bytes.len() as u32)?.join()?,
            bytes.len() as u32
        );
        let mut actual = vec![0; bytes.len()];
        reader.ReadBytes(&mut actual)?;
        assert_eq!(actual, bytes);
    }
    unsafe { RoUninitialize() };
    Ok(())
}
