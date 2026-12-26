use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::Win32::{
    Foundation::HANDLE,
    Storage::FileSystem::*,
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_Screenshots, SHGetKnownFolderPath, KF_FLAG_CREATE},
};

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}
fn folder() -> io::Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_CREATE, None)?;
        let path = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(PathBuf::from(path.map_err(io::Error::other)?))
    }
}
fn handle(file: &File) -> HANDLE {
    HANDLE(file.as_raw_handle())
}
fn identity(file: &File) -> io::Result<FILE_ID_INFO> {
    let mut id = FILE_ID_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            handle(file),
            FileIdInfo,
            (&mut id as *mut FILE_ID_INFO).cast(),
            size_of_val(&id) as u32,
        )?;
    }
    Ok(id)
}
fn stamp(file: &File, digest: Sha256) -> io::Result<String> {
    let id = identity(file)?;
    let mut info = FILE_BASIC_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            handle(file),
            FileBasicInfo,
            (&mut info as *mut FILE_BASIC_INFO).cast(),
            size_of_val(&info) as u32,
        )?;
    }
    Ok(format!(
        "{}:{:x?}:{}:{}:{:x}",
        id.VolumeSerialNumber,
        id.FileId.Identifier,
        info.CreationTime,
        info.LastWriteTime,
        digest.finalize()
    ))
}
#[derive(Debug, PartialEq)]
enum Outcome {
    Keep,
    Deleted,
    Busy,
    Early,
}
struct Record {
    path: PathBuf,
    expiry: u128,
    signature: String,
}
impl Record {
    #[cfg(test)]
    fn create(path: PathBuf, bytes: &[u8], ttl: u128) -> io::Result<Self> {
        Self::stream(path, bytes, ttl)
    }
    fn stream(path: PathBuf, mut source: impl io::Read, ttl: u128) -> io::Result<Self> {
        let mut digest = Sha256::new();
        let mut out = OpenOptions::new()
            .access_mode(0x40000000 | DELETE.0 | FILE_READ_ATTRIBUTES.0)
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&path)?;
        let original = match identity(&out).and_then(|id| {
            let mut buf = vec![0; 1024 * 1024];
            loop {
                let n = source.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
                digest.update(&buf[..n]);
            }
            out.sync_all()?;
            Ok(id)
        }) {
            Ok(id) => id,
            Err(e) => {
                let _ = mark_deleted(&out);
                return Err(e);
            }
        };
        drop(out);
        // Allow Explorer and indexing services to read previews during registration.
        let f = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(&path)?;
        if identity(&f)? != original {
            return Err(io::Error::other("file replaced during creation"));
        }
        // Keep the expected digest even if the path was edited after closing the writer.
        // Deletion still requires a full match under an exclusive handle.
        let signature = stamp(&f, digest)?;
        Ok(Self {
            path,
            expiry: now() + ttl,
            signature,
        })
    }
    fn save(&self, journal: &Path) -> io::Result<()> {
        let mut f = File::create_new(journal)?;
        write!(
            f,
            "{}\n{}\n{}",
            self.path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| io::Error::other("invalid name"))?,
            self.expiry,
            self.signature
        )?;
        f.sync_all()
    }
    fn load(dir: &Path, journal: &Path) -> Option<Self> {
        if fs::metadata(journal).ok()?.len() > 1024 {
            return None;
        }
        let data = fs::read_to_string(journal).ok()?;
        let mut lines = data.lines();
        let name = lines.next()?;
        let id = name.strip_prefix("Fadely-")?.strip_suffix(".png")?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return None;
        }
        let expiry = lines.next()?.parse().ok()?;
        let signature = lines.next()?.into();
        Some(Self {
            path: dir.join(name),
            expiry,
            signature,
        })
    }
    fn attempt(&self, exit: bool) -> io::Result<Outcome> {
        if !exit && now() < self.expiry {
            return Ok(Outcome::Early);
        }
        let f = match exclusive(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Outcome::Keep),
            Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) => return Ok(Outcome::Busy),
            Err(e) => return Err(e),
        };
        let mut digest = Sha256::new();
        io::copy(&mut &f, &mut digest)?;
        if stamp(&f, digest)? != self.signature {
            return Ok(Outcome::Keep);
        }
        // 用核验时的句柄删除，避免误删后来换到同一路径的文件。
        // Delete through the verified handle so a replacement at the same path is safe.
        mark_deleted(&f)?;
        Ok(Outcome::Deleted)
    }
}
fn mark_deleted(f: &File) -> io::Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            handle(f),
            FileDispositionInfo,
            (&info as *const FILE_DISPOSITION_INFO).cast(),
            size_of_val(&info) as u32,
        )?;
    }
    Ok(())
}
fn exclusive(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(0x80000000 | DELETE.0)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
}

