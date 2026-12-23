use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};
use windows::{
    Win32::{
        Foundation::*, Storage::FileSystem::*, System::Registry::*, UI::WindowsAndMessaging::*,
    },
    core::*,
};
pub mod update;

pub fn chime() {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u8, module: usize, flags: u32) -> i32;
    }
    // Static storage outlives asynchronous playback. SND_MEMORY | ASYNC | NODEFAULT.
    static GLASS: &[u8] = include_bytes!("../../assets/Q9-glass.wav");
    unsafe {
        PlaySoundW(GLASS.as_ptr(), 0, 0x0007);
    }
}
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CLASS: PCWSTR = if cfg!(feature = "test-input") {
    w!("Q9.Test.Host")
} else {
    w!("Q9.Rust.Host")
};
pub const TRAY: u32 = WM_APP + 10;
pub const RELOAD: u32 = WM_APP + 11;
pub const TOGGLE: u32 = WM_APP + 12;
pub const OPEN: u32 = WM_APP + 13;
pub const QUIT: u32 = WM_APP + 14;
pub const CHECK: u32 = WM_APP + 15;
pub const STATUS_MSG: u32 = WM_APP + 17;
pub const INSTALL: u32 = WM_APP + 16;
pub const DEMO: usize = 9001;
pub fn host() -> Option<HWND> {
    unsafe { FindWindowW(CLASS, None).ok() }
}
pub fn post(msg: u32) {
    if let Some(h) = host() {
        unsafe {
            let _ = PostMessageW(Some(h), msg, WPARAM(0), LPARAM(0));
        }
    }
}
pub fn root() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
pub fn folder() -> PathBuf {
    if cfg!(feature = "test-input") {
        root().join("testing")
    } else {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join(r"QBiX\Q9")
    }
}
pub fn alert(reason: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(reason),
            w!("Q9 · QBiX Team"),
            MB_ICONWARNING,
        );
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct Options {
    pub active: bool,
    pub fix: bool,
    pub complete: bool,
    pub auto: bool,
    pub guard: bool,
    pub threats: bool,
    pub underline: bool,
    pub commas: bool,
    pub delay: u64,
    pub threshold: i32,
    pub theme: String,
    pub typeface: String,
    pub words: String,
    pub exclude: String,
    pub auto_update: bool,
    pub install_on_exit: bool,
    pub layout_mode: u8,
    pub layout_sound: bool,
    pub layout_switch: bool,
    pub double_shift: bool,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            active: true,
            fix: true,
            complete: true,
            auto: true,
            guard: true,
            threats: false,
            underline: true,
            commas: true,
            delay: 160,
            threshold: 9700,
            theme: "system".into(),
            typeface: "geo".into(),
            words: String::new(),
            exclude: "KeePass.exe\nKeePassXC.exe\n1Password.exe\nBitwarden.exe".into(),
            auto_update: false,
            install_on_exit: false,
            layout_mode: 2,
            layout_sound: true,
            layout_switch: true,
            double_shift: true,
            extra: Default::default(),
        }
    }
}
impl Options {
    pub fn read() -> io::Result<Self> {
        let data = match fs::read_to_string(folder().join("settings.json")) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        Self::parse(data.trim_start_matches('\u{feff}'))
    }
    fn parse(s: &str) -> io::Result<Self> {
        let mut o: Self = serde_json::from_str(s)?;
        o.layout_mode = o.layout_mode.min(2);
        o.delay = o.delay.clamp(60, 500);
        if o.threshold == 9900 {
            o.threshold = 9993
        }
        o.threshold = o.threshold.clamp(9000, 9999);
        if !matches!(o.typeface.as_str(), "pixel" | "rus") {
            o.typeface = "geo".into()
        }
        if !matches!(o.theme.as_str(), "light" | "dark") {
            o.theme = "system".into()
        }
        Ok(o)
    }
    pub fn change(f: impl FnOnce(&mut Self)) -> io::Result<Self> {
        let dir = folder();
        fs::create_dir_all(&dir)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("settings.lock"))?;
        lock.lock()?;
        let mut o = Self::read()?;
        f(&mut o);
        let tmp = dir.join("settings.json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&o)?)?;
        unsafe {
            MoveFileExW(
                &HSTRING::from(tmp.as_path()),
                &HSTRING::from(dir.join("settings.json").as_path()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )?
        }
        drop(lock);
        post(RELOAD);
        Ok(o)
    }
    pub fn dark(&self) -> bool {
        self.theme == "dark"
            || self.theme == "system"
                && unsafe {
                    let mut val = 1u32;
                    let mut size = 4;
                    RegGetValueW(
                        HKEY_CURRENT_USER,
                        w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
                        w!("AppsUseLightTheme"),
                        RRF_RT_REG_DWORD,
                        None,
                        Some((&raw mut val).cast()),
                        Some(&mut size),
                    )
                    .is_ok()
                        && val == 0
                }
    }
    pub fn font(&self) -> &'static str {
        match self.typeface.as_str() {
            "rus" => "Q9 Slavonic",
            "pixel" => "Press Start 2P",
            _ => "Unbounded",
        }
    }
    pub fn size(&self, n: f32) -> f32 {
        match self.typeface.as_str() {
            "rus" => n * 1.13,
            "pixel" => (n * 0.73).round(),
            _ => n,
        }
    }
}
pub fn has(list: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let w = word.to_lowercase();
    list.split(['\n', '\r', ',', ';'])
        .any(|s| s.trim().to_lowercase() == w)
}
const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const KEY: PCWSTR = w!("QBiX Q9");
pub fn startup() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, KEY, RRF_RT_REG_SZ, None, None, None).is_ok() }
}
pub fn set_startup(yes: bool) -> Result<()> {
    unsafe {
        let mut k = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            RUN,
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut k,
            None,
        )
        .ok()?;
        let r = if yes {
            let value = HSTRING::from(format!("\"{}\" --tray", root().join("Q9.exe").display()));
            RegSetValueExW(
                k,
                KEY,
                None,
                REG_SZ,
                Some(std::slice::from_raw_parts(
                    value.as_ptr().cast(),
                    (value.len() + 1) * 2,
                )),
            )
        } else {
            RegDeleteValueW(k, KEY)
        };
        let _ = RegCloseKey(k);
        r.ok()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate() {
        let old =
            r#"{"Active":false,"Words":"имя\nQBiX","Typeface":"rus","Threshold":9900,"Future":42}"#;
        let o = Options::parse(old).unwrap();
        assert!(!o.active && o.fix && !o.auto_update && has(&o.words, "Имя"));
        assert_eq!(o.threshold, 9993);
        assert_eq!(serde_json::to_value(o).unwrap()["Future"], 42);
        assert!(Options::parse("{").is_err());
    }
}
