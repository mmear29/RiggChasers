"""Compose les musiques des décors et quelques bruitages (aucun échantillon :
tout est calculé), puis les enregistre dans assets/sounds/*.ogg.

    blender -b --python outils/musiques.py                       tout
    blender -b --python outils/musiques.py -- nuit volcan        seulement ceux-là

(Il faut numpy et de quoi écrire du OGG : le Python de Blender a les deux.)

Musiques en boucle parfaite : ce qui dépasse la fin (réverbération, notes
tenues) revient au début. Notes : "A4:2" = la, 2 croches ; "-:4" = silence.
"""
import os
import sys

import aud
import numpy as np

SR = 44100
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "sounds")
rng = np.random.default_rng(7)
NAMES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def midi(n):
    k = NAMES[n[0]] + (1 if "#" in n else -1 if "b" in n else 0)
    return k + 12 * (int(n[-1]) + 1)


def hz(n):
    return 440.0 * 2 ** (((midi(n) if isinstance(n, str) else n) - 69) / 12)


def filt(x, lo=None, hi=None, order=2):
    """Passe-bas à `lo` Hz et passe-haut à `hi` Hz (pente douce, sans déphasage)"""
    f = np.fft.rfftfreq(len(x), 1 / SR)
    g = np.ones(len(f))
    if lo:
        g /= np.sqrt(1 + (f / lo) ** (2 * order))
    if hi:
        g *= (f / hi) ** order / np.sqrt(1 + (f / hi) ** (2 * order))
    return np.fft.irfft(np.fft.rfft(x, axis=0) * (g if x.ndim == 1 else g[:, None]), len(x), axis=0)


def env(n, a, d, s, r):
    """Enveloppe : attaque, chute, tenue, relâchement (s) pour `n` échantillons tenus"""
    t = np.arange(n + int(r * SR)) / SR
    e = np.minimum(t / max(a, 1e-4), 1) * (s + (1 - s) * np.exp(-np.maximum(t - a, 0) / max(d, 1e-4)))
    held = n / SR
    return e * np.where(t > held, np.exp(-(t - held) * 5 / max(r, 1e-3)), 1)


def saw(f, t, ph=0.0):
    """Dent de scie sans repliement (somme d'harmoniques limitée)"""
    out = np.zeros(len(t))
    for k in range(1, min(int(9000 / f), 40) + 1):
        out += np.sin(2 * np.pi * k * (f * t + ph)) / k
    return out * 0.6


def square(f, t):
    out = np.zeros(len(t))
    for k in range(1, min(int(9000 / f), 40) + 1, 2):
        out += np.sin(2 * np.pi * k * f * t) / k
    return out * 0.9


class Song:
    def __init__(self, bpm, bars, beats=4):
        self.beat = 60 / bpm
        self.n = int(round(bars * beats * self.beat * SR))
        self.dry = np.zeros((self.n, 2))
        self.wet = np.zeros((self.n, 2))

    def put(self, x, beat, gain=1.0, pan=0.0, wet=0.2):
        """Pose un son (en boucle : ce qui dépasse revient au début)"""
        if x.ndim == 1:
            a = (pan + 1) * np.pi / 4
            x = np.stack([x * np.cos(a), x * np.sin(a)], 1) * 1.2
        i = int(beat * self.beat * SR) % self.n
        while len(x):
            m = min(len(x), self.n - i)
            self.dry[i:i + m] += x[:m] * gain
            self.wet[i:i + m] += x[:m] * gain * wet
            x, i = x[m:], 0

    def line(self, text, voice, start=0.0, gain=1.0, pan=0.0, wet=0.2, unit=0.5, shift=0, hold=0.95):
        """Joue une suite de notes ; renvoie le temps où elle finit"""
        at = start
        for word in text.replace("|", " ").split():
            note, _, d = word.partition(":")
            d = float(d or 1) * unit
            if note != "-":
                for n in note.split("+"):
                    self.put(voice(hz(midi(n) + shift), d * hold * self.beat), at, gain, pan, wet)
            at += d
        return at

    def finish(self, room=1.6, bright=5000, name="", loud=0.20, delay=None):
        x = self.dry
        w = self.wet
        if delay:  # écho calé sur le rythme, d'un côté puis de l'autre
            d = int(delay * self.beat * SR)
            for k in range(1, 5):
                e = np.roll(w, d * k, 0) * 0.42 ** k
                x = x + (e if k % 2 else e[:, ::-1]) * [0.9, 0.5]
        t = np.arange(int(room * 1.5 * SR)) / SR
        ir = rng.standard_normal((len(t), 2)) * np.exp(-t * 6.9 / room)[:, None]
        ir[: int(0.012 * SR)] = 0
        ir = filt(ir, bright, 180)
        ir /= np.sqrt((ir ** 2).sum(0))
        pad = np.zeros((self.n, 2))
        m = min(len(ir), self.n)
        pad[:m] = ir[:m]
        rev = np.fft.irfft(np.fft.rfft(w, axis=0) * np.fft.rfft(pad, axis=0), self.n, axis=0)
        x = filt(x + rev * 0.9, None, 28)
        x = x / np.sqrt((x ** 2).mean()) * loud
        x = np.tanh(x * 1.25) / 1.25
        save(name, x)


