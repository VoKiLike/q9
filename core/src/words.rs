// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Русский словарь: упакованный список слов (формат MSW1) с частотами,
//! поиск по префиксу, проверка слова и кандидаты в одну правку.

use std::cmp::Ordering;
use std::sync::OnceLock;

pub const MAX_WORD: usize = 24;
pub const MAX_CANDIDATES: usize = 32;
pub const MIN_FIX_LETTERS: usize = 2;

const ALPHABET: &str = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя";

fn ru_pos(c: char) -> usize {
    crate::symbols::ru_index(c).unwrap_or(usize::MAX)
}

/// Сравнение слов в русском алфавитном порядке (ё между е и ж).
fn alpha_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars();
    let mut bi = b.chars();
    loop {
        match (ai.next(), bi.next()) {
            (Some(x), Some(y)) => {
                let ox = ru_pos(x);
                let oy = ru_pos(y);
                if ox != oy {
                    return ox.cmp(&oy);
                }
            }
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
        }
    }
}

/// Все ли символы — строчные русские буквы (а-я, ё).
pub fn is_ru_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| ALPHABET.contains(c))
}

// One UTF-8 buffer and a 32-bit offset per entry. No allocation per word.
// The loader limits count and byte length before inserting each entry.
struct Lexicon {
    text: String,
    offsets: Vec<u32>,
}
impl Lexicon {
    fn new(count: usize) -> Self {
        let mut offsets = Vec::with_capacity(count + 1);
        offsets.push(0);
        Self {
            text: String::with_capacity(count * 16),
            offsets,
        }
    }
    fn push(&mut self, word: &str) {
        self.text.push_str(word);
        self.offsets.push(
            self.text
                .len()
                .try_into()
                .expect("dictionary exceeds 4 GiB"),
        );
    }
    fn len(&self) -> usize {
        self.offsets.len() - 1
    }
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn get(&self, i: usize) -> &str {
        &self.text[self.offsets[i] as usize..self.offsets[i + 1] as usize]
    }
}

pub struct Dictionary {
    words: Lexicon,
    freqs: Vec<u32>,
    prior: Vec<u8>,
    tail: Vec<u8>,
    root: usize,
    protected: usize,
}

impl Dictionary {
    pub fn from_bytes(data: &[u8]) -> Result<Dictionary, String> {
        let v3 = data.starts_with(b"MSW3");
        let v2 = v3 || data.starts_with(b"MSW2");
        if data.len() < 8 || (!v2 && &data[0..4] != b"MSW1") {
            return Err("не файл словаря MSW1".into());
        }
        let count = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
        if count > (data.len() - 8) / 6 || count > 2_000_000 {
            return Err("некорректный размер словаря".into());
        }
        let mut words = Lexicon::new(count);
        let mut freqs = Vec::with_capacity(count);
        let mut prior = Vec::with_capacity(if v3 { count } else { 0 });
        let mut at = 8usize;
        for _ in 0..count {
            let (freq, used) = read_varint(&data[at..]).ok_or("словарь обрезан (частота)")?;
            at += used;
            if v3 {
                prior.push(*data.get(at).ok_or("обрезана частота MSW3")?);
                at += 1;
            }
            if at >= data.len() {
                return Err("словарь обрезан (длина)".into());
            }
            let len = data[at] as usize;
            at += 1;
            if at + len > data.len() {
                return Err("словарь обрезан (слово)".into());
            }
            let word = std::str::from_utf8(&data[at..at + len])
                .map_err(|_| "слово в словаре не UTF-8".to_string())?;
            at += len;
            if freq > u32::MAX as u64
                || word.len() < 4
                || !is_ru_word(word)
                || word.chars().count() > MAX_WORD
            {
                return Err(format!("недопустимое слово в словаре: {word}"));
            }
            words.push(word);
            freqs.push(freq as u32);
        }
        words.text.shrink_to_fit();
        if v2 {
            let trailer = data
                .get(at..)
                .filter(|b| b.len() >= 9)
                .ok_or("обрезанный автомат")?;
            let protected = u32::from_le_bytes(trailer[..4].try_into().unwrap()) as usize;
            let root = u32::from_le_bytes(trailer[4..8].try_into().unwrap()) as usize;
            let tail = &trailer[8..];
            let mut i = 0;
            let mut starts = vec![false; tail.len()];
            while i < tail.len() {
                let degree = (tail[i] & 127) as usize;
                let end = i + 1 + degree * 4;
                if degree > 33 || end > tail.len() {
                    return Err("повреждён автомат".into());
                }
                starts[i] = true;
                for e in tail[i + 1..end].as_chunks::<4>().0 {
                    let child = offset(e);
                    if e[0] >= 33 || child >= i || !starts[child] {
                        return Err("ошибка перехода".into());
                    }
                }
                i = end;
            }
            if starts.get(root) != Some(&true)
                || !(1..count).all(|i| alpha_cmp(words.get(i - 1), words.get(i)) == Ordering::Less)
            {
                return Err("повреждён словарь".into());
            }
            return Ok(Self {
                words,
                freqs,
                prior,
                tail: tail.to_vec(),
                root,
                protected,
            });
        }
        if at != data.len() {
            return Err("в файле словаря лишние байты".into());
        }
        Ok(Dictionary::build(
            (0..count).map(|i| words.get(i).to_owned()).collect(),
            freqs,
        ))
    }

