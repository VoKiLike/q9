//! Q9 layout detector. A key sequence has two possible readings.
//! Positive quantized log odds favour Russian. Zero marks word boundaries.
use crate::analysis::Edit;
use q9_desktop::{Options, has};
use rusklm_core::Dictionary;

const KEYS: &[u8] = b"qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const SHIFT: &[u8] = b"QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>~";
const RU: &str = "йцукенгшщзхъфывапролджэячсмитьбюё";
const N: usize = 34;
const MODEL: &[u8] = include_bytes!("../../data/layout.bin");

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

type Index = &'static [[u8; 5]];
const INDEX_END: usize = N * N * N + 137901 * 5;
static CONTEXT: std::sync::LazyLock<[Index; 4]> = std::sync::LazyLock::new(|| {
    let mut data = &MODEL[INDEX_END..];
    std::array::from_fn(|_| {
        let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        let (bytes, rest) = data[4..].split_at(count * 5);
        data = rest;
        bytes.as_chunks::<5>().0
    })
});

fn indexed(list: Index, word: &str) -> bool {
    let id = word.bytes().fold(14695981039346656037u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(1099511628211)
    });
    list.binary_search_by(|x| x.as_slice().cmp(&id.to_be_bytes()[..5]))
        .is_ok()
}
fn english(word: &str, common_only: bool) -> bool {
    let (common, rare) = MODEL[N * N * N..INDEX_END]
        .as_chunks::<5>()
        .0
        .split_at(50000);
    indexed(common, word) || (!common_only && indexed(rare, word))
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

// Context is limited to the tail that Field::replace can verify and undo.
fn phrase(dict: &Dictionary, text: &str, o: &Options) -> Option<Edit> {
    let line = text.strip_suffix(' ').unwrap_or(text);
    let body = line.strip_suffix(['!', '?', '&']).unwrap_or(line);
    if body.len() == text.len() {
        return None;
    }
    let last = body.split(' ').next_back()?;
    let to = if last.is_ascii() {
        Language::Russian
    } else {
        Language::English
    };
    let tables = &*CONTEXT;
    let (short, pairs) = match to {
        Language::Russian => (tables[0], tables[2]),
        Language::English => (tables[1], tables[3]),
    };
    let mut next = String::new();
    let mut converted = Vec::new();
    let mut score = 0;
    let mut matched = 0;
    let mut anchors = 0;
    let mut ambiguous_words = 0;
    let mut best = None;
    let mut start = body.len();
    for word in body.rsplit(' ').take(5) {
        if word.is_empty() || has(&o.words, word) || word.chars().skip(1).any(char::is_uppercase) {
            break;
        }
        start -= word.len();
        if text[start..].chars().count() > 26 {
            break;
        }
        let Some((candidate, margin)) = convert(word, to) else {
            break;
        };
        let lower = word.to_lowercase();
        let target = candidate.to_lowercase();
        let n = word.chars().count();
        // Single-letter fragments in the corpus include initials and punctuation splits.
        if to == Language::English && n == 1 && !matches!(target.as_str(), "a" | "i") {
            break;
        }
        let source_known = match to {
            Language::Russian => {
                if n < 3 {
                    indexed(tables[1], &lower)
                } else {
                    english(&lower, true)
                }
            }
            Language::English => dict.contains(&lower) || indexed(tables[0], &lower),
        };
        let valid = indexed(short, &target)
            || n >= 3
                && match to {
                    Language::Russian => dict.contains(&target),
                    Language::English => english(&target, false),
                };
        if !valid || (source_known && n > 3) || has(&o.words, &candidate) {
            break;
        }
        if !next.is_empty() && indexed(pairs, &format!("{target} {next}")) {
            matched += 1;
        }
        next = target;
        if source_known {
            ambiguous_words += 1;
        } else if margin >= 24 {
            anchors += 1;
        }
        score += margin.clamp(-15, 90);
        converted.push(candidate);
        if converted.len() >= 2
            && anchors > 0
            && score + matched * 30 >= 62
            && (ambiguous_words == 0 || matched >= ambiguous_words || anchors >= 2 && score >= 105)
        {
            let suffix = &text[body.len()..];
            let punctuation = if to == Language::Russian {
                suffix.replace('&', "?")
            } else {
                suffix.to_owned()
            };
            best = Some(Edit {
                from: text[start..].to_owned(),
                to: converted
                    .iter()
                    .rev()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(" ")
                    + &punctuation,
                auto: o.layout_mode == 2,
                correction: true,
                layout: Some(to),
            });
        }
        if start == 0 {
            break;
        }
        start -= 1;
    }
    best
}

pub fn detect(dict: &Dictionary, text: &str, o: &Options, manual: bool) -> Option<Edit> {
    if !manual
        && o.layout_mode != 0
        && let Some(edit) = phrase(dict, text, o)
    {
        return Some(edit);
    }
    single(dict, text, o, manual)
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
                Language::English => {
                    !dict.contains(&lower)
                        && english(&target, false)
                        && !(n >= 4
                            && ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
                                .iter()
                                .any(|row| row.contains(&target)))
                }
            };
            if !valid || margin < 16 {
                continue;
            }
        }
        // Require four keys for English to protect short Russian abbreviations.
        let strong = (n >= 4 || n == 3 && to == Language::Russian && margin >= 38)
            && margin >= 24
            && (to == Language::English
                || (!english(&lower, false) && (dict.freq(&target).is_some() || margin >= 42)));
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
        for (src, want) in [
            ("Lf xnj ", "Да что "),
            ("Lf xnj ns?", "Да что ты?"),
            ("Lf xnj ns&", "Да что ты?"),
            ("z yt pyf. ", "я не знаю "),
        ] {
            let e = detect(&d, src, &o, false).unwrap_or_else(|| panic!("{src}"));
            assert_eq!(e.to, want);
            assert!(e.auto, "{src}");
        }
        assert!(!detect(&d, "зы ы ырк ", &o, false).is_some_and(|e| e.auto));
        let mut settings = o.clone();
        settings.layout_mode = 1;
        assert!(!detect(&d, "ghbdtn ", &settings, false).unwrap().auto);
        assert!(!detect(&d, "Lf xnj ns?", &settings, false).unwrap().auto);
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
            "йцукен ",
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
            let mut partial = 0;
            for w in words
                .lines()
                .filter(|w| w.is_ascii() == (to == Language::English))
            {
                total += 1;
                let original = format!("{w} ");
                let typed = format!(
                    "{} ",
                    w.split_whitespace()
                        .map(|x| convert(x, to.opposite()).unwrap().0)
                        .collect::<Vec<_>>()
                        .join(" ")
                );
                if let Some(e) = detect(&d, &typed, &o, false) {
                    if e.to == original && e.from == typed {
                        suggested += 1;
                        corrected += usize::from(e.auto)
                    } else if original.ends_with(&e.to) {
                        partial += 1;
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
                "{to:?} total={total} auto={corrected} incl_hints={suggested} partial={partial} wrong={wrong} false_auto={false_auto} false_incl_hints={false_hint}"
            );
        }
    }
}
