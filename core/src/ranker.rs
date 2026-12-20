// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Features shared by offline training and the in-process typo ranker.
use crate::symbols::ru_index;
use crate::words::{edit_kind, EditKind};
const TRI: &[u8; 34 * 34 * 34] = include_bytes!("../../data/trigrams.bin");
pub const INPUT: usize = 24;

fn evidence(word: &[char], at: usize) -> (f32, f32) {
    let id = |i: usize| word.get(i).and_then(|&c| ru_index(c)).unwrap_or(33);
    let mut min = 1.0_f32;
    let mut sum = 0.;
    let start = at.saturating_sub(1);
    let end = (at + 2).min(word.len());
    for i in start..end {
        let val = TRI[(id(i.wrapping_sub(1)) * 34 + id(i)) * 34 + id(i + 1)] as f32 / 200.;
        min = min.min(val);
        sum += val;
    }
    (min, sum / (end - start).max(1) as f32)
}
fn flag(b: bool) -> f32 {
    u8::from(b) as f32
}

/// Both strings must already be lowercase Russian and one edit apart.
pub fn features(typed: &str, target: &str, freq: u32) -> [f32; INPUT] {
    let a: Vec<char> = typed.chars().collect();
    let b: Vec<char> = target.chars().collect();
    let i = a.iter().zip(&b).take_while(|(l, r)| l == r).count();
    let x = a.get(i).copied().unwrap_or(' ');
    let y = b.get(i).copied().unwrap_or(' ');
    let sound = [
        "ао", "ие", "яе", "яи", "юу", "еэ", "шщ", "жш", "жз", "зс", "дт", "пб", "вф", "гк", "ыи",
        "ьъ", "чш", "щч", "йи", "оё",
    ]
    .iter()
    .any(|pair| pair.contains(x) && pair.contains(y));
    let (lo, avg) = evidence(&a, i);
    let (correct_lo, correct_avg) = evidence(&b, i);
    let kind = edit_kind(target, typed);
    let n = a.len();
    let vowel = |c| "аоуыэиеёюя".contains(c);
    [
        (freq.max(1) as f32).ln() / 10.,
        (n.min(14) as f32) / 10.,
        i as f32 / n.max(1) as f32,
        flag(i == 0),
        flag(i >= n.min(b.len())),
        flag(i + 1 == n.min(b.len())),
        flag(kind == EditKind::Swapped),
        flag(kind == EditKind::Doubled),
        flag(kind == EditKind::Missing),
        flag(kind == EditKind::ExtraNear),
        flag(kind == EditKind::ExtraFar),
        flag(kind == EditKind::NearKey),
        flag(kind == EditKind::FarKey),
        flag(a.len() == b.len() && sound),
        flag(vowel(x)),
        flag(vowel(y)),
        flag("ьъй".contains(x)),
        flag("ьъй".contains(y)),
        flag(i > 0 && y == b[i - 1]),
        flag(i > 0 && x == a[i - 1]),
        lo,
        avg,
        correct_lo - lo,
        correct_avg - avg,
    ]
}
// PyTorch Linear(24,24), ReLU, Linear(24,1); all weights little-endian.
// Compile-time shape validation. No runtime loader or tensor library.
const BYTES: &[u8; 2500] = include_bytes!("../../data/ranker.bin");
pub fn score(typed: &str, target: &str, freq: u32) -> f32 {
    let x = features(typed, target, freq);
    let at = |i: usize| f32::from_le_bytes(BYTES[i * 4..i * 4 + 4].try_into().unwrap());
    let mut result = at(624);
    for h in 0..24 {
        let mut v = at(576 + h);
        for (i, t) in x.iter().enumerate() {
            v += at(h * 24 + i) * t;
        }
        result += v.max(0.) * at(600 + h);
    }
    result
}
pub fn spelling(a: &str, b: &str) -> f32 {
    let i = a.chars().zip(b.chars()).take_while(|(l, r)| l == r).count() * 2;
    let x = a[i..].chars().next().unwrap_or(' ');
    let y = b[i..].chars().next().unwrap_or(' ');
    // Prefer a change of the soft sign alone to changing the verb stem.
    if (a.ends_with("ться") && b.ends_with("тся") && a[..a.len() - 8] == b[..b.len() - 6])
        || (a.ends_with("тся") && b.ends_with("ться") && a[..a.len() - 6] == b[..b.len() - 8])
    {
        return 4.5;
    }
    if a.len() == b.len() {
        if ["ао", "еи", "яе", "еэ", "оё", "оы", "юу", "яи", "ыи"]
            .iter()
            .any(|pair| pair.contains(x) && pair.contains(y))
        {
            return 1.8;
        }
        if [
            "зс", "щш", "дт", "тд", "вф", "гк", "бп", "жш", "чш", "йи", "ьъ",
        ]
        .iter()
        .any(|pair| pair.contains(x) && pair.contains(y))
        {
            return 1.1;
        }
    } else if a.len() < b.len() {
        if (i >= 2 && b[i..].starts_with(&b[i - 2..i])) || "ьъй".contains(y) {
            return 1.8;
        }
    } else if "ьъ".contains(x) {
        return 1.7;
    }
    0.
}
