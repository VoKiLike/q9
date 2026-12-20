//! Windows EDIT controls keep native IME, selections, undo, clipboard and
//! accessibility. Their position follows GPUI layout and the scroll mask.
use gpui::{Bounds, IntoElement, Pixels, Styled, Window, canvas, px};
use q9_desktop::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};
pub fn hwnd(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window).unwrap().as_raw() {
        RawWindowHandle::Win32(w) => HWND(w.hwnd.get() as _),
        _ => unreachable!(),
    }
}
#[derive(Default)]
struct Editor {
    child: HWND,
    kind: usize,
    brush: HBRUSH,
    font: HFONT,
    dark: bool,
    face: String,
    scale: f32,
    last: [i32; 6],
}
thread_local! {static EDIT:RefCell<Editor>=RefCell::new(Editor::default());}
fn value(h: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(h).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let used = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..used.max(0) as usize])
    }
}
unsafe extern "system" fn parent(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if m == WM_CTLCOLOREDIT {
            let dc = HDC(w.0 as _);
            if let Some(b) = EDIT.with(|e| {
                e.try_borrow().ok().map(|e| {
                    let bg = if e.dark { 0x191919 } else { 0xececec };
                    SetTextColor(dc, COLORREF(if e.dark { 0xf4f4f4 } else { 0x151515 }));
                    SetBkColor(dc, COLORREF(bg));
                    e.brush
                })
            }) {
                return LRESULT(b.0 as _);
            }
        }
        if m == WM_COMMAND && w.0 >> 16 == 0x300 {
            let child = HWND(l.0 as _);
            let id = w.0 & 65535;
            if id == DEMO + 1 || id == DEMO + 2 {
                let s = value(child);
                if Options::change(|o| {
                    if id == DEMO + 1 {
                        o.words = s
                    } else {
                        o.exclude = s
                    }
                })
                .is_err()
                {
                    alert("Не удалось сохранить список. Проверьте доступ к папке настроек.")
                }
            }
        }
        DefSubclassProc(h, m, w, l)
    }
}
unsafe extern "system" fn edit(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if m == WM_CHAR && w.0 == 13 {
            let _ = SetWindowTextW(h, w!(""));
            return LRESULT(0);
        }
        let ret = DefSubclassProc(h, m, w, l);
        if m == WM_PAINT && GetWindowTextLengthW(h) == 0 {
            let dc = GetDC(Some(h));
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            EDIT.with(|e| {
                if let Ok(e) = e.try_borrow() {
                    let old = SelectObject(dc, e.font.into());
                    SetBkMode(dc, TRANSPARENT);
                    SetTextColor(dc, COLORREF(if e.dark { 0xb6b6b6 } else { 0x555555 }));
                    DrawTextW(
                        dc,
                        &mut "Напишите «превет» и пробел"
                            .encode_utf16()
                            .collect::<Vec<_>>(),
                        &mut r,
                        DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );
                    SelectObject(dc, old);
                }
            });
            ReleaseDC(Some(h), dc);
        }
        ret
    }
}
pub fn init(h: HWND) {
    unsafe {
        let _ = SetWindowSubclass(h, Some(parent), 1, 0);
        SetWindowLongW(
            h,
            GWL_STYLE,
            GetWindowLongW(h, GWL_STYLE) | WS_CLIPCHILDREN.0 as i32,
        );
        for name in ["Unbounded-400.ttf", "q9slavonic.ttf", "pressstart2p.ttf"] {
            AddFontResourceExW(
                &HSTRING::from(root().join("fonts").join(name).as_path()),
                FR_PRIVATE,
                None,
            );
        }
    }
}
pub fn clear() {
    let old = EDIT.take();
    unsafe {
        if !old.child.0.is_null() {
            let _ = DestroyWindow(old.child);
            let _ = DeleteObject(old.font.into());
            let _ = DeleteObject(old.brush.into());
        }
    }
}
pub fn area(kind: usize, o: &Options, height: f32) -> impl IntoElement {
    let o = o.clone();
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let mask = window.content_mask().bounds;
            position(
                hwnd(window),
                kind,
                &o,
                b,
                b.intersect(&mask),
                window.scale_factor(),
            )
        },
    )
    .w_full()
    .h(px(height))
    .flex_none()
}
fn position(
    h: HWND,
    kind: usize,
    o: &Options,
    b: Bounds<Pixels>,
    clip: Bounds<Pixels>,
    scale: f32,
) {
    unsafe {
        let dark = o.dark();
        if EDIT.with_borrow(|e| !e.child.0.is_null() && e.kind != kind) {
            clear()
        }
        let mut e = EDIT.take();
        let fresh = e.child.0.is_null();
        if fresh {
            let style = if kind == 0 {
                ES_AUTOHSCROLL
            } else {
                ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL | WS_VSCROLL.0 as i32
            };
            let initial = match kind {
                1 => o.words.as_str(),
                2 => &o.exclude,
                _ => "",
            }
            .replace("\r\n", "\n")
            .replace('\n', "\r\n");
            let Ok(c) = CreateWindowExW(
                WS_EX_LAYERED,
                w!("EDIT"),
                &HSTRING::from(initial),
                WS_CHILD | WS_TABSTOP | WINDOW_STYLE(style as u32),
                0,
                0,
                1,
                1,
                Some(h),
                Some(HMENU((DEMO + kind) as _)),
                None,
                None,
            ) else {
                return;
            };
            let _ = SetLayeredWindowAttributes(c, COLORREF(0), 255, LWA_ALPHA);
            e.child = c;
            e.kind = kind;
            SendMessageW(
                c,
                0xc5,
                Some(WPARAM(if kind == 0 { 512 } else { 1_000_000 })),
                None,
            );
            if kind == 0 {
                let _ = SetWindowSubclass(c, Some(edit), 2, 0);
            }
        }
        let child = e.child;
        let changed = fresh || e.dark != dark || e.face != o.typeface || e.scale != scale;
        if changed {
            let old = e.font;
            if !fresh {
                let _ = DeleteObject(e.brush.into());
            }
            e.brush = CreateSolidBrush(COLORREF(if dark { 0x191919 } else { 0xececec }));
            e.font = CreateFontW(
                -(o.size(if kind == 0 { 20. } else { 14. }) * scale).round() as i32,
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
            );
            e.face = o.typeface.clone();
            e.dark = dark;
            e.scale = scale;
            SendMessageW(child, WM_SETFONT, Some(WPARAM(e.font.0 as _)), None);
            if !fresh {
                let _ = DeleteObject(old.into());
            }
        }
        let [x, y, w, ht, start, end] = [
            b.origin.x,
            b.origin.y,
            b.size.width,
            b.size.height,
            clip.top() - b.top(),
            clip.bottom() - b.top(),
        ]
        .map(|n| (f32::from(n) * scale).round() as i32);
        let last = [x, y, w, ht, start, end];
        let moved = last != e.last;
        e.last = last;
        EDIT.set(e);
        if moved || changed {
            if end <= start {
                let _ = ShowWindow(child, SW_HIDE);
                return;
            }
            let r = CreateRectRgn(0, start, w, end);
            if SetWindowRgn(child, Some(r), false) == 0 {
                let _ = DeleteObject(r.into());
            }
            let _ = SetWindowPos(
                child,
                Some(HWND_TOP),
                x,
                y,
                w,
                ht,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = InvalidateRect(Some(child), None, true);
        }
    }
}