def save(name, x):
    x = np.asarray(x, dtype=np.float32)
    if x.ndim == 1:
        x = np.stack([x, x], 1)
    peak = np.abs(x).max()
    if peak > 0.95:
        x = x * (0.95 / peak)
    path = os.path.join(OUT, name + ".ogg")
    music = len(x) > 20 * SR
    aud.Sound.buffer(np.ascontiguousarray(x, dtype=np.float32), SR).write(
        path, SR, aud.CHANNELS_STEREO if music else aud.CHANNELS_MONO, aud.FORMAT_S16, aud.CONTAINER_OGG, aud.CODEC_VORBIS, 96000 if music else 80000, 4096)
    print(f"{name}.ogg : {len(x) / SR:.1f} s, {os.path.getsize(path) // 1024} Ko, niveau {np.sqrt((x ** 2).mean()):.3f}")


# ───────────── instruments ─────────────

def tt(d):
    return np.arange(int(d * SR)) / SR


def noise(d):
    return rng.standard_normal(int(d * SR))


def kick(d=0.38, f0=150, f1=46, click=0.25):
    t = tt(d)
    ph = 2 * np.pi * np.cumsum(f1 + (f0 - f1) * np.exp(-t * 32)) / SR
    return np.tanh(1.8 * np.sin(ph) * np.exp(-t * 8.5)) * 0.9 + click * noise(d) * np.exp(-t * 300)


def snare(d=0.28, tone=185, gate=None):
    t = tt(d)
    x = filt(noise(d), 8500, 900) * np.exp(-t * (14 if not gate else 3)) * 0.75 + np.sin(2 * np.pi * tone * t) * np.exp(-t * 26) * 0.6
    return x * (t < gate) if gate else x


def hat(d=0.05, op=False):
    d = 0.24 if op else d
    t = tt(d)
    return filt(noise(d), None, 7500, 3) * np.exp(-t * (16 if op else 75)) * 0.55


def taiko(f=70, d=0.9):
    t = tt(d)
    ph = 2 * np.pi * np.cumsum(f * (1 + 0.9 * np.exp(-t * 28))) / SR
    return np.tanh(1.6 * np.sin(ph) * np.exp(-t * 5)) + filt(noise(d), 1200, 100) * np.exp(-t * 34) * 0.9


def anvil(f=420, d=1.0):
    t = tt(d)
    return sum(np.sin(2 * np.pi * f * r * t) * np.exp(-t * (5 + 2 * k)) / (k + 1) for k, r in enumerate([1, 1.51, 2.32, 3.17, 4.66])) * 0.5


def pad(f, d, bright=1500, a=0.35, r=0.9):
    e = env(int(d * SR), a, 1.5, 0.75, r)
    t = np.arange(len(e)) / SR
    side = lambda s: sum(saw(f * 2 ** (c / 1200), t, s * 0.13 + c * 0.017) for c in (-11, -4, 5, 12))
    return filt(np.stack([side(1), side(2)], 1), bright) * e[:, None] * 0.22


