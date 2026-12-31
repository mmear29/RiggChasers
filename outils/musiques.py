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
    "Bb": "A# D F", "Gm": "G A# D", "G7": "G B D F", "A7": "A C# E G", "D7": "D F# A C",
    "Eb": "D# G A#", "Cm": "C D# G",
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


# ───────────── le colisée ─────────────

def tonnerre(d=1.8):
    """Très grosse caisse, celle qui fait trembler les gradins"""
    t = tt(d)
    low = np.sin(2 * np.pi * np.cumsum(41 + 70 * np.exp(-t * 26)) / SR) * np.exp(-t * 3.2)
    return np.tanh(2.2 * low) + filt(noise(d), 900, 60) * np.exp(-t * 16) * 0.8


def cymbale(d=2.6):
    t = tt(d)
    return filt(noise(d), 13000, 3200) * np.exp(-t * 2.0) * np.minimum(t * 400, 1) * 0.5


def spiccato(f, d):
    """Cordes nerveuses, archet qui rebondit"""
    e = env(int(min(d, 0.16) * SR), 0.006, 0.09, 0.25, 0.10)
    t = np.arange(len(e)) / SR
    x = sum(saw(f * 2 ** (c / 1200), t, c * 0.013) for c in (-9, 0, 8))
    return filt(x, 2300, 120) * e * 0.42


def trompette(f, d):
    """Trompettes romaines : plusieurs, droites, qui claquent"""
    e = env(int(d * SR), 0.03, 0.25, 0.80, 0.14)
    t = np.arange(len(e)) / SR
    vib = 1 + 0.005 * np.sin(2 * np.pi * 5.2 * t) * np.minimum(t * 1.5, 1) - 0.02 * np.exp(-t * 30)
    p = np.cumsum(f * vib) / SR
    x = sum(np.sin(2 * np.pi * k * p * c + c) / k ** 0.85 for k in range(1, 15) if k * f < 9000 for c in (0.997, 1.0, 1.004))
    return filt(x, 3600, 200) * e * (0.7 + 0.3 * np.minimum(t * 5, 1)) * 0.20


def cor(f, d):
    """Cors graves et larges"""
    e = env(int(d * SR), 0.07, 0.5, 0.85, 0.25)
    t = np.arange(len(e)) / SR
    x = sum(saw(f * c, t, c) for c in (0.996, 1.0, 1.004))
    return (filt(x, 620) + 0.5 * filt(x, 1700) * np.minimum(t * 3, 1)) * e * 0.42


def homme(f, d, vowel=((620, 130, 1), (1080, 170, 0.6), (2500, 350, 0.25))):
    """Un groupe d'hommes qui crie une syllabe"""
    e = env(int(d * SR), 0.02, 0.18, 0.55, 0.10)
    t = np.arange(len(e)) / SR
    x = sum(saw(f * c, t, c * 3) for c in (0.97, 0.985, 1.0, 1.012, 1.03, 0.5)) + 0.5 * rng.standard_normal(len(t))
    fr = np.fft.rfftfreq(len(x), 1 / SR)
    s = np.fft.rfft(x)
    return sum(g * np.fft.irfft(s * np.exp(-((fr - c) / w) ** 2), len(x)) for c, w, g in vowel) * e * 0.8


def timbale(f, d=1.1):
    t = tt(d)
    return (np.sin(2 * np.pi * f * t * (1 + 0.02 * np.exp(-t * 20))) + 0.5 * np.sin(2 * np.pi * f * 1.5 * t) * np.exp(-t * 3)) * np.exp(-t * 4.2) + filt(noise(d), 700, 80) * np.exp(-t * 45) * 0.6


def cloche(f, d=4.5):
    """Grande cloche de bronze"""
    t = tt(d)
    return sum(g * np.sin(2 * np.pi * f * r * t) * np.exp(-t * k) for r, g, k in ((0.5, 0.6, 0.7), (1, 1, 1.0), (1.19, 0.6, 1.4), (1.5, 0.4, 1.8), (2, 0.5, 2.2), (2.74, 0.25, 3.5))) * 0.45


def colisee():
    """Colisée : grand péplum. Fanfares, marche des légions, hymne avec chœur
    et cloches, puis tout remonte d'un ton pour la fin. Ré mineur, 118."""
    s = Song(118, 60)
    a = ["Dm", "Dm", "Gm", "Dm", "Bb", "Gm", "A", "Dm"]
    b = ["F", "C", "Dm", "Bb", "Bb", "F", "Gm", "A"]
    parts = (  # (partie, accords, demi-tons en plus)
        ("fanfare", ["Dm", "Am", "Dm", "F"], 0),    # 0-3
        ("marche", a, 0),                           # 4-11
        ("legion", a, 0),                           # 12-19
        ("gloire", b, 0),                           # 20-27
        ("cris", ["Dm"] * 4, 0),                    # 28-31
        ("hymne", ["Bb", "Gm", "C", "F", "Bb", "Dm", "A", "D"], 0),  # 32-39
        ("legion", a, 2),                           # 40-47
        ("gloire", b, 2),                           # 48-55
        ("fin", ["Bb", "C", "D", "A"], 0),          # 56-59
    )
    march = ((0, 52, 1.0), (0.75, 70, 0.5), (1, 70, 0.65), (1.5, 58, 0.75), (2, 52, 0.95), (2.75, 74, 0.5), (3, 64, 0.8), (3.5, 82, 0.6))
    bar, starts = 0, []
    for name, chords, up in parts:
        starts.append((name, bar * 4, up))
        full = name in ("legion", "gloire", "fin")
        for n_, ch in enumerate(chords):
            at = bar * 4
            tones = CHORDS[ch].split()
            root = 38 + (NAMES[tones[0][0]] + ("#" in tones[0]) - 2) % 12
            root += up - (12 if root > 45 else 0)
            # percussions
            if name == "fanfare":
                for p, g in ((0, 1.0), (1, 0.5), (2, 0.8), (3, 0.5), (3.5, 0.6)):
                    s.put(timbale(hz(root)), at + p, 0.75 * g, 0.2, 0.4)
                s.put(tonnerre(), at, 0.70, 0, 0.4)
            elif name == "hymne":
                for p, g in ((0, 1.0), (2, 0.7), (3.5, 0.45)):
                    s.put(taiko(50), at + p, 0.75 * g, 0, 0.5)
                    s.put(timbale(hz(root)), at + p, 0.45 * g, 0.3, 0.4)
                s.put(cloche(hz(root + 24)), at, 0.24, 0.45 * (-1) ** n_, 0.8)
            else:
                for k, (p, f, g) in enumerate(march):
                    s.put(taiko(f * rng.uniform(0.98, 1.02)), at + p, g * 0.74, -0.5 + k * 0.14, 0.35)
                s.put(tonnerre(), at, 0.74, 0, 0.35)
                if full:
                    s.put(tonnerre(1.2), at + 2, 0.40, 0, 0.35)
                    s.put(timbale(hz(root)), at + 1.5, 0.40, 0.3, 0.3)
                    s.put(timbale(hz(root)), at + 3.5, 0.45, 0.3, 0.3)
                for b_ in (0, 0.5, 0.75, 1, 1.5, 1.75, 2, 2.5, 2.75, 3, 3.25, 3.5, 3.75):
                    s.put(snare(0.16, 200), at + b_, 0.17 if b_ % 1 else 0.28, -0.2, 0.25)
            if n_ == 0 or (full and n_ == 4):
                s.put(cymbale(), at, 0.46, 0.25, 0.4)
            if n_ == len(chords) - 1 or n_ % 4 == 3 and name != "hymne":
                for k in range(12):  # roulement vers la phrase suivante
                    s.put(taiko(112 - 4 * k, 0.5), at + 2.5 + k / 8, 0.15 + 0.035 * k, 0.6 - 0.1 * k, 0.3)
            # socle : cors et tuba, cordes obstinées
            s.put(cor(hz(root - 12), 3.9 * s.beat), at, 0.52, 0.1, 0.25)
            s.put(cor(hz(root - 5), 3.9 * s.beat), at, 0.26, -0.2, 0.3)
            notes = [n + up for n in voicing(ch, 57)]
            low = root + 12
            if name not in ("fanfare", "hymne"):
                run = [low, low, notes[1], low, low, notes[2], low, notes[1], low, low, notes[2], low, notes[1], low, notes[2], notes[1]]
                for k, n in enumerate(run):
                    s.put(spiccato(hz(n), 0.25 * s.beat), at + k / 4, 0.42 if k in (0, 3, 6, 10, 12) else 0.26, 0.35, 0.18)
                    if full:
                        s.put(spiccato(hz(n + 12), 0.25 * s.beat), at + k / 4, 0.17, -0.45, 0.25)
            # chœur
            if name in ("legion", "gloire", "hymne", "fin"):
                for n in voicing(ch, 62):
                    s.put(choir(hz(n + up), 3.9 * s.beat), at, 0.40 if name == "hymne" else 0.27, 0.35 * np.sin(n), 0.8)
            if name in ("cris", "fin"):
                for p, g in ((0, 1.0), (1.5, 0.75), (2, 1.0), (3, 0.6)):
                    for note, pan in (("D3", -0.3), ("A2", 0.3), ("D2", 0)):
                        s.put(homme(hz(midi(note) + up), 0.24), at + p, 0.62 * g, pan, 0.5)
                s.put(anvil(330), at + 2, 0.20, 0.5, 0.6)
            bar += 1
    # (la fanfare est écrite en triolets : 12 par mesure)
    fanfare = "A4:1 A4:1 A4:1 D5:6 D5:1 E5:1 F5:1 | E5:3 C5:3 A4:6 | A4:1 A4:1 A4:1 D5:3 E5:3 F5:3 | A5:9 -:3"
    theme = ("D4:3 E4:1 F4:2 G4:2 | A4:6 G4:1 F4:1 | G4:3 A4:1 C5:2 Bb4:2 | A4:8 |"
             "D5:3 C5:1 Bb4:2 A4:2 | G4:3 A4:1 Bb4:4 | A4:2 G4:2 F4:2 E4:2 | D4:8")
    glory = ("F4:2 A4:2 C5:4 | C5:3 D5:1 C5:2 G4:2 | A4:2 D5:2 F5:4 | F5:3 E5:1 D5:4 |"
             "D5:2 F5:2 Bb5:4 | A5:3 G5:1 F5:2 C5:2 | D5:4 Bb4:4 | C#5:4 E5:4")
    high = "A5:8 | A5:8 | Bb5:8 | A5:8 | F5:4 D5:4 | G5:8 | E5:4 C#5:4 | D5:8"
    hymn = "D5:4 C5:4 | Bb4:4 A4:4 | G4:4 A4:2 Bb4:2 | A4:8 | D5:4 E5:4 | F5:6 E5:2 | D5:4 C#5:4 | D5:8"
    end = "D5:2 F5:2 Bb5:4 | C6:4 G5:4 | A5:6 F#5:2 | E5:3 C#5:3 A4:2"
    for name, at, up in starts:
        if name == "fanfare" or name == "cris":
            for v, g, k in ((trompette, 0.56, 0), (trompette, 0.34, -5), (cor, 0.50, -12), (trompette, 0.20, 12)):
                s.line(fanfare, v, at, g, 0.35 - 0.05 * k, 0.6, unit=1 / 3, shift=up + k)
        elif name == "marche":
            s.line(theme, cor, at, 0.78, -0.15, 0.4)
            s.line(theme, cor, at, 0.48, 0.25, 0.4, shift=-12)
            s.line(theme, trompette, at, 0.20, 0.3, 0.5)
        elif name == "legion":
            for v, g, k in ((cor, 0.72, 0), (cor, 0.44, -12), (trompette, 0.48, 0), (trompette, 0.28, -5), (trompette, 0.44 if up else 0.0, 12)):
                if g:
                    s.line(theme, v, at, g, 0.15 + 0.02 * k, 0.4, shift=up + k)
            s.line(high, choir, at, 0.42 if up else 0.30, 0.0, 0.8, shift=up)
        elif name == "gloire":
            for v, g, k in ((trompette, 0.60, 0), (cor, 0.66, -12), (trompette, 0.26, -5), (choir, 0.40, 0)):
                s.line(glory, v, at, g, 0.1 + 0.01 * k, 0.45, shift=up + k)
        elif name == "hymne":
            for v, g, k in ((choir, 0.62, 0), (choir, 0.40, -12), (cor, 0.62, -12), (trompette, 0.34, 0)):
                s.line(hymn, v, at, g, 0.1 + 0.01 * k, 0.7, shift=up + k)
        else:
            for v, g, k in ((trompette, 0.58, 0), (cor, 0.66, -12), (trompette, 0.24, -5), (choir, 0.42, 0)):
                s.line(end, v, at, g, 0.1 + 0.01 * k, 0.5, shift=up + k)
    s.finish(2.8, 5400, "musique_colisee", 0.21)


