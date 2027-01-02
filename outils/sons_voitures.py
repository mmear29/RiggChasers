"""Bruits réalistes des voitures (réglage « Sons des voitures » : 2), tous
calculés, puis enregistrés dans assets/sounds/v2_*.ogg.

    blender -b --python outils/sons_voitures.py                  tout
    blender -b --python outils/sons_voitures.py -- pneus         seulement ceux-là

Moteur : chaque explosion d'un quatre cylindres est un coup de pression, jamais
tout à fait le même, qui résonne dans l'échappement et la caisse. Quatre
boucles (ralenti, moyen, haut régime, pied levé) que le jeu mélange
(`src/audio/engine.rs`, mêmes régimes : RPM). Toutes les boucles sont
parfaites : bruits et filtres reviennent à leur début.
"""
import os
import sys

import numpy as np

SR = 44100
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "sounds")
# Régimes (tours par minute) des boucles du moteur : à garder comme dans le jeu
RPM = {"ralenti": 1000, "moyen": 2600, "haut": 5200, "leve": 2600}


# ───────────── outils (tout est circulaire : rien ne coupe au raccord) ─────────────

def band(x, lo=None, hi=None, order=2):
    """Garde ce qui est entre `lo` et `hi` Hz"""
    f = np.fft.rfftfreq(len(x), 1 / SR)
    g = np.ones(len(f))
    if hi:
        g /= np.sqrt(1 + (f / hi) ** (2 * order))
    if lo:
        g *= (f / lo) ** order / np.sqrt(1 + (f / lo) ** (2 * order))
    return np.fft.irfft(np.fft.rfft(x) * g, len(x))


def noise(rng, n, slope=0.0):
    """Bruit qui boucle ; `slope` : dB par octave (-3 : rose, -6 : brun)"""
    f = np.fft.rfftfreq(n, 1 / SR)
    f[0] = f[1]
    s = np.fft.rfft(rng.standard_normal(n)) * (f / 1000) ** (slope / 6.02)
    s[f < 18] = 0
    x = np.fft.irfft(s, n)
    return x / x.std()


