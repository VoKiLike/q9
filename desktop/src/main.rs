#![windows_subsystem = "windows"]
mod analysis;
mod fields;
mod input;
mod layout;
mod surfaces;
mod weights;
use q9_desktop::*;
use std::{
    cell::RefCell,
    process::{Child, Command},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use windows::{
    Win32::{
        Foundation::*,
        System::{LibraryLoader::*, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};
static STATUS: AtomicUsize = AtomicUsize::new(0);
static READY_PACKAGE: Mutex<Option<update::Package>> = Mutex::new(None);
thread_local! {static PANEL:RefCell<Option<Child>>=const{RefCell::new(None)};}
fn panel_window() -> Option<HWND> {
    unsafe {
        let h = FindWindowW(None, w!("Q9 · QBiX Team")).ok()?;
        (PANEL.with_borrow(|p| p.as_ref().map(Child::id)) == Some(fields::pid(h))).then_some(h)
    }
}
fn open_panel() {
    if let Some(h) = panel_window() {
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
        return;
    }
    PANEL.with_borrow_mut(|p| {
        if p.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))) {
            return;
        }
        match Command::new(root().join("Q9Panel.exe")).spawn() {
            Ok(c) => *p = Some(c),
            Err(e) => alert(&format!("Не удалось открыть настройки. {e}")),
        }
    })
}
fn check() {
    if STATUS
        .try_update(Ordering::AcqRel, Ordering::Acquire, |v| {
            if matches!(v, 1 | 5) { None } else { Some(1) }
        })
        .is_err()
    {
        return;
    }
    std::thread::spawn(|| {
        let state = match update::latest() {
            Ok(None) => 2,
            Err(_) => 4,
            Ok(Some(pkg)) => {
                if pkg.download().is_ok() {
                    *READY_PACKAGE.lock().unwrap() = Some(pkg);
                    3
                } else {
                    4
                }
            }
        };
        STATUS.store(state, Ordering::Release);
    });
}
fn install() {
    if STATUS
        .compare_exchange(3, 5, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    std::thread::spawn(|| {
        let Some(pkg) = READY_PACKAGE.lock().unwrap().clone() else {
            STATUS.store(4, Ordering::Release);
            return;
        };
        let msg = if update::installed() {
            "Q9 закроется и запустится снова. Настройки и личный словарь сохранятся."
        } else {
            "Откроется установщик. Переносная копия останется в своей папке."
        };
        if unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(format!("Установить Q9 {}?\n\n{msg}", pkg.version)),
                w!("Обновление Q9"),
                MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND,
            )
        } != IDYES
        {
            STATUS.store(3, Ordering::Release);
            return;
        }
        if pkg.launch(true).is_ok() {
            post(QUIT)
        } else {
            STATUS.store(4, Ordering::Release);
            alert("Не удалось проверить и запустить пакет. Повторите проверку обновлений.")
        }
    });
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            OPEN => open_panel(),
            QUIT | WM_CLOSE => {
                if let Some(p) = panel_window() {
                    let _ = PostMessageW(Some(p), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                if m == QUIT
                    && STATUS.load(Ordering::Acquire) == 3
                    && Options::read().is_ok_and(|o| o.auto_update && o.install_on_exit)
                    && update::installed()
                    && let Some(pkg) = READY_PACKAGE.lock().unwrap().take()
                    && pkg.launch(false).is_err()
                {
                    alert("Обновление не запущено. Действующая версия Q9 сохранена.")
                }
                PostQuitMessage(0)
            }
            TRAY if l.0 as u32 == WM_LBUTTONUP => open_panel(),
            TRAY if l.0 as u32 == WM_RBUTTONUP => {
                if let Ok(o) = Options::read() {
                    surfaces::menu(&o)
                }
            }
            TOGGLE => {
                if Options::change(|o| o.active = !o.active).is_err() {
                    alert("Не удалось сохранить настройки.")
                }
            }
            RELOAD | WM_SETTINGCHANGE => {
                if let Ok(o) = Options::read() {
                    input::reload(&o);
                    let _ = surfaces::tray(h, o.active, NIM_MODIFY);
                }
            }
            CHECK => check(),
            INSTALL => install(),
            STATUS_MSG => return LRESULT(STATUS.load(Ordering::Acquire) as isize),
            WM_TIMER if w.0 == 2 => {
                if Options::read().is_ok_and(|o| o.auto_update) {
                    check()
                }
            }
            WM_TIMER | input::CLEAR | input::READY | input::CONFIRM => input::event(h, m),
            _ if m >= 0xc000 && m == RegisterWindowMessageW(w!("TaskbarCreated")) => {
                let _ = surfaces::tray(h, Options::read().is_ok_and(|o| o.active), NIM_ADD);
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let mutex = if cfg!(feature = "test-input") {
            w!(r"Local\QBiX.Q9.Tests.InUse")
        } else {
            w!(r"Local\QBiX.Q9.Desktop.InUse")
        };
        let lock = CreateMutexW(None, false, mutex)?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if host().is_some() {
                post(OPEN)
            } else {
                alert("Q9 уже работает. Закройте предыдущую версию в трее.")
            }
            return Ok(());
        }
        let options = Options::read()?;
        let engine = analysis::load()?;
        let i: HINSTANCE = GetModuleHandleW(None)?.into();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: i,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            w!("Q9 Host"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(i),
            None,
        )?;
        surfaces::init(i)?;
        let active = options.active;
        let auto = options.auto_update;
        let (kb, mouse) = input::init(i, options, engine)?;
        surfaces::tray(h, active, NIM_ADD)?;
        if !std::env::args().any(|a| a == "--tray") {
            open_panel()
        }
        if auto {
            check()
        }
        SetTimer(Some(h), 2, 86400000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(kb);
        let _ = UnhookWindowsHookEx(mouse);
        let _ = surfaces::tray(h, active, NIM_DELETE);
        let _ = DestroyWindow(h);
        let _ = CloseHandle(lock);
        Ok(())
    }
}
fn main() {
    if let Err(e) = run() {
        if cfg!(feature = "test-input") {
            let _ = std::fs::write(root().join("test-error.txt"), e.to_string());
        } else {
            alert(&format!("Q9 не запущен. {e}"))
        }
        std::process::exit(1)
    }
}
