"""Train the Q9 EN/RU key sequence model with wordfreq 3.1.1."""
from collections import Counter
import math
import bz2
import re
import sys
from pathlib import Path
from wordfreq import top_n_list

EN = "qwertyuiop[]asdfghjkl;'zxcvbnm,." + chr(96)
RU = "йцукенгшщзхъфывапролджэячсмитьбюё"
N = 34  # 33 letter keys plus boundary
assert len(EN) == len(RU) == N - 1


def fingerprint(word):
    value = 14695981039346656037
    for byte in word.encode("utf-8"):
        value = ((value ^ byte) * 1099511628211) % (1 << 64)
    return value


def train(language, keys):
    rows = Counter()
    triples = Counter()
    english = []
    count = 0
    validation = []
    for rank, word in enumerate(top_n_list(language, 150000)):
        if not (1 <= len(word) <= 24 and word.isalpha() and set(word) <= set(keys)):
            continue
        if language == "en" and len(word) >= 3:
            english.append(fingerprint(word) >> 24)
        seq = [0, 0] + [keys.index(c) + 1 for c in word] + [0]
        if rank % 10 == 7:
            if len(word) >= 3:
                validation.append(word)
            continue
        weight = (1000 / (1000 + rank)) ** 0.4
        count += 1
        for a, b, c in zip(seq, seq[1:], seq[2:]):
            pair = a * N + b
            rows[pair] += weight
            triples[pair * N + c] += weight
    print(language, "train", count, "held out", len(validation))
    # Additive smoothing for unseen key sequences.
    return [math.log((triples[i] + .02) / (rows[i // N] + N * .02))
            for i in range(N ** 3)], english, validation


def context(path, alphabet):
    """Reserve the initial benchmark sentences, then count adjacent word pairs."""
    counts = Counter()
    pairs = Counter()
    seen = windows = 0
    tokens = re.compile(f"[{alphabet}]{{1,24}}")
    benchmark = re.compile(rf"(?<![\w'-])[{alphabet}]{{3,24}}(?![\w'-])")
    held = []
    audit = []
    with bz2.open(path, 'rt', encoding='utf8') as corpus:
        for line in corpus:
            sentence = line.split('\t')[2].lower()
            words = tokens.findall(sentence)
            if seen < 50000:
                seen += len(benchmark.findall(sentence))
                if 2 <= len(words) and sum(map(len, words[:3])) <= 23:
                    held.append(" ".join(words[:3]))
                continue
            if int(line.split('\t')[0]) % 10 == 0:
                if len(words) >= 2 and sum(map(len, words[:3])) <= 23:
                    audit.append(" ".join(words[:3]))
                continue
            counts.update(words)
            for i, word in enumerate(words):
                for size in range(2, min(5, len(words)-i)+1):
                    # Marginalise the 2–5 word windows to weighted adjacent pairs.
                    windows += 1
                    for j in range(i, i+size-1):
                        pairs[words[j]+" "+words[j+1]] += 1
    print(path, windows, "training windows", len(held), "held phrases")
    short = [w for w, count in counts.most_common() if len(w)<=3 and count>=6]
    return short, [w for w, count in pairs.most_common(50000) if count>=3], held, audit


def index(strings):
    ids = sorted({fingerprint(s) >> 24 for s in strings})
    return len(ids).to_bytes(4, "little") + b"".join(i.to_bytes(5, "big") for i in ids)


if __name__ == "__main__":
    en, known, test_en = train("en", EN)
    ru, _, test_ru = train("ru", RU)
    assert len(set(known)) == len(known) == 137901
    weights = bytes(round(8 * (r - e)) % 256 for r, e in zip(ru, en))
    assert max(abs(8 * (r - e)) for r, e in zip(ru, en)) < 127
    short_ru, pairs_ru, held_ru, audit_ru = context(sys.argv[1], "а-яё")
    short_en, pairs_en, held_en, audit_en = context(sys.argv[2], "a-z")
    english = b"".join(k.to_bytes(5, "big") for k in sorted(known[:50000]) + sorted(known[50000:]))
    tables = [short_ru, short_en, pairs_ru, pairs_en]
    packed = weights + english + b"".join(map(index, tables))
    print("entries", list(map(len, tables)), "bytes", len(packed))
    Path("data/layout.bin").write_bytes(packed)
    Path("target").mkdir(exist_ok=True)
    Path("target/layout-eval.txt").write_text("\n".join(test_en + test_ru), encoding="utf-8")
    Path("target/phrase-eval.txt").write_text("\n".join(held_ru+held_en), encoding="utf-8")
    Path("target/phrase-audit.txt").write_text("\n".join(audit_ru+audit_en), encoding="utf-8")