def strings_bass(f, d, bright=520):
    e = env(int(d * SR), 0.006, 0.16, 0.45, 0.05)
    t = np.arange(len(e)) / SR
    return filt(saw(f, t) + 0.6 * np.sin(2 * np.pi * f * t), bright) * e


def pluck(f, d, decay=0.16, bright=2600):
    e = env(int(min(d, 0.4) * SR), 0.003, decay, 0.05, 0.12)
    t = np.arange(len(e)) / SR
    return filt(0.6 * saw(f, t) + 0.5 * square(f * 1.003, t), bright) * e * 0.8


def lead(f, d, vib=0.006, bright=3200, bend=0.0):
    e = env(int(d * SR), 0.02, 0.4, 0.7, 0.18)
    t = np.arange(len(e)) / SR
    wob = f * (1 + vib * np.sin(2 * np.pi * 5.4 * t) * np.minimum(t * 3, 1) - bend * np.exp(-t * 22))
    p = np.cumsum(wob) / SR
    x = sum(np.sin(2 * np.pi * k * p * c) / k for k in range(1, 13) for c in (1, 1.004)) * 0.35
    return filt(x, bright) * e


def bell(f, d, ratio=3.5, index=2.2, decay=1.4):
    t = tt(decay * 2.2)
    m = np.sin(2 * np.pi * f * ratio * t) * index * np.exp(-t * 5)
    return np.sin(2 * np.pi * f * t + m) * np.exp(-t * 3 / decay) * 0.6


def musicbox(f, d):
    t = tt(1.6)
    return (np.sin(2 * np.pi * f * t) * np.exp(-t * 3.4) + 0.45 * np.sin(2 * np.pi * f * 3.93 * t) * np.exp(-t * 11) + 0.2 * np.sin(2 * np.pi * f * 9.2 * t) * np.exp(-t * 30)) * 0.55


def xylo(f, d):
    t = tt(0.45)
    return (np.sin(2 * np.pi * f * t) * np.exp(-t * 11) + 0.35 * np.sin(2 * np.pi * f * 3.98 * t) * np.exp(-t * 28)) * 0.7


def tuba(f, d):
    e = env(int(d * SR), 0.025, 0.2, 0.6, 0.06)
    t = np.arange(len(e)) / SR
    return filt(sum(np.sin(2 * np.pi * k * f * t) / k ** 1.3 for k in range(1, 9)), 700) * e * 0.75


def pizz(f, d):
    t = tt(0.4)
    return filt(saw(f, t), 1700) * np.exp(-t * 13) * 0.9


def whistle(f, d):
    e = env(int(d * SR), 0.05, 0.5, 0.85, 0.12)
    t = np.arange(len(e)) / SR
    p = np.cumsum(f * (1 + 0.008 * np.sin(2 * np.pi * 5.8 * t) - 0.03 * np.exp(-t * 30))) / SR
    return (np.sin(2 * np.pi * p) + 0.07 * np.sin(4 * np.pi * p) + 0.02 * filt(rng.standard_normal(len(t)), 4000, 1500)) * e * 0.5


def theremin(f, d):
    e = env(int(d * SR), 0.16, 0.5, 0.9, 0.4)
    t = np.arange(len(e)) / SR
    p = np.cumsum(f * (1 + 0.011 * np.sin(2 * np.pi * 5.1 * t) * np.minimum(t * 2, 1) - 0.05 * np.exp(-t * 9))) / SR
    return (np.sin(2 * np.pi * p) + 0.22 * np.sin(4 * np.pi * p) + 0.08 * np.sin(6 * np.pi * p)) * e * 0.5


def guitar(f, d, mute=False):
    """Accord de puissance saturé (fondamentale, quinte, octave)"""
    e = env(int(d * SR), 0.004, 0.07 if mute else 0.9, 0.0 if mute else 0.6, 0.05)
    t = np.arange(len(e)) / SR
    x = saw(f, t) + 0.8 * saw(f * 1.4983, t, 0.2) + 0.6 * saw(f * 2.004, t, 0.4)
    x = np.tanh(filt(x, 2600, 70) * 5 * e)
    return filt(x, 900 if mute else 3300, 75) * e ** 0.35 * 0.55


