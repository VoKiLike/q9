// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Движок символьной модели — порт `makes_sense/firmware/engine/model.c` на Rust.
//!
//! Формат упакованной модели тот же: "MKS1", 8-битные веса с одним шагом (float) на таблицу,
//! Llama-подобный трансформер: RMSNorm, RoPE, SwiGLU, связанные эмбеддинги символов и выхода.
//! В отличие от прошивки, размеры берутся из заголовка (на ПК можно запускать и S0 на 36 КБ,
//! и модель в миллионы параметров).

use crate::symbols::{CONTEXT, VOCAB};

#[derive(Clone, Copy)]
struct Table {
    step: f32,
    start: usize,
}

const Q: usize = 0;
const K: usize = 1;
const V: usize = 2;
const O: usize = 3;
const GATE: usize = 4;
const UP: usize = 5;
const DOWN: usize = 6;
const LINEARS: usize = 7;

struct Layer {
    attention_norm: Table,
    mlp_norm: Table,
    linear: [Table; LINEARS],
}

pub struct Model {
    pub vocab: usize,
    pub context: usize,
    pub width: usize,
    pub layers: usize,
    pub heads: usize,
    pub hidden: usize,
    head_size: usize,
    data: Vec<u8>,
    symbols: Table,
    final_norm: Table,
    stack: Vec<Layer>,
    turn: Vec<f32>,
    length: usize,
    keys: Vec<i16>,
    values: Vec<i16>,
    kscale: Vec<f32>,
    vscale: Vec<f32>,
}

fn take(data: &[u8], at: usize, count: usize) -> Option<(Table, usize)> {
    if at + 4 + count > data.len() {
        return None;
    }
    let step = f32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    if !step.is_finite() || !(0.0..=100.0).contains(&step) {
        return None;
    }
    Some((
        Table {
            step,
            start: at + 4,
        },
        at + 4 + count,
    ))
}

fn normalize(data: &[u8], gain: &Table, x: &[f32], width: usize, out: &mut [f32]) {
    let mut squares = 0f32;
    for &value in x.iter().take(width) {
        squares += value * value;
    }
    let scale = 1.0 / (squares / width as f32 + 1e-6).sqrt();
    for i in 0..width {
        out[i] = x[i] * scale * (gain.step * (data[gain.start + i] as i8) as f32);
    }
}

fn multiply(
    data: &[u8],
    weights: &Table,
    x: &[f32],
    out: &mut [f32],
    inputs: usize,
    outputs: usize,
) {
    for (o, output) in out.iter_mut().take(outputs).enumerate() {
        let row = weights.start + o * inputs;
        let mut sum = 0f32;
        for i in 0..inputs {
            sum += (data[row + i] as i8) as f32 * x[i];
        }
        *output = sum * weights.step;
    }
}

fn rotate(v: &mut [f32], heads: usize, head_size: usize, position: usize, turn: &[f32]) {
    let half = head_size / 2;
    for h in 0..heads {
        let base = h * head_size;
        for j in 0..half {
            let angle = position as f32 * turn[j];
            let (s, c) = angle.sin_cos();
            let a = v[base + j];
            let b = v[base + j + half];
            v[base + j] = a * c - b * s;
            v[base + j + half] = b * c + a * s;
        }
    }
}

fn keep(v: &[f32], width: usize, out: &mut [i16], scale: &mut f32) {
    let mut largest = 1e-12f32;
    for &vi in v.iter().take(width) {
        let a = vi.abs();
        if a > largest {
            largest = a;
        }
    }
    *scale = largest / 32767.0;
    let s = *scale;
    for i in 0..width {
        let n = v[i] / s;
        out[i] = if n < 0.0 {
            (n - 0.5) as i16
        } else {
            (n + 0.5) as i16
        };
    }
}

fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

impl Model {
    /// Открыть упакованную модель. Проверяет магию, размеры и что таблицы помещаются в файл.
    pub fn open(data: Vec<u8>) -> Result<Model, String> {
        if data.len() < 16 || &data[0..4] != b"MKS1" {
            return Err("не файл модели MKS1".into());
        }
        let vocab = data[4] as usize;
        let width = data[5] as usize;
        let layers = data[6] as usize;
        let heads = data[7] as usize;
        let hidden = u16::from_le_bytes([data[8], data[10]]) as usize;
        let context = data[9] as usize;
        let theta = f32::from_le_bytes([data[12], data[13], data[14], data[15]]);
        if vocab != VOCAB {
            return Err(format!(
                "алфавит модели {vocab} символов, а движок ждёт {VOCAB}"
            ));
        }
        if context != CONTEXT {
            return Err(format!(
                "контекст модели {context}, а движок ждёт {CONTEXT}"
            ));
        }
        if width == 0 || width > 1024 || layers == 0 || layers > 64 || hidden == 0 || hidden > 8192
        {
            return Err("недопустимые размеры модели".into());
        }
        if heads == 0
            || !width.is_multiple_of(heads)
            || !(width / heads).is_multiple_of(2)
            || !theta.is_finite()
            || theta <= 0.0
        {
            return Err("недопустимые heads/theta".into());
        }
        let head_size = width / heads;
        let mut at = 16usize;
        let mut next = |count: usize| -> Result<Table, String> {
            let (t, after) =
                take(&data, at, count).ok_or_else(|| "файл модели обрезан".to_string())?;
            at = after;
            Ok(t)
        };
        let symbols = next(vocab * width)?;
        let mut stack = Vec::with_capacity(layers);
        for _ in 0..layers {
            let attention_norm = next(width)?;
            let q = next(width * width)?;
            let k = next(width * width)?;
            let v = next(width * width)?;
            let o = next(width * width)?;
            let mlp_norm = next(width)?;
            let gate = next(width * hidden)?;
            let up = next(width * hidden)?;
            let down = next(hidden * width)?;
            stack.push(Layer {
                attention_norm,
                mlp_norm,
                linear: [q, k, v, o, gate, up, down],
            });
        }
        let final_norm = next(width)?;
        if at != data.len() {
            return Err(format!(
                "в файле модели лишние байты: {at} из {}",
                data.len()
            ));
        }
        let mut turn = vec![0f32; head_size / 2];
        for (j, t) in turn.iter_mut().enumerate() {
            *t = theta.powf(-2.0 * j as f32 / head_size as f32);
        }
        let keys = vec![0i16; layers * context * width];
        let values = vec![0i16; layers * context * width];
        Ok(Model {
            vocab,
            context,
            width,
            layers,
            heads,
            hidden,
            head_size,
            data,
            symbols,
            final_norm,
            stack,
            turn,
            length: 0,
            keys,
            values,
            kscale: vec![0f32; layers * context],
            vscale: vec![0f32; layers * context],
        })
    }

