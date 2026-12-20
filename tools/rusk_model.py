# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Русская символьная модель в архитектуре makes_sense/student/arch.py (Llama: RMSNorm, RoPE, SwiGLU,
связанные эмбеддинги), обучение на PyTorch и экспорт в упакованный формат MKS1, который читает
движок Rust (core/src/model.rs).

Модель обучается с нуля (случайная инициализация) предсказывать следующий символ на русском тексте.
Размеры S0/S1/S2 совпадают с arch.py: S0 (24 ширина, 5 слоёв, 64 hidden) ≈ 36 КБ в INT8.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

# --- Алфавит (должен совпадать с core/src/symbols.rs) --------------------------------------------

LETTERS_RU = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"
LETTERS_LAT = "abcdefghijklmnopqrstuvwxyz"
MARKS = " .,?!-:;'\"«»"
VOCAB = 81
CONTEXT = 64
PAD, BOS, EOS, UNK, C_COMPLETE, C_FIX, C_GUARD, C_NOTHING, C_HOLD = range(9)
FIRST_LETTER = 9
RU_END = 42
LAT_END = 68
MARKS_END = 80
DIGIT = 80
SPACE = LAT_END

CHAR_TO_SYM = {}
for _i, _c in enumerate(LETTERS_RU):
    CHAR_TO_SYM[_c] = FIRST_LETTER + _i
for _i, _c in enumerate(LETTERS_LAT):
    CHAR_TO_SYM[_c] = RU_END + _i
for _i, _c in enumerate(MARKS):
    CHAR_TO_SYM[_c] = LAT_END + _i

SIZES = {
    "S0": (24, 5, 4, 64),
    "S1": (48, 6, 4, 128),
    "S2": (96, 6, 6, 256),
}


def encode(text: str) -> list[int]:
    out = []
    last_space = False
    for ch in text.lower():
        if ch.isdigit():
            s = DIGIT
        elif ch in CHAR_TO_SYM:
            s = CHAR_TO_SYM[ch]
        elif ch in "\n\t\r\u00a0":
            s = SPACE
        else:
            s = UNK
        if s == SPACE:
            if last_space:
                continue
            last_space = True
        else:
            last_space = False
        out.append(s)
    return out


# --- Модель (семантика совпадает с model.c) -------------------------------------------------------