def brass(f, d):
    e = env(int(d * SR), 0.05, 0.35, 0.75, 0.12)
    t = np.arange(len(e)) / SR
    x = sum(saw(f * c, t, c) for c in (0.997, 1.003, 0.5))
    return (filt(x, 700) + filt(x, 2600) * np.minimum(t * 6, 1) * 0.6) * e * 0.35


def choir(f, d):
    e = env(int(d * SR), 0.3, 1, 0.9, 0.5)
    t = np.arange(len(e)) / SR
    x = sum(saw(f * 2 ** (c / 1200), t, c) for c in (-9, 0, 8))
    out = np.zeros(len(t))
    for c, w, g in ((600, 160, 1), (1040, 200, 0.55), (2500, 400, 0.22)):
        fr = np.fft.rfftfreq(len(x), 1 / SR)
        out += g * np.fft.irfft(np.fft.rfft(x) * np.exp(-((fr - c) / w) ** 2), len(x))
    return out * e * 0.6


CHORDS = {
    "Am": "A C E", "F": "F A C", "C": "C E G", "G": "G B D", "Dm": "D F A", "Em": "E G B", "E": "E G# B",
    "Dmaj": "D F# A C#", "E/D": "D E G# B", "Bm": "B D F# A", "Gmaj": "G B D F#", "A": "A C# E", "D": "D F# A",
    "G7": "G B D F", "A7": "A C# E G", "D7": "D F# A C",
}


def voicing(name, low):
    """Notes d'un accord, serrées à partir de la note MIDI `low`"""
    out = []
    for n in CHORDS[name].split():
        k = NAMES[n[0]] + (1 if "#" in n else 0)
        out.append(low + (k - low) % 12)
    return sorted(out)


# ───────────── les morceaux ─────────────

def nuit():
    """Ville la nuit : synthwave, néons et circulation. La mineur, 108."""
    s = Song(108, 32)
    prog = ["Am", "F", "C", "G"] * 3 + ["Dm", "Am", "E", "E"] + ["Am", "F", "C", "G"] * 3 + ["F", "G", "Am", "Am"]
    for bar, ch in enumerate(prog):
        at = bar * 4
        full = bar >= 8 and not 16 <= bar < 18
        for n in voicing(ch, 57):
            s.put(pad(hz(n), 4 * s.beat * 0.97, 1200 + 900 * np.sin(bar / 32 * np.pi)), at, 0.40, wet=0.35)
        root = 33 + (NAMES[CHORDS[ch].split()[0][0]] - 9) % 12
        for k in range(8):
            s.put(strings_bass(hz(root + (12 if k % 4 == 3 else 0)), 0.42 * s.beat, 420 + 60 * (k % 2)), at + k / 2, 0.62, wet=0.03)
        notes = voicing(ch, 69) + [voicing(ch, 69)[0] + 12]
        order = [0, 1, 2, 3, 2, 1, 2, 3, 0, 2, 1, 3, 2, 3, 1, 2]
        for k in range(16):
            s.put(pluck(hz(notes[order[k] % len(notes)]), 0.2 * s.beat), at + k / 4, 0.20 if k % 4 else 0.27, 0.5 * np.sin(k * 0.8 + bar), 0.5)
        if bar >= 4 and not 16 <= bar < 18:
            for k in range(4):
                s.put(kick(), at + k, 0.95, wet=0.02)
            for k in (1, 3):
                s.put(snare(0.30, gate=0.19), at + k, 0.62, wet=0.30)
            for k in range(8):
                s.put(hat(op=k % 2 == 1), at + k / 2, 0.30 if k % 2 else 0.22, 0.25, 0.05)
        if full and bar % 8 == 7:
            for k in range(8):
                s.put(taiko(150 - 9 * k, 0.35), at + 2 + k / 4, 0.35 + 0.03 * k, 0.6 - 0.15 * k, 0.25)
    theme = ("E5:3 D5:1 C5:2 A4:2 | C5:3 D5:1 C5:4 | G4:3 C5:1 E5:2 D5:2 | D5:6 B4:2 |"
             "E5:3 D5:1 C5:2 E5:2 | A5:3 G5:1 F5:4 | E5:2 G5:2 E5:2 C5:2 | D5:4 B4:4")
    bridge = "F5:3 E5:1 D5:4 | E5:3 D5:1 C5:4 | B4:2 E5:2 G#5:2 B5:2 | B5:3 A5:1 G#5:4"
    end = "A5:4 C6:4 | B5:4 G5:4 | A5:8 | -:8"
    s.line(theme, lead, 16, 0.42, 0.1, 0.45)
    s.line("|".join(theme.split("|")[:4]), lead, 32, 0.38, 0.1, 0.45)
    s.line(bridge, lead, 48, 0.42, 0.1, 0.5)
    s.line(theme, lambda f, d: lead(f, d) + 0.5 * lead(f * 2, d)[: len(lead(f, d))], 72, 0.34, -0.1, 0.5)
    s.line(end, lead, 112, 0.42, 0.1, 0.5)
    s.finish(1.7, 6000, "musique_nuit", 0.19, delay=0.75)


