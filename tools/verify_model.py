# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Сверка модели: PyTorch-чекпоинт vs упакованный MKS1 (numpy-референс, повторяющий model.c/model.rs).
Печатает топ-5 следующих символов для нескольких контекстов из обоих представлений.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).parent))
import rusk_model as rm  # noqa: E402


def dequant(data: bytes, at: int, count: int):
    step = float(np.frombuffer(data, np.float32, 1, at)[0])
    q = np.frombuffer(data, np.int8, count, at + 4).astype(np.float32)
    return q * step, at + 4 + count


def load_packed(path: Path):
    data = path.read_bytes()
    assert data[:4] == b"MKS1"
    vocab, width, layers, heads, hidden, context = data[4], data[5], data[6], data[7], data[8] + 256 * data[10], data[9]
    theta = float(np.frombuffer(data, np.float32, 1, 12)[0])
    at = 16
    w = {}
    w["wte"], at = dequant(data, at, vocab * width)
    w["wte"] = w["wte"].reshape(vocab, width)
    for l in range(layers):
        p = f"l{l}"
        w[p + ".attn_norm"], at = dequant(data, at, width)
        w[p + ".wq"], at = dequant(data, at, width * width)
        w[p + ".wk"], at = dequant(data, at, width * width)
        w[p + ".wv"], at = dequant(data, at, width * width)
        w[p + ".wo"], at = dequant(data, at, width * width)
        w[p + ".mlp_norm"], at = dequant(data, at, width)
        w[p + ".w_gate"], at = dequant(data, at, width * hidden)
        w[p + ".w_up"], at = dequant(data, at, width * hidden)
        w[p + ".w_down"], at = dequant(data, at, hidden * width)
    w["final_norm"], at = dequant(data, at, width)
    assert at == len(data), (at, len(data))
    # движок хранит строку на каждый ВЫХОД: (out, in); в numpy-референсе: x @ W_out.T
    for p in list(w):
        if p.endswith((".wq", ".wk", ".wv", ".wo")):
            w[p] = w[p].reshape(width, width)          # (out, in)
        elif p.endswith((".w_gate", ".w_up")):
            w[p] = w[p].reshape(hidden, width)         # (out=hidden, in=width)
        elif p.endswith(".w_down"):
            w[p] = w[p].reshape(width, hidden)         # (out=width, in=hidden)
    return {"vocab": vocab, "width": width, "layers": layers, "heads": heads, "hidden": hidden, "context": context, "theta": theta}, w


def numpy_forward(m, w, syms):
    width, layers, heads, hidden = m["width"], m["layers"], m["heads"], m["hidden"]
    hs = width // heads
    x = w["wte"][syms[-1]].copy()  # эмбеддинг последнего символа (нужен весь контекст через K/V — упростим: полный проход)
    # Полный проход по всем символам с кэшем K/V (как model.c)
    keys = np.zeros((layers, len(syms), width), np.float32)
    vals = np.zeros((layers, len(syms), width), np.float32)
    turn = m["theta"] ** (-2.0 * np.arange(hs // 2) / hs)
    def norm(v, g):
        return v / np.sqrt((v * v).mean() + 1e-6) * g
    def rotate(v, pos):
        out = v.copy()
        for h in range(heads):
            for j in range(hs // 2):
                a, b = v[h * hs + j], v[h * hs + j + hs // 2]
                ang = pos * turn[j]
                out[h * hs + j] = a * np.cos(ang) - b * np.sin(ang)
                out[h * hs + j + hs // 2] = b * np.cos(ang) + a * np.sin(ang)
        return out
    for at, sym in enumerate(syms):
        x = w["wte"][sym].copy()
        for l in range(layers):
            p = f"l{l}"
            h = norm(x, w[p + ".attn_norm"])
            q = w[p + ".wq"] @ h
            k = w[p + ".wk"] @ h
            v = w[p + ".wv"] @ h
            q = rotate(q, at)
            k = rotate(k, at)
            keys[l, at] = k
            vals[l, at] = v
            mixed = np.zeros(width, np.float32)
            for head in range(heads):
                fr = head * hs
                sc = np.array([q[fr:fr + hs] @ keys[l, t, fr:fr + hs] for t in range(at + 1)]) / np.sqrt(hs)
                sc = np.exp(sc - sc.max())
                sc = sc / sc.sum()
                mixed[fr:fr + hs] = sc @ vals[l, :at + 1, fr:fr + hs]
            x = x + w[p + ".wo"] @ mixed
            h = norm(x, w[p + ".mlp_norm"])
            gate = w[p + ".w_gate"] @ h
            up = w[p + ".w_up"] @ h
            act = gate / (1 + np.exp(-gate)) * up
            x = x + w[p + ".w_down"] @ act
    x = norm(x, w["final_norm"])
    logits = w["wte"] @ x
    logits = logits - logits.max()
    p = np.exp(logits)
    return p / p.sum()


def torch_probs(ck_path: Path, text: str):
    model, meta = rm.load_checkpoint(ck_path)
    model.eval()
    syms = [rm.BOS] + rm.encode(text)
    with torch.no_grad():
        logits = model(torch.tensor([syms], dtype=torch.long))[0, -1]
    p = torch.softmax(logits, dim=-1).numpy()
    return p


def show(name: str, p: np.ndarray):
    idx = np.argsort(-p)[:5]
    items = []
    for i in idx:
        c = rm.CHAR_TO_SYM and {v: k for k, v in rm.CHAR_TO_SYM.items()}.get(int(i), "?")
        if int(i) == rm.SPACE:
            c = "␠"
        items.append(f"{c!r}:{p[i] * 100:.1f}%")
    print(f"{name:24s} " + "  ".join(items))


if __name__ == "__main__":
    base = Path(sys.argv[1] if len(sys.argv)>1 else "data")
    ck = base/"model.pt"
    packed = base/"model.bin"
    m, w = load_packed(packed)
    for text in ["сегодня мы обсудим новый ", "прив", "Я хочу сказ"]:
        syms = [rm.BOS] + rm.encode(text)
        pt = torch_probs(ck, text)
        npf = numpy_forward(m, w, syms)
        print(f"== контекст {text!r}")
        show("torch float", pt)
        show("MKS1 numpy", npf)
        print(f"   argmax совпал: {int(pt.argmax()) == int(npf.argmax())}, L1={np.abs(pt - npf).sum():.4f}")
