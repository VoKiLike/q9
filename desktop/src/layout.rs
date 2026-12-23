//! Q9 layout detector. A key sequence has two possible readings.
//! Positive quantized log odds favour Russian. Zero marks word boundaries.
use crate::analysis::Edit;
use q9_desktop::{Options, has};
use rusklm_core::Dictionary;

const KEYS: &[u8] = b"qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const SHIFT: &[u8] = b"QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>~";
const RU: &str = "йцукенгшщзхъфывапролджэячсмитьбюё";
const N: usize = 34;
const MODEL: &[u8; N * N * N + 137901 * 5] = include_bytes!("../../data/layout.bin");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Language {
    English,
    Russian,
}
impl Language {
    pub fn opposite(self) -> Self {
        match self {
            Self::English => Self::Russian,
            Self::Russian => Self::English,
        }
    }
}

fn english(word: &str, common_only: bool) -> bool {
    let id = word.bytes().fold(14695981039346656037u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(1099511628211)
    });
    let (common, rare) = MODEL[N * N * N..].as_chunks::<5>().0.split_at(50000);
    let known = |list: &[[u8; 5]]| {
        list.binary_search_by(|x| x.as_slice().cmp(&id.to_be_bytes()[..5]))
            .is_ok()
    };
    known(common) || (!common_only && known(rare))
}

fn key(c: char, to: Language) -> Option<(usize, char)> {
    let upper = c.is_uppercase();
    match to {
        Language::Russian => {
            let byte = u8::try_from(c).ok()?;
            let shift = SHIFT.contains(&byte);
            let i = (if shift { SHIFT } else { KEYS })
                .iter()
                .position(|&x| x == byte)?;
            let ch = RU.chars().nth(i)?;
            Some((i, if shift { ch.to_uppercase().next()? } else { ch }))
        }
        Language::English => {
            let i = RU
                .chars()
                .position(|x| Some(x) == c.to_lowercase().next())?;
            Some((i, char::from((if upper { SHIFT } else { KEYS })[i])))
        }
    }
}

fn convert(word: &str, to: Language) -> Option<(String, i32)> {
    let mut pair = 0;
    let mut score = 0;
    let mut out = String::new();
    for c in word.chars() {
        let (i, ch) = key(c, to)?;
        let triple = pair * N + i + 1;
        score += i32::from(MODEL[triple] as i8);
        pair = triple % (N * N);
        out.push(ch);
    }
    score += i32::from(MODEL[pair * N] as i8);
    Some((
        out,
        if to == Language::Russian {
            score
        } else {
            -score
        },
    ))
}

pub fn detect(dict: &Dictionary, text: &str, o: &Options, manual: bool) -> Option<Edit> {
    let mut last = single(dict, text, o, manual)?;
    // Rescue a short ambiguous word when a strong neighbour confirms its language.
    if !manual && last.auto {
        let prefix = text.strip_suffix(&last.from)?;
        if let Some(prev) = single(dict, prefix, o, false)
            && prev.layout == last.layout
            && prev.from.ends_with(' ')
            && prev.from.chars().count() == 4
            && prev.from.chars().take(3).all(char::is_alphabetic)
            && prev.to.chars().take(3).all(char::is_alphabetic)
            && last.from.chars().count() <= 22
        {
            last.from.insert_str(0, &prev.from);
            last.to.insert_str(0, &prev.to);
        }
    }
    Some(last)
}

