"""Музыка, куранты и скрип двери (только стандартная библиотека). Остальные звуки: assets-src/snd."""
import math, random, struct, sys, wave
out, R, tau = sys.argv[1], 22050, 2 * math.pi
random.seed(7)

def save(name, s, peak=0.85):
    m = max(1e-9, max(abs(x) for x in s))
    with wave.open(f"{out}/{name}.wav", "wb") as w:
        w.setparams((1, 2, R, 0, "NONE", ""))
        w.writeframes(b"".join(struct.pack("<h", int(32767 * peak * x / m)) for x in s))

# скрип двери: медленно, без верхов
ph = lp = 0.0; creak = []
for i in range(int(1.1 * R)):
    t = i / R; ph += (48 + 30 * math.sin(2.8 * t) + 6 * math.sin(33 * t)) / R
    lp += 0.09 * (((ph % 1) ** 4 - 0.2) * (1 + 0.4 * math.sin(tau * 420 * t)) - lp)
    creak.append(lp * math.sin(math.pi * t / 1.1) ** 2)
save("creak", creak, 0.3)

def bell(f, sec, soft=4.0):
    return [sum(a * math.sin(tau * f * h * i / R) * math.exp(-soft * d * i / R) for h, a, d in ((1, 1, 1), (2, .22, 1.6), (3.01, .07, 2.6))) * min(1, i / R / 0.012) for i in range(int(sec * R))]
save("chime", bell(196, 3.5, 1.1), 0.4)

# «В лесу родилась ёлочка», музыкальная шкатулка: (нота, доли)
N = {"-": 0, "C": 523.25, "D": 587.33, "E": 659.25, "F": 698.46, "G": 783.99, "A": 880.0, "B": 932.33, "c": 1046.5}
tune = "C1 A1 A1 G1 A1 F1 C1 C1 C1 A1 A1 B1 G1 c3 c1 D1 D1 B1 B1 A1 G1 F1 C1 A1 A1 G1 A1 F3 -1".split()
beat = 0.42; total = sum(int(x[1:]) for x in tune) * beat; buf = [0.0] * int(total * R)
def add(at, f, sec, g):
    for i, x in enumerate(bell(f, sec, 3.2)):
        buf[(int(at * R) + i) % len(buf)] += g * x
at = 0.0
for k, x in enumerate(tune):
    f, d = N[x[0]], int(x[1:]) * beat
    if f: add(at, f / 2, 1.3, 0.5)
    at += d
for i in range(int(total / beat)):
    if i % 3 != 2: add(i * beat, (174.6, 130.8, 174.6, 116.5)[i // 6 % 4] * (1 if i % 3 == 0 else 1.5), 0.7, 0.16)
save("music", buf, 0.4)