VOYELLES = {"a": ((750, 150, 1), (1200, 200, 0.7), (2600, 400, 0.25)), "o": ((430, 110, 1), (820, 150, 0.6), (2500, 400, 0.12)), "e": ((520, 120, 1), (1750, 250, 0.55), (2500, 400, 0.3))}


def voix(n, count, pitch, vowels, burst, seed=0):
    """`count` gens qui crient ensemble, en boucle sur `n` échantillons.
    `pitch(t)` : hauteur relative ; `burst` : durée de chaque cri (s)"""
    out = np.zeros(n)
    f = np.fft.rfftfreq(n, 1 / SR)
    for v in vowels:
        mix = np.zeros(n)
        for _ in range(count // len(vowels)):
            base = rng.choice([rng.uniform(120, 210), rng.uniform(210, 370)])
            for _ in range(max(1, int(round(n / SR / (burst * 1.6))))):
                m = min(int(burst * rng.uniform(0.6, 1.3) * SR), n)
                t = np.arange(m) / SR
                drift = np.interp(t, np.linspace(0, m / SR, 6), rng.uniform(0.94, 1.06, 6))
                ph = np.cumsum(base * pitch(t / t[-1]) * drift * (1 + 0.012 * np.sin(2 * np.pi * rng.uniform(4, 7) * t))) / SR
                x = (2 * ((ph + rng.random()) % 1) - 1) * np.maximum(np.sin(np.pi * t / t[-1]), 0) ** 0.6 * rng.uniform(0.3, 1)
                mix[(rng.integers(n) + np.arange(m)) % n] += x
        s = np.fft.rfft(mix + rng.standard_normal(n) * np.std(mix) * 0.5)
        out += np.fft.irfft(s * sum(g * np.exp(-((f - c) / w) ** 2) for c, w, g in VOYELLES[v]), n)
    return out / np.sqrt((out ** 2).mean())


def claps(n, count):
    x = np.zeros(n)
    c = filt(noise(0.05), 3800, 900) * np.exp(-tt(0.05) * 90)
    for i in rng.integers(n, size=count):
        x[(i + np.arange(len(c))) % n] += c * rng.uniform(0.2, 1)
    return x / np.sqrt((x ** 2).mean())


def gradins(x, room=1.3):
    """La résonance de l'arène, en boucle"""
    n = len(x)
    t = tt(min(room * 1.4, n / SR))
    ir = filt(rng.standard_normal(len(t)) * np.exp(-t * 6.9 / room), 3500, 200)
    ir /= np.sqrt((ir ** 2).sum())
    return x + 0.8 * np.fft.irfft(np.fft.rfft(x) * np.fft.rfft(ir, n), n)


def foule_boucle():
    """La foule qui gronde sans arrêt (boucle)"""
    n = int(11 * SR)
    x = voix(n, 170, lambda k: 1 + 0.10 * np.sin(np.pi * k), "aoe", 1.6) + 0.25 * claps(n, 1500) + 0.30 * filt(rng.standard_normal(n), 900, 200)
    x = gradins(x)
    save("foule_boucle", x / np.abs(x).max() * 0.75)


def foule_ola():
    """L'arène entière hurle (boucle) : les cris de l'ola"""
    n = int(8 * SR)
    x = 0.8 * voix(n, 260, lambda k: 0.95 + 0.35 * np.sin(np.pi * k), "ae", 1.2) + 0.6 * voix(n, 140, lambda k: 0.8 + 0.3 * k, "o", 1.8)
    x = gradins(x + 0.35 * claps(n, 2600) + 0.35 * filt(rng.standard_normal(n), 3500, 300), 1.6)
    x = x / np.sqrt((x ** 2).mean()) * 0.30
    save("foule_ola", np.tanh(x * 1.4) / 1.4)


def montee(n, up, down):
    t = np.arange(n) / SR
    return np.minimum(t / up, 1) ** 1.3 * np.where(t > n / SR - down, np.maximum((n / SR - t) / down, 0) ** 1.5, 1)


def foule_clameur():
    """Toute l'arène se lève"""
    n = int(4.2 * SR)
    x = voix(n, 200, lambda k: 0.9 + 0.35 * np.sin(np.pi * k ** 0.7), "ae", 1.3) + 0.55 * claps(n, 1800)
    for _ in range(4):  # sifflets
        t = tt(rng.uniform(0.35, 0.6))
        w = np.sin(2 * np.pi * np.cumsum(rng.uniform(1700, 2400) * (1 + 0.25 * np.sin(np.pi * t / t[-1]))) / SR) * np.sin(np.pi * t / t[-1])
        i = rng.integers(int(0.4 * SR), int(2.6 * SR))
        x[i:i + len(w)] += w * 0.45
    x = gradins(x) * montee(n, 0.45, 2.6)
    save("foule_clameur", fade(x / np.abs(x).max() * 0.85, 0.2))


def foule_oh():
    """« Ooooh ! » : une voiture vient d'être détruite"""
    n = int(2.8 * SR)
    x = gradins(voix(n, 190, lambda k: 1.28 - 0.42 * k ** 0.8, "o", 1.9)) * montee(n, 0.18, 1.9)
    save("foule_oh", fade(x / np.abs(x).max() * 0.85, 0.2))


def cornu():
    """Les trompes romaines annoncent le départ"""
    x = np.zeros(int(4.4 * SR))
    for at, n, d in ((0, "D3", 0.5), (0.55, "D3", 0.22), (0.8, "A3", 0.75), (1.6, "D4", 1.7)):
        for f, g in ((hz(n), 1.0), (hz(n) * 1.4983, 0.55), (hz(n) * 0.5, 0.5)):
            c = cor(f, d)
            b = trompette(f, d)
            for y, h in ((c, 0.8), (b, 0.9)):
                i = int(at * SR)
                x[i:i + len(y)] += (y * g * h)[: len(x) - i]
    x = gradins(x, 2.0)
    save("cornu", fade(x / np.abs(x).max() * 0.7, 0.5))


# ───────────── le lagon ─────────────

def corde(f, d, soft=1.0, decay=1.0):
    """Corde pincée en nylon (ukulélé, guitare) : l'aigu s'éteint le premier"""
    t = tt(min(d + 0.25, 1.8))
    x = np.zeros(len(t))
    for k in range(1, 15):
        if k * f > 9000:
            break
        # (pincée au quart de la corde)
        x += np.sin(np.pi * k * 0.24) / k ** (0.9 + 0.35 * soft) * np.sin(2 * np.pi * k * f * (1 + 0.00006 * k * k) * t) * np.exp(-t * (2.6 + 0.9 * k) / decay)
    x += filt(noise(len(t) / SR)[: len(t)], 3200, 700) * np.exp(-t * 160) * 0.12
    return x * np.where(t > d, np.exp(-(t - d) * 22), 1) * np.minimum(t * 900, 1) * 0.9


def steel(f, d):
    """Steel-drum : fût d'acier accordé, brillant puis rond"""
    t = tt(1.1)
    wob = 1 + 0.0025 * np.sin(2 * np.pi * 6.2 * t)
    p = 2 * np.pi * f * np.cumsum(wob) / SR
    x = np.sin(p) * np.exp(-t * 4.2) + 0.62 * np.sin(2.003 * p + 0.5) * np.exp(-t * 6.0) + 0.30 * np.sin(3.01 * p) * np.exp(-t * 10) + 0.16 * np.sin(4.12 * p) * np.exp(-t * 15) + 0.08 * np.sin(6.7 * p) * np.exp(-t * 34)
    return x * np.minimum(t * 500, 1) * 0.55


def marimba(f, d):
    t = tt(0.6)
    return (np.sin(2 * np.pi * f * t) * np.exp(-t * 8) + 0.25 * np.sin(2 * np.pi * f * 3.93 * t) * np.exp(-t * 26) + 0.05 * np.sin(2 * np.pi * f * 9.5 * t) * np.exp(-t * 60)) * np.minimum(t * 700, 1) * 0.75


def flute(f, d):
    e = env(int(d * SR), 0.06, 0.6, 0.85, 0.16)
    t = np.arange(len(e)) / SR
    vib = 0.007 * np.sin(2 * np.pi * 5.0 * t) * np.clip(t * 2.2 - 0.4, 0, 1)
    p = 2 * np.pi * np.cumsum(f * (1 + vib - 0.02 * np.exp(-t * 26))) / SR
    air = filt(rng.standard_normal(len(t)), min(f * 4, 9000), f) * (0.05 + 0.14 * np.exp(-t * 18))
    return (np.sin(p) + 0.28 * np.sin(2 * p) + 0.10 * np.sin(3 * p) + air) * e * 0.42


def voix_ete(f, d):
    """Des amis qui chantent « oh » autour du feu"""
    e = env(int(d * SR), 0.07, 0.5, 0.80, 0.22)
    t = np.arange(len(e)) / SR
    x = np.zeros(len(t))
    for c, ph in ((-13, 0.1), (-5, 0.5), (3, 0.8), (9, 0.3), (15, 0.6)):
        drift = 1 + 0.004 * np.sin(2 * np.pi * (4.6 + ph) * t + ph * 9) - 0.025 * np.exp(-t * (14 + 9 * ph))
        p = np.cumsum(f * 2 ** (c / 1200) * drift) / SR + ph
        x += sum(np.sin(2 * np.pi * k * p) / k for k in range(1, 20) if k * f < 6000)
    fr = np.fft.rfftfreq(len(x), 1 / SR)
    s = np.fft.rfft(x)
    shape = sum(g * np.exp(-((fr - c) / w) ** 2) for c, w, g in ((480, 150, 1), (860, 190, 0.7), (2600, 450, 0.20)))
    return np.fft.irfft(s * shape, len(x)) * e * 0.30


def basse(f, d):
    """Basse ronde, aux doigts"""
    e = env(int(d * SR), 0.008, 0.5, 0.55, 0.07)
    t = np.arange(len(e)) / SR
    return (np.sin(2 * np.pi * f * t) + 0.42 * np.sin(4 * np.pi * f * t) * np.exp(-t * 5) + 0.16 * np.sin(6 * np.pi * f * t) * np.exp(-t * 9)) * e * 0.8


def conga(f, slap=False):
    t = tt(0.32)
    x = np.sin(2 * np.pi * np.cumsum(f * (1 + 0.25 * np.exp(-t * 60))) / SR) * np.exp(-t * (30 if slap else 13))
    return x * 0.8 + filt(noise(0.32), 5200, 1300 if slap else 500) * np.exp(-t * (70 if slap else 120)) * (0.55 if slap else 0.25)


def shaker(g=1.0):
    t = tt(0.10)
    return filt(noise(0.10), 11000, 4800) * np.minimum(t * 60, 1) * np.exp(-t * 48) * 0.6 * g


def mains():
    """Plusieurs personnes frappent dans leurs mains"""
    x = np.zeros(int(0.30 * SR))
    for k in range(7):
        i = int(rng.uniform(0, 0.022) * SR)
        t = tt(0.2)
        x[i:i + len(t)] += filt(noise(0.2), 4200, 850) * np.exp(-t * rng.uniform(38, 60)) * rng.uniform(0.3, 0.6)
    return x


def lagon():
    """Lagon : l'appel du large. Ukulélé, steel-drum, marimba, percussions de
    plage et chœur d'amis. Ré majeur puis mi pour le dernier refrain, 112."""
    s = Song(112, 56)
    verse = ["D", "A", "Bm", "G"]
    chorus = ["G", "D", "A", "Bm", "G", "D", "A", "A"]
    parts = (  # (partie, accords, demi-tons en plus)
        ("aube", ["D", "D", "G", "A"], 0),          # 0-3
        ("route", verse * 2, 0),                    # 4-11
        ("route2", verse + ["D", "A", "G", "A"], 0),  # 12-19
        ("refrain", chorus, 0),                     # 20-27
        ("large", ["Em", "G", "Bm", "A", "Em", "G", "A", "A"], 0),  # 28-35
        ("refrain", chorus, 0),                     # 36-43
        ("refrain2", chorus, 2),                    # 44-51
        ("retour", ["D", "G", "D", "A"], 0),        # 52-55
    )
    # ukulélé : bas, bas-haut, haut-bas-haut (le balancement des îles)
    strum = ((0, 1, 1.0), (1, 1, 0.75), (1.5, -1, 0.5), (2.5, -1, 0.6), (3, 1, 0.85), (3.5, -1, 0.5))
    bar, starts = 0, []
    for name, chords, up in parts:
        starts.append((name, bar * 4, up))
        big = name.startswith("refrain")
        for n_, ch in enumerate(chords):
            at = bar * 4
            root = 38 + (NAMES[CHORDS[ch].split()[0][0]] - 2) % 12
            root += up - (12 if root > 45 else 0)
            tones = [n + up for n in voicing(ch, 62)]
            four = sorted(tones + [tones[0] + 12])
            # l'ukulélé, une corde après l'autre
            for b, way, g in strum:
                for k, n in enumerate(four if way > 0 else four[::-1]):
                    s.put(corde(hz(n), 0.42, 1.0, 0.75), at + b + k * 0.022, g * rng.uniform(0.85, 1.0) * (0.27 if big else 0.31), -0.35, 0.22)
            # guitare en arpège
            arp = [root + 12, tones[0], tones[1], tones[2], tones[1], tones[2], tones[0], tones[1]]
            for k, n in enumerate(arp):
                s.put(corde(hz(n), 0.8, 1.5, 1.6), at + k / 2, 0.20 if k % 4 else 0.28, 0.45, 0.35)
            # nappe
            for n in voicing(ch, 57):
                s.put(pad(hz(n + up), 4 * s.beat, 1500 if big else 900, 0.5, 1.2), at, 0.30 if big else 0.22, wet=0.5)
            if name != "aube":
                for b, d, k in ((0, 1.35, 0), (1.5, 0.45, 0), (2.5, 0.9, 7 if root < 40 else -5), (3.5, 0.45, 0)):
                    s.put(basse(hz(root + k), d * s.beat), at + b, 0.50, 0, 0.04)
            # marimba en contretemps
            if name in ("route2", "large") or big:
                ost = [0, 2, 1, 3, 2, 1, 3, 1, 0, 2, 1, 3, 2, 3, 1, 2]
                for k, o in enumerate(ost):
                    if k % 4 != 0 or k == 0:
                        s.put(marimba(hz(four[o] + (12 if big else 0)), 0.2), at + k / 4, 0.13 if k % 2 else 0.18, 0.55 * np.sin(k * 1.1), 0.35)
            # percussions
            for k in range(16):
                s.put(shaker((1.0 if k % 4 == 2 else 0.5) * rng.uniform(0.8, 1)), at + k / 4 + (0.03 if k % 2 else 0), 0.50 if name != "aube" else 0.26, 0.5, 0.08)
            if name != "aube":
                for b, f, slap, g in ((0.5, 210, False, 0.5), (1, 290, True, 0.8), (1.75, 210, False, 0.5), (2.5, 165, False, 0.8), (3, 290, True, 0.7), (3.25, 210, False, 0.5), (3.5, 210, False, 0.7)):
                    s.put(conga(f * rng.uniform(0.98, 1.02), slap), at + b, 0.33 * g, -0.45, 0.2)
            soft = name == "large" and n_ < 4 or name == "retour" and n_ >= 2
            if name != "aube" and not soft:
                for b in (range(4) if big or name == "large" else (0, 2)):
                    s.put(kick(0.32, 125, 48, 0.12), at + b, 0.62 if big else 0.50, wet=0.02)
                for b in (1, 3):
                    s.put(mains(), at + b, 0.72 if big else 0.45, 0.1, 0.35)
            if big and n_ in (0, 4):
                s.put(cymbale(2.2), at, 0.20, 0.3, 0.5)
            if n_ == len(chords) - 1 and name not in ("aube", "retour"):
                for k in range(8):  # relance
                    s.put(conga(165 + 22 * k, k % 3 == 2), at + 2 + k / 4, 0.26 + 0.03 * k, -0.6 + 0.16 * k, 0.3)
            bar += 1
    intro = "-:4 F#5:2 A5:2 | D6:6 A5:2 | B5:3 A5:1 G5:2 B5:2 | A5:8"
    tune = ("F#5:2 A5:1 F#5:2 E5:1 D5:2 | E5:3 C#5:1 A4:4 | D5:2 F#5:1 D5:2 E5:1 F#5:2 | G5:3 F#5:1 D5:4 |"
            "F#5:2 A5:1 F#5:2 E5:1 D5:2 | E5:3 F#5:1 A5:4 | B5:2 A5:1 F#5:2 E5:1 D5:2 | B4:2 D5:2 G5:4")
    tune2 = "|".join(tune.split("|")[:4]) + "| A5:2 F#5:1 A5:2 B5:1 A5:2 | C#6:3 B5:1 A5:4 | B5:2 A5:1 G5:2 F#5:1 G5:2 | A5:8"
    hook = ("B5:3 D6:3 B5:2 | A5:3 F#5:1 D5:4 | E5:3 A5:3 C#6:2 | D6:4 B5:4 |"
            "B5:3 D6:3 E6:2 | D6:3 A5:1 F#5:4 | E5:2 F#5:2 A5:2 B5:2 | A5:8")
    oh = "G4:3 B4:3 D5:2 | D5:4 A4:4 | C#5:3 E5:3 C#5:2 | D5:8 | G4:3 B4:3 D5:2 | F#5:4 D5:4 | E5:4 C#5:4 | E5:8"
    wide = "G5:6 F#5:2 | E5:4 D5:4 | F#5:6 E5:2 | C#5:4 E5:4 | G5:6 A5:2 | B5:4 D6:4 | C#6:12 | -:4"
    home = "F#5:2 A5:1 F#5:2 E5:1 D5:2 | B4:4 D5:4 | A4:8 | -:8"
    for name, at, up in starts:
        if name == "aube":
            s.line(intro, flute, at, 0.42, 0.1, 0.8)
        elif name == "route":
            s.line(tune, steel, at, 0.46, 0.15, 0.4)
        elif name == "route2":
            s.line(tune2, steel, at, 0.38, 0.15, 0.4)
            s.line(tune2, flute, at, 0.30, -0.2, 0.55)
        elif name == "large":
            s.line(wide, flute, at, 0.50, 0.0, 0.8)
            s.line(wide, voix_ete, at, 0.34, 0.0, 0.8, shift=-12)
        elif name == "retour":
            s.line(home, steel, at, 0.42, 0.15, 0.5)
            s.line(home, flute, at, 0.22, -0.2, 0.7)
        else:
            last = name == "refrain2"
            s.line(hook, steel, at, 0.44, 0.2, 0.4, shift=up)
            s.line(hook, whistle, at, 0.40, -0.15, 0.55, shift=up)
            for pan in (-0.55, 0.55):
                s.line(oh, voix_ete, at, 0.44, pan, 0.6, shift=up)
            s.line(hook, voix_ete, at, 0.42 if last else 0.26, 0.0, 0.6, shift=up - 12)
            if last:
                s.line(hook, flute, at, 0.24, 0.35, 0.6, shift=up)
    s.finish(2.2, 7000, "musique_lagon", 0.18)


def vagues():
    """La mer au bord de la plage, des mouettes et le vent dans les palmes (boucle)"""
    n = int(24 * SR)
    t = np.arange(n) / SR
    x = 0.10 * filt(rng.standard_normal(n), 500, 90)
    for at, d, g in ((0.5, 6.5, 1.0), (6.0, 7.0, 0.75), (12.2, 6.2, 1.0), (17.6, 7.2, 0.85)):
        u = ((t - at) % 24) / d
        swell = np.where(u < 1, np.where(u < 0.42, (np.clip(u, 0, 1) / 0.42) ** 2.2, (np.clip(1 - u, 0, 1) / 0.58) ** 1.7), 0)
        x += g * swell * 0.42 * filt(rng.standard_normal(n), 1500, 120)
        # l'écume qui se retire, plus aiguë
        back = np.where((u > 0.40) & (u < 1), np.sin(np.pi * np.clip((u - 0.40) / 0.60, 0, 1)) ** 1.5, 0)
        x += g * back * 0.20 * filt(rng.standard_normal(n), 7500, 2200)
    x += 0.05 * filt(rng.standard_normal(n), 5000, 1800) * (0.5 + 0.5 * np.sin(2 * np.pi * t / 8)) ** 2
    for at, pitch, calls, g in ((3.4, 1150, 4, 0.10), (10.2, 1320, 2, 0.06), (15.0, 1080, 5, 0.11), (20.8, 1250, 3, 0.06)):
        for k in range(calls):
            c = tt(0.34 - 0.02 * k)
            u = c / c[-1]
            f = pitch * (0.80 + 0.42 * np.sin(np.pi * u ** 0.6)) * (1 - 0.03 * k)
            ph = 2 * np.pi * np.cumsum(f) / SR
            y = (np.sin(ph) + 0.55 * np.sin(2 * ph) + 0.30 * np.sin(3 * ph)) * np.sin(np.pi * u) ** 0.8 * g * (1 - 0.10 * k)
            x[(int((at + 0.40 * k) * SR) + np.arange(len(y))) % n] += y

    save("vagues", (x / np.abs(x).max() * 0.8))


# ───────────── la guerre ─────────────

def tambour(g=1.0, d=0.22):
    """Caisse claire de défilé : peau tendue et timbre"""
    t = tt(d)
    x = filt(noise(d), 9000, 1500) * np.exp(-t * 19) * 0.8 + filt(noise(d), 1500, 250) * np.exp(-t * 34) * 0.5
    return (x + np.sin(2 * np.pi * (205 + 60 * np.exp(-t * 80)) * t) * np.exp(-t * 32) * 0.55) * g


def roulement(d):
    """Roulement de caisse claire, qui enfle"""
    x = np.zeros(int((d + 0.25) * SR))
    k = 0.0
    while k < d:
        y = tambour(0.22 + 0.78 * (k / d) ** 1.6, 0.13)
        i = int(k * SR)
        x[i:i + len(y)] += y
        k += rng.uniform(0.028, 0.036)
    return x


def guerre():
    """Champ de bataille : marche patriotique. Tambours de défilé, cors et
    trompettes, chœur d'hommes, puis l'hymne en majeur. Sol mineur, 104."""
    s = Song(104, 52)
    dark = ["Gm", "Gm", "Cm", "D7", "Gm", "Bb", "Eb", "D7"]
    bright = ["Bb", "Bb", "Eb", "F", "Eb", "Bb", "F", "Bb"]
    parts = (  # (partie, accords, demi-tons en plus)
        ("veille", ["Gm", "Gm", "Eb", "D7"], 0),                       # 0-3
        ("marche", dark, 0),                                          # 4-11
        ("assaut", dark, 0),                                          # 12-19
        ("hymne", bright, 0),                                         # 20-27
        ("memoire", ["Gm", "Bb", "F", "Gm", "Eb", "Cm", "F", "F"], 0),  # 28-35
        ("hymne", bright, 0),                                         # 36-43
        ("gloire", bright[:-1] + ["D7"], 2),                          # 44-51
    )
    # frappes du tambour (en doubles croches : force)
    step = {0: 1.0, 2: 0.35, 3: 0.40, 4: 0.85, 6: 0.35, 7: 0.40, 8: 1.0, 10: 0.45, 11: 0.35, 12: 0.85, 13: 0.40, 14: 0.55, 15: 0.45}
    bar, starts = 0, []
    for name, chords, up in parts:
        starts.append((name, bar * 4, up))
        big = name in ("hymne", "gloire")
        calm = name in ("veille", "memoire")
        for n_, ch in enumerate(chords):
            at = bar * 4
            if name == "gloire" and ch == "D7":  # (ramène au début : sol mineur)
                up = 0
            root = 31 + (NAMES[CHORDS[ch].split()[0][0]] + (1 if "#" in CHORDS[ch].split()[0] else 0) - 7) % 12 + up
            tones = [n + up for n in voicing(ch, 55)]
            for n in tones:
                s.put(pad(hz(n), 4 * s.beat, 1500 if big else 950, 0.3, 0.8), at, 0.34 if big else 0.30, wet=0.45)
            # basses : une-deux, une-deux
            for b in range(4):
                n = root + (0 if b % 2 == 0 else 7 if root < 38 else -5)
                if not calm:
                    s.put(tuba(hz(n), 0.6 * s.beat), at + b, 0.62, -0.1, 0.12)
                    s.put(strings_bass(hz(n), 0.5 * s.beat, 420), at + b, 0.36, 0.1, 0.06)
            if calm:
                s.put(tuba(hz(root), 3.8 * s.beat), at, 0.42, 0, 0.3)
            # tambours
            soft = 0.30 if name == "veille" else 0.24 if name == "memoire" else 0.52 if name == "marche" else 0.62
            for k, g in step.items():
                s.put(tambour(g * rng.uniform(0.9, 1.05)), at + k / 4, soft, 0.18, 0.22)
            if n_ % 4 == 3:
                s.put(roulement(1.9 * s.beat), at + 2, soft * 0.9, -0.15, 0.25)
            for b in ((0, 2) if not calm else (0,)):
                s.put(taiko(58, 1.0), at + b, 0.62 if not calm else 0.42, 0, 0.35)
                s.put(timbale(hz(root + 12), 1.2), at + b, 0.45 if not calm else 0.3, -0.25, 0.35)
            if big or name == "assaut":
                for b in (1, 3):
                    s.put(timbale(hz(root + 7), 0.8), at + b, 0.26, -0.25, 0.3)
            if (big and n_ % 4 == 0) or (name == "assaut" and n_ == 0):
                s.put(cymbale(3.0), at, 0.34, 0.3, 0.5)
            if big and n_ % 4 == 3:
                s.put(cymbale(2.0), at + 2, 0.18, -0.3, 0.5)
            # cordes qui galopent
            if not calm:
                run = [root + 12, root + 12, tones[0], tones[1], tones[2], tones[1], tones[0], tones[1]] * 2
                for k, n in enumerate(run):
                    s.put(spiccato(hz(n + (12 if big else 0)), 0.25 * s.beat), at + k / 4, 0.34 if k % 4 == 0 else 0.21, 0.4, 0.2)
            # chœur d'hommes
            if name in ("assaut", "hymne", "gloire"):
                for n in tones:
                    s.put(choir(hz(n), 3.8 * s.beat), at, 0.32 if big else 0.22, 0.4 * np.sin(n), 0.7)
            if name == "assaut":
                for b, g in ((0, 1.0), (2, 0.8), (3, 0.6)):
                    for note, pan in (("G2", -0.3), ("D3", 0.3), ("G3", 0)):
                        s.put(homme(hz(midi(note)), 0.22), at + b, 0.44 * g, pan, 0.45)
            bar += 1
    call = "-:4 D4:3 D4:1 | G4:6 D4:2 | G4:3 A4:1 Bb4:4 | A4:8"
    theme = ("D4:3 D4:1 G4:2 A4:2 | Bb4:3 A4:1 G4:4 | C5:3 Bb4:1 A4:2 G4:2 | A4:6 D4:2 |"
             "G4:3 A4:1 Bb4:2 C5:2 | D5:4 Bb4:4 | Eb5:3 D5:1 C5:2 Bb4:2 | A4:4 D5:4")
    hymn = ("Bb4:3 C5:1 D5:2 Bb4:2 | F5:6 D5:2 | Eb5:3 D5:1 C5:2 G5:2 | F5:8 |"
            "G5:3 F5:1 Eb5:2 G5:2 | F5:4 D5:2 Bb4:2 | C5:3 D5:1 Eb5:2 A4:2 | Bb4:8")
    under = ("F4:4 F4:4 | Bb4:6 Bb4:2 | G4:4 G4:2 Bb4:2 | A4:8 | Bb4:4 G4:2 Bb4:2 | Bb4:4 F4:4 | A4:4 A4:2 F4:2 | F4:8")
    high = "D6:8 | F6:8 | G6:4 Eb6:4 | F6:8 | G6:4 Eb6:4 | D6:8 | C6:4 Eb6:4 | D6:8"
    grief = "G4:4 Bb4:4 | D5:6 C5:2 | C5:4 A4:4 | G4:8 | Eb5:4 D5:4 | C5:6 Eb5:2 | C5:4 F5:4 | A5:8"
    last = "|".join(hymn.split("|")[:7])
    for name, at, up in starts:
        if name == "veille":
            s.line(call, trompette, at, 0.36, 0.2, 0.9)
        elif name == "marche":
            s.line(theme, cor, at, 0.80, -0.15, 0.4)
            s.line(theme, cor, at, 0.50, 0.2, 0.4, shift=-12)
        elif name == "assaut":
            for v, g, k in ((trompette, 0.52, 0), (cor, 0.66, -12), (trompette, 0.24, -5), (homme, 0.42, -12)):
                s.line(theme, v, at, g, 0.15 + 0.02 * k, 0.45, shift=k)
        elif name == "memoire":
            s.line(grief, trompette, at, 0.40, 0.1, 0.9)
            s.line("G5:8 | F5:8 | F5:8 | D5:8 | G5:8 | G5:8 | A5:8 | A5:8", choir, at, 0.30, -0.2, 0.9)
        else:
            tune = last if name == "gloire" else hymn
            for v, g, k in ((trompette, 0.60, 0), (cor, 0.66, -12), (homme, 0.50, -12), (choir, 0.36, 0)):
                s.line(tune, v, at, g, 0.1 + 0.01 * k, 0.5, shift=up + k)
            s.line("|".join(under.split("|")[:7]) if name == "gloire" else under, trompette, at, 0.34, -0.3, 0.45, shift=up)
            s.line("|".join(high.split("|")[:7]) if name == "gloire" else high, choir, at, 0.22, 0.2, 0.9, shift=up)
            if name == "gloire":
                s.line(last, trompette, at, 0.22, 0.4, 0.6, shift=up + 12)
                s.line("A4:4 D5:4", trompette, at + 28, 0.52, 0.1, 0.5)
                s.line("A3:4 D4:4", cor, at + 28, 0.62, -0.1, 0.5)
    s.finish(2.4, 5600, "musique_guerre", 0.21)


def front():
    """Le front, au loin (boucle) : canonnade, rafales, feux qui crépitent, vent"""
    n = int(26 * SR)
    t = np.arange(n) / SR
    x = 0.16 * filt(rng.standard_normal(n), 380, 60) * (0.75 + 0.25 * np.sin(2 * np.pi * t * 3 / 26))

    def at(y, when, g):
        x[(int(when * SR) + np.arange(len(y))) % n] += y * g

    for _ in range(17):  # canons au loin : un choc, puis le roulement
        d = rng.uniform(1.6, 3.0)
        u = tt(d)
        far = rng.uniform(0.3, 1.0)
        y = filt(noise(d), 110 + 160 * far, 28) * np.minimum(u * 60, 1) * np.exp(-u * rng.uniform(1.6, 2.8)) * 4.0
        at(y + np.sin(2 * np.pi * 42 * u) * np.exp(-u * 6) * 0.7, rng.uniform(0, 26), 0.26 * far)
    for _ in range(9):  # rafales
        when, rate, g = rng.uniform(0, 26), rng.uniform(0.075, 0.12), rng.uniform(0.05, 0.13)
        for k in range(rng.integers(4, 13)):
            u = tt(0.16)
            at(filt(noise(0.16), 1700, 260) * np.exp(-u * 42), when + k * rate, g * rng.uniform(0.8, 1.1))
    for when in rng.uniform(0, 26, 520):  # crépitements
        u = tt(0.02)
        at(filt(noise(0.02), 6500, 1300) * np.exp(-u * 260), when, 0.11 * rng.random() ** 2.5)
    save("front", x / np.abs(x).max() * 0.85)


def helico():
    """Pales d'hélicoptère et turbine (boucle)"""
    rate, blades = 11.0, 22
    n = int(blades / rate * SR)
    t = np.arange(n) / SR
    x = 0.10 * filt(rng.standard_normal(n), 2600, 400)
    x += 0.035 * np.sin(2 * np.pi * 700 * t) + 0.02 * np.sin(2 * np.pi * 1130 * t)
    for k in range(blades):
        u = tt(0.10)
        y = np.sin(2 * np.pi * (58 + 50 * np.exp(-u * 60)) * u) * np.exp(-u * 30) + 0.55 * filt(noise(0.10), 900, 120) * np.exp(-u * 45)
        x[(int(k / rate * SR) + np.arange(len(y))) % n] += y * (1.0 if k % 2 else 0.82)
    save("helico", x / np.abs(x).max() * 0.8)


def canon():
    """Tir d'un char"""
    t = tt(1.5)
    low = np.sin(2 * np.pi * np.cumsum(44 + 130 * np.exp(-t * 26)) / SR) * np.exp(-t * 5)
    crack = filt(noise(1.5), 5200, 300) * np.exp(-t * 36)
    tail = filt(noise(1.5), 420, 50) * np.exp(-t * 3.6) * 1.3
    save("canon", fade(np.tanh(2.4 * (low + crack * 0.9 + tail * 0.6)) * 0.85, 0.3))


def dca():
    """Rafale d'un canon antiaérien : 14 coups en 2 s, puis l'écho"""
    out = np.zeros(int(2.9 * SR))
    for k in range(14):
        t = tt(0.5)
        low = np.sin(2 * np.pi * np.cumsum(72 + 150 * np.exp(-t * 42)) / SR) * np.exp(-t * 17)
        crack = filt(noise(0.5), 4200, 500) * np.exp(-t * 48)
        tail = filt(noise(0.5), 700, 90) * np.exp(-t * 9) * 0.5
        a = int((0.14 * k + 0.004 * np.sin(k * 5.1) + 0.005) * SR)
        x = (low + crack * 0.8 + tail) * (0.86 + 0.14 * np.cos(k * 2.3))
        out[a:a + len(x)] += x[:len(out) - a]
    echo = np.zeros_like(out)
    d = int(0.21 * SR)
    echo[d:] = filt(out, 900, 80)[:-d] * 0.35
    save("dca", fade(np.tanh(1.8 * (out + echo)) * 0.8, 0.4))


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


def special():
    """Annonce d'un événement spécial : montée, deux coups, accord tenu"""
    n = int(2.4 * SR)
    x = np.zeros(n)

    def add(c, at, g):
        i = int(at * SR)
        c = c[: n - i]
        x[i:i + len(c)] += c * g

    t = tt(0.3)
    add(filt(noise(0.3), 6000, 700) * (t / 0.3) ** 2, 0.0, 0.35)
    for at, notes, d in ((0.05, ("D3", "A3", "D4"), 0.18), (0.30, ("F3", "C4", "F4"), 0.18), (0.55, ("G3", "D4", "G4", "B4"), 1.1)):
        for m in notes:
            add(brass(hz(m), d), at, 0.5)
        u = tt(0.5)
        add(np.sin(2 * np.pi * np.cumsum(46 + 120 * np.exp(-u * 30)) / SR) * np.exp(-u * 8), at, 1.0)
        add(filt(noise(0.5), 7000, 1500) * np.exp(-u * 14), at, 0.3)
    for k in range(6):
        add(bell(hz(midi("G5") + (0, 4, 7, 12, 16, 19)[k]), 1, 2.76, 1.2, 0.3), 0.62 + 0.07 * k, 0.16)
    x = np.tanh(1.5 * x / np.abs(x).max())
    save("special", fade(x, 0.4) * 0.75)


def borne():
    """La borne sort du sol : pierre qui racle, moteur qui force, butée"""
    d = 1.75
    t = tt(d)
    up = np.minimum(t / 0.1, 1) * (t < 1.48) + np.exp(-np.maximum(t - 1.48, 0) * 30) * (t >= 1.48)
    grind = filt(noise(d), 900, 90) * (0.6 + 0.4 * np.sin(2 * np.pi * 17 * t) * np.sin(2 * np.pi * 2.3 * t))
    motor = saw(1.0, np.cumsum(62 + 26 * t / d) / SR) * 0.35
    x = (grind * 1.1 + filt(motor, 700)) * up
    i = int(1.47 * SR)
    u = tt(d)[: len(t) - i]
    x[i:] += 1.1 * np.sin(2 * np.pi * np.cumsum(70 + 90 * np.exp(-u * 40)) / SR) * np.exp(-u * 16)
    save("borne", fade(x / np.abs(x).max() * 0.75, 0.05))


def pompe():
    """Le plein : moteur de pompe qui ronronne, essence qui glougloute, compteur (boucle)"""
    d = 4.0
    n = int(d * SR)
    t = np.arange(n) / SR
    x = np.zeros(n)
    # ronron (nombres entiers de tours : la boucle est parfaite)
    for k, g in ((1, 0.5), (2, 0.35), (3, 0.22), (5, 0.1)):
        x += g * np.sin(2 * np.pi * 54 * k * t + 0.4 * np.sin(2 * np.pi * 6 * t))
    x *= 0.34 * (0.85 + 0.15 * np.sin(2 * np.pi * 13.5 * t))
    x += filt(rng.standard_normal(n), 1500, 350) * 0.045 * (0.7 + 0.3 * np.sin(2 * np.pi * 1.5 * t))
    # glouglous irréguliers, de plus en plus aigus puis on recommence
    for k in range(26):
        s = 0.09 + 0.05 * rng.random()
        u = tt(s)
        f = 190 + 210 * ((k * 0.37) % 1) + 90 * rng.random()
        c = np.sin(2 * np.pi * np.cumsum(f + 300 * u / s) / SR) * np.sin(np.pi * u / s) ** 1.4
        x[(int((k + 0.35 * rng.random()) * d / 26 * SR) + np.arange(len(c))) % n] += c * (0.32 + 0.2 * rng.random())
    # le compteur qui tourne
    for k in range(20):
        u = tt(0.03)
        c = np.sin(2 * np.pi * 2300 * u) * np.exp(-u * 190)
        x[(int(k * d / 20 * SR) + np.arange(len(c))) % n] += c * (0.16 if k % 5 else 0.32)
    save("pompe", x / np.abs(x).max() * 0.75)


def _boucle(d):
    """Une boucle vide, et de quoi y poser un bruit sans couture"""
    x = np.zeros(int(d * SR))

    def pose(at, c):
        x[(int(at * SR) + np.arange(len(c))) % len(x)] += c
    return x, pose


def huile_roule():
    """Des roues qui pataugent dans l'huile : clapots gras, bulles qui éclatent (boucle)"""
    d = 2.4
    x, pose = _boucle(d)
    n = len(x)
    t = np.arange(n) / SR
    # le film d'huile qu'on écrase : un souffle grave qui va et vient
    x += filt(rng.standard_normal(n), 520, 110) * (0.55 + 0.45 * np.sin(2 * np.pi * 10 / d * t)) * 0.5
    # clapots : du bruit dont le timbre s'ouvre puis se referme
    for k in range(15):
        s = 0.10 + 0.07 * rng.random()
        u = tt(s)
        c = filt(rng.standard_normal(len(u)), 700 + 900 * rng.random(), 260) * np.sin(np.pi * u / s) ** 2
        pose((k + 0.5 * rng.random()) * d / 15, c * (1.0 + 0.7 * rng.random()))
    # « bloup » : des bulles, la note monte et s'arrête net
    for k in range(30):
        s = 0.035 + 0.06 * rng.random()
        u = tt(s)
        f = 130 + 260 * rng.random()
        c = np.sin(2 * np.pi * np.cumsum(f * (1 + 1.6 * (u / s) ** 2)) / SR) * np.sin(np.pi * u / s) ** 0.8 * np.exp(-u * 9)
        pose((k + 0.8 * rng.random()) * d / 30, c * (0.35 + 0.5 * rng.random()))
    save("huile_roule", np.tanh(x / np.abs(x).max() * 1.8) * 0.75)


def huile_colle():
    """Des roues qui s'arrachent à la mauve : ça s'étire, ça se décolle, ça claque (boucle)"""
    d = 2.4
    x, pose = _boucle(d)
    for k in range(9):
        # décollement : des petits crans de plus en plus serrés
        s = 0.20 + 0.10 * rng.random()
        at = (k + 0.3 * rng.random()) * d / 9
        u = tt(s)
        crans = np.sin(2 * np.pi * np.cumsum(45 + 150 * (u / s) ** 1.5) / SR)
        c = filt(rng.standard_normal(len(u)), 2600, 500) * np.clip(crans, 0, 1) ** 3 * np.sin(np.pi * u / s) ** 0.7
        pose(at, c * 1.1)
        # le fil qui se tend
        f = 150 + 70 * rng.random()
        c = np.sin(2 * np.pi * np.cumsum(f * (1 + 0.9 * (u / s) ** 2)) / SR) * np.sin(np.pi * u / s) * 0.35
        pose(at, c)
        # et qui casse
        u = tt(0.05)
        pose(at + s, np.sin(2 * np.pi * np.cumsum(900 * np.exp(-u * 45) + 160) / SR) * np.exp(-u * 70) * (0.9 + 0.4 * rng.random()))
    x += filt(rng.standard_normal(len(x)), 380, 90) * 0.35
    save("huile_colle", np.tanh(x / np.abs(x).max() * 1.7) * 0.75)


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


def victoire():
    """Danse du vainqueur : huit temps à 120 (4 s), puis l'accord s'éteint"""
    b = 0.5
    n = int((8 * b + 1.3) * SR)
    x = np.zeros(n)

    def add(c, at, g):
        i = int(at * SR)
        c = c[: n - i]
        x[i:i + len(c)] += c * g

    # grosse caisse sur chaque temps, mains et caisse claire entre deux
    for k in range(8):
        add(kick(), k * b, 0.95)
        add(hat(), (k + 0.5) * b, 0.30)
        add(hat(), (k + 0.25) * b, 0.14)
        add(hat(), (k + 0.75) * b, 0.14)
        if k % 2:
            add(snare(), k * b, 0.55)
    # basse qui saute
    for k, m in enumerate("C2 C2 F2 F2 G2 G2 C2 C2".split()):
        for h, o in ((0, 0), (0.5, 12)):
            add(pluck(hz(midi(m) + o), 0.24, 0.2, 900), (k + h) * b, 0.75)
    # cuivres : le thème, tierce au-dessus ; le saut a sa montée, l'arrivée son coup
    for at, m, d in ((0, "G4", .2), (.5, "G4", .12), (.75, "G4", .12), (1, "C5", .42), (2, "A4", .2), (2.5, "C5", .2), (3, "F5", .42),
                     (4, "G4", .12), (4.25, "A4", .12), (4.5, "B4", .12), (4.75, "D5", .12), (5, "G5", .40), (6, "E5", .2), (6.5, "D5", .2), (7, "C5", 1.1)):
        for o, g in ((0, 0.5), (4 if m in ("C5", "F5", "G4", "G5") else 3, 0.3), (-12, 0.28)):
            add(brass(hz(midi(m) + o), d + 0.05), at * b, g)
    # (le saut : ça monte, et ça retombe)
    t = tt(0.62)
    add(np.sin(2 * np.pi * np.cumsum(380 + 900 * np.sin(np.pi * t / 0.62)) / SR) * np.sin(np.pi * t / 0.62), 4.6 * b, 0.28)
    add(taiko(58, 0.8), 5.85 * b, 0.8)
    add(cymbale(1.6)[: int(1.6 * SR)], 7 * b, 0.5)
    add(cymbale(1.2)[: int(1.2 * SR)], 0, 0.35)
    for k in range(6):
        add(bell(hz(midi("C6") + (0, 4, 7, 12, 16, 19)[k]), 1, 2.76, 1.2, 0.3), 7 * b + 0.06 * k, 0.14)
    x = np.tanh(1.4 * x / np.abs(x).max())
    save("victoire", fade(x, 0.5) * 0.72)


def defile():
    """Défilé de l'équipe gagnante : une marche de douze temps à 120 (6 s)"""
    b = 0.5
    n = int((12 * b + 1.4) * SR)
    x = np.zeros(n)

    def add(c, at, g):
        i = int(at * SR)
        c = c[: n - i]
        x[i:i + len(c)] += c * g

    for k in range(12):
        add(kick(), k * b, 0.9 if k % 2 == 0 else 0.5)
        if k % 2:
            add(snare(), k * b, 0.5)
        # roulement de caisse claire, comme une fanfare
        for h, g in ((0.5, 0.26), (0.75, 0.18)):
            add(snare(0.14), (k + h) * b, g)
    for h in range(8):
        add(snare(0.12), (10 + h / 8) * b, 0.12 + 0.04 * h)
    # le tuba : poum, poum
    for k, m in enumerate("C2 G2 C2 G2 F2 C2 G2 D2 C2 G2 G2 C2".split()):
        add(brass(hz(midi(m)), 0.26), k * b, 0.55)
        add(pluck(hz(midi(m)), 0.24, 0.2, 700), k * b, 0.6)
    for at, m, d in ((0, "C5", .3), (.75, "C5", .1), (1, "E5", .3), (2, "G5", .42), (3, "E5", .2), (3.5, "G5", .2),
                     (4, "A5", .42), (5, "G5", .2), (5.5, "F5", .2), (6, "G5", .3), (6.75, "F5", .1), (7, "D5", .4),
                     (8, "E5", .2), (8.5, "F5", .2), (9, "G5", .2), (9.5, "A5", .2), (10, "B5", .4), (11, "C6", 1.2)):
        for o, g in ((-12, 0.5), (-5 if m in ("C5", "C6", "D5", "G5") else -4, 0.3), (-24, 0.2)):
            add(brass(hz(midi(m) + o), d + 0.05), at * b, g)
        add(bell(hz(midi(m) + 12), 0.8, 2.76, 1.0, 0.2), at * b, 0.07)
    add(cymbale(1.2)[: int(1.2 * SR)], 0, 0.35)
    add(cymbale(1.0)[: int(1.0 * SR)], 6 * b, 0.25)
    add(cymbale(1.6)[: int(1.6 * SR)], 11 * b, 0.55)
    add(taiko(58, 0.8), 11 * b, 0.8)
    x = np.tanh(1.4 * x / np.abs(x).max())
    save("defile", fade(x, 0.5) * 0.72)


def pouet():
    """Klaxon de voiture : deux notes ensemble, deux coups (« tut tut »)"""
    x = np.zeros(int(0.42 * SR))
    for at, d in ((0.0, 0.11), (0.17, 0.2)):
        t = tt(d)
        c = sum(np.tanh(2.2 * np.sin(2 * np.pi * f * t + 0.4 * np.sin(2 * np.pi * 2 * f * t))) for f in (415, 523))
        c = filt(c, 3200, 250) * np.minimum(1, t / 0.008) * np.minimum(1, (d - t) / 0.03).clip(0)
        i = int(at * SR)
        x[i:i + len(c)] += c
    save("pouet", fade(x / np.abs(x).max(), 0.02) * 0.6)


def pistolet():
    """Pistolet à peinture : la gâchette, puis l'air et la peinture qui sifflent"""
    d = 0.75
    t = tt(d)
    x = filt(noise(d), 9000, 1800) * (1 + 0.25 * np.sin(2 * np.pi * 31 * t)) + 0.5 * filt(noise(d), 1400, 500)
    x *= np.minimum(1, t / 0.03) * np.clip((d - t) / 0.35, 0, 1) ** 1.5
    n = int(0.02 * SR)
    x = x / np.abs(x).max()
    x[:n] += 0.8 * noise(0.02)[:n] / 3 * np.linspace(1, 0, n) ** 2
    save("pistolet", fade(x / np.abs(x).max(), 0.02) * 0.6)


def pipette():
    """Pipette : une goutte aspirée, qui monte et se referme"""
    d = 0.2
    t = tt(d)
    f = 330 + 900 * np.clip(t / 0.12, 0, 1) ** 1.6
    x = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.minimum(1, t / 0.006) * np.clip((0.14 - t) / 0.07, 0, 1) ** 1.3
    # la petite bulle qui claque à la fin
    k = np.maximum(t - 0.12, 0)
    x += 0.7 * np.sin(2 * np.pi * (1500 * k - 3200 * k ** 2)) * (t > 0.12) * np.exp(-k * 55)
    save("pipette", fade(x / np.abs(x).max(), 0.01) * 0.6)


def niveau():
    """Un niveau de plus : quatre notes de carillon qui montent"""
    x = np.zeros(int(1.5 * SR))
    for at, n in ((0, "C6"), (0.09, "E6"), (0.18, "G6"), (0.27, "C7")):
        t = tt(1.1)
        f = hz(midi(n))
        c = sum(g * np.sin(2 * np.pi * f * k * t) * np.exp(-t * w) for k, g, w in ((1, 1, 4.5), (2.76, 0.35, 9), (5.4, 0.12, 18)))
        c *= np.minimum(1, t / 0.003)
        i = int(at * SR)
        x[i:i + len(c)] += c[: len(x) - i]
    save("niveau", fade(x / np.abs(x).max(), 0.2) * 0.6)


# ───────────── le grand jour, le Far West, la cité volante ─────────────

def banjo(f, d):
    """Banjo : corde d'acier sur une peau, sèche et brillante"""
    t = tt(0.55)
    x = sum(np.sin(np.pi * k * 0.12) / k ** 0.75 * np.sin(2 * np.pi * k * f * (1 + 0.00012 * k * k) * t) * np.exp(-t * (5.5 + 1.5 * k)) for k in range(1, 18) if k * f < 9500)
    peau = np.sin(2 * np.pi * 330 * t) * np.exp(-t * 55) * 0.25
    return (x + peau + filt(noise(0.55), 5000, 1500) * np.exp(-t * 220) * 0.2) * np.minimum(t * 1500, 1) * 0.85


def accordeon(f, d):
    """Accordéon : deux lames un peu désaccordées"""
    e = env(int(d * SR), 0.05, 0.6, 0.85, 0.09)
    t = np.arange(len(e)) / SR
    x = sum(sum(np.sin(2 * np.pi * k * f * c * t + k * c) / k ** 1.15 for k in (1, 2, 3, 4, 5, 6, 7, 9)) for c in (0.9965, 1.0035))
    x += 0.35 * sum(np.sin(2 * np.pi * k * f * 0.5 * t) / k for k in (1, 3, 5))
    return filt(x, 3400, 160) * e * (1 + 0.06 * np.sin(2 * np.pi * 5.2 * t)) * 0.22


def violon(f, d):
    e = env(int(d * SR), 0.06, 0.6, 0.85, 0.12)
    t = np.arange(len(e)) / SR
    p = np.cumsum(f * (1 + 0.007 * np.sin(2 * np.pi * 5.6 * t) * np.clip(t * 3 - 0.4, 0, 1) - 0.02 * np.exp(-t * 28))) / SR
    x = sum(np.sin(2 * np.pi * k * p) / k * (1.4 if k in (3, 4, 7) else 1) for k in range(1, 20) if k * f < 9000)
    return (filt(x, 4600, 220) + filt(rng.standard_normal(len(t)), 6000, 2500) * 0.03) * e * 0.34


def jour():
    """Grand jour : la fête au village. Banjo, accordéon, violon, sifflet et
    mains qui claquent. Sol majeur, 126, un ton plus haut à la fin."""
    s = Song(126, 56)
    a = ["G", "G", "C", "G", "G", "Em", "C", "D"]
    b = ["C", "G", "D", "Em", "C", "G", "D", "G"]
    parts = (("matin", ["G", "C", "G", "D"], 0), ("couplet", a, 0), ("couplet2", a, 0), ("refrain", b, 0),
             ("pont", ["Em", "C", "G", "D", "Em", "C", "D", "D"], 0), ("refrain", b, 0), ("refrain2", b, 2), ("fin", ["G", "C", "D", "G"], 0))
    bar, starts = 0, []
    for name, chords, up in parts:
        starts.append((name, bar * 4, up))
        big = name.startswith("refrain")
        for k_, ch in enumerate(chords):
            at = bar * 4
            root = 43 + (NAMES[CHORDS[ch].split()[0][0]] - 7) % 12
            root += up - (12 if root > 48 else 0)
            tones = [n + up for n in voicing(ch, 62)]
            five = 79 + up  # la corde haute du banjo, toujours la même
            roll = [tones[0], tones[1], five, tones[2], tones[1], five, tones[2], tones[0], tones[1], tones[2], five, tones[1], tones[2], five, tones[0], tones[1]]
            quiet = name in ("matin",) or name == "pont" and k_ < 4
            if not (name == "pont" and k_ < 4):
                for k, n in enumerate(roll):
                    s.put(banjo(hz(n), 0.2), at + k / 4 + (0.02 if k % 2 else 0), (0.27 if k % 4 == 0 else 0.19) * rng.uniform(0.9, 1.05), 0.4, 0.14)
            else:
                for k in range(8):
                    s.put(corde(hz([root + 12, *tones, tones[1], tones[2], tones[0], tones[1]][k]), 0.8, 1.4, 1.5), at + k / 2, 0.27, 0.3, 0.4)
            # contrebasse : la fondamentale, puis la quinte
            if name != "matin" or k_ >= 2:
                fifth = root + 7 if root < 43 else root - 5
                for k, n in ((0, root), (1, fifth), (2, root), (3, fifth)) if big else ((0, root), (2, fifth)):
                    s.put(basse(hz(n), 0.8 * s.beat), at + k, 0.62, 0, 0.05)
            # guitare : à contretemps
            for k in (0.5, 1, 1.5, 2.5, 3, 3.5) if big else (1, 3, 3.5):
                for j, n in enumerate(tones + [tones[0] + 12]):
                    s.put(corde(hz(n), 0.28, 0.8, 0.6), at + k + j * 0.012, 0.17 if k % 1 else 0.24, -0.45, 0.15)
            for n in voicing(ch, 55):
                s.put(accordeon(hz(n + up), 3.9 * s.beat) * 1.0, at, 0.24 if big or name == "pont" else 0.13, -0.2, 0.3)
            if not quiet:
                for k in (range(4) if big else (0, 2)):
                    s.put(kick(0.30, 118, 52, 0.15), at + k, 0.60, wet=0.03)
                for k in (1, 3):
                    s.put(mains(), at + k, 0.78 if big else 0.55, 0.15, 0.3)
                for k in range(8):
                    s.put(shaker(1.0 if k % 2 else 0.5), at + k / 2, 0.42, -0.5, 0.06)
                if big:  # tambourin
                    for k in (0.5, 1.5, 2.5, 3.5):
                        s.put(hat(op=True), at + k, 0.20, 0.5, 0.15)
            if big and k_ in (0, 4):
                s.put(cymbale(1.8), at, 0.16, 0.2, 0.4)
            if k_ == len(chords) - 1 and name not in ("matin", "fin"):
                for k in range(8):
                    s.put(tambour(0.4 + 0.07 * k, 0.12), at + 2 + k / 4, 0.24, 0.1, 0.2)
            bar += 1
    matin = "D5:2 G5:2 B5:4 | C6:3 B5:1 A5:2 G5:2 | B5:2 D6:2 G5:4 | A5:8"
    air = ("G5:1 A5:1 B5:2 D6:1 B5:1 A5:1 G5:1 | B5:2 A5:1 G5:1 D5:4 | E5:1 G5:1 C6:2 B5:1 A5:1 G5:2 | B5:6 -:2 |"
           "G5:1 A5:1 B5:2 D6:1 E6:1 D6:1 B5:1 | G5:2 B5:2 E5:4 | E5:1 G5:1 A5:2 G5:1 E5:1 C5:2 | D5:2 F#5:2 A5:4")
    air2 = "|".join(air.split("|")[:4]) + "| D6:2 B5:1 D6:1 G6:2 D6:2 | E6:2 D6:1 B5:1 G5:4 | C6:1 B5:1 A5:2 G5:1 A5:1 B5:2 | A5:3 B5:1 D6:4"
    chant = ("E6:3 D6:1 C6:2 G5:2 | D6:3 B5:1 G5:4 | A5:2 F#5:2 A5:2 D6:2 | B5:6 A5:2 |"
             "G5:2 C6:2 E6:3 C6:1 | D6:2 B5:2 G5:4 | F#5:2 A5:2 C6:2 A5:2 | G5:8")
    ohe = "G4:4 E4:4 | D4:6 -:2 | A4:4 F#4:4 | B4:6 -:2 | G4:4 C5:4 | B4:6 -:2 | A4:4 F#4:4 | G4:8"
    pont = "E5:6 G5:2 | C5:6 E5:2 | D5:4 G5:4 | F#5:6 A5:2 | G5:4 B5:4 | E6:4 C6:4 | D6:8 | D6:4 -:4"
    for name, at, up in starts:
        if name == "matin":
            s.line(matin, whistle, at, 0.42, 0.1, 0.6)
        elif name == "couplet":
            s.line(air, violon, at, 0.42, 0.15, 0.35)
        elif name == "couplet2":
            s.line(air2, violon, at, 0.36, 0.25, 0.35)
            s.line(air2, whistle, at, 0.34, -0.25, 0.45)
        elif name == "pont":
            s.line(pont, accordeon, at, 0.62, 0.0, 0.5)
        elif name == "fin":
            s.line("B5:3 A5:1 G5:4 | E5:2 G5:2 C6:4 | A5:2 F#5:2 D5:4 | G5:8", violon, at, 0.40, 0.1, 0.5)
        else:
            s.line(chant, accordeon, at, 0.62, -0.2, 0.35, shift=up)
            s.line(chant, violon, at, 0.34, 0.3, 0.35, shift=up)
            for pan in (-0.5, 0.5):
                s.line(ohe, voix_ete, at, 0.44, pan, 0.5, shift=up)
            if name == "refrain2":
                s.line(chant, whistle, at, 0.30, 0.0, 0.5, shift=up)
    s.finish(1.5, 7500, "musique_jour", 0.18)


def twang(f, d):
    """Guitare électrique grave au son clair, avec trémolo"""
    t = tt(min(d + 0.5, 2.4))
    x = sum(np.sin(np.pi * k * 0.15) / k ** 0.8 * np.sin(2 * np.pi * k * f * (1 - 0.012 * np.exp(-t * 18)) * t) * np.exp(-t * (1.5 + 0.7 * k)) for k in range(1, 22) if k * f < 6500)
    trem = 1 - 0.32 * (0.5 + 0.5 * np.sin(2 * np.pi * 6.4 * t)) * np.clip(t * 4, 0, 1)
    return np.tanh(x * 1.3) * trem * np.where(t > d, np.exp(-(t - d) * 9), 1) * np.minimum(t * 1200, 1) * 0.8


def harmonica(f, d):
    e = env(int(d * SR), 0.09, 0.6, 0.85, 0.16)
    t = np.arange(len(e)) / SR
    p = np.cumsum(f * (1 + 0.010 * np.sin(2 * np.pi * 5.0 * t) * np.clip(t * 2.5 - 0.3, 0, 1) - 0.055 * np.exp(-t * 11))) / SR
    x = sum(np.sin(2 * np.pi * k * p + 0.3 * k) / k ** 0.85 * (1.5 if k % 2 else 0.8) for k in range(1, 14) if k * f < 8000)
    return filt(x + 0.06 * rng.standard_normal(len(t)), 3600, 380) * e * (1 + 0.22 * np.sin(2 * np.pi * 5.0 * t)) * 0.26


def fouet():
    t = tt(0.5)
    vent = filt(noise(0.5), 3500, 900) * np.exp(-((t - 0.13) / 0.05) ** 2) * 0.25
    clac = np.where(t > 0.19, np.exp(-(t - 0.19) * 48), 0) * filt(noise(0.5), 9000, 1400) * 1.3
    return vent + clac


def couchant():
    """Far West : le duel au soleil. Siffleur, guitare qui résonne, galop,
    trompette, chœur d'hommes, cloche et fouet. Ré mineur, 116."""
    s = Song(116, 60)
    a = ["Dm", "Dm", "C", "Dm", "Bb", "F", "Gm", "A"]
    b = ["Dm", "C", "Bb", "F", "Gm", "Dm", "A", "Dm"]
    parts = (("seul", ["Dm", "Dm", "Bb", "A"], 0), ("piste", a, 0), ("piste2", a, 0), ("duel", b, 0),
             ("village", ["Gm", "Dm", "Bb", "F", "Gm", "Dm", "A", "A7"], 0), ("duel", b, 0), ("train", ["Dm", "Dm", "Bb", "C"], 0), ("duel2", b, 2), ("nuit", ["Dm", "Gm", "A", "Dm"], 0))
    bar, starts = 0, []
    for name, chords, up in parts:
        starts.append((name, bar * 4, up))
        big = name.startswith("duel")
        still = name in ("seul", "village", "nuit")
        for k_, ch in enumerate(chords):
            at = bar * 4
            root = 38 + (NAMES[CHORDS[ch].split()[0][0]] + (1 if "#" in CHORDS[ch].split()[0] else 0) - 2) % 12
            root += up - (12 if root > 45 else 0)
            tones = [n + up for n in voicing(ch, 57)]
            # le galop : ta-ga-da, ta-ga-da
            if not still:
                for k in range(4):
                    for b_, g in ((0, 1.0), (0.5, 0.55), (0.75, 0.75)):
                        s.put(conga((105 if g == 1.0 else 150) * rng.uniform(0.97, 1.03), False), at + k + b_, 0.46 * g, 0.35 * (-1) ** k, 0.15)
                        s.put(corde(hz(tones[(k + int(b_ * 4)) % 3] + 12), 0.16, 0.6, 0.4), at + k + b_, 0.20 * g, -0.5, 0.15)
                for k in (0, 2):
                    s.put(kick(0.34, 110, 44, 0.08), at + k, 0.62, wet=0.05)
                for k in (1, 3):
                    s.put(snare(0.22, 170), at + k, 0.30 if not big else 0.44, 0.1, 0.4)
            for k, n in ((0, root), (1.5, root), (2, root + 7 if root < 40 else root - 5), (3.5, root)) if not still else ((0, root),):
                s.put(basse(hz(n), (0.9 if not still else 3.6) * s.beat), at + k, 0.60, 0, 0.06)
            # guitare en arpège, large
            if still or name.startswith("piste"):
                arp = [root + 12, tones[0] + 0, tones[1], tones[2], tones[0] + 12, tones[2], tones[1], tones[2]]
                for k, n in enumerate(arp):
                    s.put(corde(hz(n), 1.2, 1.2, 2.0), at + k / 2, 0.30 if still else 0.18, 0.45, 0.55)
            if big or name == "train":
                for n in voicing(ch, 50):
                    s.put(pad(hz(n + up), 4 * s.beat, 1900, 0.25, 0.8), at, 0.34, wet=0.45)
                for n in voicing(ch, 62)[:2]:
                    s.put(violon(hz(n + up), 3.8 * s.beat), at, 0.13, -0.3, 0.6)
            if name in ("village", "nuit"):
                for n in voicing(ch, 53):
                    s.put(choir(hz(n), 3.9 * s.beat), at, 0.20, 0, 0.7)
            # « hou ! ha ! » et le fouet
            if big or name == "piste2":
                for k, f_, d in ((1.0, 146, 0.16), (1.5, 146, 0.12), (3.0, 110, 0.22)):
                    if (k_ + int(k)) % 2:
                        for pan in (-0.5, 0.0, 0.5):
                            s.put(homme(f_ * 2 ** (up / 12) * rng.uniform(0.99, 1.01), d), at + k, 0.30, pan, 0.4)
                if k_ % 4 == 3:
                    s.put(fouet(), at + 2.6, 0.55, 0.5, 0.5)
            if name == "train":  # la vapeur, de plus en plus vite
                for k in range(16):
                    t = tt(0.16)
                    s.put(filt(noise(0.16), 3800, 700) * np.exp(-t * (26 if k % 4 else 14)), at + k / 4, 0.42 if k % 4 == 0 else 0.22, 0.6 - 0.1 * k_, 0.15)
            if big and k_ in (0, 4) or name == "village" and k_ == 0:
                s.put(cloche(hz(50 + up), 4.0), at, 0.34, -0.3, 0.6)
                s.put(cymbale(2.4), at, 0.14 if big else 0.05, 0.3, 0.5)
            if k_ == len(chords) - 1 and name in ("piste2", "village", "train"):
                for k in range(8):
                    s.put(timbale(hz(38 + (k // 4) * 3), 0.8), at + 2 + k / 4, 0.20 + 0.04 * k, 0, 0.35)
            bar += 1
    # (le sifflet du train, trois notes à la fois)
    train = starts[6][1]
    for k, d in ((0, 0.8), (1.2, 1.9), (8, 0.5), (9, 2.2)):
        for n, g in ((69, 1), (74, 0.8), (77, 0.8), (81, 0.4)):
            s.put(flute(hz(n), d * s.beat) * 1.0, train + k, 0.32 * g, 0.55, 0.8)
    seul = "A5:4 D6:3 A5:1 | F5:8 | G5:2 F5:2 D5:4 | E5:8"
    piste = ("D3:2 -:1 D3:1 F3:2 A3:2 | G3:1 F3:1 D3:6 | C3:2 -:1 C3:1 E3:2 G3:2 | F3:1 E3:1 D3:6 |"
             "D3:2 F3:2 A#3:4 | A3:2 G3:1 F3:1 C3:4 | G3:2 A#3:2 D4:2 A#3:2 | A3:8")
    siffle = ("A5:3 D6:1 F6:2 E6:2 | D6:3 A5:1 F5:4 | G5:3 C6:1 E6:2 D6:2 | A5:8 |"
              "A#5:3 D6:1 F6:4 | E6:2 C6:2 A5:4 | A#5:2 D6:2 G6:3 F6:1 | E6:8")
    duel = ("F5:3 A5:1 D6:4 | E6:3 D6:1 C6:2 G5:2 | F5:2 A#5:2 D6:3 A#5:1 | C6:6 A5:2 |"
            "D6:3 A#5:1 G5:2 A#5:2 | A5:3 F5:1 D5:4 | E5:2 A5:2 C#6:2 E6:2 | D6:8")
    hommes = "D4:4 D4:4 | E4:4 C4:4 | D4:4 A#3:4 | C4:6 A3:2 | G3:4 A#3:4 | A3:4 D4:4 | C#4:4 E4:4 | D4:8"
    village = ("D6:4 A#5:4 | A5:6 F5:2 | A#5:3 A5:1 F5:4 | A5:2 G5:2 F5:4 |"
               "D5:2 G5:2 A#5:4 | A5:6 D6:2 | C#6:4 E6:4 | A5:8")
    nuit_ = "D6:4 A5:4 | A#5:2 A5:2 G5:4 | E5:4 C#5:4 | D5:8"
    for name, at, up in starts:
        if name == "seul":
            s.line(seul, whistle, at, 0.60, 0.1, 1.0)
        elif name == "piste":
            s.line(piste, twang, at, 0.62, -0.1, 0.5)
        elif name == "piste2":
            s.line(piste, twang, at, 0.44, -0.2, 0.5)
            s.line(siffle, whistle, at, 0.58, 0.15, 0.8)
        elif name == "village":
            s.line(village, harmonica, at, 0.60, 0.1, 0.8)
        elif name == "nuit":
            s.line(nuit_, whistle, at, 0.50, 0.1, 1.0)
        elif name == "train":
            s.line("D3:1 D3:1 F3:1 D3:1 A3:1 D3:1 G3:1 F3:1 | D3:1 D3:1 F3:1 D3:1 A3:1 D3:1 C4:1 A3:1 | A#2:1 A#2:1 D3:1 A#2:1 F3:1 A#2:1 G3:1 F3:1 | C3:1 C3:1 E3:1 C3:1 G3:1 C3:1 A#3:1 G3:1", twang, at, 0.55, -0.1, 0.35)
        else:
            s.line(duel, trompette, at, 0.52, 0.12, 0.7, shift=up)
            s.line(duel, violon, at, 0.26, -0.35, 0.6, shift=up)
            s.line(duel, twang, at, 0.26, 0.4, 0.5, shift=up - 24)
            for pan in (-0.55, 0.0, 0.55):
                s.line(hommes, lambda f, d: homme(f, d), at, 0.24, pan, 0.6, shift=up)
            if name == "duel2":
                s.line(duel, whistle, at, 0.36, 0.0, 0.8, shift=up)
    s.finish(2.6, 6000, "musique_couchant", 0.18)


def alien():
    """Cité volante : arpèges de synthé, cloches de verre, thérémine et chœur,
    en ré lydien (la quarte haute fait flotter). 124."""
    s = Song(124, 64)
    a = ["D", "E/D", "Dmaj", "E/D"] * 2
    b = ["Bm", "A", "Gmaj", "D", "Bm", "A", "E/D", "E/D"]
    c = ["Gmaj", "A", "Bm", "D", "Gmaj", "A", "D", "D"]
    parts = (("nuages", ["D", "E/D", "D", "E/D"], 0), ("ville", a, 0), ("ville2", b, 0), ("vol", c, 0), ("abîme", ["Bm", "Bm", "E/D", "E/D", "Gmaj", "Gmaj", "A", "A"], 0),
             ("ville3", a, 0), ("vol", c, 0), ("vol2", c, 2), ("nuages", ["D", "E/D", "D", "E/D"], 0))
    bar, starts = 0, []
    for name, chords, up in parts:
        starts.append((name, bar * 4, up))
        big = name.startswith("vol")
        for k_, ch in enumerate(chords):
            at = bar * 4
            root = 38 + (NAMES[CHORDS[ch].split()[0][0]] - 2) % 12
            root += up - (12 if root > 45 else 0)
            tones = [n + up for n in voicing(ch, 62)]
            notes = tones + [tones[0] + 12, tones[1] + 12]
            for n in voicing(ch, 55):
                s.put(pad(hz(n + up), 4 * s.beat, 1400 if big else 850 + 500 * np.sin((bar % 8) / 8 * np.pi), 0.4, 1.4), at, 0.40, wet=0.6)
            # l'arpège : 3 par 3, à cheval sur la mesure
            if name != "abîme":
                soft = name == "nuages"
                for k in range(16):
                    n = notes[(k * 3 + bar) % len(notes)] + (12 if k % 6 == 5 else 0)
                    s.put(pluck(hz(n), 0.2 * s.beat, 0.13, 1500 + 1600 * (0.5 - 0.5 * np.cos(bar / 4 * np.pi))), at + k / 4, (0.17 if k % 4 else 0.25) * (0.7 if soft else 1), 0.7 * np.sin(k * 0.9 + bar), 0.5)
            # cloches de verre
            for k, j in ((0, 3), (1.5, 1), (2.75, 4)) if bar % 2 == 0 else ((0.75, 2), (2, 4), (3.5, 0)):
                s.put(bell(hz(notes[j % len(notes)] + 12), 1, 2.76, 1.3, 1.6), at + k, 0.13, 0.6 * (-1) ** j, 0.8)
            if name not in ("nuages", "abîme"):
                for k in range(8):  # basse qui rebondit
                    s.put(strings_bass(hz(root + (12 if k % 2 else 0)), 0.36 * s.beat, 520 + 260 * (k % 4 == 3)), at + k / 2, 0.55, wet=0.04)
                for k in range(4):
                    s.put(kick(), at + k, 0.80, wet=0.02)
                    s.put(hat(op=True), at + k + 0.5, 0.26, 0.3, 0.08)
                for k in (1, 3):
                    s.put(snare(0.26, 200), at + k, 0.34, 0.0, 0.35)
                    s.put(mains(), at + k, 0.42, 0.0, 0.35)
                for k in range(16):
                    s.put(shaker(0.4 + 0.5 * (k % 4 == 2)), at + k / 4, 0.32, -0.5, 0.1)
            elif name == "abîme":
                for k, g in ((0, 1.0), (0.5, 0.5), (2.5, 0.7)):
                    s.put(taiko(58, 1.1), at + k, 0.42 * g, 0, 0.4)
                s.put(strings_bass(hz(root - 12 if root > 36 else root), 3.6 * s.beat, 300), at, 0.50, wet=0.1)
            if big and k_ in (0, 4):
                s.put(cymbale(2.4), at, 0.18, 0.3, 0.5)
            if k_ == len(chords) - 1 and name not in ("nuages",):
                t = tt(4 * s.beat)  # montée de bruit
                s.put(filt(noise(4 * s.beat), 7000, 900) * (t / t[-1]) ** 2.2 * 0.5, at, 0.30, 0, 0.3)
            bar += 1
    nuages = "A5:8 | G#5:8 | F#5:4 E5:4 | E5:8"
    ville = ("F#5:3 E5:3 A5:2 | G#5:3 F#5:3 E5:2 | F#5:3 A5:3 C#6:2 | B5:8 |"
             "F#5:3 E5:3 A5:2 | G#5:3 B5:3 E6:2 | C#6:3 A5:3 F#5:2 | G#5:8")
    ville2 = ("D6:3 C#6:3 B5:2 | C#6:3 A5:3 E5:2 | B5:3 A5:3 G5:2 | A5:8 |"
              "D6:3 C#6:3 F#6:2 | E6:3 C#6:3 A5:2 | B5:4 G#5:4 | E5:4 B5:4")
    vol = ("B5:4 D6:3 F#6:1 | E6:4 C#6:4 | D6:3 C#6:1 B5:4 | A5:6 F#5:2 |"
           "G5:2 B5:2 D6:2 F#6:2 | E6:4 A6:4 | F#6:8 | -:4 A5:2 C#6:2")
    abime = "F#5:8 | D5:8 | E5:8 | G#5:8 | B5:8 | F#5:6 G5:2 | A5:8 | E5:8"
    chœur = "G4:8 | A4:8 | B4:8 | A4:8 | G4:8 | A4:8 | A4:8 | F#4:8"
    verre = lambda f, d: bell(f, d, 2.0, 1.1, 0.9)
    for name, at, up in starts:
        if name == "nuages":
            s.line(nuages, theremin, at, 0.34, 0.0, 0.9)
        elif name in ("ville", "ville3"):
            s.line(ville, verre, at, 0.52, 0.15, 0.6)
            if name == "ville3":
                s.line(ville, lead, at, 0.24, -0.2, 0.5)
        elif name == "ville2":
            s.line(ville2, lead, at, 0.36, -0.1, 0.5)
            s.line(ville2, verre, at, 0.30, 0.3, 0.6)
        elif name == "abîme":
            s.line(abime, theremin, at, 0.44, 0.0, 1.0)
            s.line(abime, choir, at, 0.40, 0.0, 0.9, shift=-12)
        else:
            s.line(vol, lead, at, 0.42, 0.1, 0.5, shift=up)
            s.line(vol, theremin, at, 0.26, -0.3, 0.7, shift=up)
            s.line(vol, verre, at, 0.24, 0.35, 0.6, shift=up)
            s.line(chœur, choir, at, 0.44, -0.2, 0.8, shift=up)
            s.line(chœur, choir, at, 0.34, 0.3, 0.8, shift=up + 7 if name == "vol2" else up)
    s.finish(2.4, 7500, "musique_alien", 0.18, delay=0.75)


def _fond(d):
    """Un bruit de fond de `d` secondes, et de quoi y poser un son en boucle"""
    x = np.zeros(int(d * SR))

    def pose(y, when, g=1.0):
        i = (int(when * SR) + np.arange(len(y))) % len(x)
        x[i] += y * g
    return x, pose


def campagne():
    """La vallée au soleil (boucle) : oiseaux, abeilles, vaches et clocher au loin"""
    d = 26
    x, pose = _fond(d)
    t = np.arange(len(x)) / SR
    x += 0.05 * filt(rng.standard_normal(len(x)), 900, 150) * (0.7 + 0.3 * np.sin(2 * np.pi * t * 2 / d))
    for _ in range(26):  # chants d'oiseaux, chacun le sien
        when, base, g = rng.uniform(0, d), rng.uniform(2300, 4600), rng.uniform(0.03, 0.10)
        way, rate = rng.uniform(-0.25, 0.35), rng.uniform(0.09, 0.17)
        for k in range(rng.integers(2, 8)):
            u = tt(rate * 0.8)
            f = base * (1 + way * u / u[-1] + 0.05 * np.sin(2 * np.pi * 28 * u)) * (1 + 0.06 * (k % 3))
            pose(np.sin(2 * np.pi * np.cumsum(f) / SR) * np.sin(np.pi * u / u[-1]) ** 1.5, when + k * rate, g)
    for when, g in ((5.0, 0.13), (17.0, 0.09)):  # le coucou
        for k, f in ((0, 660), (0.34, 523), (1.5, 660), (1.84, 523)):
            u = tt(0.26)
            pose(np.sin(2 * np.pi * f * u) * np.sin(np.pi * u / u[-1]), when + k, g)
    for when, f, g in ((9.5, 118, 0.20), (20.6, 98, 0.15)):  # meuh
        u = tt(1.5)
        p = np.cumsum(f * (1 + 0.28 * np.sin(np.pi * np.clip(u / 1.3, 0, 1)))) / SR
        y = sum(np.sin(2 * np.pi * k * p) / k for k in range(1, 16))
        pose(filt(y, 750, 130) * np.sin(np.pi * u / u[-1]) ** 0.6, when, g)
    for k in range(4):  # le clocher
        pose(cloche(hz("G4"), 3.5), 13.0 + 1.6 * k, 0.075)
    for when in (2.0, 15.5):  # une abeille passe
        u = tt(2.6)
        f = 215 * (1 + 0.06 * np.sin(2 * np.pi * 1.3 * u))
        pose(filt(saw(1.0, np.cumsum(f) / SR), 1600, 200) * np.sin(np.pi * u / u[-1]) ** 3, when, 0.06)
    save("campagne", x / np.abs(x).max() * 0.75)


def western():
    """Le désert au soir (boucle) : vent, grillons, coyotes, aigle, train au loin"""
    d = 28
    x, pose = _fond(d)
    t = np.arange(len(x)) / SR
    x += 0.20 * filt(rng.standard_normal(len(x)), 420, 90) * (0.55 + 0.45 * np.sin(2 * np.pi * t * 3 / d - 1))
    souffle = filt(rng.standard_normal(len(x)), 1300, 700, 3)  # le vent qui siffle
    x += 0.10 * souffle * np.clip(np.sin(2 * np.pi * t * 2 / d), 0, 1) ** 2
    # grillons : des trilles courts et réguliers
    for f, rate, g, off in ((4300, 0.62, 0.028, 0.0), (4850, 0.70, 0.020, 0.3)):
        for k in range(int(d / rate)):
            for j in range(3):
                u = tt(0.030)
                pose(np.sin(2 * np.pi * f * u) * np.sin(np.pi * u / u[-1]), off + k * d / int(d / rate) + j * 0.045, g)
    for when, f, g, long in ((6.0, 470, 0.13, 2.2), (8.6, 560, 0.09, 1.7), (21.5, 430, 0.08, 2.4)):  # coyotes
        u = tt(long)
        k = u / long
        pitch = f * (0.72 + 0.55 * np.sin(np.pi * np.clip(k * 1.15, 0, 1)) ** 0.7) * (1 + 0.012 * np.sin(2 * np.pi * 6 * u))
        p = 2 * np.pi * np.cumsum(pitch) / SR
        y = (np.sin(p) + 0.35 * np.sin(2 * p) + 0.12 * np.sin(3 * p)) * np.sin(np.pi * k) ** 0.7
        pose(y, when, g)
        pose(y, when + 0.42, g * 0.35)  # l'écho du canyon
    for when in (13.0, 13.9):  # l'aigle
        u = tt(0.75)
        p = 2 * np.pi * np.cumsum(2500 * (1 - 0.32 * u / u[-1])) / SR
        pose((np.sin(p) + 0.4 * np.sin(2.01 * p) + 0.12 * noise(0.75)) * np.sin(np.pi * u / u[-1]) ** 0.8, when, 0.055)
    for when, long in ((16.5, 0.6), (17.5, 2.0)):  # le sifflet du train, très loin
        u = tt(long)
        y = sum(np.sin(2 * np.pi * f * (1 - 0.02 * np.exp(-u * 8)) * u) for f in (440, 554, 659)) * np.minimum(u * 9, 1) * np.minimum((long - u) * 6, 1)
        pose(filt(y, 1500), when, 0.055)
        pose(filt(y, 900), when + 0.5, 0.025)
    save("western", x / np.abs(x).max() * 0.75)


def cite_volante():
    """La cité (boucle) : ronron des réacteurs, soucoupes, chants de baleines,
    carillons et radio alien"""
    d = 28
    x, pose = _fond(d)
    t = np.arange(len(x)) / SR
    q = lambda f: round(f * d) / d  # (tombe juste au bout de la boucle)
    x += 0.10 * filt(rng.standard_normal(len(x)), 300, 50)
    x += 0.07 * sum(np.sin(2 * np.pi * q(f) * t + k) / (k + 1) for k, f in enumerate((55, 55.4, 110.3, 165.2))) * (0.7 + 0.3 * np.sin(2 * np.pi * t * 4 / d))
    x += 0.05 * filt(rng.standard_normal(len(x)), 1800, 500) * (0.5 + 0.5 * np.sin(2 * np.pi * t * 2 / d)) ** 2
    for when, f, g in ((2.0, 340, 0.11), (9.0, 420, 0.08), (15.5, 290, 0.12), (23.0, 380, 0.08)):  # une soucoupe passe
        u = tt(2.4)
        k = u / u[-1]
        pitch = f * (1.25 - 0.45 * k) * (1 + 0.09 * np.sin(2 * np.pi * 9 * u))
        p = 2 * np.pi * np.cumsum(pitch) / SR
        pose((np.sin(p) + 0.35 * np.sin(2 * p)) * np.sin(np.pi * k) ** 2, when, g)
    for when, f, up, g in ((5.0, 150, 1.7, 0.17), (12.0, 210, 0.6, 0.12), (19.0, 130, 1.9, 0.16)):  # les baleines
        u = tt(3.4)
        k = u / u[-1]
        p = 2 * np.pi * np.cumsum(f * (1 + (up - 1) * k ** 1.6) * (1 + 0.02 * np.sin(2 * np.pi * 4.5 * u))) / SR
        y = (np.sin(p) + 0.5 * np.sin(2 * p) + 0.2 * np.sin(3 * p)) * np.sin(np.pi * k) ** 1.2
        for n in range(4):
            pose(y, when + 0.55 * n, g * 0.45 ** n)
    for k in range(16):  # carillons
        pose(bell(hz([86, 88, 90, 92, 93, 97][rng.integers(6)]), 1, 2.76, 0.9, 1.2), rng.uniform(0, d), rng.uniform(0.015, 0.045))
    for when in (8.0, 21.0):  # la radio : un babil de petits bips
        for k in range(11):
            u = tt(0.06)
            pose(np.sin(2 * np.pi * rng.choice([780, 980, 1170, 1560]) * u) * np.sin(np.pi * u / u[-1]), when + k * 0.085, 0.035)
    save("cite_volante", x / np.abs(x).max() * 0.75)


ALL = {f.__name__: f for f in (nuit, volcan, lune, grenier, colisee, lagon, vagues, guerre, front, helico, canon, dca, foule_boucle, foule_ola, foule_clameur, foule_oh, cornu, fleau_choc, fleau_sol, fleau_roule, fleau_lache, plein, special, borne, pompe, huile_roule, huile_colle, patate_tic, patate_passe, jour, couchant, alien, campagne, western, cite_volante, manche, victoire, defile, pouet, pistolet, pipette, niveau)}
wanted = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else list(ALL)
for name in wanted:
    ALL[name]()