class Block(nn.Module):
    def __init__(self, width: int, heads: int, hidden: int, theta: float):
        super().__init__()
        self.width, self.heads, self.head_size = width, heads, width // heads
        self.attn_norm = nn.Parameter(torch.ones(width))
        self.mlp_norm = nn.Parameter(torch.ones(width))
        self.wq = nn.Parameter(torch.empty(width, width))
        self.wk = nn.Parameter(torch.empty(width, width))
        self.wv = nn.Parameter(torch.empty(width, width))
        self.wo = nn.Parameter(torch.empty(width, width))
        self.w_gate = nn.Parameter(torch.empty(width, hidden))
        self.w_up = nn.Parameter(torch.empty(width, hidden))
        self.w_down = nn.Parameter(torch.empty(hidden, width))
        for p in (self.wq, self.wk, self.wv, self.wo, self.w_gate, self.w_up, self.w_down):
            nn.init.normal_(p, std=0.02)
        j = torch.arange(self.head_size // 2, dtype=torch.float32)
        self.register_buffer("turn", theta ** (-2.0 * j / self.head_size))

    @staticmethod
    def _norm(x, g):
        return x / torch.sqrt((x * x).mean(-1, keepdim=True) + 1e-6) * g

    def _rotate(self, v, pos):
        # v: (B, T, H, hs); классическая пара (i, i+half): a' = a*cos - b*sin, b' = b*cos + a*sin
        half = self.head_size // 2
        ang = pos[None, :, None].float() * self.turn[None, None, :]
        c, s = torch.cos(ang)[:, :, None, :], torch.sin(ang)[:, :, None, :]
        a, b = v[..., :half], v[..., half:]
        return torch.cat([a * c - b * s, b * c + a * s], dim=-1)

    def forward(self, x, pos, cache, start):
        B, T, D = x.shape
        h = self._norm(x, self.attn_norm)
        q = (h @ self.wq).view(B, T, self.heads, self.head_size)
        k = (h @ self.wk).view(B, T, self.heads, self.head_size)
        v = (h @ self.wv).view(B, T, self.heads, self.head_size)
        q = self._rotate(q, pos).transpose(1, 2)
        k = self._rotate(k, pos).transpose(1, 2)
        v = v.transpose(1, 2)
        if cache is not None:
            cache["k"][:, start : start + T] = k[0].float()
            cache["v"][:, start : start + T] = v[0].float()
            k_all = cache["k"][:, : start + T].unsqueeze(0).to(k.dtype)
            v_all = cache["v"][:, : start + T].unsqueeze(0).to(v.dtype)
        else:
            k_all, v_all = k, v
        scores = (q @ k_all.transpose(-2, -1)) / math.sqrt(self.head_size)
        total = start + T
        # маска: позиция i видит позиции 0..start+i
        allowed = torch.arange(total)[None, :] <= (torch.arange(T) + start)[:, None]
        scores = scores.masked_fill(~allowed[None, None], -1e30)
        att = torch.softmax(scores, dim=-1)
        mx = (att @ v_all).transpose(1, 2).reshape(B, T, D)
        x = x + mx @ self.wo
        hn = self._norm(x, self.mlp_norm)
        gate = hn @ self.w_gate
        up = hn @ self.w_up
        x = x + (F.silu(gate) * up) @ self.w_down
        return x


class TinyLM(nn.Module):
    def __init__(self, width=24, layers=5, heads=4, hidden=64, theta=100.0):
        super().__init__()
        self.width, self.layers, self.heads, self.hidden, self.theta = width, layers, heads, hidden, theta
        self.wte = nn.Parameter(torch.empty(VOCAB, width))
        nn.init.normal_(self.wte, std=0.02)
        self.blocks = nn.ModuleList([Block(width, heads, hidden, theta) for _ in range(layers)])
        self.final_norm = nn.Parameter(torch.ones(width))

    def forward(self, idx, cache=None, start=0):
        B, T = idx.shape
        x = self.wte[idx]
        pos = torch.arange(start, start + T, device=idx.device)
        for l, blk in enumerate(self.blocks):
            x = blk(x, pos, None if cache is None else cache[l], start)
        x = x / torch.sqrt((x * x).mean(-1, keepdim=True) + 1e-6) * self.final_norm
        return x @ self.wte.T

    @torch.no_grad()
    def generate(self, idx, n, temperature=0.0):
        out = idx
        for _ in range(n):
            if out.shape[1] >= CONTEXT:
                break
            logits = self.forward(out)[:, -1, :]
            if temperature <= 0:
                nxt = logits.argmax(-1, keepdim=True)
            else:
                probs = torch.softmax(logits / temperature, dim=-1)
                nxt = torch.multinomial(probs, 1)
            out = torch.cat([out, nxt], dim=1)
        return out

    def state_dict_cpu(self):
        return {k: v.detach().cpu().numpy().astype(np.float32) for k, v in self.state_dict().items()}


# --- Экспорт MKS1 ---------------------------------------------------------------------------------

def export_packed(sd: dict[str, np.ndarray], meta: dict, out_path: Path) -> int:
    """state_dict PyTorch -> MKS1. Порядок таблиц точно как в model.c/model.rs."""
    width, layers, heads, hidden, theta = meta["width"], meta["layers"], meta["heads"], meta["hidden"], meta["theta"]

    def pack(arr: np.ndarray) -> bytes:
        a = np.asarray(arr, np.float32).ravel()
        largest = float(np.abs(a).max()) or 1.0
        step = np.float32(largest / 127.0)
        q = np.clip(np.round(a / step), -127, 127).astype(np.int8)
        return step.tobytes() + q.tobytes()

    body = bytearray()
    body += b"MKS1"
    body += bytes([VOCAB, width, layers, heads, hidden & 255, CONTEXT, hidden >> 8, 0])
    body += np.float32(theta).tobytes()
    body += pack(sd["wte"])  # (V, D) -> vocab*width
    for l in range(layers):
        p = f"blocks.{l}."
        body += pack(sd[p + "attn_norm"])  # (D,)
        # В PyTorch веса (вход, выход) из-за x @ W; движок ждёт строку на каждый выход -> транспонируем.
        body += pack(sd[p + "wq"].T)
        body += pack(sd[p + "wk"].T)
        body += pack(sd[p + "wv"].T)
        body += pack(sd[p + "wo"].T)
        body += pack(sd[p + "mlp_norm"])
        body += pack(sd[p + "w_gate"].T)  # (D, hidden) -> (hidden, D)
        body += pack(sd[p + "w_up"].T)
        body += pack(sd[p + "w_down"].T)  # (hidden, D) -> (D, hidden)
    body += pack(sd["final_norm"])
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(bytes(body))
    return len(body)


def save_checkpoint(model: TinyLM, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    torch.save(
        {"state": model.state_dict(), "meta": {"width": model.width, "layers": model.layers, "heads": model.heads, "hidden": model.hidden, "theta": model.theta}},
        path,
    )


def load_checkpoint(path: Path):
    ck = torch.load(path, map_location="cpu", weights_only=True)
    m = ck["meta"]
    model = TinyLM(m["width"], m["layers"], m["heads"], m["hidden"], m["theta"])
    model.load_state_dict(ck["state"])
    return model, m


# --- Обучение -------------------------------------------------------------------------------------

def batch_from_lines(lines: list[list[int]], ctx: int, rng: np.random.Generator):
    """Случайные окна из строк: вход — контекст (с BOS, если строка начинается с начала),
    цель — следующий символ. Строки уже закодированы."""
    xs, ys = [], []
    for syms in lines:
        if len(syms) < 3:
            continue
        start = int(rng.integers(0, max(1, len(syms) - 2)))
        chunk = syms[start : start + ctx + 1]
        if start == 0:
            chunk = [BOS] + chunk
        if len(chunk) < 2:
            continue
        chunk = chunk[: ctx + 1]
        xs.append(chunk[:-1])
        ys.append(chunk[1:])
    L = max(len(x) for x in xs)
    X = torch.zeros((len(xs), L), dtype=torch.long)
    Y = torch.full((len(xs), L), -100, dtype=torch.long)
    for i, (x, y) in enumerate(zip(xs, ys)):
        X[i, : len(x)] = torch.tensor(x)
        Y[i, : len(y)] = torch.tensor(y)
    return X, Y


def train(corpus_path: Path, out_dir: Path, size: str = "S0", steps: int = 300, batch: int = 32, lr: float = 3e-3, seq: int = 48, seed: int = 0, eval_lines: int = 300, threads: int = 0, bins: int = 64, resume: Path | None = None):
    """Обучение на случайных окнах фиксированной длины `seq` из предварительно разбитого на батчи
    корпуса (быстрее и стабильнее, чем собирать строки каждый шаг)."""
    if threads > 0:
        torch.set_num_threads(threads)
    torch.manual_seed(seed)
    rng = np.random.default_rng(seed)
    width, layers, heads, hidden = SIZES[size]
    lines = []
    for raw in corpus_path.read_text(encoding="utf-8").splitlines():
        s = encode(raw.strip())
        if len(s) >= seq + 2:
            lines.append(s)
    rng.shuffle(lines)
    eval_set = lines[:eval_lines]
    train_set = lines[eval_lines:]
    print(f"корпус: {len(lines)} строк (>= {seq + 2} симв.), обучение {len(train_set)}, валидация {len(eval_set)}, размер {size}, потоков {torch.get_num_threads()}", flush=True)

    def make_batch(batch_lines):
        X = np.zeros((len(batch_lines), seq), dtype=np.int64)
        Y = np.full((len(batch_lines), seq), -100, dtype=np.int64)
        for i, syms in enumerate(batch_lines):
            start = int(rng.integers(0, len(syms) - seq))
            chunk = np.array(([BOS] + syms[:seq]) if start == 0 or rng.random() < 0.18 else syms[start : start + seq + 1], dtype=np.int64)
            X[i] = chunk[:-1]
            Y[i] = chunk[1:]

        return torch.from_numpy(X), torch.from_numpy(Y)

    # Фиксированные валидационные батчи: начало каждой валидационной строки (<s> + строка).
    eval_set = eval_set[:128]
    eval_batches = [(torch.from_numpy(np.array([([BOS] + s)[:seq] for s in eval_set[i : i + 32]], dtype=np.int64)),
                     torch.from_numpy(np.array([([BOS] + s + [EOS])[1 : seq + 1] for s in eval_set[i : i + 32]], dtype=np.int64)))
                    for i in range(0, len(eval_set), 32)]

    if resume:
        model, _ = load_checkpoint(resume)
        if (model.width, model.layers, model.heads, model.hidden) != SIZES[size]:
            raise ValueError("Размер исходной модели не совпадает с --size")
        print(f"Дообучение из {resume}", flush=True)
    else:
        model = TinyLM(width, layers, heads, hidden)
    opt = torch.optim.AdamW(model.parameters(), lr=lr, weight_decay=0.01)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=steps, eta_min=lr / 30)
    t0 = time.time()
    best_val = 1e9
    best_sd = None

    def validate():
        model.eval()
        tot, n = 0.0, 0
        with torch.no_grad():
            for X, Y in eval_batches:
                tot += F.cross_entropy(model(X).reshape(-1, VOCAB), Y.reshape(-1), ignore_index=-100, reduction="sum").item()
                n += int((Y != -100).sum())
        model.train()
        return tot / max(n, 1)

    for step in range(1, steps + 1):
        # каждый шаг — новые случайные окна из случайных строк
        X, Y = make_batch([train_set[int(i)] for i in rng.integers(0, len(train_set), size=batch)])
        logits = model(X)
        loss = F.cross_entropy(logits.reshape(-1, VOCAB), Y.reshape(-1), ignore_index=-100)
        opt.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
        opt.step()
        sched.step()
        if step % max(1, steps // 10) == 0 or step == 1:
            val = validate()
            mark = ""
            if val < best_val and step > steps // 5:
                best_val = val
                best_sd = {k: v.detach().clone() for k, v in model.state_dict().items()}
                mark = " *"
            print(f"шаг {step:5d}  loss {loss.item():.3f}  val {val:.3f}  lr {sched.get_last_lr()[0]:.4f}  ({time.time() - t0:.1f} с){mark}", flush=True)
    val = validate()
    if best_sd is not None and best_val <= val:
        model.load_state_dict(best_sd)
        val = best_val
        print(f"взята лучшая валидационная точка: {val:.3f}", flush=True)
    print(f"итоговая потеря на валидации: {val:.3f} (перплексия {math.exp(val):.1f})", flush=True)
    out_dir.mkdir(parents=True, exist_ok=True)
    sd = model.state_dict_cpu()
    meta = {"width": width, "layers": layers, "heads": heads, "hidden": hidden, "theta": 100.0}
    size_bytes = export_packed(sd, meta, out_dir / "model.bin")
    save_checkpoint(model, out_dir / "model.pt")
    print(f"экспорт: {out_dir / 'model.bin'} ({size_bytes} байт, ~{size_bytes // 1024} КБ)", flush=True)
    return val




def demo(corpus_path: Path, model_path: Path, prompt: str = "сегодня", n: int = 40):
    model, meta = load_checkpoint(model_path)
    model.eval()
    syms = torch.tensor([encode(prompt)], dtype=torch.long)
    out = model.generate(syms, n, temperature=0.0)
    sym_to_char = {v: k for k, v in CHAR_TO_SYM.items()}
    sym_to_char[SPACE] = " "
    sym_to_char[DIGIT] = "0"
    text = "".join(sym_to_char.get(int(s), "?") for s in out[0])
    print(text)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("command", choices=["train", "export", "demo", "verify"])
    ap.add_argument("--corpus", type=Path, default=Path("data/corpus.txt"))
    ap.add_argument("--out", type=Path, default=Path("data"))
    ap.add_argument("--size", default="S0")
    ap.add_argument("--resume", type=Path)
    ap.add_argument("--steps", type=int, default=300)
    ap.add_argument("--batch", type=int, default=32)
    ap.add_argument("--lr", type=float, default=3e-3)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--prompt", default="сегодня")
    ap.add_argument("--threads", type=int, default=0)
    args = ap.parse_args()
    if args.command == "train":
        train(args.corpus, args.out, args.size, args.steps, args.batch, args.lr, seed=args.seed, threads=args.threads, resume=args.resume)
    elif args.command == "export":
        model, meta = load_checkpoint(args.out / "model.pt")
        n = export_packed(model.state_dict_cpu(), meta, args.out / "model.bin")
        print(f"экспорт: {n} байт")
    elif args.command == "demo":
        demo(args.corpus, args.out / "model.pt", args.prompt)
