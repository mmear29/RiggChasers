"""Prépare le jeu pour un autre PC sous Windows : export/RingRacers.

    python outils/exporter.py

Compile en version rapide, sans la fenêtre noire de texte, puis copie le jeu
et son dossier assets. Les sauvegardes de ce PC (pseudo, réglages, garage) n'y
sont pas : le jeu crée les siennes. Si un ancien export contient des parties
(dossier saves), ce dossier est gardé.
"""
import os
import shutil
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "export", "RingRacers")
# (à part : le jeu peut rester ouvert, et target/release garde sa version avec texte)
BUILD = os.path.join(ROOT, "target", "export")

NOTE = """RING RACERS

Copier TOUT ce dossier sur le PC (pas dans « Program Files »), puis
double-cliquer sur RingRacers.exe. Rien d'autre à installer.

- « Windows a protégé votre ordinateur » : le jeu n'est pas signé.
  Cliquer sur « Informations complémentaires », puis « Exécuter quand même ».
- Pare-feu : accepter, pour jouer en réseau.
- Plein écran ou fenêtre : Paramètres > Graphismes > Plein écran.
- Si ça rame : Paramètres > Graphismes > Qualité : Basse.
- Jouer à distance : voir JOUER_A_DISTANCE.md. Tout le monde doit avoir la
  même version du jeu (elle est écrite dans le menu principal).

- Si le jeu plante : relance-le, il propose d'envoyer un rapport. S'il ne
  démarre plus, le rapport est dans saves\\plantages. Rien n'est envoyé seul.

Les réglages du joueur sont dans le dossier « saves », créé par le jeu.
"""

subprocess.run(
    ["cargo", "rustc", "--release", "--target-dir", BUILD, "--bin", "ring_racers", "--", "-C", "link-args=/SUBSYSTEM:WINDOWS /ENTRY:mainCRTStartup"],
    # (RING_RACERS_EXPORT : sans l'onglet « Test » des paramètres)
    cwd=ROOT, env=dict(os.environ, RING_RACERS_EXPORT="1"), check=True)
assets = os.path.join(OUT, "assets")
if os.path.isdir(assets):
    shutil.rmtree(assets)
os.makedirs(OUT, exist_ok=True)
shutil.copytree(os.path.join(ROOT, "assets"), assets)
shutil.copy2(os.path.join(BUILD, "release", "ring_racers.exe"), os.path.join(OUT, "RingRacers.exe"))
# (noms des fonctions, sous le nom que l'exe connaît : sans lui, un rapport de
# plantage ne donne que des adresses)
shutil.copy2(os.path.join(BUILD, "release", "ring_racers.pdb"), OUT)
shutil.copy2(os.path.join(ROOT, "JOUER_A_DISTANCE.md"), OUT)
# (BOM et fins de ligne de Windows : lisible dans le Bloc-notes)
with open(os.path.join(OUT, "LISEZMOI.txt"), "w", encoding="utf-8-sig", newline="\r\n") as f:
    f.write(NOTE)
size = sum(os.path.getsize(os.path.join(d, n)) for d, _, names in os.walk(OUT) for n in names)
print(f"{OUT} : {size / 1e6:.0f} Mo")
