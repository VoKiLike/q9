// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Instant;

use rusklm_core::engine::Engine;
use rusklm_core::model::Model;
use rusklm_core::words::Dictionary;

const USAGE: &str = "\
rusklm — русское ядро клавиатурного помощника

  rusklm info                         сведения о модели и словаре
  rusklm complete \"<контекст>\"        подсказка-дополнение для строки до курсора
  rusklm fix \"<до слова>\" \"<слово>\"   исправление слова (как после пробела)
  rusklm explain \"<до слова>\" \"<слово>\"   признаки предлагаемой правки
  rusklm guard \"<сообщение>\"          удержать ли Enter (секрет/угроза)
  rusklm simulate \"<строка>\"          прогон: подсказки и исправления по мере набора
  rusklm next \"<контекст>\"            топ-5 следующих символов по модели (отладка/сверка)
  rusklm serve [--port N]             API на 127.0.0.1 для локальных программ
  rusklm bench [n]                    замер скорости

Опции: --model <data/model.bin>  --words <data/words.bin>  --no-abuse
Если файл модели не найден, ядро работает в режиме словаря (дополнение по частоте).
";

struct Paths {
    model: Option<PathBuf>,
    words: PathBuf,
}

fn resolve(explicit: Option<String>, name: &str) -> Option<PathBuf> {
    if let Some(p) = explicit {
        let p = PathBuf::from(p);
        return p.exists().then_some(p);
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    cands.push(PathBuf::from("data").join(name));
    cands.push(PathBuf::from("..").join("data").join(name));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("data").join(name));
            cands.push(dir.join("..").join("..").join("data").join(name));
            cands.push(dir.join("..").join("..").join("..").join("data").join(name));
        }
    }
    if let Ok(v) = std::env::var(format!(
        "RUSKLM_{}",
        name.split('.').next().unwrap_or(name).to_uppercase()
    )) {
        let p = PathBuf::from(v);
        if p.exists() {
            return Some(p);
        }
    }
    cands.into_iter().find(|p| p.exists())
}

fn parse_paths(args: &[String]) -> Result<Paths, String> {
    let mut model = None;
    let mut words = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--model" => {
                i += 1;
                model = args.get(i).cloned();
            }
            "--words" => {
                i += 1;
                words = args.get(i).cloned();
            }
            _ => {}
        }
        i += 1;
    }
    let model = resolve(model, "model.bin");
    let words = resolve(words, "words.bin").ok_or_else(|| {
        "не найден словарь data/words.bin — соберите его: python tools/build_dict.py".to_string()
    })?;
    Ok(Paths { model, words })
}

fn load_engine(args: &[String]) -> Result<Engine, String> {
    let paths = parse_paths(args)?;
    let dict = Dictionary::from_bytes(&fs::read(&paths.words).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{}: {e}", paths.words.display()))?;
    let model = match paths.model {
        Some(p) => Some(
            Model::open(fs::read(&p).map_err(|e| e.to_string())?)
                .map_err(|e| format!("{}: {e}", p.display()))?,
        ),
        None => None,
    };
    let mut e = Engine::new(model, dict);
    if args.iter().any(|a| a == "--no-abuse") {
        e.abuse_enabled = false;
    }
    Ok(e)
}

fn positional(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--model" | "--words" => i += 2,
            "--no-abuse" => i += 1,
            _ => {
                out.push(args[i].clone());
                i += 1;
            }
        }
    }
    out
}

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn json_field(body: &str, key: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()?
        .get(key)?
        .as_str()
        .map(str::to_owned)
}

fn send(mut stream: TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
    // Windows can send RST on close if an invalid request has unread bytes.
    // Finish the response before draining a small, bounded amount of input.
    if status.starts_with('4') {
        let _ = stream.shutdown(std::net::Shutdown::Write);
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(40)));
        let _ = std::io::copy(&mut stream.take(32 * 1024), &mut std::io::sink());
    }
}

