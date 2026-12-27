"""Fabrique l'app Android du jeu : export/RingRacers.apk.

    python outils/exporter_android.py
    python outils/exporter_android.py banc   # version de mesure : export/RingRacersBanc.apk

Le jeu est le même que sur PC : son code est compilé pour téléphone (64 bits),
puis mis avec le dossier assets dans la petite app de android/. Il faut les
outils Android (SDK, NDK, Gradle) dans D:/AndroidOutils, ou ailleurs avec la
variable ANDROID_OUTILS, et cargo-ndk.
"""
import glob
import json
import os
import shutil
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLS = os.environ.get("ANDROID_OUTILS", "D:/AndroidOutils")
APP = os.path.join(ROOT, "android")
# (hors du projet : plusieurs Go, et des chemins sans espace)
BUILD = os.path.join(TOOLS, "construction")
READY = os.path.join(BUILD, "prepare")
# lus par le jeu lui-même, pas par Bevy : ils voyagent dans un seul fichier
TEXTS = ("cars", "circuits", "configs", "modes")

BENCH = "banc" in sys.argv[1:]
ndk = sorted(glob.glob(os.path.join(TOOLS, "sdk", "ndk", "*")))[-1]
env = dict(os.environ, ANDROID_HOME=os.path.join(TOOLS, "sdk"), ANDROID_NDK_HOME=ndk,
           GRADLE_USER_HOME=os.path.join(TOOLS, "gradle-cache"),
           # (Java ouvre une liaison interne par un fichier : pas dans le dossier Temp de Windows)
           JAVA_TOOL_OPTIONS=f"-Djdk.net.unixdomain.tmpdir={TOOLS}/construction/tmp")
os.makedirs(os.path.join(BUILD, "tmp"), exist_ok=True)

# 1. les fichiers du jeu
assets = os.path.join(READY, "assets")
shutil.rmtree(READY, ignore_errors=True)
shutil.copytree(os.path.join(ROOT, "assets"), assets, ignore=lambda d, _: TEXTS if os.path.basename(d) == "assets" else ())
bundle = {}
# (seulement les fichiers connus de git : pas les brouillons de ce PC)
files = subprocess.run(["git", "ls-files", "-z", "assets"], cwd=ROOT, capture_output=True, check=True).stdout.decode("utf-8")
for path in filter(None, files.split("\0")):
    full = os.path.join(ROOT, path)
    if not os.path.exists(full):
        continue
    text = path.split("/")[1] in TEXTS and path.endswith(".json")
    bundle[path] = open(full, encoding="utf-8").read() if text else None
with open(os.path.join(assets, "contenu.json"), "w", encoding="utf-8") as f:
    json.dump(bundle, f, ensure_ascii=False)

# 2. le jeu, compilé pour téléphone
subprocess.run(["cargo", "ndk", "-t", "arm64-v8a", "-P", "28", "--link-libcxx-shared", "-o", os.path.join(READY, "jniLibs"),
                "build", "--release", "--target-dir", os.path.join(BUILD, "target"), *(["--features", "banc"] if BENCH else [])], cwd=APP, env=env, check=True)

# 3. l'app
gradle = glob.glob(os.path.join(TOOLS, "gradle-*", "bin", "gradle.bat"))[0]
subprocess.run([gradle, "--no-daemon", "-q", "--project-cache-dir", os.path.join(BUILD, "cache"),
                f"-Pprepare={READY}", f"-Pnumero={int(time.time() // 60 - 29_000_000)}", *(["-Pbanc"] if BENCH else []), "assembleDebug"], cwd=APP, env=env, check=True)
os.makedirs(os.path.join(ROOT, "export"), exist_ok=True)
out = os.path.join(ROOT, "export", "RingRacersBanc.apk" if BENCH else "RingRacers.apk")
shutil.copy2(os.path.join(APP, "app", "build", "outputs", "apk", "debug", "app-debug.apk"), out)
print(f"{out} : {os.path.getsize(out) / 1e6:.0f} Mo")