    pub fn build(words: Vec<String>, freqs: Vec<u32>) -> Dictionary {
        let mut order: Vec<usize> = (0..words.len()).collect();
        order.sort_by(|&a, &b| alpha_cmp(&words[a], &words[b]));
        let mut packed = Lexicon::new(words.len());
        for &i in &order {
            packed.push(&words[i]);
        }
        let words = packed;
        let freqs: Vec<u32> = order.iter().map(|&i| freqs[i]).collect();
        Self {
            words,
            freqs,
            prior: Vec::new(),
            tail: vec![],
            root: 0,
            protected: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.words.len() + self.protected
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Первый индекс слова, которое не меньше prefix в русском алфавитном порядке.
    fn lower_bound(&self, prefix: &str) -> usize {
        let mut lo = 0usize;
        let mut hi = self.words.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            if alpha_cmp(self.words.get(mid), prefix) == Ordering::Less {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn contains(&self, word: &str) -> bool {
        let i = self.lower_bound(word);
        i < self.words.len() && self.words.get(i) == word || self.in_tail(word)
    }

    fn in_tail(&self, word: &str) -> bool {
        if self.tail.is_empty() {
            return false;
        }
        let mut state = self.root;
        for c in word.chars() {
            let id = ru_pos(c);
            let stop = state + 1 + (self.tail[state] & 127) as usize * 4;
            let Some(edge) = self.tail[state + 1..stop]
                .as_chunks::<4>()
                .0
                .iter()
                .find(|e| e[0] as usize == id)
            else {
                return false;
            };
            state = offset(edge);
        }
        self.tail[state] & 128 != 0
    }

    pub fn freq(&self, word: &str) -> Option<u32> {
        let i = self.lower_bound(word);
        if i < self.words.len() && self.words.get(i) == word {
            Some(self.freqs[i])
        } else {
            None
        }
    }

    /// MSW3 records log counts from a second corpus without affecting completions.
    pub fn has_priors(&self) -> bool {
        !self.prior.is_empty()
    }
    pub fn edit_prior(&self, word: &str) -> Option<u8> {
        let i = self.lower_bound(word);
        self.prior
            .get(i)
            .copied()
            .filter(|_| self.words.get(i) == word)
    }

    /// Есть ли слово, начинающееся с prefix.
    pub fn has_prefix(&self, prefix: &str) -> bool {
        if prefix.is_empty() {
            return !self.words.is_empty();
        }
        let i = self.lower_bound(prefix);
        i < self.words.len() && self.words.get(i).starts_with(prefix)
    }

    /// Есть ли слово длиннее prefix, начинающееся с него (то есть дополнение возможно).
    pub fn has_longer(&self, prefix: &str) -> bool {
        let i = self.lower_bound(prefix);
        let n = prefix.len();
        let mut j = i;
        while j < self.words.len() && self.words.get(j).starts_with(prefix) {
            if self.words.get(j).len() > n {
                return true;
            }
            j += 1;
            if j - i > 4 {
                break;
            }
        }
        false
    }

    /// Слова, начинающиеся с prefix, в алфавитном порядке (не более limit).
    pub fn with_prefix(&self, prefix: &str, limit: usize) -> Vec<(&str, u32)> {
        let mut out = Vec::new();
        let mut i = self.lower_bound(prefix);
        while i < self.words.len() && self.words.get(i).starts_with(prefix) && out.len() < limit {
            out.push((self.words.get(i), self.freqs[i]));
            i += 1;
        }
        out
    }

    /// Топ-`k` слов, начинающихся с prefix, по убыванию частоты. Просматривает не больше `max_scan` слов,
    /// поэтому вызывается за микросекунды даже для короткого префикса вроде «п».
    pub fn top_by_freq(&self, prefix: &str, k: usize, max_scan: usize) -> Vec<(&str, u32)> {
        if k == 0 {
            return vec![];
        }
        let mut best: Vec<(&str, u32)> = Vec::new();
        let mut i = self.lower_bound(prefix);
        let mut scanned = 0usize;
        while i < self.words.len() && self.words.get(i).starts_with(prefix) && scanned < max_scan {
            let f = self.freqs[i];
            if (self.prior.is_empty() || f != 6)
                && f > 0
                && (best.len() < k || f > best[best.len() - 1].1)
            {
                let w = self.words.get(i);
                let mut at = best.len().min(k);
                if at == k {
                    at -= 1;
                    if f <= best[at].1 {
                        i += 1;
                        continue;
                    }
                } else {
                    best.push((w, 0));
                }
                while at > 0 && best[at - 1].1 < f {
                    best[at] = best[at - 1];
                    at -= 1;
                }
                best[at] = (w, f);
            }
            i += 1;
            scanned += 1;
        }
        best.truncate(k);
        best
    }

    /// Самое частое слово, строго продолжающее prefix (для дополнения без модели).
    pub fn best_completion(&self, prefix: &str) -> Option<(&str, u32)> {
        let n = prefix.len();
        let mut i = self.lower_bound(prefix);
        let mut best: Option<(&str, u32)> = None;
        while i < self.words.len() && self.words.get(i).starts_with(prefix) {
            let w = self.words.get(i);
            if w.len() > n {
                let f = self.freqs[i];
                if best.is_none_or(|(_, bf)| f > bf) {
                    best = Some((w, f));
                }
            }
            i += 1;
        }
        best
    }

    /// Стоит ли предлагать автодополнение до конца слова: среди words с этим префиксом (топ по частоте)
    /// слово ровно `prefix` встречается реже, чем какое-либо более длинное продолжение хотя бы вдвое
    /// (в половине случаев человек уже набрал бы слово целиком). Лучший кандидат — самое частое длинное слово.
    pub fn should_prefix_complete(&self, prefix: &str) -> Option<(&str, u32, f32)> {
        let top = self.top_by_freq(prefix, 8, 3000);
        if top.is_empty() || top[0].1 == 0 {
            return None;
        }
        let long_best = top.iter().find(|(w, _)| w.len() > prefix.len())?;
        let exact_share = self.freq(prefix).unwrap_or(0) as f32;
        let long_share: f32 = top
            .iter()
            .filter(|(w, _)| w.len() > prefix.len())
            .map(|(_, f)| *f as f32)
            .sum();
        if long_share <= 0.0 {
            return None;
        }
        let p = long_share / (long_share + exact_share);
        if p >= 0.82 {
            Some((long_best.0, long_best.1, p))
        } else {
            None
        }
    }

    /// Generate edits at every position including the first character. Only
    /// ranked words may replace text. Other forms only prevent false positives.
    pub fn one_edit_candidates(&self, typed: &str, max: usize) -> Vec<&str> {
        if max == 0 || !is_ru_word(typed) || typed.len() > 2 * (MAX_WORD + 1) {
            return vec![];
        }
        let mut hits = Vec::new();
        let mut probe = String::with_capacity(typed.len() + 2);
        let mut check = |left: &str, mid: Option<char>, right: &str| {
            probe.clear();
            probe.push_str(left);
            if let Some(c) = mid {
                probe.push(c)
            }
            probe.push_str(right);
            let i = self.lower_bound(&probe);
            if i < self.words.len() && self.words.get(i) == probe && self.freqs[i] > 0 {
                hits.push(i)
            }
        };
        for i in (0..=typed.len()).step_by(2) {
            let (left, right) = typed.split_at(i);
            if !right.is_empty() {
                check(left, None, &right[2..]);
                if right.len() >= 4 && right[..2] != right[2..4] {
                    let mut swapped = left.to_owned();
                    swapped.push_str(&right[2..4]);
                    swapped.push_str(&right[..2]);
                    check(&swapped, None, &right[4..]);
                }
            }
            let orig = right.chars().next();
            for c in ALPHABET.chars() {
                check(left, Some(c), right);
                if orig.is_some() && orig != Some(c) {
                    check(left, Some(c), &right[2..])
                }
            }
        }
        hits.sort_unstable();
        hits.dedup();
        hits.sort_by_key(|&i| std::cmp::Reverse(self.freqs[i]));
        hits.into_iter()
            .take(max)
            .map(|i| self.words.get(i))
            .collect()
    }
}

fn offset(edge: &[u8]) -> usize {
    u32::from_le_bytes([edge[1], edge[2], edge[3], 0]) as usize
}

fn read_varint(data: &[u8]) -> Option<(u64, usize)> {
    let mut value = 0u64;
    let mut shift = 0u32;
    for (i, &b) in data.iter().enumerate() {
        value |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Some((value, i + 1));
        }
        shift += 7;
        if shift > 28 {
            return None;
        }
    }
    None
}

// --- Одна правка. Все слова — строчные русские буквы, каждая занимает 2 байта UTF-8,
// поэтому работаем с байтовыми парами без разбора строк.

#[inline]
fn ch(a: &[u8], i: usize) -> &[u8] {
    &a[2 * i..2 * i + 2]
}

#[inline]
fn eq_at(a: &[u8], i: usize, b: &[u8], j: usize) -> bool {
    ch(a, i) == ch(b, j)
}

fn rest_equal(a: &[u8], ai: usize, b: &[u8], bi: usize, count: usize) -> bool {
    for k in 0..count {
        if !eq_at(a, ai + k, b, bi + k) {
            return false;
        }
    }
    true
}

/// `typed` (как набрано) и `word` (слово из словаря) отличаются на одну правку?
pub fn one_edit_away(typed: &str, word: &str) -> bool {
    let low = typed.as_bytes();
    let w = word.as_bytes();
    let n = low.len() / 2;
    let m = w.len() / 2;
    if n.abs_diff(m) > 1 || n == 0 || m == 0 {
        return false;
    }
    let mut at = 0usize;
    let shorter = n.min(m);
    while at < shorter && eq_at(low, at, w, at) {
        at += 1;
    }
    if n == m {
        if at == n {
            return false;
        }
        if rest_equal(low, at + 1, w, at + 1, n - at - 1) {
            return true; // замена
        }
        return at + 1 < n
            && eq_at(low, at, w, at + 1)
            && eq_at(low, at + 1, w, at)
            && rest_equal(low, at + 2, w, at + 2, n - at - 2); // перестановка
    }
    if m == n + 1 {
        return rest_equal(low, at, w, at + 1, n - at); // в слове лишняя буква (пропущена при наборе)
    }
    // n == m + 1: в наборе лишняя буква
    let _ = at;
    rest_equal(low, at + 1, w, at, m - at)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    Variant,
    NearKey,
    FarKey,
    Swapped,
    Missing,
    Doubled,
    ExtraNear,
    ExtraFar,
}

impl EditKind {
    /// Лог-вес правки (из rules.h оригинала, KB_SLIP_WEIGHT).
    pub fn log_weight(self) -> f32 {
        match self {
            EditKind::NearKey
            | EditKind::Swapped
            | EditKind::Missing
            | EditKind::Doubled
            | EditKind::ExtraNear => -6.2265367,
            EditKind::Variant | EditKind::FarKey | EditKind::ExtraFar => -9.733095,
        }
    }
}

/// Соседи клавиш на русской раскладке ЙЦУКЕН (включая диагонали).
fn neighbours() -> &'static [u64; 33] {
    static TABLE: OnceLock<[u64; 33]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let rows = ["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"];
        let mut pos: Vec<(i32, i32)> = vec![(0, 0); 33];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                // строки физически сдвинуты: верхняя на полклавиши
                let fx = x as i32 * 2 + y as i32;
                pos[ru_index_of(c)] = (fx, y as i32 * 2);
            }
        }
        pos[ru_index_of('ё')] = (0, -1);
        let mut table = [0u64; 33];
        for a in 0..33 {
            for b in 0..33 {
                if a == b {
                    continue;
                }
                let (ax, ay) = pos[a];
                let (bx, by) = pos[b];
                if (ax - bx).abs() <= 2
                    && (ay - by).abs() <= 2
                    && (ax - bx).abs() + (ay - by).abs() <= 3
                {
                    table[a] |= 1u64 << b;
                }
            }
        }
        // «ё» стоит слева от цифрового ряда над Tab; ближайшая буква — «й»
        table[ru_index_of('ё')] |= 1u64 << ru_index_of('й');
        table[ru_index_of('й')] |= 1u64 << ru_index_of('ё');
        table
    })
}

