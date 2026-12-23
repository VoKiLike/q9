//! All UI Automation calls stay on the worker's MTA thread. Fail closed if
//! a provider can't prove focus, password status, editability or selection.
use q9_desktop::{DEMO, Options, has};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::ClientToScreen,
        System::{Com::*, Ole::*, Threading::*, Variant::*},
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};
pub const OWN: usize = 0x51394B42;
pub fn down(key: i32) -> bool {
    unsafe { GetAsyncKeyState(key) < 0 }
}
pub fn modifier() -> bool {
    [17, 18, 91, 92].into_iter().any(down)
}
pub fn pid(w: HWND) -> u32 {
    let mut id = 0;
    unsafe {
        GetWindowThreadProcessId(w, Some(&mut id));
    }
    id
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub window: isize,
    pub focus: isize,
    pub pid: u32,
}
fn gui(h: HWND) -> Option<GUITHREADINFO> {
    unsafe {
        let t = GetWindowThreadProcessId(h, None);
        if t == 0 {
            return None;
        }
        let mut g = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        GetGUIThreadInfo(t, &mut g).ok()?;
        Some(g)
    }
}
impl Target {
    pub fn switch(self, language: crate::layout::Language) -> bool {
        use crate::layout::Language;
        if !self.current() {
            return false;
        }
        let (source, dest) = match language {
            Language::Russian => (0x0409, 0x0419),
            Language::English => (0x0419, 0x0409),
        };
        unsafe {
            let focus = HWND(self.focus as _);
            let thread = GetWindowThreadProcessId(focus, None);
            if thread == 0 || GetKeyboardLayout(thread).0 as u16 != source {
                return false;
            }
            let mut list = [HKL::default(); 32];
            let count = GetKeyboardLayoutList(Some(&mut list)).max(0) as usize;
            let Some(layout) = list[..count].iter().find(|k| k.0 as u16 == dest) else {
                return false;
            };
            self.current()
                && PostMessageW(
                    Some(focus),
                    WM_INPUTLANGCHANGEREQUEST,
                    WPARAM(0),
                    LPARAM(layout.0 as isize),
                )
                .is_ok()
        }
    }

