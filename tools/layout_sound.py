"""Original Q9 notification. Render a damped glass chime as mono PCM."""
from pathlib import Path
from math import exp, sin, tau
import random
import struct
import wave

rate = 32000
length = .602
noise = random.Random(9)
samples = bytearray()
for i in range(round(length * rate)):
    t = i / rate
    envelope = (1 - exp(-t / .002)) * min(1, (length - t) / .025)
    signal = (sin(tau * 2500 * t) * exp(-t / .136)
              + .18 * sin(tau * 2503 * t) * exp(-t / .164)
              + .26 * sin(tau * 4694 * t) * exp(-t / .065)
              + .11 * sin(tau * 3748 * t) * exp(-t / .056)
              + .055 * noise.uniform(-1, 1) * exp(-t / .009))
    samples.extend(struct.pack("<h", round(5100 * envelope * signal)))

with wave.open(str(Path("assets") / "Q9-glass.wav"), "wb") as out:
    out.setparams((1, 2, rate, 0, "NONE", "PCM"))
    out.writeframes(samples)
