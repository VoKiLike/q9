// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Логика решений: дополнить (complete), исправить (fix), удержать (guard).
//! Порт `makes_sense/firmware/keyboard/keyboard.c` + `predict.py` на уровень «строка текста».

use crate::guard::{self, GuardResult};
use crate::model::Model;
use crate::symbols::{is_ru_letter, letter_symbol, window, CONTEXT, SPACE};
use crate::words::{edit_kind, Dictionary, EditKind, MAX_CANDIDATES, MAX_WORD, MIN_FIX_LETTERS};

pub const MAX_ANSWER: usize = 16;
pub const PENALTY: f32 = 2.0;
pub const MIN_GAIN: f32 = 0.0;
pub const FIX_AT: f32 = 0.97;

#[derive(Clone, Debug)]
pub struct Completion {
    /// Символы, которые нужно вставить после курсора (хвост слова и, возможно, знак).
    pub continuation: String,
    /// Полное слово (набранная часть + продолжение) для показа пользователю.
    pub word: String,
    /// Относительный вес варианта среди рассмотренных кандидатов.
    pub chance: f32,
    /// Ожидаемая экономия нажатий (значение, по которому выбирается лучший префикс).
    pub expected_gain: f32,
}

#[derive(Clone, Debug)]
pub struct Fix {
    pub from: String,
    pub to: String,
    pub confidence: f32,
    pub kind: EditKind,
}

pub struct Engine {
    pub model: Option<Model>,
    pub dict: Dictionary,
    pub abuse_enabled: bool,
}

fn russian(c: char) -> bool {
    is_ru_letter(c) || matches!(c, 'А'..='Я' | 'Ё')
}
fn plain_case(s: &str) -> bool {
    s.chars().skip(1).all(char::is_lowercase) || s.chars().all(char::is_uppercase)
}
fn safe_boundary(s: &str) -> bool {
    s.chars()
        .next_back()
        .is_none_or(|c| c.is_whitespace() || "«(“\"[—,!?".contains(c))
}
fn last_word(context: &str) -> &str {
    let mut start = context.len();
    for (i, c) in context.char_indices().rev() {
        if russian(c) {
            start = i;
        } else {
            break;
        }
    }
    &context[start..]
}

