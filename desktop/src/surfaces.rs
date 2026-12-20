//! Small native surfaces live with the hook. GPUI is only loaded by Q9Panel.
use q9_desktop::*;
use std::cell::RefCell;
use windows::Win32::{
    System::Registry::*,
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        Controls::MARGINS,
    },
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};
fn backdrop(h: HWND, dark: bool) -> bool {
    unsafe {
        let mut contrast = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as _,
            ..Default::default()
        };
        let mut transparency = 1u32;
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut transparency).cast()),
            Some(&mut 4),
        );
        let allowed = transparency != 0
            && GetSystemMetrics(SM_REMOTESESSION) == 0
            && SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                contrast.cbSize,
                Some((&raw mut contrast).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_ok()
            && !contrast.dwFlags.contains(HCF_HIGHCONTRASTON);
        let set =
            |id, v: i32| DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(id), (&raw const v).cast(), 4);
        let _ = set(20, dark as i32);
        let _ = set(33, 2);
        let _ = set(34, -2);
        let ok = allowed
            && set(38, 3).is_ok()
            && DwmExtendFrameIntoClientArea(
                h,
                &MARGINS {
                    cxLeftWidth: -1,
                    cxRightWidth: -1,
                    cyTopHeight: -1,
                    cyBottomHeight: -1,
                },
            )
            .is_ok();
        if !ok {
            let _ = set(38, 1);
            let _ = DwmExtendFrameIntoClientArea(h, &MARGINS::default());
        }
        ok
    }
}

