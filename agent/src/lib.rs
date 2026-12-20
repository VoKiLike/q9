// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Q9 Unicode ABI. The UI passes only the limited context of a verified field.
//! No handles, logging, callbacks or retained user text across calls.
use rusklm_core::{guard, Dictionary, Engine, Model};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();

unsafe fn input(p: *const u16, n: i32) -> Option<String> {
    if p.is_null() || !(0..=32768).contains(&n) {
        return None;
    }
    String::from_utf16(std::slice::from_raw_parts(p, n as usize)).ok()
}

/// # Safety
/// Caller provides a readable buffer of n UTF-16 units for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn q9_init(p: *const u16, n: i32) -> i32 {
    let Some(dir) = input(p, n) else { return 0 };
    let read = |file: &str| std::fs::read(Path::new(&dir).join(file)).ok();
    let Some(dict) = read("words.bin").and_then(|b| Dictionary::from_bytes(&b).ok()) else {
        return 0;
    };
    let Some(model) = read("model.bin").and_then(|b| Model::open(b).ok()) else {
        return -1;
    };
    let size = dict.len();
    let _ = ENGINE.set(Mutex::new(Engine::new(Some(model), dict)));
    size as i32
}

/// # Safety
/// The caller supplies n readable UTF-16 code units and a non-overlapping
/// writable buffer of capacity units, including space for a NUL terminator.
/// Positive score = fix, negative = completion. Zero means no action.
#[no_mangle]
pub unsafe extern "C" fn q9_predict(
    p: *const u16,
    n: i32,
    word_units: i32,
    flags: i32,
    out: *mut u16,
    capacity: i32,
) -> i32 {
    if out.is_null() || !(3..=25).contains(&word_units) || n < word_units || n > 512 {
        return 0;
    }
    let Some(ctx) = input(p, n) else { return 0 };
    let Some(engine) = ENGINE.get() else { return 0 };
    let Ok(mut e) = engine.lock() else { return 0 };
    let suffix = ctx
        .char_indices()
        .rev()
        .take_while(|(_, c)| matches!(c, 'А'..='я' | 'ё' | 'Ё'))
        .count();
    if suffix != word_units as usize {
        return 0;
    }
    let (before, typed) = ctx.split_at(ctx.len() - suffix * 2);
    let mut result = None;
    if flags & 1 != 0 && (flags & 4 != 0 || !e.dict.has_longer(&typed.to_lowercase())) {
        result = e.suggest_fix(before, typed).map(|f| (f.to, f.confidence));
    }
    if result.is_none() && flags & 2 != 0 {
        result = e.complete(&ctx).map(|c| (c.word, -c.chance));
    }
    let Some((word, score)) = result else {
        return 0;
    };
    let units: Vec<_> = word.encode_utf16().chain([0]).collect();
    if capacity < units.len() as i32 {
        return 0;
    }
    std::ptr::copy_nonoverlapping(units.as_ptr(), out, units.len());
    (score * 10000.).round() as i32
}

/// # Safety
/// The caller supplies n readable UTF-16 units.
#[no_mangle]
pub unsafe extern "C" fn q9_guard(p: *const u16, n: i32) -> i32 {
    let Some(text) = input(p, n) else { return 0 };
    match guard::check(&text).reason {
        Some("pin") => 1,
        Some("password") => 2,
        Some("card") => 3,
        Some("abuse") => 4,
        _ => 0,
    }
}