fn single(dict: &Dictionary, text: &str, o: &Options, manual: bool) -> Option<Edit> {
    if o.layout_mode == 0 {
        return None;
    }
    let body = text.strip_suffix([' ', '\u{a0}']).unwrap_or(text);
    if body.ends_with(char::is_whitespace) {
        return None;
    }
    let raw = body.split_whitespace().next_back()?;
    if raw.chars().count() > 25 || has(&o.words, raw) {
        return None;
    }
    let to = if raw.chars().any(|c| c.is_ascii_alphabetic()) {
        Language::Russian
    } else {
        Language::English
    };
    // A comma or period can itself be the key for б or ю.
    let mut result = None;
    let mut ambiguous = false;
    for source in [Some(raw), raw.strip_suffix(['.', ',', '!', '?', ':', ';'])]
        .into_iter()
        .flatten()
    {
        if source.is_empty() || has(&o.words, source) {
            return None;
        }
        let Some((candidate, margin)) = convert(source, to) else {
            continue;
        };
        if has(&o.words, &candidate) {
            return None;
        }
        let n = source.chars().count();
        let lower = source.to_lowercase();
        let target = candidate.to_lowercase();
        // For a manual conversion, keep a literal trailing punctuation mark
        // when only the shorter reading is a known word (ghbdtn, vs cltkf.).
        if manual
            && to == Language::Russian
            && source == raw
            && !dict.contains(&target)
            && let Some(stem) = raw.strip_suffix([',', '.', ';', ':'])
            && let Some((short, _)) = convert(stem, to)
            && dict.contains(&short.to_lowercase())
        {
            continue;
        }
        if !manual {
            if n < 3 || source.chars().skip(1).any(char::is_uppercase) {
                continue;
            }
            let valid = match to {
                Language::Russian => !english(&lower, true) && dict.contains(&target),
                Language::English => !dict.contains(&lower) && english(&target, false),
            };
            if !valid || margin < 24 {
                continue;
            }
        }
        // Require four keys for English to protect short Russian abbreviations.
        let strong = (n >= 4 || n == 3 && to == Language::Russian && margin >= 72)
            && margin >= 56
            && (to == Language::English
                || (!english(&lower, false) && dict.freq(&target).is_some()));
        if result.is_some() {
            ambiguous = true;
            break;
        }
        result = Some((source, candidate, strong));
    }
    let (source, candidate, strong) = result?;
    // A letter key at the end may still be inside a word (e.g. lj,hjt).
    let unfinished = to == Language::Russian && text.ends_with([',', '.', ';', ':']);
    if !manual
        && source != raw
        && (unfinished || raw.ends_with([',', '.', ';']) && to == Language::Russian)
    {
        // A punctuation-stripped guess can silently lose a final б, ю or ж.
        ambiguous = true;
    }
    let start = body.len() - raw.len();
    let suffix = &text[start + source.len()..];
    let raw = &text[start..];
    Some(Edit {
        from: raw.into(),
        to: format!("{candidate}{suffix}"),
        auto: manual
            || (o.layout_mode == 2 && strong && !ambiguous && !unfinished && !suffix.is_empty()),
        correction: true,
        layout: Some(to),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dictionary() -> Dictionary {
        Dictionary::from_bytes(include_bytes!("../../data/words.bin")).unwrap()
    }
    #[test]
    fn layout_cases() {
        let d = dictionary();
        let o = Options::default();
        for (src, want) in [
            ("Ghbdtn ", "Привет "),
            ("руддщ ", "hello "),
            ("lj,hjt ", "доброе "),
            ("rfr ", "как "),
            ("ghbdtn!", "привет!"),
            ("xnj ", "что "),
            ("cltkf. ", "сделаю "),
        ] {
            let e = detect(&d, src, &o, false).unwrap_or_else(|| panic!("{src}"));
            assert_eq!(e.to, want);
            if src == "Ghbdtn " || src == "руддщ " {
                assert!(e.auto)
            }
        }
        assert_eq!(detect(&d, "rfr ltkf ", &o, false).unwrap().to, "как дела ");
        assert!(!detect(&d, "ифк ", &o, false).is_some_and(|e| e.auto));
        let mut settings = o.clone();
        settings.layout_mode = 1;
        assert!(!detect(&d, "ghbdtn ", &settings, false).unwrap().auto);
        settings.words = "привет".into();
        assert!(detect(&d, "ghbdtn ", &settings, false).is_none());
        settings.layout_mode = 0;
        assert!(detect(&d, "руддщ ", &settings, true).is_none());
        for word in [
            "ghbdtn  ",
            "ghbdtn\n",
            "GitHub ",
            "QBiX ",
            "hello ",
            "привет ",
            "fn ",
            "import ",
            "foo_bar ",
            "https://ghbdtn ",
            "a@ghbdtn ",
            "да ",
            "1234 ",
            "C:\\ghbdtn ",
            "ghbdtn42 ",
            "ПРИВЕТ ",
        ] {
            assert!(detect(&d, word, &o, false).is_none(), "{word}")
        }
        assert_eq!(detect(&d, "ghbdtn", &o, true).unwrap().to, "привет");
        assert!(!detect(&d, "ghbdtn", &o, false).unwrap().auto);
        for (src, want) in [
            ("ghbdtn, ", "привет, "),
            ("Ghbdtn.", "Привет."),
            ("cltkf.", "сделаю"),
        ] {
            assert_eq!(detect(&d, src, &o, true).unwrap().to, want);
        }
        for (i, c) in RU.chars().enumerate() {
            assert_eq!(
                key(key(c, Language::English).unwrap().1, Language::Russian),
                Some((i, c))
            );
        }
    }
    #[test]
    #[ignore = "run tools/train_layout.py first"]
    fn layout_report() {
        let d = dictionary();
        let o = Options::default();
        let path =
            std::env::var("Q9_LAYOUT_EVAL").unwrap_or_else(|_| "../target/layout-eval.txt".into());
        let words = std::fs::read_to_string(path).unwrap();
        for to in [Language::Russian, Language::English] {
            let mut total = 0;
            let mut corrected = 0;
            let mut suggested = 0;
            let mut false_auto = 0;
            let mut false_hint = 0;
            let mut wrong = 0;
            for w in words
                .lines()
                .filter(|w| w.is_ascii() == (to == Language::English))
            {
                total += 1;
                let original = format!("{w} ");
                let typed = format!("{} ", convert(w, to.opposite()).unwrap().0);
                if let Some(e) = detect(&d, &typed, &o, false) {
                    if e.to == original {
                        suggested += 1;
                        corrected += usize::from(e.auto)
                    } else {
                        if wrong < 10 {
                            println!("{typed} => {} expected {w} auto={}", e.to, e.auto);
                        }
                        wrong += 1
                    }
                }
                if let Some(e) = detect(&d, &original, &o, false) {
                    if e.auto && false_auto < 5 {
                        println!("false {w} => {}", e.to);
                    }
                    false_hint += 1;
                    false_auto += usize::from(e.auto)
                }
            }
            println!(
                "{to:?} total={total} auto={corrected} incl_hints={suggested} wrong={wrong} false_auto={false_auto} false_incl_hints={false_hint}"
            );
        }
    }
}