pub struct Queue {
    dir: PathBuf,
    pending: Vec<(Record, PathBuf)>,
}
impl Queue {
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        Self::load_from(dir, &folder()?)
    }
    fn load_from(dir: PathBuf, pictures: &Path) -> io::Result<Self> {
        let mut pending = Vec::new();
        for item in fs::read_dir(&dir)?.flatten() {
            let path = item.path();
            if !matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("pending" | "due")
            ) {
                continue;
            }
            if let Some(mut r) = Record::load(pictures, &path) {
                if path.extension().unwrap() == "due" {
                    r.expiry = 0
                }
                pending.push((r, path));
            }
        }
        Ok(Self { dir, pending })
    }
    pub fn add(&mut self, bytes: impl io::Read) -> io::Result<PathBuf> {
        let name = format!("Fadely-{:?}", windows::core::GUID::new()?);
        let path = folder()?.join(format!("{name}.png"));
        let journal = self.dir.join(format!("{name}.pending"));
        let record = Record::stream(
            path.clone(),
            bytes,
            crate::settings::lifetime() as u128 * 1000,
        )?;
        if let Err(e) = record.save(&journal) {
            let _ = record.attempt(true);
            return Err(e);
        }
        self.pending.push((record, journal));
        Ok(path)
    }
    // No timer when idle. A locked file is checked again against the original signature.
    pub fn sweep(&mut self, exit: bool) -> Option<u32> {
        let mut delay = None;
        self.pending.retain_mut(|(r, j)| {
            let wait = match r.attempt(exit) {
                Ok(Outcome::Keep | Outcome::Deleted) => {
                    let _ = fs::remove_file(j);
                    return false;
                }
                Ok(Outcome::Early) => r.expiry.saturating_sub(now()).clamp(1, 600_000) as u32,
                other => {
                    if exit {
                        // 标记为已到期，下次启动时立即重试清理。
                        // Mark it due so cleanup retries on startup without waiting for expiry.
                        let _ = fs::rename(&*j, j.with_extension("due"));
                    }
                    if other.is_err() {
                        15000
                    } else {
                        1200
                    }
                }
            };
            delay = Some(delay.unwrap_or(u32::MAX).min(wait));
            true
        });
        delay
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sandbox() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "FadelyProbe-{:?}",
            windows::core::GUID::new().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn interrupted_read_leaves_no_partial_file() {
        use std::io::Read;
        struct Failed;
        impl Read for Failed {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("source unavailable"))
            }
        }
        let dir = sandbox();
        let source = b"partial".as_slice().chain(Failed);
        assert!(Record::stream(dir.join("Fadely-abcd.png"), source, 60000).is_err());
        fs::remove_dir(dir).unwrap();
    }
    fn sample(dir: &Path, ttl: u128) -> Record {
        Record::create(dir.join("Fadely-abcd.png"), b"sample", ttl).unwrap()
    }
    fn finish(dir: PathBuf, files: &[&Path]) {
        for file in files {
            assert!(file.starts_with(&dir));
            fs::remove_file(file).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn rename_move_and_same_name_replacement() {
        for name in ["renamed.png", "moved/file.png"] {
            let d = sandbox();
            let r = sample(&d, 0);
            let target = d.join(name);
            fs::create_dir(d.join("moved")).unwrap();
            fs::rename(&r.path, &target).unwrap();
            assert_eq!(r.attempt(false).unwrap(), Outcome::Keep);
            fs::write(&r.path, b"sample").unwrap();
            assert_eq!(r.attempt(true).unwrap(), Outcome::Keep);
            assert_eq!(fs::read(&target).unwrap(), b"sample");
            fs::remove_file(target).unwrap();
            fs::remove_dir(d.join("moved")).unwrap();
            finish(d, &[&r.path]);
        }
    }
    #[test]
    fn edited_same_size_and_restored_timestamp() {
        let d = sandbox();
        let r = sample(&d, 0);
        let m = fs::metadata(&r.path).unwrap().modified().unwrap();
        fs::write(&r.path, b"edited").unwrap();
        File::options()
            .write(true)
            .open(&r.path)
            .unwrap()
            .set_modified(m)
            .unwrap();
        assert_eq!(r.attempt(false).unwrap(), Outcome::Keep);
        assert_eq!(fs::read(&r.path).unwrap(), b"edited");
        finish(d, &[&r.path]);
    }
    #[test]
    fn metadata_change_does_not_cancel_lifetime() {
        let d = sandbox();
        let r = sample(&d, 0);
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            .open(&r.path)
            .unwrap();
        let mut info = FILE_BASIC_INFO::default();
        unsafe {
            GetFileInformationByHandleEx(
                handle(&f),
                FileBasicInfo,
                (&mut info as *mut FILE_BASIC_INFO).cast(),
                size_of_val(&info) as u32,
            )
            .unwrap();
        }
        let old_change_time = info.ChangeTime;
        info.ChangeTime += 10_000_000;
        info.FileAttributes |= FILE_ATTRIBUTE_HIDDEN.0;
        unsafe {
            SetFileInformationByHandle(
                handle(&f),
                FileBasicInfo,
                (&info as *const FILE_BASIC_INFO).cast(),
                size_of_val(&info) as u32,
            )
            .unwrap();
        }
        let mut updated = FILE_BASIC_INFO::default();
        unsafe {
            GetFileInformationByHandleEx(
                handle(&f),
                FileBasicInfo,
                (&mut updated as *mut FILE_BASIC_INFO).cast(),
                size_of_val(&updated) as u32,
            )
            .unwrap();
        }
        assert_ne!(updated.ChangeTime, old_change_time);
        drop(f);
        assert_eq!(r.attempt(false).unwrap(), Outcome::Deleted);
        finish(d, &[]);
    }
    #[test]
    fn busy_retry_rechecks_edits() {
        for edit in [true, false] {
            let d = sandbox();
            let r = sample(&d, 0);
            let mut lock = File::options()
                .write(true)
                .share_mode(0)
                .open(&r.path)
                .unwrap();
            assert_eq!(r.attempt(false).unwrap(), Outcome::Busy);
            if edit {
                lock.write_all(b"edited").unwrap();
            }
            drop(lock);
            if edit {
                assert_eq!(r.attempt(false).unwrap(), Outcome::Keep);
                finish(d, &[&r.path]);
            } else {
                assert_eq!(r.attempt(false).unwrap(), Outcome::Deleted);
                finish(d, &[]);
            }
        }
    }
    #[test]
    fn independent_and_exit() {
        let d = sandbox();
        let a = sample(&d, 0);
        let b = Record::create(d.join("FadelyProbe-b.png"), b"b", 60000).unwrap();
        assert_eq!(a.attempt(false).unwrap(), Outcome::Deleted);
        assert_eq!(b.attempt(false).unwrap(), Outcome::Early);
        assert!(b.path.exists());
        assert_eq!(b.attempt(true).unwrap(), Outcome::Deleted);
        finish(d, &[]);
    }
    #[test]
    fn restart() {
        if let Some(dir) = std::env::var_os("FADELY_TEST_CHILD") {
            let d = PathBuf::from(dir);
            let r = sample(&d, 0);
            r.save(&d.join("journal")).unwrap();
            std::process::exit(42);
        }
        for edit in [true, false] {
            let d = sandbox();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "lifetime::tests::restart"])
                .env("FADELY_TEST_CHILD", &d)
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(42));
            let j = d.join("journal");
            let r = Record::load(&d, &j).unwrap();
            if edit {
                fs::write(&r.path, b"edit").unwrap();
                assert_eq!(r.attempt(false).unwrap(), Outcome::Keep);
                finish(d, &[&j, &r.path]);
            } else {
                assert_eq!(r.attempt(false).unwrap(), Outcome::Deleted);
                finish(d, &[&j]);
            }
        }
    }
    #[test]
    fn exit_busy_then_restart() {
        let d = sandbox();
        let r = sample(&d, 60000);
        let lock = exclusive(&r.path).unwrap();
        assert_eq!(r.attempt(true).unwrap(), Outcome::Busy);
        let journal = d.join("journal");
        Record { expiry: 0, ..r }.save(&journal).unwrap();
        drop(lock);
        assert_eq!(
            Record::load(&d, &journal).unwrap().attempt(false).unwrap(),
            Outcome::Deleted
        );
        finish(d, &[&journal]);
    }
    #[test]
    fn persisted_exit_retry_and_invalid_journal() {
        let dir = sandbox();
        let entry = sample(&dir, 60_000);
        let journal = dir.join("test.pending");
        entry.save(&journal).unwrap();
        let invalid = dir.join("invalid.pending");
        fs::write(&invalid, b"Fadely-../secret.png\n0\nx").unwrap();
        let mut queue = Queue::load_from(dir.clone(), &dir).unwrap();
        assert_eq!(queue.pending.len(), 1);
        assert!(queue.sweep(false).unwrap() > 0);
        let lock = exclusive(&entry.path).unwrap();
        queue.sweep(true);
        assert!(journal.with_extension("due").is_file());
        drop(lock);
        let mut restarted = Queue::load_from(dir.clone(), &dir).unwrap();
        assert_eq!(restarted.sweep(false), None);
        assert!(!entry.path.exists());
        finish(dir, &[&invalid]);
    }
}

#[cfg(test)]
#[test]
#[ignore]
fn registration_benchmark() {
    let dir = std::env::temp_dir().join(format!(
        "FadelyBench-{:?}",
        windows::core::GUID::new().unwrap()
    ));
    fs::create_dir(&dir).unwrap();
    for mb in [1, 8, 20] {
        let bytes = vec![123u8; mb * 1024 * 1024];
        let mut times = Vec::new();
        for _ in 0..11 {
            let start = std::time::Instant::now();
            let r = Record::create(dir.join("Fadely-abcd.png"), &bytes, 60000).unwrap();
            times.push(start.elapsed());
            assert_eq!(r.attempt(true).unwrap(), Outcome::Deleted);
        }
        times.sort();
        println!("{mb} MiB: {:?}", times[5]);
    }
    fs::remove_dir(dir).unwrap();
}