fn handle(method: &str, path: &str, body: &str, engine: &mut Engine) -> (String, String) {
    let required = if path == "/health" { "GET" } else { "POST" };
    if method != required {
        return (
            "405 Method Not Allowed".into(),
            r#"{"error":"method"}"#.into(),
        );
    }
    let text_field = |name: &str| -> Option<String> {
        json_field(body, name).or_else(|| {
            let t = body.trim();
            (!t.is_empty() && !t.starts_with(['{', '['])).then(|| body.to_string())
        })
    };
    match path {
        "/health" => ("200 OK".into(), r#"{"ok":true}"#.into()),
        "/v1/complete" => {
            let Some(context) = text_field("context") else {
                return (
                    "400 Bad Request".into(),
                    r#"{"error":"нужно поле context"}"#.into(),
                );
            };
            match engine.complete(&context) {
                Some(c) => (
                    "200 OK".into(),
                    format!(
                        r#"{{"suggestion":{},"continuation":{},"chance":{:.4},"gain":{:.4}}}"#,
                        json_escape_opt(Some(&c.word)),
                        json_escape_opt(Some(&c.continuation)),
                        c.chance,
                        c.expected_gain
                    ),
                ),
                None => ("200 OK".into(), r#"{"suggestion":null}"#.into()),
            }
        }
        "/v1/fix" => {
            let before = json_field(body, "before").unwrap_or_default();
            let Some(word) = json_field(body, "word").or_else(|| json_field(body, "typed")) else {
                return (
                    "400 Bad Request".into(),
                    r#"{"error":"нужно поле word"}"#.into(),
                );
            };
            match engine.fix(&before, &word) {
                Some(f) => (
                    "200 OK".into(),
                    format!(
                        r#"{{"fix":{},"from":{},"to":{},"confidence":{:.4},"kind":"{:?}"}}"#,
                        json_escape_opt(Some(&f.to)),
                        json_escape_opt(Some(&f.from)),
                        json_escape_opt(Some(&f.to)),
                        f.confidence,
                        f.kind
                    ),
                ),
                None => ("200 OK".into(), r#"{"fix":null}"#.into()),
            }
        }
        "/v1/guard" => {
            let Some(text) = text_field("text") else {
                return (
                    "400 Bad Request".into(),
                    r#"{"error":"нужно поле text"}"#.into(),
                );
            };
            let g = engine.guard(&text);
            (
                "200 OK".into(),
                format!(
                    r#"{{"hold":{},"reason":{},"score":{:.3}}}"#,
                    g.hold,
                    json_escape_opt(g.reason),
                    g.score
                ),
            )
        }
        _ => (
            "404 Not Found".into(),
            r#"{"error":"неизвестный путь"}"#.into(),
        ),
    }
}

fn json_escape_opt(v: Option<&str>) -> String {
    serde_json::to_string(&v).unwrap_or_else(|_| "null".to_owned())
}

fn serve(args: &[String]) -> Result<(), String> {
    let mut engine = load_engine(args)?;
    let port: u16 = opt(args, "--port")
        .and_then(|s| s.parse().ok())
        .unwrap_or(8765);
    let listener =
        TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("порт {port}: {e}"))?;
    println!(
        "rusklm API: http://127.0.0.1:{port}/  (GET /health, POST /v1/complete /v1/fix /v1/guard)"
    );
    for stream in listener.incoming().flatten() {
        let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(2)));
        let response = read_request(&stream, port)
            .map(|(method, path, body)| handle(&method, &path, &body, &mut engine))
            .unwrap_or_else(|| {
                (
                    "400 Bad Request".into(),
                    r#"{"error":"invalid request"}"#.into(),
                )
            });
        send(stream, &response.0, &response.1);
    }
    Ok(())
}

