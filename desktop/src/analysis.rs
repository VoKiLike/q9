use crate::weights::W;
use q9_desktop::{Options, has, root};
use regex::Regex;
use rusklm_core::{Dictionary, Engine, Model, guard, predict};
use std::sync::LazyLock;
pub fn load() -> Result<Engine, String> {
    let data = root().join("data");
    let read = |name: &str| std::fs::read(data.join(name)).map_err(|e| e.to_string());
    let dict = Dictionary::from_bytes(&read("words.bin")?)?;
    Ok(Engine::new(Some(Model::open(read("model.bin")?)?), dict))
}
pub fn danger(text: &str, o: &Options) -> Option<&'static str> {
    if !o.guard {
        return None;
    }
    match guard::check(text).reason {
        Some("pin") => Some("Возможный код"),
        Some("password") => Some("Возможный пароль"),
        Some("card") => Some("Похоже на номер карты"),
        Some("abuse") if o.threats => Some("Возможная угроза"),
        _ => None,
    }
}
#[derive(Clone, Debug)]
pub struct Edit {
    pub from: String,
    pub to: String,
    pub auto: bool,
    pub correction: bool,
    pub layout: Option<crate::layout::Language>,
}
pub fn analyze(e: &mut Engine, text: &str, o: &Options, boundary: bool) -> Option<Edit> {
    if !o.active || text.is_empty() {
        return None;
    }
    if let Some(mut edit) = crate::layout::detect(&e.dict, text, o, false) {
        edit.auto &= boundary;
        return Some(edit);
    }
    if o.fix
        && o.commas
        && let Some(mut c) = comma(text, o)
    {
        if c.auto
            && boundary
            && let Some(x) = word(e, text, o, true)
            && x.auto
            && let Some(pre) = c.to.strip_suffix(&x.from)
        {
            let combined = format!("{pre}{}", x.to);
            if combined.chars().count() <= 26 {
                c.to = combined
            }
        }
        return Some(c);
    }
    word(e, text, o, boundary)
}
fn word(e: &mut Engine, text: &str, o: &Options, boundary: bool) -> Option<Edit> {
    let ctx = text
        .strip_suffix([' ', '\u{a0}', '.', ',', '!', '?', ';', ':', '…'])
        .unwrap_or(text);
    let sep = &text[ctx.len()..];
    let end = !sep.is_empty();
    if end && !boundary {
        return None;
    }
    let n = ctx
        .chars()
        .rev()
        .take_while(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё'))
        .count();
    if !(3..=25).contains(&n) {
        return None;
    }
    let token = &ctx[ctx.len() - n * 2..];
    if has(&o.words, token) {
        return None;
    }
    let flags = o.fix as i32 | ((o.complete && !end) as i32) << 1 | (end as i32) << 2;
    if flags & 3 == 0 {
        return None;
    }
    let (to, score) = predict(e, ctx, n, flags)?;
    if score == 0 || end && score < 0 {
        return None;
    }
    Some(Edit {
        from: format!("{token}{sep}"),
        to: format!("{to}{sep}"),
        auto: end && o.auto && score >= o.threshold,
        layout: None,
        correction: score > 0,
    })
}
static RULES: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    let end = r"(?: [А-ЯЁа-яё]{1,15})?[ .!?;:…]?";
    [
        r" {1,3}, {0,3}",
        r" {0,3}, {0,3}(?<next>[А-ЯЁа-яё]{1,20})END",
        r",? (?<join>но|а),? (?<phrase>к сожалению|к счастью|без сомнения),? ",
        r" (?<join>а|но) (?<next>[А-ЯЁа-яё]{0,18})END",
    ]
    .map(|s| {
        Regex::new(&format!(
            r"(?:^|[\s«(—])(?<prev>[А-ЯЁа-яё]{{1,32}})(?<suffix>{})\z",
            s.replace("END", end)
        ))
        .unwrap()
    })
});
static LABELS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(include_str!("labels.txt").trim()).unwrap());
fn comma(text: &str, o: &Options) -> Option<Edit> {
    if !text.contains(',') && !text.contains(" но ") && !text.contains(" а ") {
        return None;
    }
    let (i, m) = RULES
        .iter()
        .enumerate()
        .find_map(|(i, r)| r.captures(text).map(|m| (i, m)))?;
    let get = |key: &str| m.name(key).map_or("", |x| x.as_str());
    if ["prev", "next", "join"]
        .iter()
        .any(|s| has(&o.words, get(s)))
    {
        return None;
    }
    let from = get("suffix");
    let to = match i {
        0 => {
            if text.ends_with(' ') {
                ", ".into()
            } else {
                ",".into()
            }
        }
        1 => format!(", {}", &text[m.name("next")?.start()..]),
        _ => {
            let prev = get("prev").to_lowercase();
            let p = prev.as_str();
            let j = get("join");
            let special = matches!(
                p,
                "ну" | "так" | "от" | "буква" | "буквы" | "класс" | "пункт" | "без"
            );
            let len = p.chars().count();
            let score = W
                .iter()
                .zip([
                    true,
                    true,
                    j.starts_with(char::is_uppercase),
                    j == "но",
                    special,
                    len >= 3,
                    len >= 5,
                ])
                .filter(|(_, b)| *b)
                .map(|(w, _)| w)
                .sum::<f64>();
            if score <= 2.
                || len == 1 && p != "я"
                || j == "а" && (LABELS.is_match(p) || matches!(p, "ну" | "так"))
                || j == "но"
                    && matches!(
                        p,
                        "никаких"
                            | "без"
                            | "одно"
                            | "одним"
                            | "своё"
                            | "свое"
                            | "есть"
                            | "союз"
                            | "слово"
                    )
                || matches!(p, "но" | "или" | "что")
            {
                return None;
            }
            if i == 2 {
                format!(", {j}, {}, ", get("phrase"))
            } else {
                format!(",{from}")
            }
        }
    };
    if from == to || from.chars().count() > 26 || to.chars().count() > 26 {
        return None;
    }
    Some(Edit {
        from: from.into(),
        to,
        auto: i != 2 && o.auto,
        correction: true,
        layout: None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn punctuation() {
        let o = Options::default();
        for s in ["Буква а ", "Одно но ", "Ну а ", "нота ", "Он, но ", "3,14 "]
        {
            assert!(comma(s, &o).is_none(), "{s}")
        }
        for (s, t) in [
            ("Хотел но ", ", но "),
            ("слово ,текст ", ", текст "),
            ("Он , ", ", "),
        ] {
            assert_eq!(comma(s, &o).unwrap().to, t)
        }
        assert!(!comma("Хотел, но к сожалению ", &o).unwrap().auto)
    }
}