fn ru_index_of(c: char) -> usize {
    ru_pos(c)
}

fn touches(a: char, b: char) -> bool {
    let (ia, ib) = (ru_pos(a), ru_pos(b));
    if ia >= 33 || ib >= 33 {
        return false;
    }
    neighbours()[ia] >> ib & 1 == 1
}

/// Вид опечатки, превратившей слово `meant` (кандидат) в набранное `typed`.
pub fn edit_kind(meant: &str, typed: &str) -> EditKind {
    let w = meant.as_bytes();
    let low = typed.as_bytes();
    let m = w.len() / 2;
    let t = low.len() / 2;
    let mut at = 0usize;
    let shorter = m.min(t);
    while at < shorter && eq_at(w, at, low, at) {
        at += 1;
    }
    if t == m && at < m {
        if rest_equal(low, at + 1, w, at + 1, m - at - 1) {
            let (a, b) = (
                meant.chars().nth(at).unwrap(),
                typed.chars().nth(at).unwrap(),
            );
            return if touches(a, b) {
                EditKind::NearKey
            } else {
                EditKind::FarKey
            };
        }
        if at + 1 < m
            && eq_at(low, at, w, at + 1)
            && eq_at(low, at + 1, w, at)
            && rest_equal(low, at + 2, w, at + 2, m - at - 2)
        {
            return EditKind::Swapped;
        }
    }
    if t + 1 == m && rest_equal(low, at, w, at + 1, t - at) {
        return EditKind::Missing;
    }
    // В набранном слове лишняя буква.
    let Some(extra) = typed.chars().nth(at) else {
        return EditKind::FarKey;
    };
    if at > 0 && extra == typed.chars().nth(at - 1).unwrap() {
        return EditKind::Doubled;
    }
    let near = (at > 0 && touches(typed.chars().nth(at - 1).unwrap(), extra))
        || (at + 1 < t && touches(typed.chars().nth(at + 1).unwrap(), extra));
    if near {
        EditKind::ExtraNear
    } else {
        EditKind::ExtraFar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict() -> Dictionary {
        let words = [
            "привет",
            "приветик",
            "приветствие",
            "превет",
            "пример",
            "мир",
            "дом",
            "дома",
            "домашний",
            "ёлка",
            "елка",
            "пора",
            "поработать",
        ];
        Dictionary::build(
            words.iter().map(|s| s.to_string()).collect(),
            (1..=words.len() as u32).collect(),
        )
    }

    #[test]
    fn prefix_and_order_with_yo() {
        let d = dict();
        assert!(d.has_prefix("прив"));
        assert!(d.has_longer("прив"));
        assert!(!d.has_longer("приветик"));
        assert!(d.contains("ёлка"));
        let v = d.with_prefix("дом", 10);
        assert_eq!(
            v.iter().map(|x| x.0).collect::<Vec<_>>(),
            vec!["дом", "дома", "домашний"]
        );
        assert_eq!(d.best_completion("прив").unwrap().0, "приветствие");
    }

    #[test]
    fn one_edit_kinds() {
        assert!(one_edit_away("превет", "привет")); // замена
        assert!(one_edit_away("пирвет", "привет")); // перестановка
        assert!(one_edit_away("привт", "привет")); // пропуск
        assert!(one_edit_away("приивет", "привет")); // лишняя
        assert!(!one_edit_away("привет", "привет"));
        assert!(!one_edit_away("привет", "пример"));
        assert_eq!(edit_kind("привет", "превет"), EditKind::FarKey);
        assert_eq!(edit_kind("привет", "пирвет"), EditKind::Swapped);
        assert_eq!(edit_kind("привет", "привт"), EditKind::Missing);
        assert_eq!(edit_kind("привет", "приивет"), EditKind::Doubled);
        // соседние клавиши: «привет» -> «привет» с заменой в на й (й рядом с в? нет) — проверим т/ь
        assert!(touches('т', 'ь'));
    }
}