fn read_request(mut stream: &TcpStream, port: u16) -> Option<(String, String, String)> {
    let start = Instant::now();
    let mut buffer = Vec::new();
    let mut block = [0; 4096];
    let mut header = None;
    loop {
        let remaining = std::time::Duration::from_secs(2).checked_sub(start.elapsed())?;
        stream.set_read_timeout(Some(remaining)).ok()?;
        let n = stream.read(&mut block).ok()?;
        if n == 0 {
            return None;
        }
        buffer.extend_from_slice(&block[..n]);
        if header.is_none() {
            if let Some(i) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                if i > 8192 {
                    return None;
                }
                let head = std::str::from_utf8(&buffer[..i]).ok()?;
                let mut lines = head.lines();
                let mut request = lines.next()?.split_ascii_whitespace();
                let method = request.next()?.to_owned();
                let path = request.next()?.split('?').next()?.to_owned();
                if !matches!(request.next()?, "HTTP/1.1" | "HTTP/1.0") || request.next().is_some() {
                    return None;
                }
                let mut size = None;
                let mut host = false;
                for line in lines {
                    let (name, value) = line.split_once(':')?;
                    let value = value.trim();
                    match name.trim().to_ascii_lowercase().as_str() {
                        "content-length" if size.is_none() => {
                            size = Some(value.parse::<usize>().ok()?)
                        }
                        "host"
                            if !host
                                && (value == format!("127.0.0.1:{port}")
                                    || value == format!("localhost:{port}")) =>
                        {
                            host = true
                        }
                        "host" | "origin" | "content-length" | "transfer-encoding" => return None,
                        _ => {}
                    }
                }
                let length = size.unwrap_or(0);
                if !host || length > 16384 {
                    return None;
                }
                header = Some((method, path, i + 4, length));
            } else if buffer.len() > 8192 {
                return None;
            }
        }
        if let Some((method, path, h, len)) = &header {
            if buffer.len() >= h + len {
                let body = std::str::from_utf8(&buffer[*h..h + len]).ok()?.to_owned();
                return Some((method.clone(), path.clone(), body));
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        print!("{USAGE}");
        return;
    }
    if let Err(e) = run(&args) {
        eprintln!("ошибка: {e}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let cmd = args[0].clone();
    let rest = &args[1..];
    let pos = positional(rest);
    match cmd.as_str() {
        "serve" => serve(rest),
        "info" => {
            println!("Q9 Штрих-1 · оценка опечаток · 24 → 24 → 1 · 625 параметров · фильтр 32 → 8 → 1 · 273 параметра");
            let paths = parse_paths(rest)?;
            let dict = Dictionary::from_bytes(&fs::read(&paths.words).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            println!("словарь: {} слов ({})", dict.len(), paths.words.display());
            match &paths.model {
                Some(p) => {
                    let bytes = fs::read(p).map_err(|e| e.to_string())?;
                    let m = Model::open(bytes)?;
                    println!(
                        "модель: {} ({} КБ, vocab {}, контекст {}, ширина {}, слоёв {}, heads {}, hidden {})",
                        p.display(),
                        fs::metadata(p).map(|m| m.len()).unwrap_or(0) / 1024,
                        m.vocab,
                        m.context,
                        m.width,
                        m.layers,
                        m.heads,
                        m.hidden
                    );
                }
                None => println!("модель: не найдена (режим словаря)"),
            }
            Ok(())
        }
        "complete" => {
            let context = pos.first().cloned().ok_or("нужен контекст")?;
            let mut e = load_engine(rest)?;
            match e.complete(&context) {
                Some(c) => println!(
                    "{}  (вес {:.0}%, выигрыш {:.2} нажатия; вставить: «{}»)",
                    c.word,
                    c.chance * 100.0,
                    c.expected_gain,
                    c.continuation
                ),
                None => println!("(молчит)"),
            }
            Ok(())
        }
        "explain" => {
            let before = pos.first().cloned().unwrap_or_default();
            let word = pos.get(1).cloned().ok_or("нужно слово")?;
            let mut e = load_engine(rest)?;
            let typed = word.to_lowercase();
            if let Some(f) = e.suggest_fix(&before, &word) {
                if f.kind == rusklm_core::words::EditKind::Variant {
                    let action = if f.confidence >= rusklm_core::engine::FIX_AT {
                        "автозамена"
                    } else {
                        "только подсказка"
                    };
                    println!(
                        "{} → {} · таблица вариантов · итог {:.4} · {}",
                        word, f.to, f.confidence, action
                    );
                    return Ok(());
                }
                let target = f.to.to_lowercase();
                let freq = e.dict.freq(&target).unwrap_or_default();
                let logit = rusklm_core::ranker::score(&typed, &target, freq);
                let spelling = rusklm_core::ranker::spelling(&typed, &target);
                let action = if f.confidence >= rusklm_core::engine::FIX_AT {
                    "автозамена"
                } else {
                    "только подсказка"
                };
                println!("{} → {} · {:?} · словарный вес {} · Штрих {:.2} · поправка за написание {:.2} · итог {:.4} · {}",word,f.to,f.kind,freq,logit,spelling,f.confidence,action);
            } else if e.dict.contains(&typed) {
                println!("Словарная форма. Оставить без изменений.");
            } else {
                println!("Нет подходящей замены или сработало ограничение ввода.");
            }
            Ok(())
        }
        "fix" => {
            let before = pos.first().cloned().unwrap_or_default();
            let word = pos.get(1).cloned().ok_or("нужно слово")?;
            let mut e = load_engine(rest)?;
            match e.fix(&before, &word) {
                Some(f) => println!(
                    "{} -> {}  (оценка {:.0}%, {:?})",
                    f.from,
                    f.to,
                    f.confidence * 100.0,
                    f.kind
                ),
                None => println!("(оставить как есть)"),
            }
            Ok(())
        }
        "guard" => {
            let text = pos.first().cloned().ok_or("нужен текст")?;
            let e = load_engine(rest)?;
            let g = e.guard(&text);
            if g.hold {
                println!(
                    "УДЕРЖАТЬ Enter ({}), уверенность {:.0}%",
                    g.reason.unwrap_or("?"),
                    g.score * 100.0
                );
            } else {
                println!("можно отправлять");
            }
            Ok(())
        }
        "simulate" => {
            let line = pos.first().cloned().ok_or("нужна строка")?;
            let mut e = load_engine(rest)?;

            println!("строка: {line}");
            let t0 = Instant::now();
            for (i, _) in line.char_indices().skip(1).chain([(line.len(), ' ')]) {
                let ctx = &line[..i];
                if let Some(c) = e.complete(ctx) {
                    println!(
                        "  после «{}…» -> {}  (Tab допишет «{}»)",
                        last_fragment(ctx),
                        c.word,
                        c.continuation
                    );
                }
                if let Some(before_space) = ctx.strip_suffix(' ') {
                    let word: String = before_space
                        .chars()
                        .rev()
                        .take_while(|c| c.is_alphabetic())
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    if word.chars().count() >= 2 {
                        let before = &before_space[..before_space.len() - word.len()];
                        if let Some(f) = e.fix(before, &word) {
                            println!(
                                "  пробел после «{}» -> исправить на «{}» ({:.0}%)",
                                f.from,
                                f.to,
                                f.confidence * 100.0
                            );
                        }
                    }
                }
            }
            let g = e.guard(&line);
            if g.hold {
                println!("  Enter удержан: {}", g.reason.unwrap_or("?"));
            }
            println!(
                "  время разбора: {:.1} мс",
                t0.elapsed().as_secs_f64() * 1000.0
            );

            Ok(())
        }
        "next" => {
            use rusklm_core::symbols::{char_of_symbol, symbol_str, window, CONTEXT};
            let context = pos.first().cloned().ok_or("нужен контекст")?;
            let paths = parse_paths(rest)?;
            let model_path = paths.model.ok_or("нужна модель data/model.bin")?;
            let mut model = Model::open(fs::read(&model_path).map_err(|e| e.to_string())?)?;
            let (_, syms) = window(&context, CONTEXT - 1);
            let mut logits = Vec::new();
            for &s in &syms {
                logits = model.step(s as usize);
            }
            let mut idx: Vec<usize> = (0..logits.len()).collect();
            idx.sort_by(|&a, &b| {
                logits[b]
                    .partial_cmp(&logits[a])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for &i in idx.iter().take(5) {
                let ch = char_of_symbol(i as u8);
                println!(
                    "{:>6}  {:>7.2}%  {}",
                    symbol_str(i as u8).escape_debug(),
                    logits[i].exp() * 100.0,
                    ch.map(|c| format!("'{c}'")).unwrap_or_default()
                );
            }
            Ok(())
        }
        "bench" => {
            let n: usize = pos
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(200)
                .max(1);
            let mut e = load_engine(rest)?;
            let ctx = "сегодня мы обсудим новый прое";
            let t0 = Instant::now();
            let mut hits = 0usize;
            for _ in 0..n {
                if e.complete(ctx).is_some() {
                    hits += 1;
                }
            }
            let per = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
            println!(
                "complete: {:.2} мс/вызов ({n} вызовов, подсказок {hits})",
                per
            );
            Ok(())
        }
        other => Err(format!("неизвестная команда {other}\n\n{USAGE}")),
    }
}

fn last_fragment(ctx: &str) -> String {
    let tail: String = ctx
        .chars()
        .rev()
        .take(12)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    tail
}
