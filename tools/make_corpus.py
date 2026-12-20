# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Собирает data/corpus.txt из data/corpus/*.txt: режет тексты на строки 40..100 символов по границам
слов. Такие строки — «то, что человек набирает в одной строке», как строки WildChat в оригинале.
"""
from __future__ import annotations

import argparse
from pathlib import Path


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dir", type=Path, default=Path("data/corpus"))
    ap.add_argument("--out", type=Path, default=Path("data/corpus.txt"))
    ap.add_argument("--min-chars", type=int, default=30)
    ap.add_argument("--max-chars", type=int, default=90)
    args = ap.parse_args()
    lines: list[str] = []
    for path in sorted(args.dir.glob("*.txt")):
        cur = ""
        for raw in path.read_text(encoding="utf-8").splitlines():
            for sentence in raw.replace("! ", "!\n").replace("? ", "?\n").replace(". ", ".\n").splitlines():
                sentence = " ".join(sentence.split())
                if not sentence:
                    continue
                while len(sentence) > 0:
                    space = sentence.rfind(" ", 0, args.max_chars)
                    cut = space if space >= args.min_chars else min(len(sentence), args.max_chars)
                    part = sentence[:cut].strip()
                    if len(part) >= args.min_chars:
                        lines.append(part)
                    sentence = sentence[cut:].strip()
    args.out.write_text("\n".join(lines), encoding="utf-8")
    print(f"{args.out}: {len(lines)} строк, {sum(map(len, lines)) // 1024} КБ")


if __name__ == "__main__":
    main()
