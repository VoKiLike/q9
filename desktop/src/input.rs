use crate::{analysis::*, fields::*, surfaces};
use q9_desktop::*;
use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::*,
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::Com::*,
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::*,
};
pub const READY: u32 = WM_APP + 20;
pub const CLEAR: u32 = WM_APP + 21;
pub const CONFIRM: u32 = WM_APP + 22;
static SERIAL: AtomicU64 = AtomicU64::new(0);
fn serial() -> u64 {
    SERIAL.load(Ordering::Acquire)
}
struct Job {
    id: u64,
    target: Target,
    options: Arc<Options>,
    when: Instant,
    boundary: bool,
    manual: bool,
    action: Option<(Field, Edit, bool)>,
}
struct ResultItem {
    id: u64,
    field: Field,
    decision: Decision,
    when: Instant,
}
enum Decision {
    Warn(&'static str),
    Suggest(Edit),
    Apply(Edit, bool),
}
struct Armed {
    field: Field,
    expires: Instant,
    warning: Option<&'static str>,
    offer: Option<Edit>,
    undo: Option<Edit>,
    held: Option<Instant>,
}
struct State {
    worker: std::thread::Thread,
    tx: Sender<Job>,
    rx: Receiver<ResultItem>,
    options: Arc<Options>,
    armed: Option<Armed>,
    shift_down: Option<(Target, Instant)>,
    tap: Option<(Target, Instant)>,
    enter: bool,
    pending: bool,
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
fn access<T: Default>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| {
        s.try_borrow_mut()
            .ok()
            .and_then(|mut s| s.as_mut().map(f))
            .unwrap_or_default()
    })
}
fn cancel(s: &mut State) {
    SERIAL.fetch_add(1, Ordering::AcqRel);
    if s.pending {
        s.worker.unpark()
    }
    s.pending = false;
    if s.armed.take().is_some() {
        post(CLEAR)
    }
}
fn key(s: &mut State, k: i32) -> bool {
    if (k == 32 || k == 81) && down(17) && down(18) {
        if !down(k) {
            post(if k == 32 { TOGGLE } else { QUIT })
        }
        return true;
    }
    let o = &s.options;
    if !o.active || !(o.guard || o.fix || o.complete || o.layout_mode > 0) {
        return false;
    }
    if matches!(k, 16 | 160 | 161) {
        return false;
    }
    if modifier() || matches!(k, 17 | 18 | 162..=165) {
        cancel(s);
        return false;
    }
    let Some(t) = Target::now() else {
        cancel(s);
        return false;
    };
    let now = Instant::now();
    let mut action = None;
    if let Some(a) = &mut s.armed
        && a.field.target == t
        && now < a.expires
        && !down(16)
    {
        match k {
            27 if a.warning.is_none() || a.held.is_some() => {
                cancel(s);
                return true;
            }
            9 if a.offer.is_some() => {
                action = Some((a.field.clone(), a.offer.take().unwrap(), false))
            }
            8 if a.undo.is_some() => action = Some((a.field.clone(), a.undo.take().unwrap(), true)),
            13 if a.warning.is_some() => {
                if s.enter {
                    return true;
                }
                s.enter = true;
                if a.held.is_some_and(|x| now < x) {
                    cancel(s);
                    return false;
                }
                a.held = Some(now + Duration::from_secs(3));
                a.expires = now + Duration::from_secs(30);
                post(CONFIRM);
                return true;
            }
            _ => {}
        }
    }
    cancel(s);
    let consumed = action.is_some();
    if consumed || matches!(k,8|32|48..=90|96..=111|186..=226|231) {
        let job = Job {
            id: serial(),
            target: t,
            when: now,
            options: s.options.clone(),
            boundary: matches!(k, 32 | 186..=191 | 49 | 54 | 55 | 231),
            manual: false,
            action,
        };
        s.pending = s.tx.send(job).is_ok();
    }
    consumed
}
// Observe unmodified Shift taps without swallowing the OS modifier.
fn shift(s: &mut State, up: bool) {
    if !s.options.active || !s.options.double_shift || s.options.layout_mode == 0 || modifier() {
        s.tap = None;
        s.shift_down = None;
        return;
    }
    let Some(target) = Target::now() else {
        s.tap = None;
        s.shift_down = None;
        return;
    };
    let now = Instant::now();
    if !up {
        s.shift_down.get_or_insert((target, now));
    } else if let Some((old, start)) = s.shift_down.take()
        && old == target
        && start.elapsed() < Duration::from_millis(330)
    {
        if s.tap
            .take()
            .is_some_and(|(t, time)| t == target && time.elapsed() < Duration::from_millis(400))
        {
            let action = s.armed.as_ref().and_then(|a| {
                a.undo
                    .clone()
                    .filter(|e| e.layout.is_some())
                    .map(|e| (a.field.clone(), e, true))
            });
            cancel(s);
            s.pending =
                s.tx.send(Job {
                    id: serial(),
                    target,
                    options: s.options.clone(),
                    when: now,
                    boundary: true,
                    manual: true,
                    action,
                })
                .is_ok();
        } else {
            s.tap = Some((target, now))
        }
    } else {
        s.tap = None
    }
}
unsafe extern "system" fn keyboard(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 {
            let event = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if event.dwExtraInfo != OWN
                && access(|s| {
                    let k = event.vkCode as i32;
                    let up = event.flags.contains(LLKHF_UP);
                    let trusted = !event.flags.contains(LLKHF_INJECTED)
                        || (cfg!(feature = "test-input") && event.dwExtraInfo == 0x395451);
                    if trusted && matches!(k, 16 | 160 | 161) {
                        shift(s, up);
                        return false;
                    }
                    if !up {
                        s.shift_down = None;
                        s.tap = None;
                    }
                    if up {
                        if k == 13 {
                            s.enter = false
                        }
                        return false;
                    }
                    if !trusted {
                        cancel(s);
                        return false;
                    }
                    key(s, k)
                })
            {
                return LRESULT(1);
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 && w.0 as u32 != WM_MOUSEMOVE {
            access(|s| {
                s.tap = None;
                s.shift_down = None;
                if s.pending || s.armed.is_some() {
                    cancel(s)
                }
            })
        }
        CallNextHookEx(None, code, w, l)
    }
}
fn run(uia: &IUIAutomation, e: &mut rusklm_core::Engine, j: Job) -> Option<ResultItem> {
    let o = &j.options;
    let d = if j.action.is_some() {
        0
    } else if j.boundary {
        10
    } else if o.guard {
        18
    } else {
        o.delay
    };
    // Do not let an old completion delay the next boundary or a warning.
    let wait = |ms| {
        let delay = Duration::from_millis(ms);
        while serial() == j.id {
            let left = delay.saturating_sub(j.when.elapsed());
            if left.is_zero() {
                return true;
            }
            std::thread::park_timeout(left);
        }
        false
    };
    if j.id != serial() || !wait(d) {
        return None;
    }
    let mut f = Field::read(uia, j.target, o, 0)?;
    let (a, apply, undo) = if let Some((old, a, undo)) = j.action {
        if !old.same(&f) {
            return None;
        }
        (a, true, undo)
    } else {
        if let Some(label) = danger(&f.text, o) {
            f.text.clear();
            return Some(ResultItem {
                id: j.id,
                field: f,
                decision: Decision::Warn(label),
                when: j.when,
            });
        }
        if !j.boundary && o.delay > d && !wait(o.delay) {
            return None;
        }
        let a = if j.manual {
            crate::layout::detect(&e.dict, &f.text, o, true)?
        } else {
            analyze(e, &f.text, o, j.boundary)?
        };
        let auto = a.auto;
        (a, auto, false)
    };
    for _ in 0..12 {
        if !apply || !down(16) || serial() != j.id {
            break;
        }
        std::thread::sleep(Duration::from_millis(10))
    }
    if j.id != serial() {
        return None;
    }
    let check = Field::read(uia, j.target, o, a.from.chars().count())?;
    if !f.same(&check) || j.id != serial() {
        return None;
    }
    Some(ResultItem {
        id: j.id,
        field: check,
        when: j.when,
        decision: if apply {
            Decision::Apply(a, undo)
        } else {
            Decision::Suggest(a)
        },
    })
}
pub fn init(i: HINSTANCE, options: Options, engine: rusklm_core::Engine) -> Result<(HHOOK, HHOOK)> {
    let (tx, worker) = channel::<Job>();
    let (reply, rx) = channel();
    let (start, wait) = sync_channel(1);
    let handle = std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let mut engine = engine;
        if let Ok(uia) =
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        {
            let _ = start.send(());
            while let Ok(j) = worker.recv() {
                if let Some(v) = run(&uia, &mut engine, j) {
                    if reply.send(v).is_err() {
                        break;
                    }
                    post(READY)
                }
            }
        }
        CoUninitialize()
    });
    wait.recv_timeout(Duration::from_secs(6))
        .map_err(|_| Error::from(E_FAIL))?;
    STATE.set(Some(State {
        worker: handle.thread().clone(),
        tx,
        rx,
        options: Arc::new(options),
        armed: None,
        shift_down: None,
        tap: None,
        enter: false,
        pending: false,
    }));
    unsafe {
        Ok((
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), Some(i), 0)?,
            SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), Some(i), 0)?,
        ))
    }
}
pub fn reload(o: &Options) {
    access(|s| {
        cancel(s);
        s.options = Arc::new(o.clone())
    })
}
pub fn event(h: HWND, msg: u32) {
    access(|s| unsafe {
        let now = Instant::now();
        if msg == READY
            && let Ok(v) = s.rx.try_recv()
            && v.id == serial()
            && v.field.target.current()
        {
            s.pending = false;
            let mut a = Armed {
                field: v.field,
                expires: now + Duration::from_secs(6),
                warning: None,
                offer: None,
                undo: None,
                held: None,
            };
            match v.decision {
                Decision::Warn(label) => {
                    a.warning = Some(label);
                    a.expires = now + Duration::from_secs(30)
                }
                Decision::Suggest(e) => {
                    surfaces::show(
                        &a.field,
                        &s.options,
                        e.to.trim_end(),
                        "Tab",
                        s.options.underline && e.correction,
                    );
                    a.offer = Some(e)
                }
                Decision::Apply(e, undo) => {
                    if v.when.elapsed() > Duration::from_millis(350)
                        || !a.field.replace(&e.from, &e.to)
                    {
                        return;
                    }
                    let switched = e
                        .layout
                        .filter(|&lang| s.options.layout_switch && a.field.target.switch(lang));
                    if undo {
                        return;
                    }
                    if e.layout.is_some() && s.options.layout_sound {
                        chime()
                    }
                    let n = a.field.text.len() - e.from.len();
                    a.field.text.truncate(n);
                    a.field.text.push_str(&e.to);
                    a.expires = now + Duration::from_millis(1500);
                    surfaces::show(&a.field, &s.options, e.to.trim_end(), "Backspace", false);
                    a.undo = Some(Edit {
                        from: e.to,
                        to: e.from,
                        auto: false,
                        correction: false,
                        layout: switched.map(|lang| lang.opposite()),
                    })
                }
            }
            s.armed = Some(a);
            SetTimer(Some(h), 1, 100, None);
        }
        if let Some(a) = &mut s.armed {
            if !a.field.target.current() || a.expires < now {
                cancel(s)
            } else if a.held.is_some_and(|t| t < now) {
                a.held = None;
                surfaces::hide()
            } else if msg == CONFIRM
                && let Some(label) = a.warning
            {
                surfaces::show(&a.field, &s.options, label, "Enter ещё раз", false)
            }
        } else {
            surfaces::hide();
            let _ = KillTimer(Some(h), 1);
        }
    })
}