def volcan():
    """Volcan : tambours, guitares graves, cuivres et chœur. Mi phrygien, 140."""
    s = Song(140, 40)
    riff = "E2:1 E2:1 -:1 E2:1 F2:1 E2:1 -:1 G2:1 | E2:1 E2:1 -:1 E2:1 Bb2:1 A2:1 F2:1 G2:1"
    heavy = "E2:4 F2:2 G2:2 | E2:4 D2:2 F2:2 | E2:4 F2:2 A2:2 | Bb2:4 A2:2 F2:2"
    mute = lambda f, d: guitar(f, d, d < 0.3)
    for bar in range(40):
        at = bar * 4
        quiet = bar < 4 or 20 <= bar < 24
        for b, f, g in ((0, 58, 1.0), (1.5, 72, 0.7), (2, 58, 0.8), (3, 80, 0.7), (3.5, 92, 0.6)):
            s.put(taiko(f), at + b, g * 0.75, -0.3 + 0.12 * b, 0.22)
        if bar % 4 == 3:
            for k in range(8):
                s.put(taiko(120 - 6 * k, 0.5), at + 2 + k / 4, 0.32 + 0.04 * k, 0.7 - 0.18 * k, 0.25)
        if not quiet:
            for k in (0, 0.75, 2, 2.5):
                s.put(kick(0.3, 170, 50, 0.5), at + k, 0.75, wet=0.02)
            for k in (1, 3):
                s.put(snare(0.32, 170), at + k, 0.70, wet=0.15)
            for k in range(8):
                s.put(hat(), at + k / 2, 0.22, 0.3, 0.04)
        if bar % 8 == 0:
            s.put(anvil(310), at, 0.42, 0.2, 0.6)
        if bar % 2 == 1:
            s.put(anvil(520, 0.5), at + 2.5, 0.16, -0.5, 0.5)
        s.put(strings_bass(hz("E1"), 3.8 * s.beat, 240), at, 0.42, wet=0.05)
    for k in range(2, 20):
        if 10 <= k < 12:
            continue
        for pan in (-0.75, 0.75):
            s.line(riff, mute, k * 8, 0.33, pan, 0.06, hold=0.8)
    for start in (48, 128):
        for pan in (-0.5, 0.5):
            s.line(heavy, guitar, start, 0.20, pan, 0.1)
    call = "E4:3 F4:1 E4:4 | G4:3 A4:1 Bb4:4 | A4:2 G4:2 F4:2 E4:2 | F4:4 D4:4"
    answer = "B4:3 C5:1 B4:4 | E5:3 D5:1 C5:4 | B4:2 C5:2 A4:2 F4:2 | E4:8"
    for start, text in ((32, call), (48, answer), (96, call), (112, answer), (128, answer), (144, call)):
        s.line(text, brass, start, 0.52, -0.1, 0.4)
        s.line(text, brass, start, 0.34, 0.2, 0.4, shift=-12)
    for start in (0, 80, 112, 128, 144):
        s.line("E4+B4+E5:16 F4+C5+F5:16", choir, start, 0.30, 0.0, 0.8)
    s.finish(2.0, 4200, "musique_volcan", 0.19)