def wander(rng, n, speed):
    """Hésitation lente qui boucle (écart type 1), jusqu'à `speed` Hz"""
    k = max(2, int(speed * n / SR))
    s = np.zeros(n // 2 + 1, complex)
    s[1:k + 1] = rng.standard_normal(k) + 1j * rng.standard_normal(k)
    x = np.fft.irfft(s, n)
    return x / x.std()


def ring(x, modes):
    """Fait résonner `x` : modes (fréquence, durée en s, force)"""
    t = np.arange(min(len(x), SR)) / SR
    h = np.zeros(len(x))
    for f, d, a in modes:
        h[:len(t)] += a * np.exp(-t / d) * np.sin(2 * np.pi * f * t)
    return np.fft.irfft(np.fft.rfft(x) * np.fft.rfft(h), len(x))


def bright(x, f0, gain):
    """Plus de présence au-dessus de `f0` : sinon tout est dans les graves,
    que ni un téléphone ni de petites enceintes ne rendent"""
    f = np.fft.rfftfreq(len(x), 1 / SR)
    k = (f / f0) ** 2
    return np.fft.irfft(np.fft.rfft(x) * (1 + gain * k / (1 + k)), len(x))


def unit(x, level):
    """Au volume moyen `level`, sans jamais saturer"""
    x = x - x.mean()
    x = x / np.sqrt((x ** 2).mean()) * level
    top = np.abs(x).max()
    return np.tanh(x / 0.95) * 0.95 if top > 0.95 else x


def level(x):
    """Pointe à 0,95"""
    return x / np.abs(x).max() * 0.95


def save(name, x):
    import aud
    path = os.path.join(OUT, "v2_" + name + ".ogg")
    aud.Sound.buffer(np.ascontiguousarray(x[:, None], dtype=np.float32), SR).write(
        path, SR, aud.CHANNELS_MONO, aud.FORMAT_S16, aud.CONTAINER_OGG, aud.CODEC_VORBIS, 112000, 4096)
    print(f"v2_{name}.ogg : {len(x) / SR:.1f} s, {os.path.getsize(path) // 1024} Ko, niveau {np.sqrt((x ** 2).mean()):.3f}, pointe {np.abs(x).max():.2f}")


# ───────────── moteur ─────────────

def engine(rpm, load, seed, seconds=3.0, diesel=False):
    """Un moteur à ce régime ; `load` : 1 pied au plancher, 0 pied levé"""
    rng = np.random.default_rng(seed)
    cylinders = 6 if diesel else 4
    turns = round(seconds * rpm / 120)  # cycles complets (deux tours)
    n = round(turns * 120 / rpm * SR)
    fires = turns * cylinders
    gap = n / fires
    # chaque cylindre a son caractère, et chaque explosion varie un peu
    own = 1 + (0.10 + 0.10 * (1 - load)) * rng.standard_normal(cylinders)
    late = 0.018 * rng.standard_normal(cylinders)
    press, hiss = np.zeros(n), np.zeros(n)
    rough = 0.05 + 0.16 * (1 - load)
    for k in range(fires):
        c = k % cylinders
        force = max(0.05, own[c] * (1 + rough * rng.standard_normal()))
        at = (k + late[c] + 0.006 * rng.standard_normal()) * gap
        size = int(gap * 1.6)
        t = (np.arange(size) + 1 - (at % 1)) / SR
        rise, fall = (0.00035, 0.0042) if not diesel else (0.00022, 0.0050)
        fall = min(fall, 0.55 * gap / SR)
        pulse = (1 - np.exp(-t / rise)) * np.exp(-t / fall)
        # (l'onde qui suit la bouffée : dépression)
        pulse -= 0.42 * (t / fall) * np.exp(-t / (fall * 1.5))
        where = (int(at) + np.arange(size)) % n
        press[where] += force * pulse
        hiss[where] += force * np.exp(-t / (fall * 0.7))
    # souffle des gaz : du bruit, par bouffées
    gas = band(noise(rng, n), 350, 5200) * hiss
    x = press + (0.07 + 0.11 * load) * gas
    # échappement : tuyau ouvert, puis silencieux et tôles
    pipe = [(78, 0.030, 0.55), (156, 0.022, 0.50), (238, 0.016, 0.38), (395, 0.010, 0.34), (640, 0.007, 0.26), (1050, 0.004, 0.16), (1900, 0.0025, 0.09)]
    if diesel:
        pipe = [(48, 0.045, 0.8), (96, 0.030, 0.6), (170, 0.020, 0.42), (420, 0.008, 0.28), (980, 0.005, 0.22), (2100, 0.003, 0.14)]
    wet = ring(x, pipe)
    x = 0.45 * x / x.std() + wet / wet.std()
    # un écho court dans la ligne d'échappement
    x = x + 0.28 * np.roll(x, int(0.0061 * SR)) - 0.16 * np.roll(x, int(0.0113 * SR))
    x = band(x, 32, 1500 + 3800 * load * (rpm / 5200) ** 0.5 + 700, 1)
    x = np.tanh(x / x.std() * (0.55 + 0.35 * load))
    # admission (pied au plancher) et mécanique (soupapes, distribution)
    inlet = band(noise(rng, n), 260, 1300) * (0.6 + 0.4 * hiss / hiss.max())
    ticks = np.zeros(n)
    for k in range(fires * 2):
        ticks[int((k + 0.5 + 0.03 * rng.standard_normal()) * gap / 2) % n] += 0.6 + 0.4 * rng.random()
    ticks = ring(ticks, [(2900, 0.0016, 1.0), (4700, 0.0010, 0.7), (1700, 0.002, 0.5)] if not diesel else [(1500, 0.003, 1.0), (2600, 0.002, 0.9), (3900, 0.0012, 0.5)])
    x = x + 0.10 * load * inlet / inlet.std() + (0.035 if not diesel else 0.07) * ticks / ticks.std()
    if load < 0.5:
        # pied levé : ça gargouille et ça pétarade un peu dans le pot
        pops = np.zeros(n)
        for _ in range(int(seconds * 5)):
            pops[rng.integers(n)] += 0.3 + 0.7 * rng.random()
        pops = ring(pops, [(95, 0.018, 1.0), (210, 0.010, 0.9), (520, 0.005, 0.6), (1300, 0.002, 0.35)])
        x = x + 0.10 * pops / pops.std()
    # (un petit moteur n'a pas de basses profondes : elles noieraient le reste)
    return band(bright(x, 420, 3.2 if not diesel else 2.5), 75 if not diesel else 42, 8000, 1)


# ───────────── pneus et roulement ─────────────

def squeal(rng, seconds=3.2):
    """Gomme qui crie sur le dur : quatre pneus qui collent et décollent"""
    n = int(seconds * SR)
    x = np.zeros(n)
    for f0, gain in [(742, 1.0), (808, 0.8), (1035, 0.5), (655, 0.45)]:
        f = f0 * (1 + 0.022 * wander(rng, n, 5) + 0.006 * wander(rng, n, 38))
        phase = np.cumsum(f) / SR
        phase *= round(phase[-1]) / phase[-1]
        jag = phase + 0.05 * wander(rng, n, 220)
        voice = sum(np.sin(2 * np.pi * k * jag + k * k) / k ** 1.25 for k in range(1, 8))
        x += gain * voice * np.clip(0.75 + 0.30 * wander(rng, n, 7), 0.15, 1.6)
    x = ring(x, [(900, 0.003, 1.0), (1650, 0.002, 0.7), (2500, 0.0012, 0.35)]) + 0.02 * x
    rub = band(noise(rng, n, -2), 500, 5200) * (1 + 0.35 * wander(rng, n, 45)).clip(0.1)
    low = band(noise(rng, n, -3), 70, 260)
    return band(x / x.std() + 0.62 * rub / rub.std() + 0.25 * low / low.std(), 60, 6500, 1)


def stones(rng, n, per_second, lo, hi, decay):
    """Cailloux qui sautent : petits chocs au hasard"""
    x = np.zeros(n)
    for _ in range(int(per_second * n / SR)):
        f = lo * (hi / lo) ** rng.random()
        t = np.arange(int(decay * 6 * SR)) / SR
        hit = np.exp(-t / decay) * np.sin(2 * np.pi * f * t + 6 * rng.random()) * rng.random() ** 2.5
        x[(rng.integers(n) + np.arange(len(t))) % n] += hit
    return x


def slide(rng, seconds=3.5):
    """Dérapage sur la terre : ça racle, ça projette des cailloux"""
    n = int(seconds * SR)
    earth = band(noise(rng, n, -3), 110, 1500) * (1 + 0.34 * wander(rng, n, 24)).clip(0.15)
    grit = stones(rng, n, 420, 900, 5200, 0.0022)
    clods = stones(rng, n, 26, 90, 260, 0.016)
    return band(earth / earth.std() + 0.62 * grit / grit.std() + 0.45 * clods / clods.std(), 50, 7000, 1)


def road(rng, seconds=3.5):
    """Roulement sur le dur : grondement des pneus et un peu de vent"""
    n = int(seconds * SR)
    hum = band(noise(rng, n, -3), 70, 420) * (1 + 0.14 * wander(rng, n, 11)).clip(0.3)
    hiss = band(noise(rng, n, -2), 700, 3200)
    return band(hum / hum.std() + 0.26 * hiss / hiss.std(), 45, 5000, 1)


def mud(rng, seconds=3.5):
    """Roulement dans la boue : pâteux, avec des ventouses"""
    n = int(seconds * SR)
    body = band(noise(rng, n, -4.5), 60, 700) * (1 + 0.45 * wander(rng, n, 13)).clip(0.1)
    plops = np.zeros(n)
    for _ in range(int(seconds * 26)):
        size = int((0.02 + 0.05 * rng.random()) * SR)
        t = np.arange(size) / SR
        k = t / t[-1]
        f = (130 + 330 * rng.random()) * (1 + 1.3 * k)
        plops[(rng.integers(n) + np.arange(size)) % n] += np.sin(np.pi * k) ** 2 * np.sin(2 * np.pi * np.cumsum(f) / SR) * rng.random()
    wet = band(noise(rng, n), 900, 3600) * np.clip(wander(rng, n, 16), 0, 3) ** 2
    return band(body / body.std() + 0.5 * plops / plops.std() + 0.22 * wet / wet.std(), 45, 5000, 1)


def brakes(rng, seconds=3.0):
    """Freinage : plaquettes qui frottent, une roue qui chante à peine, gomme qui mord"""
    n = int(seconds * SR)
    turn = 1 + 0.30 * np.sin(2 * np.pi * np.arange(n) / n * round(seconds * 9))
    pads = band(noise(rng, n, -1), 900, 4200) * turn
    f = 2150 * (1 + 0.004 * wander(rng, n, 5))
    phase = np.cumsum(f) / SR
    phase *= round(phase[-1]) / phase[-1]
    sing = np.sin(2 * np.pi * phase) * np.clip(wander(rng, n, 4), 0, 2)
    bite = band(noise(rng, n, -3), 110, 520) * (1 + 0.3 * wander(rng, n, 30)).clip(0.1)
    return band(0.55 * pads / pads.std() + 0.10 * sing / sing.std() + bite / bite.std(), 70, 6000, 1)


def scrape(rng, seconds=3.0):
    """Tôle qui racle : le métal grince et vibre par à-coups"""
    n = int(seconds * SR)
    grip = band(noise(rng, n), 200, 7000) * (0.25 + np.clip(wander(rng, n, 55), 0, 3))
    metal = ring(grip, [(417, 0.030, 0.6), (689, 0.026, 0.7), (1103, 0.022, 0.8), (1741, 0.016, 0.7), (2687, 0.011, 0.6), (3909, 0.007, 0.4)])
    return band(metal / metal.std() + 0.55 * grip / grip.std(), 130, 7500, 1)


def deck(rng, seconds=3.0):
    """Plateau du camion : roulement creux sur la tôle, avec ses jointures"""
    n = int(seconds * SR)
    base = band(noise(rng, n, -4), 50, 900)
    beats = np.zeros(n)
    for k in range(18):
        for d in (0.0, 0.045):
            beats[int((k / 18 + d / seconds + 0.004 * rng.random()) * n) % n] += 0.6 + 0.4 * rng.random()
    plate = ring(base / base.std() * 0.02 + beats, [(62, 0.07, 1.0), (117, 0.055, 0.9), (203, 0.04, 0.6), (371, 0.025, 0.4), (640, 0.014, 0.25)])
    return band(bright(plate / plate.std() + 0.25 * base / base.std(), 220, 4.0), 60, 3500, 1)


# ───────────── chocs ─────────────

def sheet(rng, seconds, low, high, count, decay):
    """Une tôle frappée : beaucoup de résonances qui ne s'accordent pas"""
    t = np.arange(int(seconds * SR)) / SR
    x = np.zeros(len(t))
    for _ in range(count):
        f = low * (high / low) ** rng.random()
        d = decay * (low / f) ** 0.45 * (0.5 + rng.random())
        x += np.exp(-t / d) * np.sin(2 * np.pi * f * t + 6.3 * rng.random()) * rng.random() / (f / low) ** 0.25
    return x / np.abs(x).max()


def put(x, y, at, gain):
    k = int(at * SR)
    m = min(len(y), len(x) - k)
    if m > 0:
        x[k:k + m] += gain * y[:m]


def burst(rng, seconds, lo, hi, decay, attack=0.0008):
    n = int(seconds * SR)
    t = np.arange(n) / SR
    x = band(rng.standard_normal(n), lo, hi) * np.exp(-t / decay) * np.minimum(t / attack, 1)
    return x / np.abs(x).max()


def thump(seconds, f0, f1, decay):
    t = np.arange(int(seconds * SR)) / SR
    f = f1 + (f0 - f1) * np.exp(-t / 0.028)
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t / decay) * np.minimum(t / 0.0012, 1)