    pub fn now() -> Option<Self> {
        unsafe {
            let h = GetForegroundWindow();
            if h.0.is_null() {
                return None;
            }
            let f = gui(h)?.hwndFocus;
            let id = pid(h);
            if f.0.is_null() || id == 0 || id == std::process::id() {
                return None;
            }
            #[cfg(feature = "test-input")]
            match std::env::var("Q9_TEST_PID") {
                Ok(v) if v == id.to_string() => {}
                Err(_) if GetWindowLongPtrW(f, GWLP_ID) == DEMO as isize => {}
                _ => return None,
            }
            Some(Self {
                window: h.0 as _,
                focus: f.0 as _,
                pid: id,
            })
        }
    }
    pub fn current(self) -> bool {
        Self::now() == Some(self)
    }
}
#[derive(Debug, Clone)]
pub struct Field {
    pub target: Target,
    pub text: String,
    pub rect: RECT,
    id: Vec<i32>,
    end: bool,
}
fn message(f: HWND, m: u32, n: usize, p: isize) -> Option<i32> {
    let mut out = 0;
    (unsafe {
        SendMessageTimeoutW(
            f,
            m,
            WPARAM(n),
            LPARAM(p),
            SMTO_ABORTIFHUNG,
            60,
            Some(&mut out),
        )
    }
    .0 != 0)
        .then_some(out as i32)
}
fn allowed(t: Target, o: &Options) -> Option<()> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, t.pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let result =
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        result.ok()?;
        let path = String::from_utf16(&buf[..len as usize]).ok()?;
        let name = path.rsplit('\\').next()?.to_lowercase();
        let exe = name.strip_suffix(".exe").unwrap_or(&name);
        if exe == "q9panel" && GetWindowLongPtrW(HWND(t.focus as _), GWLP_ID) != DEMO as isize {
            return None;
        }
        (!has(&o.exclude, &name)
            && !has(&o.exclude, exe)
            && !has(
                "cmd,WindowsTerminal,conhost,powershell,pwsh,mstsc,CredentialUIBroker,LogonUI",
                exe,
            ))
        .then_some(())
    }
}
struct Array(*mut SAFEARRAY);
impl Drop for Array {
    fn drop(&mut self) {
        unsafe {
            let _ = SafeArrayDestroy(self.0);
        }
    }
}
impl Array {
    // Only scalar UIA results (runtime IDs or rectangle coordinates).
    fn values<T: Default + Copy>(&self, kind: VARENUM) -> Option<Vec<T>> {
        unsafe {
            let a = self.0;
            if a.is_null()
                || SafeArrayGetDim(a) != 1
                || SafeArrayGetVartype(a).ok()? != kind
                || SafeArrayGetElemsize(a) as usize != size_of::<T>()
            {
                return None;
            }
            let lo = SafeArrayGetLBound(a, 1).ok()?;
            let hi = SafeArrayGetUBound(a, 1).ok()?;
            if !(0..256).contains(&hi.checked_sub(lo)?) {
                return None;
            }
            (lo..=hi)
                .map(|i| {
                    let mut v = T::default();
                    SafeArrayGetElement(a, &i, (&raw mut v).cast()).ok()?;
                    Some(v)
                })
                .collect()
        }
    }
}
fn explicit_false(v: VARIANT) -> bool {
    unsafe { v.Anonymous.Anonymous.vt == VT_BOOL && v.Anonymous.Anonymous.Anonymous.boolVal.0 == 0 }
}
impl Field {
    pub fn same(&self, b: &Self) -> bool {
        self.target == b.target && self.id == b.id && self.text == b.text && self.end == b.end
    }
    pub fn read(uia: &IUIAutomation, t: Target, o: &Options, mark: usize) -> Option<Self> {
        unsafe {
            if !t.current() {
                return None;
            }
            allowed(t, o)?;
            let f = HWND(t.focus as _);
            let mut name = [0u16; 160];
            let n = GetClassNameW(f, &mut name);
            if n == 0 {
                return None;
            }
            let name = String::from_utf16(&name[..n as usize])
                .ok()?
                .to_ascii_lowercase();
            let edit = name == "edit"
                || name.starts_with("windowsforms10.edit.")
                || name.starts_with("windowsforms10.richedit20w.")
                || matches!(name.as_str(), "richedit20w" | "richedit50w");
            if edit && (GetWindowLongW(f, GWL_STYLE) & 0x820 != 0 || message(f, 0xd2, 0, 0)? != 0) {
                return None;
            }
            let e = uia.GetFocusedElement().ok()?;
            if e.CurrentProcessId().ok()? as u32 != t.pid
                || !explicit_false(
                    e.GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true)
                        .ok()?,
                )
                || !e.CurrentIsEnabled().ok()?.as_bool()
                || !e.CurrentHasKeyboardFocus().ok()?.as_bool()
            {
                return None;
            }
            if ![
                UIA_EditControlTypeId,
                UIA_DocumentControlTypeId,
                UIA_ComboBoxControlTypeId,
            ]
            .contains(&e.CurrentControlType().ok()?)
            {
                return None;
            }
            let id = Array(e.GetRuntimeId().ok()?).values::<i32>(VT_I4)?;
            let mut s = Self {
                target: t,
                id,
                text: String::new(),
                rect: e.CurrentBoundingRectangle().ok()?,
                end: true,
            };
            let mark = mark.clamp(1, 26) as i32;
            if edit {
                let sel = message(f, 0xb0, 0, 0)?;
                let pos = sel & 65535;
                if sel == -1 || pos != ((sel as u32) >> 16) as i32 {
                    return None;
                }
                let line = message(f, 0xc9, pos as _, 0)?;
                let start = message(f, 0xbb, line as _, 0)?;
                let n = pos.checked_sub(start)?;
                if start < 0 || !(1..=512).contains(&n) || message(f, 0xc1, pos as _, 0)? != n {
                    return None;
                }
                let mut buf = [0u16; 513];
                buf[0] = 512;
                let got = message(f, 0xc4, line as _, buf.as_mut_ptr() as _)?;
                // RichEdit also reports the paragraph delimiter on the last line.
                if !(got == n
                    || name.contains("richedit")
                        && got == n + 1
                        && matches!(buf[n as usize], 0 | 10 | 13))
                    || message(f, 0xb0, 0, 0)? != sel
                {
                    return None;
                }
                s.text = String::from_utf16(&buf[..n as usize]).ok()?;
                if name.contains("richedit") {
                    s.rect.right = s.rect.left;
                    return t.current().then_some(s);
                }
                let xy = message(f, 0xd6, start.max(pos - mark) as _, 0)?;
                let mut p = POINT {
                    x: xy as i16 as i32,
                    y: (xy >> 16) as i16 as i32,
                };
                let g = gui(HWND(t.window as _))?;
                let mut q = POINT {
                    x: g.rcCaret.left,
                    y: g.rcCaret.bottom,
                };
                if xy != -1
                    && g.hwndCaret == f
                    && ClientToScreen(f, &mut p).as_bool()
                    && ClientToScreen(f, &mut q).as_bool()
                    && q.x > p.x
                    && q.y > p.y
                {
                    s.rect = RECT {
                        left: p.x,
                        top: p.y,
                        right: q.x,
                        bottom: q.y,
                    }
                } else {
                    s.rect.right = s.rect.left
                }
            } else {
                let p: IUIAutomationTextPattern = e.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
                let doc = p.DocumentRange().ok()?;
                let ranges = p.GetSelection().ok()?;
                if ranges.Length().ok()? != 1 {
                    return None;
                }
                let r = ranges.GetElement(0).ok()?;
                let a = TextPatternRangeEndpoint_Start;
                let b = TextPatternRangeEndpoint_End;
                if r.CompareEndpoints(a, &r, b).ok()? != 0
                    || !explicit_false(r.GetAttributeValue(UIA_IsReadOnlyAttributeId).ok()?)
                {
                    return None;
                }
                s.end = r.CompareEndpoints(b, &doc, b).ok()? == 0;
                let next = r.Clone().ok()?;
                next.MoveEndpointByUnit(b, TextUnit_Character, 1).ok()?;
                if next.CompareEndpoints(b, &doc, b).ok()? > 0 {
                    next.MoveEndpointByRange(b, &doc, b).ok()?
                }
                if !next
                    .GetText(2)
                    .ok()?
                    .to_string()
                    .trim_matches(['\r', '\n', '\0'])
                    .is_empty()
                {
                    return None;
                }
                let left = r.Clone().ok()?;
                left.MoveEndpointByUnit(a, TextUnit_Character, -256).ok()?;
                if left.CompareEndpoints(a, &doc, a).ok()? < 0 {
                    left.MoveEndpointByRange(a, &doc, a).ok()?
                }
                let text = left.GetText(513).ok()?;
                if text.len() > 512 {
                    return None;
                }
                s.text = String::from_utf16(&text).ok()?.replace('\u{a0}', " ");
                r.MoveEndpointByUnit(a, TextUnit_Character, -mark).ok()?;
                s.rect.right = s.rect.left;
                if let Ok(arr) = r.GetBoundingRectangles()
                    && let Some(v) = Array(arr).values::<f64>(VT_R8)
                    && let Some(r) = v.as_chunks::<4>().0.last()
                {
                    s.rect = RECT {
                        left: r[0] as _,
                        top: r[1] as _,
                        right: (r[0] + r[2]) as _,
                        bottom: (r[1] + r[3]) as _,
                    }
                }
            }
            (!s.text.is_empty() && t.current()).then_some(s)
        }
    }
    pub fn replace(&self, from: &str, to: &str) -> bool {
        if !self.text.ends_with(from)
            || from.encode_utf16().count() > 26
            || to.encode_utf16().count() > 26
        {
            return false;
        }
        let common = from
            .chars()
            .zip(to.chars())
            .take_while(|(a, b)| a == b)
            .count();
        let mut keys = vec![];
        for scan in std::iter::repeat_n(None, from.chars().count() - common)
            .chain(to.chars().skip(common).map(Some))
        {
            for up in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
                let key = if let Some(ch) = scan {
                    KEYBDINPUT {
                        wScan: ch as u16,
                        dwFlags: KEYEVENTF_UNICODE | up,
                        ..Default::default()
                    }
                } else {
                    KEYBDINPUT {
                        wVk: VK_BACK,
                        dwFlags: up,
                        ..Default::default()
                    }
                };
                keys.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            dwExtraInfo: OWN,
                            ..key
                        },
                    },
                });
            }
        }
        !keys.is_empty()
            && !modifier()
            && !down(16)
            && self.target.current()
            && unsafe { SendInput(&keys, size_of::<INPUT>() as i32) } as usize == keys.len()
    }
}
