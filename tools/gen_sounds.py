"""Звуки игры без единого скачанного файла (только стандартная библиотека)."""
import math, random, struct, sys, wave
out, R, tau = sys.argv[1], 22050, 2 * math.pi
random.seed(7)

def save(name, s, peak=0.85):
    m = max(1e-9, max(abs(x) for x in s))
    with wave.open(f"{out}/{name}.wav", "wb") as w:
        w.setparams((1, 2, R, 0, "NONE", ""))
        w.writeframes(b"".join(struct.pack("<h", int(32767 * peak * x / m)) for x in s))

def squelch(sec, f0, f1, wet, seed):
    """Мокрый шлепок: шум через резонанс, который быстро ползёт вниз, и пузыри."""
    r = random.Random(seed); a = b = 0.0; res = []
    bubbles = [(r.uniform(0, sec * 0.6), r.uniform(250, 900), r.uniform(0.02, 0.06)) for _ in range(wet)]
    for i in range(int(sec * R)):
        t = i / R; k = t / sec
        f = f0 * (f1 / f0) ** k; w = tau * f / R; q = 0.985
        x = r.uniform(-1, 1) * math.exp(-9 * k)
        y = x + 2 * q * math.cos(w) * a - q * q * b; b, a = a, y
        v = y * 0.12 + 0.9 * math.sin(tau * 70 * t) * math.exp(-28 * t)
        for (s, bf, d) in bubbles:
            if s <= t < s + d:
                u = (t - s) / d; v += 0.5 * math.sin(tau * bf * (1 + 0.8 * u) * (t - s)) * math.sin(math.pi * u)
        res.append(v * min(1, t * 400) * min(1, (sec - t) * 60))
    return res

for n in range(4): save(f"crawl{n}", squelch(0.2, 700 + 130 * n, 260, 3, n), 0.5)
save("splat", squelch(0.55, 520, 110, 9, 20))
save("jump", [math.sin(tau * (110 * t + 330 * t * t)) * math.exp(-5 * t) * min(1, t * 200) * (0.7 + 0.3 * math.sin(tau * 31 * t)) for t in (i / R for i in range(int(0.4 * R)))])
slurp = squelch(0.4, 280, 1500, 8, 33); save("slurp", [x * (0.3 + i / len(slurp)) for i, x in enumerate(slurp)])

ph = 0.0; creak = []
for i in range(int(0.9 * R)):
    t = i / R; ph += (55 + 45 * math.sin(3.2 * t) + 9 * math.sin(41 * t)) / R
    creak.append(((ph % 1) ** 6 - 0.15) * math.sin(math.pi * t / 0.9) * (1 + 0.6 * math.sin(tau * 780 * t)))
save("creak", creak, 0.6)

def bell(f, sec, soft=4.0):
    return [sum(a * math.sin(tau * f * h * i / R) * math.exp(-soft * d * i / R) for h, a, d in ((1, 1, 1), (2.76, .45, 1.8), (5.4, .2, 3))) for i in range(int(sec * R))]
save("chime", bell(196, 3.5, 1.1))

# «В лесу родилась ёлочка», музыкальная шкатулка: (нота, доли)
N = {"-": 0, "C": 523.25, "D": 587.33, "E": 659.25, "F": 698.46, "G": 783.99, "A": 880.0, "B": 932.33, "c": 1046.5}
tune = "C1 A1 A1 G1 A1 F1 C1 C1 C1 A1 A1 B1 G1 c3 c1 D1 D1 B1 B1 A1 G1 F1 C1 A1 A1 G1 A1 F3 -1".split()
beat = 0.36; total = sum(int(x[1:]) for x in tune) * beat; buf = [0.0] * int(total * R)
def add(at, f, sec, g):
    for i, x in enumerate(bell(f, sec, 3.2)):
        buf[(int(at * R) + i) % len(buf)] += g * x
at = 0.0
for k, x in enumerate(tune):
    f, d = N[x[0]], int(x[1:]) * beat
    if f: add(at, f, 1.1, 0.5)
    at += d
for i in range(int(total / beat)):
    if i % 3 != 2: add(i * beat, (174.6, 130.8, 174.6, 116.5)[i // 6 % 4] * (1 if i % 3 == 0 else 1.5), 0.7, 0.16)
save("music", buf, 0.6)
