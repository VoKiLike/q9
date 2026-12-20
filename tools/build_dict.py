# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Сборка русского словаря data/words.bin (формат MSW1) из частотного списка и/или словаря словоформ.

  python tools/build_dict.py --freq data/ru_50k.txt --dict data/russian.txt --out data/words.bin
  python tools/build_dict.py --freq data/ru_50k.txt --out data/words.bin --top 50000

Формат MSW1: "MSW1", u32 count, далее для каждого слова: varint(частота), u8(длина в байтах),
байты UTF-8. Слова отсортированы в русском алфавитном порядке (ё между е и ж), только строчные
русские буквы, длина 2..24. Движок (core/src/words.rs) читает этот файл.
"""

from __future__ import annotations

import argparse
from collections import defaultdict
from pathlib import Path

ALPHABET = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"
POS = {c: i for i, c in enumerate(ALPHABET)}


def valid(word: str, min_len: int, max_len: int) -> bool:
    return min_len <= len(word) <= max_len and all(c in POS for c in word)


def varint(n: int) -> bytes:
    out = bytearray()
    while True:
        b = n & 0x7F
        n >>= 7
        if n:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


def read_freq(path: Path, top: int, min_len: int, max_len: int, words: dict[str, int]) -> None:
    lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    ranked = []
    for line in lines:
        parts = line.split()
        if len(parts) != 2 or not parts[1].isdigit():
            continue
        w = parts[0].lower().replace("ё", "ё")
        if not valid(w, min_len, max_len):
            continue
        ranked.append((int(parts[1]), w))
    ranked.sort(reverse=True)
    added = 0
    for freq, w in ranked:
        if w not in words:
            words[w] = freq
            added += 1
            if added >= top:
                break
    print(f"частотный список {path.name}: добавлено {added} слов")


def read_dict(path: Path, words: dict[str, int], room: int, min_len: int, max_len: int) -> None:
    raw = path.read_bytes()
    for enc in ("cp1251", "utf-8"):
        try:
            text = raw.decode(enc)
            break
        except UnicodeDecodeError:
            continue
    else:
        text = raw.decode("cp1251", "replace")
    by_letter: dict[int, list[str]] = defaultdict(list)
    seen: set[str] = set()
    for line in text.splitlines():
        w = line.strip().lower()
        if w in words or w in seen or not valid(w, min_len, max_len):
            continue
        seen.add(w)
        by_letter[POS[w[0]]].append(w)
    for k in by_letter:
        by_letter[k].sort()
    # равномерно по буквам, чтобы словарь не перекашивался в начало алфавита
    added = 0
    idx = {k: 0 for k in by_letter}
    letters = sorted(by_letter)
    progress = True
    while added < room and progress:
        progress = False
        for k in letters:
            lst = by_letter[k]
            if idx[k] < len(lst) and added < room:
                words[lst[idx[k]]] = 0
                idx[k] += 1
                added += 1
                progress = True
    print(f"словарь {path.name}: добавлено {added} слов (всего кандидатов {len(seen)})")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--freq", type=Path)
    ap.add_argument("--dict", type=Path)
    ap.add_argument("--out", type=Path, default=Path("data/words.bin"))
    ap.add_argument("--top", type=int, default=50_000)
    ap.add_argument("--max", type=int, default=250_000)
    ap.add_argument("--min-len", type=int, default=2)
    ap.add_argument("--max-len", type=int, default=24)
    args = ap.parse_args()

    words: dict[str, int] = {}
    if args.freq:
        read_freq(args.freq, args.top, args.min_len, args.max_len, words)
    if args.dict:
        read_dict(args.dict, words, max(0, args.max - len(words)), args.min_len, args.max_len)
    if not words:
        raise SystemExit("нет слов: укажите --freq и/или --dict")
    ordered = sorted(words, key=lambda w: [POS[c] for c in w])
    out = bytearray(b"MSW1")
    out += len(ordered).to_bytes(4, "little")
    for w in ordered:
        out += varint(words[w])
        b = w.encode("utf-8")
        out.append(len(b))
        out += b
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_bytes(bytes(out))
    with_freq = sum(1 for w in ordered if words[w] > 0)
    print(f"записано {args.out}: {len(ordered)} слов ({with_freq} с частотой), {len(out) // 1024} КБ")


if __name__ == "__main__":
    main()