    /// Сколько символов модель сейчас держит в контексте.
    pub fn length(&self) -> usize {
        self.length
    }

    /// Забыть всё после первых `keep` символов.
    pub fn truncate(&mut self, keep: usize) {
        if keep < self.length {
            self.length = keep;
        }
    }

    pub fn clear_cache(&mut self) {
        self.keys.fill(0);
        self.values.fill(0);
        self.kscale.fill(0.);
        self.vscale.fill(0.);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.length = 0;
    }

    /// Прочитать один символ и вернуть логарифм вероятности каждого следующего символа.
    pub fn step(&mut self, symbol: usize) -> Vec<f32> {
        let mut out = vec![f32::NEG_INFINITY; self.vocab];
        if symbol >= self.vocab || self.length >= self.context {
            return out;
        }
        let at = self.length;
        self.length += 1;
        let width = self.width;
        let hidden = self.hidden;
        let layers = self.layers;
        let heads = self.heads;
        let head_size = self.head_size;
        let context = self.context;
        let vocab = self.vocab;
        let shrink = 1.0 / (head_size as f32).sqrt();
        let data: &[u8] = &self.data;
        let mut x = vec![0f32; width];
        for i in 0..width {
            x[i] = (data[self.symbols.start + symbol * width + i] as i8) as f32 * self.symbols.step;
        }
        let mut h = vec![0f32; width];
        let mut q = vec![0f32; width];
        let mut k = vec![0f32; width];
        let mut v = vec![0f32; width];
        let mut mixed = vec![0f32; width];
        let mut part = vec![0f32; width];
        let mut gate = vec![0f32; hidden];
        let mut up = vec![0f32; hidden];
        let mut weights = vec![0f32; at + 1];
        for l in 0..layers {
            let layer = &self.stack[l];
            normalize(data, &layer.attention_norm, &x, width, &mut h);
            multiply(data, &layer.linear[Q], &h, &mut q, width, width);
            multiply(data, &layer.linear[K], &h, &mut k, width, width);
            multiply(data, &layer.linear[V], &h, &mut v, width, width);
            rotate(&mut q, heads, head_size, at, &self.turn);
            rotate(&mut k, heads, head_size, at, &self.turn);
            let slot = l * context + at;
            let base = slot * width;
            keep(
                &k,
                width,
                &mut self.keys[base..base + width],
                &mut self.kscale[slot],
            );
            keep(
                &v,
                width,
                &mut self.values[base..base + width],
                &mut self.vscale[slot],
            );
            for head in 0..heads {
                let from = head * head_size;
                let mut best = -1e30f32;
                for t in 0..=at {
                    let kbase = (l * context + t) * width + from;
                    let mut dot = 0f32;
                    for i in 0..head_size {
                        dot += q[from + i] * self.keys[kbase + i] as f32;
                    }
                    let w = dot * self.kscale[l * context + t] * shrink;
                    weights[t] = w;
                    if w > best {
                        best = w;
                    }
                }
                let mut total = 0f32;
                for w in &mut weights[..=at] {
                    *w = (*w - best).exp();
                    total += *w;
                }
                for i in 0..head_size {
                    let mut sum = 0f32;
                    for t in 0..=at {
                        let vbase = (l * context + t) * width + from + i;
                        sum +=
                            weights[t] * self.values[vbase] as f32 * self.vscale[l * context + t];
                    }
                    mixed[from + i] = sum / total;
                }
            }
            multiply(data, &layer.linear[O], &mixed, &mut part, width, width);
            for i in 0..width {
                x[i] += part[i];
            }
            normalize(data, &layer.mlp_norm, &x, width, &mut h);
            multiply(data, &layer.linear[GATE], &h, &mut gate, width, hidden);
            multiply(data, &layer.linear[UP], &h, &mut up, width, hidden);
            for i in 0..hidden {
                gate[i] = silu(gate[i]) * up[i];
            }
            multiply(data, &layer.linear[DOWN], &gate, &mut part, hidden, width);
            for i in 0..width {
                x[i] += part[i];
            }
        }
        normalize(data, &self.final_norm, &x, width, &mut h);
        multiply(data, &self.symbols, &h, &mut out, width, vocab);
        let mut best = -1e30f32;
        for &o in &out {
            if o > best {
                best = o;
            }
        }
        let mut total = 0f32;
        for &o in &out {
            total += (o - best).exp();
        }
        let shift = best + total.ln();
        for o in out.iter_mut() {
            *o -= shift;
        }
        out
    }
}