def close(x, seconds=0.06):
    """Fin en douceur"""
    k = int(seconds * SR)
    x[-k:] *= np.linspace(1, 0, k) ** 2
    return x


def small_hit(rng):
    """Petit choc : plastique et tôle fine, sec"""
    x = np.zeros(int(0.55 * SR))
    put(x, thump(0.3, 170, 88, 0.055), 0, 0.85)
    put(x, burst(rng, 0.2, 300, 4200, 0.016), 0, 0.75)
    put(x, sheet(rng, 0.45, 260, 3600, 34, 0.055), 0.002, 0.55)
    for _ in range(3):
        put(x, burst(rng, 0.08, 900, 5200, 0.007), 0.02 + 0.10 * rng.random(), 0.12 + 0.14 * rng.random())
    return level(np.tanh(bright(close(x), 400, 2.5) * 0.8))


def crash(rng):
    """Gros choc : coup sourd, tôle qui se froisse, verre et morceaux qui retombent"""
    x = np.zeros(int(1.7 * SR))
    put(x, thump(0.6, 130, 46, 0.14), 0, 1.15)
    put(x, burst(rng, 0.5, 90, 2600, 0.055), 0, 1.0)
    put(x, sheet(rng, 1.1, 120, 2800, 60, 0.16), 0.003, 0.75)
    # la tôle se plie : des dizaines de craquements de plus en plus rares
    at = 0.008
    while at < 0.42:
        put(x, burst(rng, 0.12, 350, 5200, 0.005 + 0.014 * rng.random()), at, 0.55 * np.exp(-at / 0.16) * (0.4 + rng.random()))
        put(x, sheet(rng, 0.25, 320, 3900, 9, 0.030), at, 0.34 * np.exp(-at / 0.18) * rng.random())
        at += 0.006 + 0.030 * rng.random() * (1 + at * 5)
    # verre
    for _ in range(26):
        when = 0.05 + 0.75 * rng.random() ** 1.6
        t = np.arange(int(0.16 * SR)) / SR
        f = 3100 + 4300 * rng.random()
        ting = np.exp(-t / (0.012 + 0.022 * rng.random())) * (np.sin(2 * np.pi * f * t) + 0.5 * np.sin(2 * np.pi * f * 1.61 * t))
        put(x, ting, when, 0.055 * rng.random() * np.exp(-when / 0.5))
    # un enjoliveur ou un bout de pare-chocs qui retombe
    for when in (0.45 + 0.2 * rng.random(), 0.75 + 0.2 * rng.random(), 0.95 + 0.15 * rng.random()):
        put(x, sheet(rng, 0.3, 480, 3600, 14, 0.040), when, 0.13 * np.exp(-when))
    return level(np.tanh(bright(close(x, 0.25), 260, 3.5) * 0.9))


