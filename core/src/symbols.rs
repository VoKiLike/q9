// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Алфавит и нормализация текста для русской модели.
//!
//! Отличия от оригинала (латиница, 43 символа):
//!   * 33 русские буквы (включая «ё» — её НЕЛЬЗЯ сворачивать в «е»),
//!   * 26 латинских букв (в русской речи встречаются английские слова, URL, код),
//!   * знаки « .,?!-:;'\"«» », цифры сворачиваются в один символ «0»,
//!   * управляющие символы: <c> дополнить, <f> исправить, <g> guard-проверка,
//!     <n> ничего не делать, <h> удержать.

pub const PAD: u8 = 0;
pub const BOS: u8 = 1;
pub const EOS: u8 = 2;
pub const UNK: u8 = 3;
pub const C_COMPLETE: u8 = 4;
pub const C_FIX: u8 = 5;
pub const C_GUARD: u8 = 6;
pub const C_NOTHING: u8 = 7;
pub const C_HOLD: u8 = 8;

pub const LETTERS_RU: &str = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя";
pub const LETTERS_LAT: &str = "abcdefghijklmnopqrstuvwxyz";
pub const MARKS: &str = " .,?!-:;'\"«»";
pub const SPACE: u8 = 68; // первый символ в MARKS

pub const FIRST_LETTER: u8 = 9;
pub const RU_END: u8 = FIRST_LETTER + 33; // 42
pub const LAT_END: u8 = RU_END + 26; // 68
pub const MARKS_END: u8 = LAT_END + 12; // 80
pub const DIGIT: u8 = 80;
pub const VOCAB: usize = 81;
pub const CONTEXT: usize = 64;

/// Порядковый номер русской буквы в алфавите (а=0 … я=32, ё=6).
pub fn ru_index(c: char) -> Option<usize> {
    match c {
        'а'..='е' => Some(c as usize - 'а' as usize),
        'ё' => Some(6),
        'ж'..='я' => Some(c as usize - 'а' as usize + 1),
        _ => None,
    }
}

/// Символ русской буквы по её индексу 0..33.
pub fn ru_char(i: usize) -> Option<char> {
    LETTERS_RU.chars().nth(i)
}

pub fn lat_index(c: char) -> Option<usize> {
    if c.is_ascii_lowercase() {
        Some((c as u8 - b'a') as usize)
    } else {
        None
    }
}

pub fn is_ru_letter(c: char) -> bool {
    ru_index(c).is_some()
}

pub fn is_letter(c: char) -> bool {
    ru_index(c).is_some() || lat_index(c).is_some()
}

/// Индекс символа для буквы (русской или латинской).
pub fn letter_symbol(c: char) -> Option<u8> {
    if let Some(i) = ru_index(c) {
        Some(FIRST_LETTER + i as u8)
    } else {
        lat_index(c).map(|i| RU_END + i as u8)
    }
}

/// Индекс символа для любого символа алфавита (без нормализации регистра).
pub fn symbol_of(c: char) -> u8 {
    let c = c.to_ascii_lowercase();
    if let Some(s) = letter_symbol(c) {
        return s;
    }
    if c.is_ascii_digit() {
        return DIGIT;
    }
    if let Some(i) = MARKS.chars().position(|m| m == c) {
        return LAT_END + i as u8;
    }
    if c == '\n' || c == '\t' || c == '\r' || c == '\u{00a0}' {
        return SPACE;
    }
    UNK
}

/// Символ по индексу -> строка (для отладки и словаря).
pub fn symbol_str(s: u8) -> String {
    match s {
        0 => "<pad>".into(),
        1 => "<s>".into(),
        2 => "</s>".into(),
        3 => "<unk>".into(),
        4 => "<c>".into(),
        5 => "<f>".into(),
        6 => "<g>".into(),
        7 => "<n>".into(),
        8 => "<h>".into(),
        FIRST_LETTER..=41 => LETTERS_RU
            .chars()
            .nth((s - FIRST_LETTER) as usize)
            .unwrap()
            .to_string(),
        RU_END..=67 => LETTERS_LAT
            .chars()
            .nth((s - RU_END) as usize)
            .unwrap()
            .to_string(),
        LAT_END..=79 => MARKS
            .chars()
            .nth((s - LAT_END) as usize)
            .unwrap()
            .to_string(),
        DIGIT => "0".into(),
        _ => "<unk>".into(),
    }
}