#[derive(Default)]
struct Surface {
    menu: HWND,
    bubble: HWND,
    line: HWND,
    options: Options,
    label: String,
    key: String,
    scale: f32,
    hover: i32,
    glass: bool,
}
thread_local! {static UI:RefCell<Surface>=RefCell::new(Surface::default());}
fn work(p: POINT) -> RECT {
    unsafe {
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
        mi.rcWork
    }
}
fn brush(dc: HDC, r: RECT, color: u32) {
    unsafe {
        let b = CreateSolidBrush(COLORREF(color));
        FillRect(dc, &r, b);
        let _ = DeleteObject(b.into());
    }
}
pub fn load_fonts() {
    for name in ["Unbounded-400.ttf", "q9slavonic.ttf", "pressstart2p.ttf"] {
        unsafe {
            AddFontResourceExW(
                &HSTRING::from(root().join("fonts").join(name).as_path()),
                FR_PRIVATE,
                None,
            );
        }
    }
}
pub fn font(o: &Options, sz: f32, scale: f32) -> HFONT {
    unsafe {
        CreateFontW(
            -(o.size(sz) * scale).round() as i32,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            &HSTRING::from(o.font()),
        )
    }
}
fn text(dc: HDC, f: HFONT, value: &str, rect: Option<RECT>) -> i32 {
    unsafe {
        let mut s: Vec<_> = value.encode_utf16().collect();
        let old = SelectObject(dc, f.into());
        let mut sz = SIZE::default();
        if let Some(mut r) = rect {
            DrawTextW(
                dc,
                &mut s,
                &mut r,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        } else {
            let _ = GetTextExtentPoint32W(dc, &s, &mut sz);
        }
        SelectObject(dc, old);
        let _ = DeleteObject(f.into());
        sz.cx
    }
}
impl Surface {
    fn n(&self, n: i32) -> i32 {
        (n as f32 * self.scale).round() as i32
    }
    fn width(&self, h: HWND, t: &str, size: f32) -> i32 {
        unsafe {
            let dc = GetDC(Some(h));
            let n = text(dc, font(&self.options, size, self.scale), t, None);
            ReleaseDC(Some(h), dc);
            n
        }
    }
    fn paint(&self, h: HWND, dc: HDC) {
        unsafe {
            if !self.glass || h == self.line {
                self.draw(h, dc);
                return;
            }
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let (w, b) = (r.right, r.bottom);
            if !(1..=8192).contains(&w) || !(1..=2048).contains(&b) {
                return;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as _,
                    biWidth: w,
                    biHeight: -b,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut ptr, None, 0)
            else {
                self.draw(h, dc);
                return;
            };
            let mem = CreateCompatibleDC(Some(dc));
            let old = SelectObject(mem, bitmap.into());
            self.draw(h, mem);
            let _ = GdiFlush();
            // GDI writes RGB. Keep lettering opaque and premultiply only the glass tint.
            let bg = if self.options.dark() {
                0x222222
            } else {
                0xfafafa
            };
            for v in std::slice::from_raw_parts_mut(ptr.cast::<u32>(), (w * b) as usize) {
                *v = if *v & 0xffffff == bg {
                    0xb0000000 | (((bg & 255) * 176 / 255) * 0x10101)
                } else {
                    *v | 0xff000000
                }
            }
            let _ = BitBlt(dc, 0, 0, w, b, Some(mem), 0, 0, SRCCOPY);
            SelectObject(mem, old);
            let _ = DeleteDC(mem);
            let _ = DeleteObject(bitmap.into());
        }
    }
    fn draw(&self, h: HWND, dc: HDC) {
        unsafe {
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            if self.line == h {
                brush(dc, r, 0x3c7ae8);
                return;
            }
            let o = &self.options;
            let dark = o.dark();
            let (bg, fg, raised, edge) = if dark {
                (0x222222, 0xf6f6f6, 0x383838, 0x535353)
            } else {
                (0xfafafa, 0x141414, 0xe5e5e5, 0xbcbcbc)
            };
            brush(dc, r, edge);
            brush(
                dc,
                RECT {
                    left: 1,
                    top: 1,
                    right: r.right - 1,
                    bottom: r.bottom - 1,
                },
                bg,
            );
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(fg));
            if h == self.menu {
                for (i, name) in [
                    "Открыть Q9",
                    if o.active {
                        "Пауза"
                    } else {
                        "Продолжить"
                    },
                    "Выйти",
                ]
                .into_iter()
                .enumerate()
                {
                    let top = self.n(5 + 28 * i as i32);
                    let mut row = RECT {
                        left: self.n(5),
                        right: r.right - self.n(5),
                        top,
                        bottom: top + self.n(28),
                    };
                    if i as i32 == self.hover {
                        brush(dc, row, raised)
                    }
                    row.left = self.n(13);
                    let icon = CreateFontW(
                        -self.n(12),
                        0,
                        0,
                        0,
                        400,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        ANTIALIASED_QUALITY,
                        0,
                        w!("Segoe MDL2 Assets"),
                    );
                    text(
                        dc,
                        icon,
                        [
                            "\u{e8a7}",
                            if o.active { "\u{e769}" } else { "\u{e768}" },
                            "\u{e8bb}",
                        ][i],
                        Some(row),
                    );
                    row.left = self.n(34);
                    text(dc, font(o, 12., self.scale), name, Some(row));
                }
            } else {
                let left = r.right - self.n(21) - self.width(h, &self.key, 11.);
                let badge = RECT {
                    left,
                    top: self.n(6),
                    right: r.right - self.n(8),
                    bottom: r.bottom - self.n(6),
                };
                brush(dc, badge, raised);
                text(
                    dc,
                    font(o, 11., self.scale),
                    &self.key,
                    Some(RECT {
                        left: left + self.n(6),
                        ..badge
                    }),
                );
                text(
                    dc,
                    font(o, 13., self.scale),
                    &self.label,
                    Some(RECT {
                        left: self.n(10),
                        right: left - self.n(6),
                        ..r
                    }),
                );
            }
        }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                UI.with_borrow(|u| u.paint(h, dc));
                let _ = EndPaint(h, &p);
            }
            WM_KILLFOCUS | WM_CANCELMODE => {
                let _ = ShowWindow(h, SW_HIDE);
            }
            WM_KEYDOWN if w.0 == 27 => {
                let _ = ShowWindow(h, SW_HIDE);
            }
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                let i =
                    UI.with_borrow(|s| ((l.0 >> 16) as f32 / s.scale - 5.).div_euclid(28.) as i32);
                if m == WM_MOUSEMOVE {
                    UI.with_borrow_mut(|s| {
                        if s.hover != i {
                            s.hover = i;
                            let _ = InvalidateRect(Some(h), None, false);
                        }
                    })
                } else {
                    let _ = ShowWindow(h, SW_HIDE);
                    if let Some(&cmd) = [OPEN, TOGGLE, QUIT].get(i as usize) {
                        post(cmd)
                    }
                }
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
pub fn init(instance: HINSTANCE) -> Result<()> {
    unsafe {
        load_fonts();
        let class = w!("Q9.Surface");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let create = |extra| {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | extra,
                class,
                w!("Q9"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance),
                None,
            )
        };
        let menu = create(WINDOW_EX_STYLE(0))?;
        let bubble = create(WS_EX_NOACTIVATE | WS_EX_TRANSPARENT)?;
        let line = create(WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED)?;
        SetLayeredWindowAttributes(line, COLORREF(0), 255, LWA_ALPHA)?;
        UI.set(Surface {
            menu,
            bubble,
            line,
            ..Default::default()
        });
        Ok(())
    }
}
fn place(h: HWND, x: i32, y: i32, w: i32, height: i32, corner: i32) {
    unsafe {
        if corner > 0 {
            let glass = backdrop(h, UI.with_borrow(|s| s.options.dark()));
            UI.with_borrow_mut(|s| s.glass = glass);
            if glass {
                SetWindowRgn(h, None, true);
            } else {
                let r = CreateRoundRectRgn(0, 0, w + 1, height + 1, corner, corner);
                if SetWindowRgn(h, Some(r), true) == 0 {
                    let _ = DeleteObject(r.into());
                }
            }
        }
        let _ = SetWindowPos(
            h,
            Some(HWND_TOPMOST),
            x,
            y,
            w,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(Some(h), None, false);
    }
}
pub fn menu(o: &Options) {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let area = work(p);
        let mut dpi = 96;
        let _ = GetDpiForMonitor(
            MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST),
            MDT_EFFECTIVE_DPI,
            &mut dpi,
            &mut 96,
        );
        let (h, w, b, c) = UI.with_borrow_mut(|s| {
            s.options = o.clone();
            s.hover = -1;
            s.scale = dpi as f32 / 96.;
            (s.menu, s.n(158), s.n(94), s.n(15))
        });
        let x = (p.x - w / 2).min(area.right - w - 4).max(area.left + 4);
        let y = (p.y - b - 8).min(area.bottom - b - 4).max(area.top + 4);
        place(h, x, y, w, b, c);
        let _ = SetForegroundWindow(h);
    }
}
pub fn hide() {
    unsafe {
        let (a, b) = UI.with_borrow(|s| (s.line, s.bubble));
        let _ = ShowWindow(a, SW_HIDE);
        let _ = ShowWindow(b, SW_HIDE);
    }
}
pub fn show(f: &crate::fields::Field, o: &Options, label: &str, key: &str, mark: bool) {
    unsafe {
        let mut r = f.rect;
        let exact = (1..1500).contains(&r.right.saturating_sub(r.left))
            && (1..140).contains(&r.bottom.saturating_sub(r.top));
        if !exact {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            r = RECT {
                left: p.x,
                right: p.x,
                top: p.y,
                bottom: p.y + 16,
            };
        }
        let a = work(POINT {
            x: r.left,
            y: r.bottom,
        });
        let scale = GetDpiForWindow(HWND(f.target.window as _)).max(96) as f32 / 96.;
        let (h, w, b, c, line) = UI.with_borrow_mut(|s| {
            s.options = o.clone();
            s.label = label.into();
            s.key = key.into();
            s.scale = scale;
            (
                s.bubble,
                (s.width(s.bubble, label, 13.) + s.width(s.bubble, key, 11.) + s.n(44))
                    .min(a.right - a.left - 8),
                s.n(30),
                s.n(14),
                s.line,
            )
        });
        let mut x = r.left.min(a.right - w - 4).max(a.left + 4);
        let mut y = if r.bottom + b + 7 > a.bottom {
            (r.top - b - 7).max(a.top)
        } else {
            r.bottom + 7
        };
        // In the sandbox keep the hotkey instructions below the input visible.
        let focus = HWND(f.target.focus as _);
        let mut area = RECT::default();
        if GetWindowLongPtrW(focus, GWLP_ID) == DEMO as isize
            && GetWindowRect(focus, &mut area).is_ok()
            && crate::panel_window() == Some(HWND(f.target.window as _))
        {
            x = (area.right - w - (38. * scale) as i32).max(area.left);
            y = (area.top - b - (7. * scale) as i32).max(a.top);
        }
        place(h, x, y, w, b, c);
        if exact && mark {
            place(
                line,
                r.left,
                r.bottom,
                r.right - r.left,
                (2. * scale).ceil() as _,
                0,
            )
        }
    }
}
pub fn tray(h: HWND, active: bool, action: NOTIFY_ICON_MESSAGE) -> Result<()> {
    unsafe {
        let icon = LoadIconW(
            Some(windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?.into()),
            PCWSTR(1 as _),
        )?;
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as _,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: TRAY,
            hIcon: icon,
            ..Default::default()
        };
        let tip = if active {
            "Q9 · Работает"
        } else {
            "Q9 · На паузе"
        };
        for (p, u) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
            *p = u
        }
        Shell_NotifyIconW(action, &data).ok()
    }
}
