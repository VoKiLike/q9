"""Train the Q9 EN/RU key sequence model with wordfreq 3.1.1."""
from collections import Counter
import math
from pathlib import Path
from wordfreq import top_n_list

EN = "qwertyuiop[]asdfghjkl;'zxcvbnm,." + chr(96)
RU = "йцукенгшщзхъфывапролджэячсмитьбюё"
N = 34  # 33 letter keys plus boundary
assert len(EN) == len(RU) == N - 1


def fingerprint(word):
    value = 14695981039346656037
    for byte in word.encode("ascii"):
        value = ((value ^ byte) * 1099511628211) % (1 << 64)
    return value


def train(language, keys):
    rows = Counter()
    triples = Counter()
    english = []
    count = 0
    validation = []
    for rank, word in enumerate(top_n_list(language, 150000)):
        if not (3 <= len(word) <= 24 and word.isalpha() and set(word) <= set(keys)):
            continue
        if language == "en":
            english.append(fingerprint(word) >> 24)
        seq = [0, 0] + [keys.index(c) + 1 for c in word] + [0]
        if rank % 10 == 7:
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


if __name__ == "__main__":
    en, known, test_en = train("en", EN)
    ru, _, test_ru = train("ru", RU)
    assert len(set(known)) == len(known) == 137901
    weights = bytes(round(8 * (r - e)) % 256 for r, e in zip(ru, en))
    assert max(abs(8 * (r - e)) for r, e in zip(ru, en)) < 127
    Path("data/layout.bin").write_bytes(weights + b"".join(k.to_bytes(5, "big") for k in sorted(known[:50000]) + sorted(known[50000:])))
    Path("target").mkdir(exist_ok=True)
    Path("target/layout-eval.txt").write_text("\n".join(test_en + test_ru), encoding="utf-8")