def landing(rng):
    """Retombée : suspensions en butée, tout le mobilier tremble"""
    x = np.zeros(int(0.85 * SR))
    put(x, thump(0.5, 105, 44, 0.12), 0, 1.2)
    put(x, burst(rng, 0.3, 70, 900, 0.045, 0.002), 0, 0.6)
    put(x, thump(0.3, 78, 52, 0.07), 0.135, 0.38)
    for k in range(9):
        put(x, sheet(rng, 0.14, 420, 2600, 8, 0.018), 0.012 + 0.034 * k + 0.012 * rng.random(), 0.16 * np.exp(-k / 4))
    put(x, burst(rng, 0.5, 900, 3800, 0.10, 0.02), 0.02, 0.09)
    return level(np.tanh(bright(close(x), 220, 3.0) * 0.8))


def deck_knock(rng):
    """Petit choc sur le plateau : tôle épaisse et creuse"""
    x = np.zeros(int(0.7 * SR))
    put(x, thump(0.4, 120, 68, 0.09), 0, 1.0)
    put(x, sheet(rng, 0.6, 95, 1300, 20, 0.13), 0, 0.6)
    put(x, burst(rng, 0.1, 200, 2400, 0.012), 0, 0.4)
    return level(bright(close(x), 300, 2.0))


