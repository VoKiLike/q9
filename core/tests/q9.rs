// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
use rusklm_core::{guard, symbols, Dictionary, Engine, Model};
use std::sync::{Mutex, MutexGuard, OnceLock};

fn engine() -> MutexGuard<'static, Engine> {
    static E: OnceLock<Mutex<Engine>> = OnceLock::new();
    E.get_or_init(|| {
        Mutex::new(Engine::new(
            Some(Model::open(include_bytes!("../../data/model.bin").to_vec()).unwrap()),
            Dictionary::from_bytes(include_bytes!("../../data/words.bin")).unwrap(),
        ))
    })
    .lock()
    .unwrap_or_else(|e| e.into_inner())
}

#[test]
fn deployed_keyboard() {
    let mut e = engine();
    for (from, to) in [
        ("Превет", "Привет"),
        ("приветт", "привет"),
        ("ПРИВТЕ", "ПРИВЕТ"),
        ("рпивет", "привет"),
        ("спосибо", "спасибо"),
        ("пожалуста", "пожалуйста"),
        ("здраствуйте", "здравствуйте"),
        ("севодня", "сегодня"),
        ("клавиатруа", "клавиатура"),
    ] {
        assert_eq!(
            e.fix("", from).map(|f| f.to),
            Some(to.to_string()),
            "{from}"
        );
    }
}
#[test]
fn leaves_valid_and_protected_words() {
    let mut e = engine();
    for w in [
        "привет",
        "приветик",
        "Пожалуйста",
        "проекта",
        "приветствовали",
        "несовершеннолетними",
        "программирования",
        "ёлка",
    ] {
        assert!(e.dict.contains(&w.to_lowercase()), "missing {w}");
        assert!(e.fix("", w).is_none());
    }
    for w in ["QBiX", "ПриВетт", "abcпревет", "12345", "ёж", "Тест_1"] {
        assert!(e.fix("", w).is_none());
    }
    for prefix in ["@", "https://", "root.", "_", "#", "username1"] {
        assert!(e.fix(prefix, "превет").is_none());
        assert!(e.complete(&format!("{prefix}прив")).is_none());
    }
}
#[test]
fn complete_reconstructs_case() {
    let mut e = engine();
    for (from, to) in [
        ("прив", "привет"),
        ("ПРИВ", "ПРИВЕТ"),
        ("Прив", "Привет"),
        ("Здравст", "Здравствуйте"),
    ] {
        let c = e.complete(from).unwrap();
        assert_eq!(c.word, to);
        assert_eq!(format!("{from}{}", c.continuation), to);
    }
    for s in [" ", "", "abcd", "фы", "ПривЕ", "Привет. ", "компьютер123"] {
        assert!(e.complete(s).is_none())
    }
}
#[test]
fn rejects_broken_files() {
    for b in [
        &b"MSW1\xff\xff\xff\xff"[..],
        &b"MSW2\0\0\0\0\0\0\0\0\0\0\0\0\x01"[..],
        b"bad",
    ] {
        assert!(Dictionary::from_bytes(b).is_err());
    }
    let bytes = include_bytes!("../../data/model.bin");
    let mut b = bytes.to_vec();
    b[12..16].fill(0);
    assert!(Model::open(b).is_err());
    assert!(Model::open(bytes[..bytes.len() - 1].to_vec()).is_err());
}
#[test]
fn model_normalized_and_reusable() {
    let mut e = engine();
    let m = e.model.as_mut().unwrap();
    m.reset();
    let first = m.step(symbols::BOS as usize);
    assert!((first.iter().map(|x| x.exp()).sum::<f32>() - 1.).abs() < 1e-4);
    for _ in 1..symbols::CONTEXT {
        m.step(9);
    }
    assert!(m.step(9).iter().all(|v| *v == f32::NEG_INFINITY));
    m.clear_cache();
    assert_eq!(first, m.step(symbols::BOS as usize));
}
#[test]
fn guard_word_boundaries() {
    for text in [
        "пароль нужно обновить",
        "штрихкод 123456",
        "тут код",
        "отладка кода 1234",
        "спина 1234",
        "убьют",
        "0000 0000 0000 0000",
    ] {
        assert!(!guard::check(text).hold, "{text}");
    }
    for text in [
        "cvv: 123",
        "пин 4921",
        "пароль: фыва",
        "код из сообщения 4567",
        "я тебя убью",
    ] {
        assert!(guard::check(text).hold, "{text}");
    }
    let mut e = engine();
    e.abuse_enabled = false;
    assert!(!e.guard("я тебя убью").hold);
    assert!(e.guard("мой код 1234").hold);
    e.abuse_enabled = true;
}

#[test]
fn ambiguous_endings_and_emphasis_are_manual_only() {
    let mut e = engine();
    for word in ["Волкова", "оочень", "приветтт", "суммму"] {
        assert!(e.suggest_fix("", word).is_none_or(|f| f.confidence < 0.90));
    }
    assert!(e.fix("", "приветт").is_some());
    assert!(e.fix("Врач ", "Превет").is_none());
}

#[test]
fn shtrikh_matches_export_reference() {
    // Independent float32 forward pass using the exported matrices in NumPy.
    for (a, b, f, expected) in [
        ("назнмачался", "назначался", 29, 4.4572954),
        ("днцм", "днём", 4990, 1.2064316),
        ("днцм", "днем", 8220, -1.8664784),
    ] {
        let logit = rusklm_core::ranker::score(a, b, f);
        assert!((logit - expected).abs() < 0.00005, "{logit}");
    }
}

#[test]
fn shtrikh_respects_typed_and_ambiguous_forms() {
    let mut e = engine();
    for s in [
        "делается",
        "делаться",
        "делаются",
        "встретишься",
        "встретиться",
        "сделай",
        "пользователь",
        "показалось",
        "Штрих",
    ] {
        assert!(e.fix("", s).is_none(), "{s}");
    }
    for (from, to) in [
        ("хочеться", "хочется"),
        ("здраствуйте", "здравствуйте"),
        ("пожалуста", "пожалуйста"),
    ] {
        assert_eq!(e.fix("мне ", from).map(|f| f.to), Some(to.into()));
    }
    assert!(e.fix("", "днцм").is_none());
}