fn recase(fixed: &str, typed: &str) -> String {
    let typed_chars: Vec<char> = typed.chars().collect();
    let all_caps = typed_chars.len() > 1 && typed_chars.iter().all(|c| c.is_uppercase());
    let first_cap = typed_chars.first().is_some_and(|c| c.is_uppercase());
    fixed
        .chars()
        .enumerate()
        .map(|(i, c)| {
            if (all_caps || (i == 0 && first_cap)) && c.is_lowercase() {
                c.to_uppercase().next().unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

fn protected(before: &str, typed: &str, lower: &str) -> bool {
    let mid_sentence = before.trim_end().ends_with(char::is_alphabetic);
    typed.starts_with(char::is_uppercase)
        && !typed.chars().all(char::is_uppercase)
        && (mid_sentence
            || ["ова", "ева", "ина", "ский", "ская", "ич"]
                .iter()
                .any(|s| lower.ends_with(s)))
}

impl Engine {
    pub fn new(model: Option<Model>, dict: Dictionary) -> Engine {
        Engine {
            model,
            dict,
            abuse_enabled: true,
        }
    }

    /// Rank a small shortlist. Context can resolve close calls, but a tiny
    /// character model cannot override an overwhelming lexical prior.
    fn context_scores(&mut self, before: &str, choices: &[String]) -> Vec<f32> {
        let mut scores = vec![0.; choices.len()];
        let Some(model) = self.model.as_mut() else {
            return scores;
        };
        if choices.len() < 2 {
            return scores;
        }
        let (_, tokens) = window(before, CONTEXT - MAX_WORD - 2);
        model.reset();
        let mut head = Vec::new();
        for t in tokens {
            head = model.step(t as usize)
        }
        if head.is_empty() {
            return scores;
        }
        let base = model.length();
        for (i, w) in choices.iter().enumerate() {
            model.truncate(base);
            let mut next = head.clone();
            for symbol in w.chars().filter_map(letter_symbol) {
                scores[i] += next[symbol as usize];
                next = model.step(symbol as usize);
            }
            scores[i] = (scores[i] + next[SPACE as usize]) / (1 + w.chars().count()) as f32;
        }
        model.clear_cache();
        let best = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        for x in &mut scores {
            *x = ((*x - best) * 1.5).clamp(-1.6, 0.)
        }
        scores
    }

    pub fn complete(&mut self, context: &str) -> Option<Completion> {
        let word = last_word(context);
        let before = &context[..context.len() - word.len()];
        if !safe_boundary(before)
            || !plain_case(word)
            || !(3..MAX_WORD).contains(&word.chars().count())
        {
            return None;
        }
        let prefix = word.to_lowercase();
        let top = self.dict.top_by_freq(&prefix, 6, 6000);
        let choices: Vec<_> = top.iter().map(|(w, _)| w.to_string()).collect();
        let mut scores: Vec<_> = top.iter().map(|(_, f)| (*f as f32).ln()).collect();
        if top.first()?.1 < 32 {
            return None;
        }
        let context = self.context_scores(before, &choices);
        for (a, b) in scores.iter_mut().zip(context) {
            *a += b
        }
        let (i, chance) = winner(&scores)?;
        let target = recase(&choices[i], word);
        let continuation = target.strip_prefix(word)?.to_string();
        let n = continuation.chars().count();
        let gain = chance * (n as f32 - 1.) - (1. - chance) * PENALTY;
        // Avoid interrupting running text with weak completions.
        let min_chance = if before.trim().is_empty() { 0.64 } else { 0.78 };
        if n > MAX_ANSWER || gain <= MIN_GAIN || chance < min_chance {
            return None;
        }
        Some(Completion {
            continuation,
            word: target,
            chance,
            expected_gain: gain,
        })
    }

    pub fn fix(&mut self, before: &str, typed: &str) -> Option<Fix> {
        self.suggest_fix(before, typed)
            .filter(|f| f.confidence >= FIX_AT)
    }

    pub fn suggest_fix(&mut self, before: &str, typed: &str) -> Option<Fix> {
        if typed.len() > 2 * (MAX_WORD + 1) {
            return None;
        }
        let lower = typed.to_lowercase();
        if self.dict.has_priors()
            && (8..=44).contains(&lower.len())
            && plain_case(typed)
            && safe_boundary(before)
        {
            if let Some((target, mode)) = crate::decision::variant(&lower) {
                if mode == 0 {
                    return None;
                }
                if self.dict.contains(target) {
                    let guarded = protected(before, typed, &lower)
                        || (typed.chars().all(char::is_uppercase) && typed.len() <= 10);
                    if mode == 1 && !guarded {
                        // Only the normal model can promote phonetic equivalence
                        // to an automatic edit in the most conservative preset.
                        if let Some(prediction) = self.ranked_fix(before, typed) {
                            if prediction.to.to_lowercase() == target
                                && prediction.confidence >= 0.9993
                            {
                                return Some(prediction);
                            }
                        }
                    }
                    let confidence = if guarded {
                        0.87
                    } else {
                        match mode {
                            1 => 0.993,
                            2 => 0.975,
                            _ => 0.9995,
                        }
                    };
                    return Some(Fix {
                        from: typed.into(),
                        to: recase(target, typed),
                        confidence,
                        kind: EditKind::Variant,
                    });
                }
            }
        }
        self.ranked_fix(before, typed)
    }

    fn ranked_fix(&mut self, before: &str, typed: &str) -> Option<Fix> {
        let mut features = [0.; 32];
        let mut f = self.assess(before, typed, |x| features = x)?;
        if self.dict.has_priors() {
            f.confidence = crate::decision::score(&features, f.confidence);
        }
        Some(f)
    }

    /// The offline trainer receives exactly the same features as production.
    pub fn assess(
        &mut self,
        before: &str,
        typed: &str,
        observe: impl FnOnce([f32; 32]),
    ) -> Option<Fix> {
        let n = typed.chars().count();
        if !(MIN_FIX_LETTERS + 2..=MAX_WORD + 1).contains(&n)
            || !plain_case(typed)
            || !safe_boundary(before)
        {
            return None;
        }
        let lower = typed.to_lowercase();
        if !lower.chars().all(is_ru_letter) || self.dict.contains(&lower) {
            return None;
        }
        let candidates = self.dict.one_edit_candidates(&lower, MAX_CANDIDATES);
        let mut ranked: Vec<_> = candidates
            .into_iter()
            .filter_map(|w| {
                let f = self.dict.freq(w)?;
                if f < 6 || w.len() < 8 {
                    return None;
                }
                let kind = edit_kind(w, &lower);
                let bias = match kind {
                    EditKind::Doubled | EditKind::Swapped => 2.8,
                    EditKind::NearKey | EditKind::ExtraNear => 1.2,
                    EditKind::Missing => 0.7,
                    _ => -0.7,
                };
                let mut score = (f as f32).ln() + bias;
                // Longer misspellings and adjacent swaps are less ambiguous.
                score += match n {
                    4 => -1.6,
                    5 => -0.5,
                    6 => 0.0,
                    7 => 0.9,
                    _ => 1.7,
                };
                if kind == EditKind::Swapped && n >= 6 {
                    score += 1.0;
                }
                if w.chars().next() != lower.chars().next() && kind != EditKind::Swapped {
                    score -= 1.5
                }
                let pair = crate::ranker::score(&lower, w, f);
                let prior = score - if n <= 5 { 5.4 } else { 4.1 };
                let spelling = crate::ranker::spelling(&lower, w);
                let weak = matches!(
                    kind,
                    EditKind::FarKey | EditKind::NearKey | EditKind::ExtraNear | EditKind::ExtraFar
                ) && spelling == 0.;
                let risk = if weak && n <= 6 {
                    1.6
                } else if weak {
                    0.7
                } else {
                    0.
                };
                let len_bias = if n <= 4 {
                    0.4
                } else if n == 5 {
                    2.1
                } else {
                    2.75
                };
                let mut score = 0.4 * prior + 0.8 * pair + spelling + len_bias - risk;
                if let Some(q) = self.dict.edit_prior(w) {
                    let modern = (q.saturating_sub(1) as f32) / 12.;
                    score += 0.38 * (modern - (f as f32).ln() - 2.).clamp(-5., 3.);
                    if q == 0 {
                        score -= 2.2
                    }
                    if lower.ends_with("мься") && w.ends_with("мся") {
                        score += 3.0
                    }
                    if lower.ends_with("шься") && !w.ends_with("шься") {
                        score -= 1.5
                    }
                }
                Some((w.to_owned(), score))
            })
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        ranked.truncate(6);
        if ranked.is_empty() {
            return None;
        }
        let (words, mut scores): (Vec<_>, Vec<_>) = ranked.into_iter().unzip();
        let lm = self.context_scores(before, &words);
        for (s, c) in scores.iter_mut().zip(lm) {
            *s += c
        }
        // Abstention competes with the edits. Scores are heuristic, not
        // calibrated probabilities of spelling correctness.
        for s in &mut scores {
            *s *= 1.56;
        }
        scores.push(0.);
        let (i, confidence) = winner(&scores)?;
        if confidence < 0.42 {
            return None;
        }
        let best = words.get(i)?;
        let freq = self.dict.freq(best)?;
        let mut x = [0f32; 32];
        x[..24].copy_from_slice(&crate::ranker::features(&lower, best, freq));
        x[24] = crate::ranker::score(&lower, best, freq).clamp(-8., 8.) / 4.;
        x[25] = crate::ranker::spelling(&lower, best) / 2.;
        x[26] = self.dict.edit_prior(best).unwrap_or(100) as f32 / 120.;
        x[27] = (scores[i] / 8.).clamp(-2., 2.);
        let runner = scores
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, s)| *s)
            .fold(0., f32::max);
        x[28] = ((scores[i] - runner) / 6.).clamp(-2., 2.);
        x[29] = (words.len() - 1) as f32 / 5.;
        x[30] = f32::from(typed.starts_with(char::is_uppercase));
        x[31] = f32::from(lower.ends_with("ся") && best.ends_with("ся"));
        observe(x);
        // A trailing letter often marks a different inflection or a surname.
        // Leave it for manual confirmation, except accidental doubling.
        let kind = edit_kind(best, &lower);
        let suffix = lower.starts_with(best) && kind != EditKind::Doubled;
        let name = protected(before, typed, &lower);
        // Preserve conversational emphasis such as «оочень» and «урааа».
        let mut letters = lower.chars();
        let first = letters.next().unwrap();
        let emphasis = "аеиоуыэюяё".contains(first) && letters.next() == Some(first)
            || lower
                .as_bytes()
                .windows(6)
                .step_by(2)
                .any(|w| w[..2] == w[2..4] && w[..2] == w[4..]);
        // A four-letter substitution is easy to mistake for an abbreviation.
        // Dropped letters are substantially less ambiguous than rewrites.
        let short = n == 4 && !matches!(kind, EditKind::Missing | EditKind::Swapped);
        let confidence = if suffix || name || emphasis || short {
            confidence.min(0.71)
        } else {
            confidence
        };
        Some(Fix {
            from: typed.to_owned(),
            to: recase(best, typed),
            confidence,
            kind,
        })
    }

    /// Guard: нужно ли удержать Enter.
    pub fn guard(&self, text: &str) -> GuardResult {
        let mut r = guard::check(text);
        if !self.abuse_enabled && r.reason == Some("abuse") {
            r.hold = false;
            r.reason = None;
            r.score = 0.0;
        }
        r
    }
}

fn winner(scores: &[f32]) -> Option<(usize, f32)> {
    let (i, &best) = scores
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    let sum: f32 = scores.iter().map(|s| (s - best).exp()).sum();
    sum.is_finite().then_some((i, 1. / sum))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Dictionary;

    fn dict() -> Dictionary {
        let words = [
            "привет",
            "приветик",
            "пример",
            "мир",
            "дом",
            "дома",
            "домашний",
            "пора",
            "поработать",
            "программирование",
        ];
        let freqs = [
            5_000_000, 10_000, 3_000_000, 4_000_000, 3_000_000, 2_500_000, 500_000, 1_500_000,
            100_000, 200_000,
        ];
        Dictionary::build(
            words.iter().map(|s| s.to_string()).collect(),
            freqs.to_vec(),
        )
    }

    #[test]
    fn dictionary_only_completion() {
        let mut e = Engine::new(None, dict());
        let c = e.complete("прив").expect("должно дополнить");
        assert_eq!(c.continuation, "ет");
        assert_eq!(c.word, "привет");
        assert!(e.complete("фыв").is_none());
        // после точки с пробелом не подсказываем
        assert!(e.complete("привет. ").is_none());
    }

    #[test]
    fn dictionary_only_fix() {
        let mut e = Engine::new(None, dict());
        let f = e.fix("это ", "превет").expect("должно исправить");
        assert_eq!(f.to, "привет");
        assert!(e.fix("это ", "привет").is_none());
        let f2 = e.fix("", "Прмиер").expect("должно исправить перестановку");
        // «Прмиер» -> «Пример» (перестановка), регистр сохраняется
        assert_eq!(f2.to, "Пример");
        assert_eq!(f2.kind, EditKind::Swapped);
    }
}
