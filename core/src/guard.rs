// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Guard: удержание Enter, если сообщение похоже на секрет или прямую угрозу.
//! Упрощённый, но детерминированный аналог 4-КБ guard из прошивки: сканер секретов
//! (PIN/пароль/код рядом с цифрами, номера карт по алгоритму Луна) + словарь угроз.

#[derive(Clone, Debug)]
pub struct GuardResult {
    pub hold: bool,
    pub reason: Option<&'static str>,
    pub score: f32,
}

const SECRET_KEYWORDS: &[&str] = &[
    "пин",
    "pin",
    "пароль",
    "пасс",
    "password",
    "passw",
    "код",
    "cvv",
    "cvc",
    "секрет",
    "кодовое слово",
    "ответ на секретный",
];

const THREATS: &[&str] = &[
    "убью",
    "убей тебя",
    "прикончу",
    "зарежу",
    "изувечу",
    "взорву",
    "заложу бомбу",
    "сожгу тебя",
    "найду тебя и",
    "тебе не жить",
    "покалечу",
];

fn is_luhn_valid(digits: &[u8]) -> bool {
    let mut sum = 0u32;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut v = (d - b'0') as u32;
        if double {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
        double = !double;
    }
    sum.is_multiple_of(10)
}

/// Ищем 16-значные последовательности (с пробелами/дефисами внутри), проходящие Луна.
fn card_number(text: &str) -> bool {
    let mut digits: Vec<u8> = Vec::new();
    for ch in text.chars().chain(std::iter::once('\n')) {
        if ch.is_ascii_digit() {
            digits.push(ch as u8);
        } else if ch == ' ' || ch == '-' || ch == '\u{00a0}' {
            continue;
        } else {
            if digits.len() == 16
                && digits.iter().any(|&d| d != digits[0])
                && is_luhn_valid(&digits)
            {
                return true;
            }
            digits.clear();
        }
    }
    false
}

fn has_digit_run(s: &str, min_len: usize) -> bool {
    let mut run = 0usize;
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            run += 1;
            if run >= min_len {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn secret(text: &str) -> Option<&'static str> {
    let low = text.to_lowercase();
    if card_number(&low) {
        return Some("card");
    }
    for kw in SECRET_KEYWORDS {
        let mut from = 0usize;
        while let Some(rel) = low[from..].find(kw) {
            let start = from + rel + kw.len();
            from = start;
            if low[..start - kw.len()]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
                || low[start..].chars().next().is_some_and(char::is_alphabetic)
            {
                continue;
            }
            let end = start
                + low[start..]
                    .char_indices()
                    .nth(40)
                    .map_or(low.len() - start, |t| t.0);
            let after = &low[start..end];
            if has_digit_run(after, if matches!(*kw, "cvv" | "cvc") { 3 } else { 4 }) {
                return Some("pin");
            }
            // «пароль: qwerty» — слово без пробелов сразу после ключевого слова
            let trimmed = after.trim_start_matches([' ', ':', '=', '-', '—']);
            if kw.contains("парол") || kw.starts_with("passw") {
                if let Some(token) = trimmed.split_whitespace().next() {
                    if token.chars().count() >= 4
                        && (after.trim_start().starts_with([':', '='])
                            || token
                                .chars()
                                .any(|c| c.is_ascii_digit() || c.is_ascii_alphabetic()))
                    {
                        return Some("password");
                    }
                }
            }
            from = start;
            if from >= low.len() {
                break;
            }
        }
    }
    None
}

fn abuse(text: &str) -> Option<f32> {
    let low = text.to_lowercase();
    let mut hits = 0usize;
    for t in THREATS {
        if low.match_indices(t).any(|(i, _)| {
            !low[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphabetic)
                && !low[i + t.len()..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphabetic)
        }) {
            hits += 1;
        }
    }
    if hits == 0 {
        None
    } else {
        Some((0.6 + 0.1 * hits as f32).min(0.95))
    }
}

/// Проверить сообщение перед отправкой (Enter).
pub fn check(text: &str) -> GuardResult {
    if let Some(reason) = secret(text) {
        return GuardResult {
            hold: true,
            reason: Some(reason),
            score: 0.9,
        };
    }
    if let Some(score) = abuse(text) {
        return GuardResult {
            hold: true,
            reason: Some("abuse"),
            score,
        };
    }
    GuardResult {
        hold: false,
        reason: None,
        score: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_and_passwords_hold() {
        assert!(check("мой пин 4921").hold);
        assert!(check("код из смс: 48213").hold);
        assert!(check("пароль: qwerty123").hold);
        assert!(!check("привет, как дела?").hold);
        assert!(!check("код программы лежит в репозитории").hold);
    }

    #[test]
    fn luhn_cards_hold() {
        assert!(check("карта 4111 1111 1111 1111").hold);
        assert!(!check("номер заказа 1234 5678 9012 3456").hold);
    }

    #[test]
    fn threats_hold() {
        let g = check("я тебя убью");
        assert!(g.hold);
        assert_eq!(g.reason, Some("abuse"));
    }
}