def lune():
    """Lune : accords suspendus, clochettes en écho, thérémine. Ré lydien, 92."""
    s = Song(92, 26)
    prog = ["Dmaj", "E/D", "Dmaj", "E/D", "Bm", "Gmaj", "A", "A"] * 3 + ["Dmaj", "E/D"]
    bass = {"Dmaj": "D2", "E/D": "D2", "Bm": "B1", "Gmaj": "G1", "A": "A1"}
    for bar, ch in enumerate(prog):
        at = bar * 4
        for n in voicing(ch, 54):
            s.put(pad(hz(n), 4 * s.beat, 1000, 0.9, 1.6), at, 0.42, wet=0.7)
        root = midi(bass[ch])
        for b, d, up in ((0, 1.4, 0), (1.5, 0.4, 12), (2.5, 0.9, 0), (3.5, 0.4, 7)):
            t = tt(d * s.beat + 0.15)
            f = hz(root + up)
            s.put((np.sin(2 * np.pi * f * t) + 0.35 * np.sin(4 * np.pi * f * t)) * env(int(d * s.beat * SR), 0.01, 0.5, 0.6, 0.15)[: len(t)], at + b, 0.50, wet=0.05)
        notes = voicing(ch, 74)
        for k, b in enumerate((0, 0.75, 1.5, 2.25, 3)):
            s.put(bell(hz(notes[(k * 2 + bar) % len(notes)] + (12 if k == 3 else 0)), 1), at + b, 0.17, 0.7 * (-1) ** k, 0.8)
        if bar >= 2:
            s.put(kick(0.5, 110, 42, 0.05), at, 0.85, wet=0.05)
            s.put(kick(0.4, 110, 42, 0.05), at + 2.5, 0.60, wet=0.05)
            s.put(snare(0.25, 210), at + 2, 0.34, 0.1, 0.8)
            for k in range(8):
                s.put(hat(0.04), at + k / 2 + (0.06 if k % 2 else 0), 0.15, 0.4 * (-1) ** k, 0.25)
        if bar % 4 == 1:  # signal radio
            for k in range(3):
                t = tt(0.07)
                s.put(np.sin(2 * np.pi * 1318 * t) * np.sin(np.pi * t / 0.07), at + 3 + k / 4, 0.10, 0.8, 0.9)
    a = "F#5:6 E5:2 | G#5:8 | A5:4 F#5:4 | E5:8 | D5:4 F#5:4 | B5:6 A5:2 | C#6:6 B5:2 | A5:8"
    b = "A5:4 C#6:4 | B5:6 G#5:2 | F#5:4 A5:4 | E5:8 | F#5:4 D5:4 | G5:4 B5:4 | A5:12 | -:4"
    s.line(a, theremin, 32, 0.36, 0.0, 0.8)
    s.line(b, theremin, 64, 0.36, 0.0, 0.8)
    s.finish(4.2, 5200, "musique_lune", 0.17, delay=0.75)


