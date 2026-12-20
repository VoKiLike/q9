// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Ядро русскоязычного аналога makes-sense/keyboard.
//!
//! * [`symbols`] — алфавит (33 русские + 26 латинских букв, знаки, управляющие символы) и нормализация;
//! * [`model`] — движок символьной INT8-модели (порт model.c);
//! * [`words`] — словарь MSW1, префиксный поиск, кандидаты в одну правку;
//! * [`engine`] — решения complete / fix / guard;
//! * [`guard`] — сканер секретов и угроз.

mod decision;
pub mod engine;
pub mod guard;
pub mod model;
pub mod ranker;
pub mod symbols;
pub mod words;

pub use engine::{Completion, Engine, Fix};
pub use model::Model;
pub use words::Dictionary;

/// Shared entry point for the desktop assistant and UTF-16 ABI.
pub fn predict(e: &mut Engine, ctx: &str, word_units: usize, flags: i32) -> Option<(String, i32)> {
    if !(3..=25).contains(&word_units) || ctx.encode_utf16().count() > 512 {
        return None;
    }
    let suffix = ctx
        .char_indices()
        .rev()
        .take_while(|(_, c)| matches!(c, 'А'..='я' | 'ё' | 'Ё'))
        .count();
    if suffix != word_units {
        return None;
    }
    let (before, typed) = ctx.split_at(ctx.len() - suffix * 2);
    let mut result = None;
    if flags & 1 != 0 && (flags & 4 != 0 || !e.dict.has_longer(&typed.to_lowercase())) {
        result = e.suggest_fix(before, typed).map(|f| (f.to, f.confidence));
    }
    if result.is_none() && flags & 2 != 0 {
        result = e.complete(ctx).map(|c| (c.word, -c.chance));
    }
    result.map(|(word, score)| (word, (score * 10000.).round() as i32))
}
