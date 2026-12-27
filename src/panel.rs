//! Small native, DPI-scaled panels shared by setup and the tray.
use super::*;
use windows_sys::Win32::Graphics::Dwm::*;
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

pub enum Page {
    Tray {
        key: Option<String>,
        from_icon: bool,
    },
    Shortcut(String),
    Install,
    Update,
    Remove,
    Message(&'static str, String),
}
pub enum Choice {
    Close,
    Error(&'static str),
    Action(i32),
    Key(Key),
}
fn tray_rows() -> [(i32, i32, &'static str, &'static str); 9] {
    [
        (1, 66, "\u{e000}\u{e722}", tr("临时截图", "Capture")),
        (
            2,
            110,
            "\u{e000}\u{e765}",
            tr("修改快捷键", "Change shortcut"),
        ),
        (
            3,
            154,
            "\u{e000}\u{e768}",
            tr("开机自启", "Start at sign-in"),
        ),
        (
            11,
            198,
            "\u{e000}\u{ea8f}",
            tr("截图通知", "Capture notifications"),
        ),
        (
            12,
            242,
            "\u{e000}\u{ed1a}",
            tr("隐藏托盘图标", "Hide tray icon"),
        ),
        (7, 286, "\u{e000}\u{e916}", tr("保留时长", "Delete after")),
        (13, 330, "\u{e000}\u{e774}", tr("语言", "Language")),
        (
            8,
            374,
            "\u{e000}\u{e895}",
            tr("检查更新", "Check for updates"),
        ),
        (4, 425, "\u{e000}\u{e7e8}", tr("退出 Fadely", "Quit Fadely")),
    ]
}
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const TAGLINE: &str = "Capture. Paste. Disappear.";
struct Panel {
    page: Page,
    dpi: i32,
    dark: bool,
    startup: bool,
    lifetime: u32,
    notify: bool,
    hidden: bool,
    picked: Option<Key>,
    hover: i32,
    focus: i32,
    down: i32,
}
const CLASS_NAME: *const u16 = w!("Fadely.Panel");
const DISMISS: u32 = WM_APP + 50;
const SCALE: f32 = 0.86;
fn rgb(hex: u32) -> u32 {
    hex.swap_bytes() >> 8
}
impl Panel {
    fn size(&self) -> (i32, i32) {
        let extra = if lang::chinese() { 0 } else { 96 };
        match self.page {
            Page::Tray { .. } => (300, 474),
            Page::Shortcut(_) => (410 + extra, 274),
            Page::Message(..) => (438 + extra, 260),
            _ => (448 + extra, 318),
        }
    }
    /// Layout units are authored at a larger size; SCALE brings them to Windows 11 menu density.
    fn pf(&self, n: i32) -> f32 {
        self.dpi as f32 * n as f32 * SCALE / 96.0
    }
    fn px(&self, n: i32) -> i32 {
        self.pf(n).round() as i32
    }
    /// Device pixels back to layout units, for hit testing.
    fn unit(&self, v: i32) -> i32 {
        (v as f32 * 96.0 / (self.dpi as f32 * SCALE)) as i32
    }
    fn can_drag(&self, y: i32) -> bool {
        let header = match self.page {
            Page::Tray {
                from_icon: true, ..
            } => return false,
            Page::Tray { .. } => 60,
            _ => 80,
        };
        self.down == 0 && (0..self.px(header)).contains(&y)
    }
    fn hit(&self, x: i32, y: i32) -> i32 {
        let (width, height) = self.size();
        if x < 0 || y < 0 || x >= width || y >= height {
            return 0;
        }
        if matches!(self.page, Page::Tray { .. }) {
            if !(10..290).contains(&x) {
                return 0;
            }
            return tray_rows()
                .iter()
                .find(|&&(_, top, _, _)| (top..top + 42).contains(&y))
                .map_or(0, |row| row.0);
        }
        if x >= width - 48 && y < 48 {
            return 9;
        }
        if matches!(self.page, Page::Install)
            && (24..width - 24).contains(&x)
            && (194..240).contains(&y)
        {
            return 3;
        }
        if (height - 66..height - 24).contains(&y) {
            if (width - 156..width - 26).contains(&x) {
                return 1;
            }
            if !matches!(self.page, Page::Message(..)) && (width - 258..width - 166).contains(&x) {
                return 2;
            }
        }
        0
    }
    fn tab(&mut self, back: bool) {
        let tray_ids = tray_rows().map(|row| row.0);
        let ids: &[i32] = match self.page {
            Page::Tray { .. } => &tray_ids,
            Page::Install => &[3, 2, 1],
            Page::Update | Page::Remove => &[2, 1],
            _ => &[1],
        };
        let len = ids.len();
        let current = ids.iter().position(|&id| id == self.focus);
        let next = if back {
            current.unwrap_or(0) + len - 1
        } else {
            current.map_or(0, |i| i + 1)
        };
        self.focus = ids[next % len];
    }
}
struct Paint<'a> {
    p: &'a Panel,
    dc: HDC,
}
impl Paint<'_> {
    fn color(&self, light: u32, dark: u32) -> u32 {
        if self.p.dark {
            dark
        } else {
            light
        }
    }
    /// Anti-aliased filled rounded rectangle (GDI's RoundRect leaves jagged corners).
    unsafe fn block(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        use windows_sys::Win32::Graphics::GdiPlus::*;
        let a = |v| self.p.pf(v);
        let (x, y, w, h, d) = (a(x), a(y), a(w), a(h), a(r * 2).min(a(w)).min(a(h)));
        let mut g = null_mut();
        if GdipCreateFromHDC(self.dc, &mut g) != 0 {
            return;
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        let mut brush = null_mut();
        GdipCreateSolidFill(0xff00_0000 | c, &mut brush);
        if d < 1.0 {
            GdipFillRectangle(g, brush.cast(), x, y, w, h);
        } else {
            let mut path = null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
            GdipFillPath(g, brush.cast(), path);
            GdipDeletePath(path);
        }
        GdipDeleteBrush(brush.cast());
        GdipDeleteGraphics(g);
    }
    unsafe fn text(
        &self,
        s: &str,
        [x, y, w, h]: [i32; 4],
        (size, bold, color): (i32, bool, u32),
        align: u32,
    ) {
        let a = |v| self.p.px(v);
        let family = if s.starts_with('\u{e000}') {
            w!("Segoe Fluent Icons")
        } else if s.is_ascii() {
            w!("Segoe UI")
        } else {
            w!("Microsoft YaHei UI")
        };
        let font = CreateFontW(
            -a(size),
            0,
            0,
            0,
            if bold { 600 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as _,
            0,
            0,
            CLEARTYPE_QUALITY as _,
            0,
            family,
        );
        let old = SelectObject(self.dc, font);
        SetTextColor(self.dc, rgb(color));
        let mut area = RECT {
            left: a(x),
            top: a(y),
            right: a(x + w),
            bottom: a(y + h),
        };
        let flags = if h > 48 {
            DT_WORDBREAK
        } else {
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS
        };
        DrawTextW(
            self.dc,
            wide(s.trim_start_matches('\u{e000}')).as_ptr(),
            -1,
            &mut area,
            flags | DT_NOPREFIX | align,
        );
        SelectObject(self.dc, old);
        DeleteObject(font);
    }
    unsafe fn icon(&self, x: i32, y: i32, n: i32) {
        let size = self.p.px(n);
        let icon = LoadImageW(
            GetModuleHandleW(null()),
            1usize as _,
            IMAGE_ICON,
            size,
            size,
            LR_SHARED,
        );
        DrawIconEx(
            self.dc,
            self.p.px(x),
            self.p.px(y),
            icon,
            size,
            size,
            0,
            null_mut(),
            DI_NORMAL,
        );
    }
    unsafe fn toggle(&self, x: i32, y: i32, on: bool) {
        self.block(
            x,
            y,
            38,
            21,
            11,
            if on {
                0x2261DC
            } else {
                self.color(0xa3acbd, 0x707782)
            },
        );
        self.block(x + if on { 20 } else { 3 }, y + 3, 15, 15, 8, 0xffffff);
    }
    unsafe fn draw(&self) {
        let p = self.p;
        let (w, h) = p.size();
        let fg = self.color(0x151f34, 0xf4f6fa);
        let muted = self.color(0x58677f, 0xb9c2d4);
        let line = self.color(0xe1e6ef, 0x424756);
        let blue = self.color(0x1756cd, 0x99beff);
        let hover = self.color(0xe7efff, 0x303f58);
        let active = |id| p.hover == id || p.focus == id;
        let bg = self.color(0xfafcff, 0x20232b);
        self.block(0, 0, w, h, 0, bg);
        if let Page::Tray { ref key, .. } = p.page {
            self.icon(19, 15, 34);
            self.text("Fadely", [64, 9, 144, 26], (18, true, fg), 0);
            self.text(TAGLINE, [64, 33, 215, 18], (12, false, muted), 0);
            self.block(16, 60, w - 32, 1, 0, line);
            for (id, y, glyph, label) in tray_rows() {
                if active(id) {
                    self.block(10, y, w - 20, 42, 8, hover);
                }
                self.text(
                    glyph,
                    [17, y, 30, 42],
                    (17, false, if id == 1 { blue } else { muted }),
                    DT_CENTER,
                );
                self.text(label, [56, y, 175, 42], (14, id == 1, fg), 0);
                match id {
                    1 => self.text(
                        key.as_deref()
                            .unwrap_or_else(|| tr("快捷键冲突", "Shortcut conflict")),
                        [122, y, 157, 42],
                        (13, true, blue),
                        DT_RIGHT,
                    ),
                    2 => self.text(
                        "\u{e000}\u{e76c}",
                        [254, y, 26, 42],
                        (12, false, muted),
                        DT_CENTER,
                    ),
                    3 => self.toggle(240, y + 10, p.startup),
                    11 => self.toggle(240, y + 10, p.notify),
                    12 => self.toggle(240, y + 10, p.hidden),
                    7 => self.text(
                        &settings::lifetime_label(p.lifetime),
                        [150, y, 129, 42],
                        (13, true, blue),
                        DT_RIGHT,
                    ),
                    13 => self.text(lang::label(), [150, y, 129, 42], (13, true, blue), DT_RIGHT),
                    8 => self.text(VERSION, [150, y, 129, 42], (13, false, muted), DT_RIGHT),
                    _ => {}
                }
            }
            self.block(16, 420, w - 32, 1, 0, line);
            return;
        }
        self.icon(26, 23, 46);
        self.text("Fadely", [86, 21, 170, 28], (21, true, fg), 0);
        self.text(TAGLINE, [86, 48, 240, 20], (13, false, muted), 0);
        if active(9) {
            self.block(w - 42, 10, 32, 32, 7, hover)
        }
        self.text(
            "\u{e000}\u{e711}",
            [w - 42, 10, 32, 32],
            (13, false, muted),
            DT_CENTER,
        );
        let (title, body, button) = match &p.page {
            Page::Install => (
                tr("安装 Fadely", "Install Fadely"),
                tr(
                    "按 Ctrl + Shift + S 截图，文件默认 60 秒后自动删除。\n快捷键和保留时长都可在系统托盘中修改。",
                    "Press Ctrl + Shift + S to capture. Files expire after 60 seconds.\nChange the shortcut and deletion time in the tray menu.",
                ),
                tr("安装并启动", "Install & run"),
            ),
            Page::Update => (
                tr("更新 Fadely", "Update Fadely"),
                tr(
                    "将保留你的快捷键和开机自启设置。\n更新前会退出旧版，并清理尚未到期的临时截图。",
                    "Your shortcut and startup settings will stay the same.\nFadely will quit and delete temporary screenshots.",
                ),
                tr("更新并启动", "Update & run"),
            ),
            Page::Remove => (
                tr("卸载 Fadely？", "Uninstall Fadely?"),
                tr(
                    "将退出应用，清理临时截图、快捷键和自启设置。\n已改名、移动或编辑的图片会保留，剪贴板不受影响。",
                    "Fadely will quit and remove temporary screenshots and settings.\nMoved, renamed or edited files and the clipboard are unaffected.",
                ),
                tr("确认卸载", "Uninstall"),
            ),
            Page::Message(title, s) => (*title, s.as_str(), tr("知道了", "OK")),
            Page::Shortcut(_) => (
                tr("按下新的快捷键", "Press a new shortcut"),
                tr(
                    "修饰键加任意键，或单按 F1–F24、PrintScreen。",
                    "Use a key combination, F1-F24, or Print Screen.",
                ),
                tr("确认", "Save"),
            ),
            _ => unreachable!(),
        };
        self.text(title, [26, 88, w - 52, 36], (22, true, fg), 0);
        for (i, s) in body.lines().enumerate() {
            self.text(
                s,
                [
                    27,
                    134 + i as i32 * 26,
                    w - 54,
                    if matches!(p.page, Page::Message(..)) {
                        60
                    } else {
                        24
                    },
                ],
                (14, false, muted),
                0,
            );
        }
        match &p.page {
            Page::Install => {
                self.block(
                    24,
                    193,
                    w - 48,
                    46,
                    9,
                    if active(3) {
                        hover
                    } else {
                        self.color(0xeef3fc, 0x292e39)
                    },
                );
                self.text(
                    tr(
                        "登录 Windows 时启动",
                        "Start Fadely when I sign in to Windows",
                    ),
                    [38, 193, 300, 46],
                    (14, false, fg),
                    0,
                );
                self.toggle(w - 77, 205, p.startup);
            }
            Page::Shortcut(k) => {
                let (label, key) = match p.picked {
                    Some(v) => (tr("新的", "New"), v.label()),
                    None => (tr("当前", "Current"), k.clone()),
                };
                self.text(
                    &format!("{label}    {key}"),
                    [27, 164, w - 54, 30],
                    (14, true, blue),
                    0,
                );
            }
            Page::Update | Page::Remove => {
                self.text(
                    tr("仅限当前 Windows 用户", "Only for this Windows account"),
                    [27, 198, w - 54, 30],
                    (13, false, muted),
                    0,
                );
            }
            _ => {}
        }
        if !matches!(p.page, Page::Message(..)) {
            if !matches!(p.page, Page::Shortcut(_)) {
                self.text(VERSION, [27, h - 66, 108, 42], (13, false, muted), 0);
            }
            self.block(
                w - 258,
                h - 66,
                92,
                42,
                9,
                if active(2) {
                    hover
                } else {
                    self.color(0xeef1f7, 0x343944)
                },
            );
            self.text(
                tr("取消", "Cancel"),
                [w - 258, h - 66, 92, 42],
                (14, true, fg),
                DT_CENTER,
            );
        }
        let primary = match (matches!(p.page, Page::Remove), active(1)) {
            (true, true) => 0xa92535,
            (true, false) => 0xc23646,
            (false, true) => 0x1149bb,
            _ => 0x1b5cda,
        };
        self.block(w - 156, h - 66, 130, 42, 9, primary);
        self.text(
            button,
            [w - 156, h - 66, 130, 42],
            (14, true, 0xffffff),
            DT_CENTER,
        );
    }
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Panel;
    match msg {
        WM_PAINT if !state.is_null() => {
            let p = &*state;
            let mut ps = PAINTSTRUCT::default();
            let out = BeginPaint(hwnd, &mut ps);
            let (w, h) = p.size();
            let (w, h) = (p.px(w), p.px(h));
            let dc = CreateCompatibleDC(out);
            let bmp = CreateCompatibleBitmap(out, w, h);
            let old = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as i32);
            Paint { p, dc }.draw();
            BitBlt(out, 0, 0, w, h, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            EndPaint(hwnd, &ps);
        }
        WM_CLOSE => {
            PostMessageW(hwnd, DISMISS, 0, 0);
        }
        WM_ACTIVATE
            if wp & 65535 == 0
                && !state.is_null()
                && matches!((*state).page, Page::Tray { .. }) =>
        {
            PostMessageW(hwnd, DISMISS, 0, 0);
        }
        WM_ERASEBKGND => return 1,
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}
pub unsafe fn show(page: Page) -> Choice {
    static GDIPLUS: std::sync::Once = std::sync::Once::new();
    GDIPLUS.call_once(|| {
        use windows_sys::Win32::Graphics::GdiPlus::*;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        GdiplusStartup(&mut token, &input, null_mut());
    });
    let tray = matches!(page, Page::Tray { .. });
    let dark = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .unwrap_or(1)
        == 0;
    let start = matches!(page, Page::Install) || settings::startup();
    let mut p = Panel {
        page,
        dpi: 96,
        dark,
        startup: start,
        lifetime: settings::lifetime(),
        notify: settings::notify(),
        hidden: settings::hidden(),
        picked: None,
        hover: 0,
        focus: 0,
        down: 0,
    };
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let mut mi = MONITORINFO::default();
    mi.cbSize = size_of_val(&mi) as u32;
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi);
    let a = mi.rcWork;
    let instance = GetModuleHandleW(null());
    let class = WNDCLASSW {
        hInstance: instance,
        lpszClassName: CLASS_NAME,
        lpfnWndProc: Some(panel_proc),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: LoadIconW(instance, 1usize as _),
        style: CS_DROPSHADOW,
        ..Default::default()
    };
    RegisterClassW(&class);
    let hwnd = CreateWindowExW(
        if tray {
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST
        } else {
            WS_EX_APPWINDOW
        },
        CLASS_NAME,
        TITLE,
        WS_POPUP | WS_SYSMENU,
        pt.x,
        pt.y,
        1,
        1,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return Choice::Close;
    }
    p.dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let (w, h) = p.size();
    let (w, h) = (p.px(w), p.px(h));
    let pad = p.px(8);
    let (x, y) = if tray {
        (
            (pt.x - w / 2).min(a.right - w - pad).max(a.left + pad),
            (pt.y - h - pad).min(a.bottom - h - pad).max(a.top + pad),
        )
    } else {
        ((a.left + a.right - w) / 2, (a.top + a.bottom - h) / 2)
    };
    SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    for (attr, val) in [
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND),
        (DWMWA_USE_IMMERSIVE_DARK_MODE, dark as i32),
    ] {
        DwmSetWindowAttribute(hwnd, attr as u32, (&val as *const i32).cast(), 4);
    }
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&raw const p) as isize);
    ShowWindow(hwnd, SW_SHOW);
    if IsWindowVisible(hwnd) == 0 {
        ShowWindow(hwnd, SW_SHOW);
    }
    SetForegroundWindow(hwnd);
    SetFocus(hwnd);
    let mut m = MSG::default();
    let result = loop {
        if GetMessageW(&mut m, null_mut(), 0, 0) <= 0 {
            PostQuitMessage(0);
            break Choice::Close;
        }
        if m.hwnd != hwnd {
            if m.message == WM_HOTKEY && tray {
                break Choice::Action(1);
            }
            if m.message == COMMAND && tray {
                break Choice::Close;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
            continue;
        }
        let hit = || {
            p.hit(
                p.unit(m.lParam as i16 as i32),
                p.unit((m.lParam >> 16) as i16 as i32),
            )
        };
        let action = match m.message {
            DISMISS => break Choice::Close,
            WM_MOUSEMOVE => {
                let id = hit();
                if id != 0 {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                }
                if id == p.hover {
                    continue;
                }
                p.hover = id;
                p.focus = 0;
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                0
            }
            0x02a3 => {
                p.hover = 0;
                0
            }
            WM_LBUTTONDOWN => {
                p.down = hit();
                if p.can_drag((m.lParam >> 16) as i16 as i32) {
                    SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        HTCAPTION as usize,
                        GetMessagePos() as isize,
                    );
                } else {
                    SetCapture(hwnd);
                }
                0
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                let id = hit();
                let prev = p.down;
                p.down = 0;
                if prev == id {
                    id
                } else {
                    0
                }
            }
            // PrintScreen only produces key-up messages.
            WM_KEYUP | WM_SYSKEYUP
                if m.wParam == VK_SNAPSHOT as usize && matches!(p.page, Page::Shortcut(_)) =>
            {
                if let Some(v) = Key::pressed(VK_SNAPSHOT as u32) {
                    p.picked = Some(v);
                }
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let k = m.wParam as u32;
                if k == 27 || (k == VK_F4 as u32 && GetKeyState(VK_MENU as i32) < 0) {
                    break Choice::Close;
                }
                if matches!(p.page, Page::Shortcut(_)) {
                    // An active IME reports VK_PROCESSKEY (229); recover the real key from the scan code.
                    let k = if k == 229 {
                        let scan = (m.lParam >> 16) as u32 & 0xff;
                        MapVirtualKeyW(scan, MAPVK_VSC_TO_VK_EX)
                    } else {
                        k
                    };
                    match Key::pressed(k) {
                        Some(v) => {
                            p.picked = Some(v);
                            0
                        }
                        None if k == 13 => 1,
                        None => continue,
                    }
                } else {
                    match k {
                        9 | 37..=40 => {
                            p.tab(
                                k == 37 || k == 38 || (k == 9 && GetKeyState(VK_SHIFT as i32) < 0),
                            );
                            p.hover = 0;
                            0
                        }
                        13 | 32 if p.focus != 0 => p.focus,
                        13 if !matches!(p.page, Page::Remove) => 1,
                        _ => 0,
                    }
                }
            }
            _ => {
                TranslateMessage(&m);
                DispatchMessageW(&m);
                continue;
            }
        };
        if action == 9 || (!tray && action == 2) {
            break Choice::Close;
        }
        if action == 3 {
            if tray && settings::set_startup(!p.startup).is_err() {
                break Choice::Error(tr(
                    "无法更改开机自启设置。",
                    "Could not change startup settings.",
                ));
            }
            p.startup = !p.startup;
        } else if action == 11 {
            if settings::set_flag("Notify", !p.notify).is_err() {
                break Choice::Error(tr(
                    "无法保存截图通知设置。",
                    "Could not save notification settings.",
                ));
            }
            p.notify = !p.notify;
        } else if action == 12 {
            // Hiding takes effect in the main loop, which also explains how to reopen.
            if settings::set_flag("HideTray", !p.hidden).is_err() {
                break Choice::Error(tr(
                    "无法保存托盘图标设置。",
                    "Could not save tray icon settings.",
                ));
            }
            break Choice::Action(12);
        } else if action == 13 {
            if lang::cycle().is_err() {
                break Choice::Error(tr(
                    "无法保存语言设置。",
                    "Could not save the language setting.",
                ));
            }
        } else if action == 7 {
            let all = settings::LIFETIMES;
            let i = all.iter().position(|v| *v == p.lifetime).unwrap_or(0);
            let next = all[(i + 1) % all.len()];
            if settings::set_lifetime(next).is_err() {
                break Choice::Error(tr(
                    "无法保存保留时长设置。",
                    "Could not save the deletion time.",
                ));
            }
            p.lifetime = next;
        } else if action != 0 {
            if matches!(p.page, Page::Shortcut(_)) {
                break p.picked.map_or(Choice::Close, Choice::Key);
            }
            break Choice::Action(if matches!(p.page, Page::Install) && !p.startup {
                6
            } else {
                action
            });
        }
        InvalidateRect(hwnd, null(), 0);
    };
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    DestroyWindow(hwnd);
    result
}

#[test]
fn hidden_tray_header_and_settings() {
    for dpi in [96, 120, 144, 192] {
        let mut panel = Panel {
            page: Page::Tray {
                key: None,
                from_icon: false,
            },
            dpi,
            dark: false,
            startup: false,
            lifetime: 60,
            notify: true,
            hidden: true,
            picked: None,
            hover: 0,
            focus: 0,
            down: 0,
        };
        for (y, id, draggable) in [
            (30, 0, true),
            (87, 1, false),
            (307, 7, false),
            (351, 13, false),
            (395, 8, false),
            (446, 4, false),
        ] {
            let py = panel.px(y);
            panel.down = panel.hit(150, panel.unit(py));
            assert_eq!(panel.down, id);
            assert_eq!(panel.can_drag(py), draggable);
        }
        panel.page = Page::Tray {
            key: None,
            from_icon: true,
        };
        panel.hidden = false;
        panel.down = panel.hit(150, 30);
        assert!(!panel.can_drag(panel.px(30)));
        assert_eq!(panel.hit(150, 351), 13);
        panel.focus = 7;
        panel.tab(false);
        assert_eq!(panel.focus, 13);
    }
}