def grenier():
    """Grenier : boîte à musique, pizzicati, tuba et tic-tac. Do majeur, 126."""
    s = Song(126, 36)
    prog = ["C", "C", "Dm", "G7", "C", "A7", "D7", "G7"] * 2 + ["F", "C", "D7", "G7", "F", "E", "Am", "G7"] + ["C", "C", "Dm", "G7", "C", "A7", "Dm", "G7"] + ["C", "G7", "C", "C"]
    tock = lambda f: np.sin(2 * np.pi * f * tt(0.09)) * np.exp(-tt(0.09) * 60)
    for bar, ch in enumerate(prog):
        at = bar * 4
        root = 36 + NAMES[CHORDS[ch].split()[0][0]]
        root -= 12 if root > 43 else 0
        s.put(tuba(hz(root), 0.6 * s.beat), at, 0.75, -0.15, 0.10)
        s.put(tuba(hz(root + (7 if root < 38 else -5)), 0.6 * s.beat), at + 2, 0.68, -0.15, 0.10)
        for b in (1, 3):
            for k, n in enumerate(voicing(ch, 60)):
                s.put(pizz(hz(n), 0.3), at + b, 0.30, 0.35 - 0.2 * k, 0.18)
        for b in range(4):  # l'horloge
            s.put(tock(1150 if b % 2 == 0 else 860), at + b, 0.34, 0.55, 0.15)
        if bar >= 8:
            s.put(kick(0.22, 120, 62, 0.2), at, 0.55, wet=0.03)
            s.put(kick(0.22, 120, 62, 0.2), at + 2, 0.50, wet=0.03)
            for b in (0.5, 1.5, 2.5, 3.25, 3.5):  # balais
                s.put(filt(noise(0.09), 6500, 2500) * np.exp(-tt(0.09) * 42), at + b, 0.22, -0.4, 0.08)
    tune = ("G5:1 E5:1 G5:1 E5:1 C5:2 E5:2 | G5:1 A5:1 G5:1 E5:1 G5:4 | F5:1 D5:1 F5:1 A5:1 G5:2 F5:2 | E5:1 D5:1 B4:1 D5:1 G5:4 |"
            "G5:1 E5:1 G5:1 C6:1 B5:2 G5:2 | A5:1 G5:1 E5:1 C#5:1 A4:4 | D5:1 F#5:1 A5:1 C6:1 B5:2 A5:2 | G5:1 F5:1 D5:1 B4:1 G4:4")
    middle = ("A5:3 C6:1 A5:2 F5:2 | G5:3 E5:1 C5:4 | F#5:2 A5:2 C6:2 A5:2 | B5:3 A5:1 G5:4 |"
              "A5:3 C6:1 A5:2 F5:2 | G#5:3 B5:1 E5:4 | C6:2 B5:2 A5:2 E5:2 | F5:2 D5:2 B4:2 G4:2")
    s.line(tune, musicbox, 0, 0.42, 0.15, 0.45)
    s.line(tune, musicbox, 32, 0.30, 0.15, 0.45, shift=12)
    s.line(tune, xylo, 32, 0.40, -0.25, 0.2)
    s.line(middle, whistle, 64, 0.52, 0.0, 0.4)
    s.line(middle, musicbox, 64, 0.16, 0.4, 0.5, shift=12)
    s.line(tune, whistle, 96, 0.44, 0.0, 0.35)
    s.line(tune, xylo, 96, 0.34, -0.3, 0.2)
    s.line("C6:1 G5:1 E5:1 G5:1 C6:2 E6:2 | D6:1 B5:1 G5:1 B5:1 D6:4 | C6:2 G5:2 E5:2 G5:2 | C6:2 -:2 C5:2 -:2", musicbox, 128, 0.42, 0.1, 0.45)
    s.finish(1.1, 5500, "musique_grenier", 0.18)


# ───────────── bruitages ─────────────

def fade(x, end=0.03):
    k = int(end * SR)
    x = np.array(x)
    x[-k:] *= np.linspace(1, 0, k)
    return x


def fleau_choc():
    """Boule d'acier de deux tonnes contre une carrosserie"""
    t = tt(1.1)
    low = np.sin(2 * np.pi * np.cumsum(38 + 95 * np.exp(-t * 24)) / SR) * np.exp(-t * 5.5)
    ring = sum(np.sin(2 * np.pi * f * t + k) * np.exp(-t * d) * g for k, (f, d, g) in enumerate([(143, 5, 0.5), (217, 6, 0.42), (356, 8, 0.32), (611, 11, 0.22), (1043, 16, 0.14)]))
    crash = filt(noise(1.1), 3800, 220) * np.exp(-t * 17)
    save("fleau_choc", fade(np.tanh(2.2 * (low * 1.1 + ring * 0.6 + crash * 0.55)) * 0.85, 0.2))


def fleau_sol():
    """La même boule qui retombe par terre"""
    t = tt(0.8)
    low = np.sin(2 * np.pi * np.cumsum(33 + 62 * np.exp(-t * 20)) / SR) * np.exp(-t * 7)
    dirt = filt(noise(0.8), 700, 60) * np.exp(-t * 13)
    save("fleau_sol", fade(np.tanh(2.0 * (low + dirt * 0.8)) * 0.8, 0.15))