def splat(rng):
    """Caisse qui tape dans la boue : sourd et mouillé"""
    x = np.zeros(int(0.65 * SR))
    put(x, thump(0.35, 95, 48, 0.085), 0, 1.0)
    put(x, burst(rng, 0.4, 80, 900, 0.050, 0.003), 0, 0.8)
    for _ in range(14):
        put(x, burst(rng, 0.1, 400, 2600, 0.008 + 0.012 * rng.random(), 0.003), 0.03 + 0.28 * rng.random() ** 1.5, 0.14 * rng.random())
    return level(np.tanh(bright(close(x), 250, 3.0) * 0.8))


def booster(rng):
    """Turbo qui monte, puis un souffle de flamme qui gronde"""
    n = int(1.9 * SR)
    t = np.arange(n) / SR
    wind = np.minimum(t / 0.28, 1) ** 1.5 * np.exp(-np.maximum(t - 0.45, 0) / 0.5)
    f = 520 + 2700 * (1 - np.exp(-t / 0.22))
    spool = (np.sin(2 * np.pi * np.cumsum(f) / SR) + 0.4 * np.sin(2 * np.pi * np.cumsum(f * 1.503) / SR)) * wind
    air = band(rng.standard_normal(n), 1400, 6000) * wind
    fire = np.minimum(np.maximum(t - 0.10, 0) / 0.07, 1) * np.exp(-np.maximum(t - 0.55, 0) / 0.42)
    roar = band(noise(rng, n, -4), 45, 1100) * fire * (1 + 0.35 * wander(rng, n, 32)).clip(0.1)
    x = 0.13 * spool + 0.28 * air / air.std() * 0.33 + 0.42 * roar / roar.std()
    put(x, thump(0.5, 120, 42, 0.13), 0.10, 0.9)
    return level(np.tanh(close(x, 0.3) * 1.1))


