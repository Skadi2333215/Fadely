#![windows_subsystem = "windows"]
mod lang;
use lang::tr;
mod capture;
mod lifetime;
mod notify;
mod panel;
mod settings;
mod uninstall;
mod update;
use panel::{show, Choice, Page};

use capture::Capture;
use lifetime::Queue;
use settings::Key;
use std::{
    cell::RefCell,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
const CLASS: *const u16 = w!("Fadely.Tray.1");
const TITLE: *const u16 = w!("Fadely");
const TRAY: u32 = WM_APP + 1;
const COMMAND: u32 = WM_APP + 2;
const CAPTURE_DONE: u32 = WM_APP + 3;
const CHECK: usize = 1;
const IMAGE: usize = 2;
const RESTORE: usize = 3;
static TASKBAR: AtomicU32 = AtomicU32::new(0);
static REOPEN: AtomicU32 = AtomicU32::new(0);
thread_local! {static FILES:RefCell<Option<Queue>>=const{RefCell::new(None)};}
fn local() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn message(title: &'static str, text: &str) {
    unsafe {
        show(Page::Message(title, text.into()));
    }
}
fn warn(text: &str) {
    message(tr("操作未完成", "Action failed"), text);
}
unsafe fn sweep(hwnd: HWND, exit: bool) {
    KillTimer(hwnd, CHECK);
    FILES.with(|cell| {
        if let Ok(mut queue) = cell.try_borrow_mut() {
            if let Some(wait) = queue.as_mut().and_then(|q| q.sweep(exit)) {
                if !exit {
                    SetTimer(hwnd, CHECK, wait, None);
                }
            }
        } else if !exit {
            SetTimer(hwnd, CHECK, 250, None);
        }
    });
}
unsafe fn tray(hwnd: HWND, action: u32) -> bool {
    let mut n = NOTIFYICONDATAW::default();
    n.cbSize = size_of_val(&n) as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    n.uCallbackMessage = TRAY;
    n.hIcon = LoadImageW(
        GetModuleHandleW(null()),
        1usize as _,
        IMAGE_ICON,
        GetSystemMetrics(SM_CXSMICON),
        GetSystemMetrics(SM_CYSMICON),
        LR_SHARED,
    );
    let tip = wide("Fadely");
    n.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(action, &n) != 0
}
unsafe fn restore(hwnd: HWND) {
    if settings::hidden() {
        tray(hwnd, NIM_DELETE);
        KillTimer(hwnd, RESTORE);
    } else if tray(hwnd, NIM_ADD) || tray(hwnd, NIM_MODIFY) {
        KillTimer(hwnd, RESTORE);
    } else {
        SetTimer(hwnd, RESTORE, 5000, None);
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    match msg {
        TRAY if matches!(lparam as u32, WM_RBUTTONUP | WM_LBUTTONUP) => {
            PostMessageW(hwnd, COMMAND, TRAY as usize, 0);
        }
        WM_CLOSE if IsWindowVisible(hwnd) != 0 => {
            ShowWindow(hwnd, SW_HIDE);
        }
        WM_CLOSE => {
            PostQuitMessage(0);
        }
        WM_TIMER if wparam == CHECK => sweep(hwnd, false),
        WM_TIMER if wparam == RESTORE => restore(hwnd),
        WM_POWERBROADCAST | WM_TIMECHANGE => {
            sweep(hwnd, false);
            return 1;
        }
        WM_ENDSESSION if wparam != 0 => sweep(hwnd, true),
        _ if msg != 0 && msg == TASKBAR.load(Ordering::Relaxed) => restore(hwnd),
        // A second launch asks the running instance to open its menu.
        _ if msg != 0 && msg == REOPEN.load(Ordering::Relaxed) => {
            PostMessageW(hwnd, COMMAND, 0, 0);
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    0
}
unsafe fn window() -> HWND {
    let instance = GetModuleHandleW(null());
    let class = WNDCLASSW {
        hInstance: instance,
        lpszClassName: CLASS,
        lpfnWndProc: Some(proc),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: (COLOR_WINDOW + 1) as _,
        hIcon: LoadIconW(instance, 1usize as _),
        ..Default::default()
    };
    RegisterClassW(&class);
    CreateWindowExW(
        WS_EX_TOOLWINDOW,
        CLASS,
        TITLE,
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        instance,
        null(),
    )
}
unsafe fn run() -> windows::core::Result<()> {
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_SINGLETHREADED};
    RoInitialize(RO_INIT_SINGLETHREADED)?;
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mode = args.first().map(String::as_str);
    let prompt = match mode {
        Some("--uninstall-cache") if args.len() == 3 => {
            let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            uninstall::clean(&user, &args[1], &args[2]);
            return Ok(());
        }
        Some("--install-ui") => Some(Page::Install),
        Some("--update-ui") => Some(Page::Update),
        Some("--remove-ui") => Some(Page::Remove),
        _ => None,
    };
    if let Some(page) = prompt {
        std::process::exit(match show(page) {
            Choice::Action(1) => 0,
            Choice::Action(6) => 6,
            _ => 1,
        })
    }
    let startup = mode == Some("--startup");
    drop(args);
    let reopen = RegisterWindowMessageW(w!("Fadely.Reopen.1"));
    REOPEN.store(reopen, Ordering::Relaxed);
    let mutex = CreateMutexW(null(), 0, w!("Local\\Fadely.Tray.1"));
    if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
        let other = FindWindowW(CLASS, null());
        if !other.is_null() && reopen != 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(other, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(other, reopen, 0, 0);
        }
        return Ok(());
    }
    notify::register();
    // Older versions wrote the autostart entry without --startup.
    if settings::startup() {
        let _ = settings::set_startup(true);
    }
    let queue = Queue::open(local().join(r"Fadely\Pending"))?;
    FILES.with(|c| c.replace(Some(queue)));
    TASKBAR.store(
        RegisterWindowMessageW(w!("TaskbarCreated")),
        Ordering::Relaxed,
    );
    let hwnd = window();
    if hwnd.is_null() {
        return Err(windows::core::Error::from_thread());
    }
    restore(hwnd);
    sweep(hwnd, false);
    let mut key = Key::load();
    let id = 1;
    let mut registered = key.register(hwnd, id);
    if !registered {
        warn(&if crate::lang::chinese() {
            format!("{} 已被占用，请从托盘菜单修改快捷键。", key.label())
        } else {
            format!(
                "{} is already in use. Change the shortcut in the tray menu.",
                key.label()
            )
        });
    }
    // Confirm a manual launch; stay quiet when started at Windows sign-in.
    if registered && !startup {
        let _ = notify::started(&key.label());
    }
    let mut request: Option<Capture> = None;
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        let action = match msg.message {
            WM_HOTKEY if msg.wParam == id as usize && IsWindowVisible(hwnd) == 0 => 1,
            COMMAND => match show(Page::Tray {
                key: registered.then(|| key.label()),
                from_icon: msg.wParam == TRAY as usize,
            }) {
                Choice::Action(n) => n,
                Choice::Error(message) => {
                    warn(message);
                    continue;
                }
                _ => 0,
            },
            CAPTURE_DONE | WM_TIMER if msg.message == CAPTURE_DONE || msg.wParam == IMAGE => {
                if request.as_ref().is_some_and(Capture::ready) {
                    KillTimer(hwnd, IMAGE);
                    let capture = request.take().unwrap();
                    let result = FILES.with(|q| capture.finish(q.borrow_mut().as_mut().unwrap()));
                    sweep(hwnd, false);
                    if let Err(e) = result {
                        warn(e);
                    }
                }
                continue;
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
        };
        match action {
            1 if request.is_none() => {
                ShowWindow(hwnd, SW_HIDE);
                match Capture::start(windows::Win32::Foundation::HWND(hwnd)) {
                    Ok(c) => {
                        // A nested modal loop may consume the completion message.
                        let interval = if c.notify_when_ready(hwnd as usize) {
                            1000
                        } else {
                            45
                        };
                        request = Some(c);
                        SetTimer(hwnd, IMAGE, interval, None);
                    }
                    Err(_) => warn(tr(
                        "无法启动 Windows 截图工具，请检查是否已安装最新版本。",
                        "Could not open Snipping Tool. Check that it is installed and up to date.",
                    )),
                }
            }
            2 => {
                // Release the current hotkey so the dialog can receive it as a key press.
                if registered {
                    UnregisterHotKey(hwnd, id);
                }
                let choice = show(Page::Shortcut(key.label()));
                registered = false;
                if let Choice::Key(new) = choice {
                    if !new.register(hwnd, id) {
                        warn(&if crate::lang::chinese() {
                            format!("{} 不可用，请换一个组合。", new.label())
                        } else {
                            format!("{} is unavailable. Try another shortcut.", new.label())
                        });
                    } else if new.save().is_err() {
                        UnregisterHotKey(hwnd, id);
                        warn(tr(
                            "无法保存快捷键，已保留原设置。",
                            "Could not save the shortcut. Your previous shortcut is still active.",
                        ));
                    } else {
                        registered = true;
                        key = new;
                    }
                }
                if !registered {
                    registered = key.register(hwnd, id);
                }
            }
            8 => update::check(),
            12 => {
                restore(hwnd);
                if settings::hidden() {
                    message(
                        tr("托盘图标已隐藏", "Tray icon hidden"),
                        tr("Fadely 仍在后台运行，截图快捷键可继续使用。\n从开始菜单再次启动 Fadely 即可打开设置。", "Fadely is still running. Your shortcut still works.\nOpen Fadely from Start to access settings."),
                    );
                }
            }
            4 => break,
            _ => {}
        }
    }
    if let Some(c) = request {
        c.cancel();
    }
    UnregisterHotKey(hwnd, id);
    tray(hwnd, NIM_DELETE);
    capture::flush_on_exit();
    sweep(hwnd, true);
    DestroyWindow(hwnd);
    CloseHandle(mutex);
    Ok(())
}
fn main() {
    if unsafe { run() }.is_err() {
        warn(tr(
            "Fadely 启动失败，请检查系统截图文件夹及本地应用数据目录。",
            "Fadely could not start. Check the Screenshots and local app data folders.",
        ));
    }
}