def fleau_roule():
    """Boule qui roule et chaîne qui traîne (boucle)"""
    n = int(1.6 * SR)
    t = np.arange(n) / SR
    x = filt(rng.standard_normal(n), 240, 45) * (1 + 0.5 * np.sin(2 * np.pi * 5 * t)) * 1.5
    for k in range(22):
        i = int((k + 0.5 * rng.random()) / 22 * n)
        c = sum(np.sin(2 * np.pi * f * rng.uniform(0.95, 1.05) * tt(0.12)) for f in (2300, 3650, 5200)) * np.exp(-tt(0.12) * 55) * rng.uniform(0.05, 0.13)
        x[(i + np.arange(len(c))) % n] += c
    save("fleau_roule", x / np.abs(x).max() * 0.7)


def fleau_lache():
    """Le crochet s'ouvre, la chaîne file"""
    x = np.zeros(int(0.7 * SR))
    for k in range(13):
        i = int(0.045 * k * SR * (1 - 0.02 * k))
        c = sum(np.sin(2 * np.pi * f * (1 + 0.03 * k) * tt(0.1)) for f in (1750, 2900, 4400)) * np.exp(-tt(0.1) * 48) * (0.9 if k == 0 else 0.35 * (1 - k / 14))
        x[i:i + len(c)] += c
    x[: int(0.2 * SR)] += kick(0.2, 260, 90) * 0.8
    save("fleau_lache", fade(x / np.abs(x).max() * 0.75))


def plein():
    """Glouglou de l'essence, puis la cloche de la pompe"""
    x = np.zeros(int(2.0 * SR))
    for k in range(9):
        d, i = 0.13, int((0.02 + 0.105 * k) * SR)
        t = tt(d)
        c = np.sin(2 * np.pi * np.cumsum(170 + 34 * k + 260 * t / d) / SR) * np.sin(np.pi * t / d) ** 1.3
        x[i:i + len(c)] += c * 0.55
    x[: int(1.05 * SR)] += filt(noise(1.05), 2200, 500) * 0.10 * np.sin(np.pi * tt(1.05) / 1.05)
    for at, f in ((1.02, 1318.5), (1.16, 1760.0)):
        c = bell(f, 1, 2.76, 1.2, 0.42)[: int(0.8 * SR)]
        i = int(at * SR)
        x[i:i + len(c)] += c * 0.75
    save("plein", fade(x, 0.1) * 0.8)


def patate_tic():
    t = tt(0.09)
    save("patate_tic", fade(np.sin(2 * np.pi * 1500 * t) * np.exp(-t * 70) + 0.5 * np.sin(2 * np.pi * 620 * t) * np.exp(-t * 55), 0.01) * 0.7)


def patate_passe():
    t = tt(0.32)
    x = np.sin(2 * np.pi * np.cumsum(260 + 1500 * t) / SR) * np.exp(-t * 7) + filt(noise(0.32), 5000, 1400) * np.exp(-t * 12) * 0.5
    save("patate_passe", fade(x) * 0.6)


def manche():
    """Fin de manche : petite fanfare"""
    x = np.zeros(int(1.9 * SR))
    for at, n, d in ((0, "G4", 0.13), (0.14, "C5", 0.13), (0.28, "E5", 0.13), (0.42, "G5", 0.8)):
        for m, g in ((0, 1), (-12, 0.6), (4 if n == "G5" else 0, 0.4)):
            c = brass(hz(midi(n) + m), d) * g
            i = int(at * SR)
            x[i:i + len(c)] += c[: len(x) - i]
    save("manche", fade(x / np.abs(x).max() * 0.7, 0.2))


ALL = {f.__name__: f for f in (nuit, volcan, lune, grenier, fleau_choc, fleau_sol, fleau_roule, fleau_lache, plein, patate_tic, patate_passe, manche)}
wanted = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else list(ALL)
for name in wanted:
    ALL[name]()