def gear(rng):
    """Passage de vitesse : un claquement mécanique, et un petit retour dans le pot"""
    x = np.zeros(int(0.32 * SR))
    put(x, burst(rng, 0.06, 500, 3200, 0.006), 0, 0.5)
    put(x, sheet(rng, 0.1, 500, 2500, 9, 0.014), 0.001, 0.4)
    put(x, thump(0.2, 135, 72, 0.035), 0.045, 0.9)
    put(x, burst(rng, 0.15, 120, 1700, 0.022), 0.045, 0.6)
    return level(close(x, 0.05))


def truck(rng):
    return unit(engine(700, 0.75, 31, 3.4, diesel=True), 0.24)


def takes(make, n):
    """Plusieurs versions d'un même choc"""
    return lambda rng: [make(rng) for _ in range(n)]


SOUNDS = {
    "moteur_ralenti": lambda r: unit(engine(RPM["ralenti"], 0.35, 11), 0.22),
    "moteur_moyen": lambda r: unit(engine(RPM["moyen"], 1.0, 12), 0.22),
    "moteur_haut": lambda r: unit(engine(RPM["haut"], 1.0, 13), 0.22),
    "moteur_leve": lambda r: unit(engine(RPM["leve"], 0.0, 14), 0.20),
    "pneus": lambda r: unit(squeal(r), 0.20),
    "glisse": lambda r: unit(slide(r), 0.20),
    "route": lambda r: unit(road(r), 0.20),
    "boue": lambda r: unit(mud(r), 0.20),
    "freins": lambda r: unit(brakes(r), 0.18),
    "racle": lambda r: unit(scrape(r), 0.20),
    "plateau": lambda r: unit(deck(r), 0.20),
    "camion": truck,
    "choc_petit": takes(small_hit, 3),
    "choc_gros": takes(crash, 3),
    "atterrissage": takes(landing, 2),
    "plateau_choc": deck_knock,
    "boue_choc": splat,
    "booster": booster,
    "vitesse": gear,
}


def main():
    wanted = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    for k, (name, make) in enumerate(SOUNDS.items()):
        if wanted and name not in wanted:
            continue
        made = make(np.random.default_rng(100 + k))
        if isinstance(made, list):
            for n, x in enumerate(made):
                save(f"{name}_{n + 1}", x)
        else:
            save(name, made)


if __name__ == "__main__":
    main()
