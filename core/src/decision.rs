// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Small decision layer and independent variants mined offline. No user text retained.
const WEIGHTS: &[u8; 1092] = include_bytes!("../../data/gate.bin");
pub fn gate(x: &[f32; 32]) -> f32 {
    let at = |i: usize| f32::from_le_bytes(WEIGHTS[i * 4..i * 4 + 4].try_into().unwrap());
    let mut result = at(272);
    for h in 0..8 {
        let mut v = at(256 + h);
        for (i, t) in x.iter().enumerate() {
            v += at(h * 32 + i) * t;
        }
        result += v.max(0.) * at(264 + h);
    }
    result
}

/// Preserve the three existing UI cutoffs. The return value is an ordering
/// score, not a probability. Log odds are capped near a perfect tie/one.
pub fn score(x: &[f32; 32], margin: f32) -> f32 {
    if margin < 0.85 {
        return margin.min(0.89);
    }
    let s = gate(x) + 0.30 * (margin / (1. - margin).max(0.000001)).ln();
    let mapped = if s < 0.43 {
        0.97 + (s - 0.43) * 0.07
    } else if s < 2.85 {
        0.97 + (s - 0.43) * (0.0293 / 2.42)
    } else {
        0.9993 + (s - 2.85) * 0.00015
    };
    mapped.clamp(0.57, 1.0)
}

const DATA: &[u8] = include_bytes!("../../data/variants.bin");
fn read(i: usize) -> usize {
    u32::from_le_bytes(DATA[i * 4..i * 4 + 4].try_into().unwrap()) as usize
}
fn record(i: usize) -> (&'static str, &'static str, u8) {
    let start = (read(0) + 2) * 4;
    let data = &DATA[start + read(1 + i)..start + read(2 + i)];
    let (a, b) = data[2..].split_at(data[1] as usize);
    (
        std::str::from_utf8(a).unwrap(),
        std::str::from_utf8(b).unwrap(),
        data[0],
    )
}
pub fn variant(word: &str) -> Option<(&'static str, u8)> {
    let (mut lo, mut hi) = (0, read(0));
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let (a, b, kind) = record(mid);
        match word.cmp(a) {
            std::cmp::Ordering::Less => hi = mid,
            std::cmp::Ordering::Greater => lo = mid + 1,
            std::cmp::Ordering::Equal => return Some((b, kind)),
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variant_table() {
        let mut prev = "";
        for i in 0..read(0) {
            let (a, b, k) = record(i);
            assert!(a > prev && k <= 3);
            assert!(crate::words::is_ru_word(a) && crate::words::is_ru_word(b));
            assert_eq!(a == b, k == 0);
            assert_eq!(variant(a), Some((b, k)));
            prev = a;
        }
    }
    #[test]
    fn gate_reference() {
        let x = [
            0.7792349,
            0.6,
            0.16666667,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            1.,
            0.,
            1.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.405,
            0.5833333,
            0.14000002,
            0.19666666,
            -0.52703047,
            0.,
            1.0166667,
            0.15034816,
            0.2004642,
            0.,
            1.,
            0.,
        ];
        assert!((gate(&x) + 1.1009941).abs() < 0.00005);
    }
}