/// Символ, который модель может напечатать как продолжение (буква, знак, пробел).
/// None — конец дополнения (EOS, управляющие, цифра, UNK).
pub fn char_of_symbol(s: u8) -> Option<char> {
    match s {
        FIRST_LETTER..=41 => LETTERS_RU.chars().nth((s - FIRST_LETTER) as usize),
        RU_END..=67 => LETTERS_LAT.chars().nth((s - RU_END) as usize),
        LAT_END..=79 => MARKS.chars().nth((s - LAT_END) as usize),
        _ => None,
    }
}

/// Нормализация текста в последовательность символов модели:
/// нижний регистр, цифры -> «0», пробелы схлопываются, неизвестное -> UNK.
pub fn normalize(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut last_space = false;
    for ch in text.chars() {
        let c = ch.to_lowercase().next().unwrap_or(ch);
        let s = symbol_of(c);
        if s == SPACE {
            if last_space {
                continue;
            }
            last_space = true;
        } else {
            last_space = false;
        }
        out.push(s);
    }
    out
}

/// Окно контекста как в rows.window оригинала: <s> и весь текст, если влезает,
/// иначе последние `room` символов, начиная с первого целого слова.
pub fn window(context: &str, room: usize) -> (bool, Vec<u8>) {
    let syms = normalize(context);
    if syms.len() <= room.saturating_sub(1) {
        let mut v = Vec::with_capacity(syms.len() + 1);
        v.push(BOS);
        v.extend_from_slice(&syms);
        return (true, v);
    }
    if syms.len() <= room {
        return (false, syms);
    }
    let cut = &syms[syms.len() - room..];
    if let Some(pos) = cut.iter().position(|&s| s == SPACE) {
        (false, cut[pos + 1..].to_vec())
    } else {
        (false, cut.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphabet_is_consistent() {
        assert_eq!(VOCAB, 81);
        assert_eq!(symbol_of(' '), SPACE);
        assert_eq!(char_of_symbol(SPACE), Some(' '));
        assert_eq!(letter_symbol('ё'), Some(FIRST_LETTER + 6));
        assert_eq!(ru_index('ё'), Some(6));
        assert_eq!(ru_index('ж'), Some(7));
        assert_eq!(ru_index('я'), Some(32));
        for (i, c) in LETTERS_RU.chars().enumerate() {
            assert_eq!(ru_index(c), Some(i), "буква {c}");
            assert_eq!(char_of_symbol(letter_symbol(c).unwrap()), Some(c));
        }
        assert_eq!(symbol_of('A'), letter_symbol('a').unwrap());
        assert_eq!(symbol_of('7'), DIGIT);
        assert_eq!(symbol_of('~'), UNK);
    }

    #[test]
    fn normalize_folds_spaces_and_digits() {
        let n = normalize("Привет,  мир!\n  Цена 250 руб.");
        assert_eq!(n[0], letter_symbol('п').unwrap());
        assert!(n.contains(&DIGIT));
        assert!(!n.windows(2).any(|w| w[0] == SPACE && w[1] == SPACE));
    }

    #[test]
    fn window_keeps_whole_words() {
        let ctx = "раз два три четыре пять шесть семь восемь девять десять одиннадцать двенадцать";
        let (bos, w) = window(ctx, 20);
        assert!(!bos);
        assert!(w.len() <= 20);
        assert_ne!(w[0], SPACE);
        let (bos2, w2) = window("привет", 20);
        assert!(bos2);
        assert_eq!(w2[0], BOS);
    }
}
