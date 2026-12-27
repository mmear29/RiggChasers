# Ring Racers

Jeu de course multijoueur « goofy » en voxels, en 3D, vue à la troisième personne.
Rust, Bevy 0.15 (bevy_egui 0.33, bevy_obj 0.15), réseau UDP maison. Développé sous Windows.
Objectif : bêta entre amis, puis Steam, peut-être mobile ensuite.

## Travailler avec l'auteur

- Répondre en français, avec des mots simples. Commentaires, libellés et messages du jeu en français.
- **Prévenir avant de coder** si une demande va contre l'intégrité du jeu ou d'une brique : l'auteur tranchera.
- Dire ce qui a été vérifié et ce qui ne l'a pas été.
- Ne faire un commit que si l'auteur le demande.

## Règles permanentes du jeu

1. **La conduite est la même partout.** Aucun mode, profil, circuit ou voiture ne change la physique de conduite.
2. **Toute nouvelle variable est réglable dans le menu de debug (F1)** : la déclarer dans `knobs!` (`src/config/tuning.rs`), dans la bonne famille et le bon groupe, avec un libellé et une info-bulle en français. Elle est alors enregistrée dans les configs toute seule.
3. La config par défaut est celle du code : ni modifiable, ni supprimable en jeu. Ses valeurs sont celles de « CT3 smokes roquettes » (choix de l'auteur).
4. **Aucune partie d'une voiture ne traverse** un véhicule, une rampe, le plateau du camion ou un mur. Exception voulue par l'auteur : les chapeaux n'ont pas de collision.
5. Un PNJ est une voiture comme les autres : mêmes composants, même physique, mêmes règles que le joueur.
6. Les voxels perdus ne disparaissent pas avec le temps : seulement quand la voiture revient à 100 PV, est détruite ou perd une vie.
7. Un mode doit marcher sur n'importe quel circuit, avec n'importe quelle voiture.

## Les briques

| Brique | Rôle | Dossiers |
|---|---|---|
| Gameplay | conduite, dégâts, objets, camion, PNJ, multijoueur local (`player/couch.rs`) | `physics` `player` `vehicle` `items` `truck` `ai` |
| Circuits | format JSON, éditeur, sol, ciel, station | `world` `editor` `assets/circuits` |
| Voitures | un fichier JSON + des modèles GLB par voiture ; Garage (couleurs, chapeaux) | `content/car.rs` `content/garage.rs` `vehicle/look.rs` `vehicle/hats.rs` `assets/cars` `assets/models` |
| Mods | modes de jeu en fichiers ; arbitre, manches, équipes (`teams`) | `content/mode.rs` `teams` `assets/modes` |
| Social | salon, chat, scores | `social` `net` |

Transversal : `config` (réglages, contrôles, graphismes), `ui` (menus, HUD), `fx`, `audio`, `camera.rs`.
L'ordre des étapes d'une image est dans `src/game.rs` (`GameSet`). `src/main.rs` réexporte tous les modules : `use crate::*;` suffit.

## Commandes

```
cargo check                        # vérifier que ça compile (viser zéro avertissement)
cargo run                          # jouer
cargo run --release                # version rapide
python outils/exporter.py          # build Windows à donner : export/RingRacers
python outils/exporter_android.py  # app Android : export/RingRacers.apk (voir « Android »)
cargo check --features banc        # à vérifier aussi : le banc utilise le code du jeu
```

### Banc d'essai (`src/banc`, option `banc`)

Absent du jeu normal. Ses sauvegardes sont à part (`target/banc/saves`), donc sans risque pour celles de l'auteur.
Il est muet par défaut ; `BANC_SON=1` remet le son, seulement pour vérifier un son.
Les variables d'environnement s'écrivent `$env:SIM_SCENARIO="mine"` avant la commande en PowerShell, ou `SIM_SCENARIO=mine cargo run ...` dans Git Bash.
En PowerShell, elles restent actives jusqu'à la fermeture du terminal : `Remove-Item Env:SIM_SCENARIO`.

**Simulation accélérée, sans fenêtre** (`cargo run --features banc`). Elle finit par une ligne `STATS`.
À lancer après tout changement de physique, d'IA, d'objets ou d'ordre des systèmes : elle révèle aussi les conflits de requêtes ECS, que `cargo check` ne voit pas.

- `SIM_SCENARIO` : `race` (défaut), `ram`, `kill`, `mine`, `truckmine`, `station`, `paint`, `heal`, `panels`, `rocketfx`, `squat`, `reverse`, `debris`, `bounds`, `tremplin`, `camionsaut`, `booster`, `fumee` (`SIM_FUMEE_VITESSE`), `lame` (voiture posée devant la lame du camion ; `SIM_DETAIL=1`), `essence`
- `SIM_SCENARIO=conduite` (`banc/conduite.rs`) : la conduite en chiffres (0-100, freinage, g en virage, dérapage), avec `SIM_CIRCUIT=stade SIM_SIZE=6 SIM_WIDTH=60 SIM_FRAMES=6600` ; `SIM_DETAIL=1` : dérapage pas à pas
- `BANC_CONFIG=ct-réalite` : config de réglages des parties (simulation et fenêtre), sinon celle par défaut
- `SIM_RAM_BALLE=1` (scénario `ram`, `SIM_MODE=foot`) : la voiture percutée porte la balle ; `SIM_RAM_BOT_SHIELD=s` lui donne un bouclier
- `SIM_TREMPLIN="longueur,largeur,hauteur[,position 0 à 1,décalage,lacet]"` : ajoute un tremplin au circuit de `SIM_CIRCUIT` ; le scénario `tremplin` y lance la voiture de face, de côté et par l'arrière (avec `SIM_PLAYER=ram`, `SIM_CIRCUIT=stade`, `SIM_SIZE=2`, `SIM_WIDTH=40`)
- `SIM_BOOSTER="longueur,largeur[,position 0 à 1,décalage,lacet]"` : ajoute un booster au sol ; le scénario `booster` le compare à l'objet (mêmes réglages que `tremplin`)
- `SIM_AUTEUR=0` (scénario `kill`) : les explosions sont signées par notre voiture (sinon personne)
- `SIM_FRAMES` (60 = 1 s de jeu ; 3600 par défaut), `SIM_SEED`, `SIM_LEVEL` (0 à 2), `SIM_PMODEL` (voiture)
- `SIM_MODE` : un mode (`foot`, `chariot`...), avec `SIM_PNJ` (1 à 7). Chaque changement est écrit sur une ligne `EQUIPES` ; `SIM_AUTOUR=1` donne en plus, chaque seconde, la place des voitures autour du camion et la hauteur du bout des rampes
- Circuit avec routes ajoutées : une ligne `ROUTES` toutes les 10 s (temps des PNJ hors de la piste et à l'arrêt, écart et place du camion) ; `SIM_SUIVI=n` : le PNJ n pas à pas
- Parties en manches : `SIM_MANCHES` (1, 3, 5, 7), `SIM_EQUIPES=1` ; règles raccourcies pour l'essai : `SIM_PLEIN` (secondes de gaz par plein), `SIM_TENIR` (temps sur le camion), `SIM_VIES`, `SIM_BUTS`, `SIM_TOURS` (tours du chariot). Valables aussi dans la fenêtre
- `SIM_CIRCUIT` : un fichier `.json`, chemin complet (`assets/circuits/...`) (`station` et `paint` veulent `assets/circuits/test_station.json`)
- `SIM_PLAYER` : `idle` (défaut), `drive`, `donut`, `burn`, `ram`, `reverse`, `oil`

**Vrai jeu dans une fenêtre** (`BANC_FENETRE=1`) : lance une partie, enregistre des captures dans `target/banc/captures`, affiche `IMAGES/S`, puis se ferme.

- `BANC_DUREE` (12 s), `BANC_CAPTURES` (`4,8` : instants en s), `BANC_NOM` (préfixe des fichiers)
- `BANC_QUALITE` (`basse`, `moyenne`, `haute`), `BANC_PARALLAX` (0 ou 1), `BANC_PNJ` (0 à 7), `BANC_VOITURE`
- `BANC_CIEL` (0 couleur unie, 1 jour, 2 couchant, 3 nuit, 4 apocalypse, 5 volcan, 6 alien, 7 lune, 8 grenier, 9 colisée, 10 lagon, 11 celui du circuit) ; `BANC_DECOR=0` : sans le décor 3D
- `BANC_CAMERA="x,y,z,x,y,z"` (position, puis point visé), `SIM_CIRCUIT`, `SIM_PLAYER=drive`
- `BANC_EXPLOSIONS="devant,droite[,s]"` : une explosion à cette distance (m) de notre voiture dès 2 s, puis toutes les `s` secondes ; notre voiture fume, un PNJ est hors service. `BANC_VOLUTES` : style des images (1 ou 2)
- `BANC_CRATERES="x,z;x,z"` : quatre explosions à chacun de ces endroits du circuit (en mètres)
- `BANC_MINE="devant,droite[,s]"` : une mine à cette distance (m) de notre voiture, posée à `s` secondes (1)
- `BANC_FUMEE=1` : l'objet fumée à 1 s, puis dans le nuage une voiture (6 s), une roquette (8 s), une explosion (10 s)
- `BANC_FUMEES` (`volumes`, `images`, `boules`) ; `BANC_PV=n` : PV de notre voiture, tenus ; `BANC_MENU=1` : page Graphismes à 3 s
- `BANC_SUIT="x,y,z[,x,y,z][,camion]"` : caméra accrochée à notre voiture ou au camion (puis point visé, dans son repère)
- `BANC_TOUCHES="1-4:gaz+frein+droite 5-6:gaz+boost"` : conduite par horaire (aussi `arriere`, `gauche`, `roquette`, `huile`) ; `BANC_PLACE=0.42` : départ à cet endroit du circuit ; `BANC_EVENEMENT=1` : événement fumée du camion, klaxon compris (`2` invisible, `3` spécial ×2, `4` essence, `5` caisse, `6` huile)
- `BANC_SANS_HUD=1` : images sans aucun texte, mini-carte ni chat
- **Les photos montrent tout, HUD et menus compris**, même écran éteint (`banc/photo.rs`). `BANC_PHOTOS="s,s"` : à ces instants depuis le lancement, dans tous les écrans, puis le programme s'arrête (`outils/photo_fenetre.ps1` ne sert plus). `BANC_HUD=1` : roquette choisie, chat et éliminations à 4 s, message en cours d'écriture à 7 s
- `BANC_TOUR="2:0.6 3:0.8"` : une capture quand le camion passe à cet endroit (0 à 1) de son n-ième tour, puis le programme s'arrête ; `BANC_VITE=6` : temps accéléré entre les photos. Seul moyen de comparer deux versions au même endroit
- `BANC_SAUT=n` : n captures dès que le camion attaque une montée
- `BANC_PARTIES="nombre,secondes"` : parties à la suite (menu une fois sur deux), avec toutes les 5 s images/s, entités, maillages, matières ; sert à trouver les fuites (regarder aussi la mémoire du programme). Avec `BANC_DUREE=9999`
- `BANC_JOUEUR=1` : comme chez un joueur (son presque inaudible, texte d'infos, manette, réglages graphiques de `target/banc/saves`)
- `BANC_REGLAGES="NOM=valeur,..."` : réglages du menu F1 forcés pour l'essai (cases à cocher : 0 ou 1) ; vaut aussi pour la simulation
- `BANC_BOOSTER=1` : lance la voiture sur le premier booster du circuit, dans le bon sens (2 s), à l'envers (5 s), en travers (8 s)
- `BANC_GARAGE="modèle,caisse,8 pièces,vitres pleines,chapeau;..."` (12 nombres par voiture, 0 = d'origine) : écran Garage avec ces voitures ; `BANC_GARAGE_TOUR=s` passe de l'une à l'autre, `BANC_GARAGE_CLIC=1` peint et enregistre, `BANC_ECRAN=voitures` montre l'écran de choix
- `BANC_LOCAL="joueurs[,PNJ]"` : multijoueur local avec de fausses manettes, du menu à la course ; `BANC_LOCAL_SALON=1` ou `2` (reste au salon, ou au choix du nombre), `BANC_LOCAL_MORTS="place:seconde,..."`, `BANC_LOCAL_DEBRANCHE="place:seconde"`, `BANC_LOCAL_SUITE=1` (rejouer, pause, salon, menu)
- `BANC_LOCAL_TOUCHES=1` (avec `BANC_LOCAL`) : chaque joueur change une touche en pause ; écrit que celles des autres et du jeu ne bougent pas
- `BANC_TOUCHES` : `fleau` (la boule sort ; interdit en zone verte), `lache`, `station` (garé sur une place). Au foot : `balle` (on la reçoit), `choisirballe`, `tirballe`
- `BANC_RESEAU=hote` et `BANC_RESEAU=joueur` : deux jeux sur ce PC, partie en réseau complète (`BANC_MODE`, `BANC_PNJ`, `BANC_CIRCUIT` : identifiant), sur un port à part (34354) pour ne jamais rejoindre une vraie partie de l'auteur ; `outils/compare_reseau.py` compare ce qu'ils ont vu. Mettre les fenêtres côte à côte (`BANC_POSITION="x,y"`, `BANC_LARGEUR`, `BANC_HAUTEUR`) et `WGPU_BACKEND=dx12` : écran éteint, une fenêtre cachée tombe à 1 image/s et fausse la mesure
- `BANC_EDITEUR=1` : ouvre l'éditeur (avec `SIM_CIRCUIT`) ; `BANC_CLICS="4:1080,13 5:1135,99"` : clics de souris (instant, place dans la fenêtre) dans les écrans faits avec egui, et glissés (`6:500,300>700,350`, `!2` à la fin : lâché 2 s après) ; écrit `ECRAN` et le nombre de PNJ
- `BANC_MANETTE=1` : lit la manette PlayStation branchée écrit ce que le jeu en reçoit, et la fait vibrer deux fois (à 4 s et 6 s)
- `BANC_TEMPS=1` : temps de chaque étape d'une image (ligne `TEMPS`, en ms, toutes les 5 s) ; à regarder d'abord quand le jeu rame. `BANC_ESSAIS="s,tout,ciel,lumieres,sol,objets,vide"` : images/s sans chaque partie de l'image. Sur le téléphone : `python outils/exporter_android.py banc` fait une app à part (« RR Banc »), lancée par `adb shell "am start -n fr.ringracers.banc/fr.ringracers.MainActivity --es env 'BANC_FENETRE=1;BANC_TEMPS=1'"`, résultats dans `adb logcat`
- Mesurer les images/s avec `--release`, sinon elles sont sous-estimées.

## À savoir avant de modifier

- **Réglages** : lire avec `.get()`, `.col()` (couleur), `.v3()` (vecteur). `knobs_generation()` change dès qu'un réglage bouge.
- **Config CT-RéALITE** (`assets/configs/ct-réalite.json`) : au plus près d'une vraie voiture, avec un dérapage entièrement contrôlé. Elle s'appuie sur quatre réglages neutres dans la config par défaut : `ENGINE_FADE`, `TIRE_SHARE`, `DRIFT_CONTROL`, `DRIFT_PUSH`. Écarts voulus avec la réalité : aides en l'air et maintien à plat (les bosses sont très raides) ; camion et PNJ ralentis.
- **Configs dans F1** : « Enregistrer » réécrit la config chargée (`update_config`, même fichier et même nom) ; « Enregistrer sous » en crée une autre.
- **Réseau** : si un message ou `CarState` change, augmenter `NET_PROTOCOL` (`net/lobby.rs`). La 9e valeur de `CarState` contient le modèle (0 à 15) et des options d'un bit chacune (`STATE_..._FLAG`).
- **Camion en réseau** (`teams/sync.rs`, message `TAG_NEWS`) : l'hôte envoie 30 fois par seconde le camion (place, vitesse, huile, événement) et la partie en équipe. Les joueurs font rouler le leur et le recalent (`update_truck`) : quelques centimètres d'écart. Balle, points et barres ne sont calculés que chez l'hôte.
- **Réseau privé** : `vpn_ip()` reconnaît l'adresse Tailscale (100.64.0.0/10), affichée dans la salle d'attente. Guide des joueurs : `JOUER_A_DISTANCE.md`.
- **VCRUNTIME** : `.cargo/config.toml` (`crt-static`) met la bibliothèque de Visual C++ dans le jeu.
- **Essais de circuit** : les touches et options de test (F1, roquettes, PNJ figés...) ne marchent que si `testing()` : essai lancé de l'éditeur, jamais en partie normale.
- **Formats de fichiers** : un nouveau champ (circuit, voiture, mode) a toujours `#[serde(default)]`, pour que les anciens fichiers s'ouvrent.
- **Contrôles** : une nouvelle `Action` s'ajoute à la FIN de la liste, sinon les touches enregistrées se décalent.
- **Manettes PlayStation** (`config/playstation.rs`, Windows) : lues directement en USB et Bluetooth, car l'interface de Windows qu'utilise Bevy n'annonce parfois aucune manette. La manette s'efface si Windows l'annonce aussi. Vibrations : `PadRumble` pour les PlayStation, le système de Bevy pour les autres (Xbox).
- **Sauvegardes** : écrire les chemins avec `saves!("fichier.json")`, jamais `"saves/..."`.
- **Avant de la voiture = -Z.** Taille d'un voxel : 0,15 m.
- **Station** : son sol et ses rampes ne sont pas des boîtes de collision (`ObstacleSegment.solid = false`), sinon les voitures cognent.
- **Lumières de la station** (`world/station_lights.rs`, réglages « Station essence : lumières ») : ajoutées par le code au modèle ; les lettres sont repérées dans son maillage par leur couleur et leur place. La vitrine est un miroir filmé par une 2e `Camera3d` (`MirrorCamera`) : toute recherche des caméras du jeu passe par `PlayerView`. Pas de reflet en qualité basse.
- **Réseau de routes** (`world/roads.rs`, `TrackLayout::net`) : piste d'origine et routes ajoutées, réduites à leur ligne du milieu, avec leurs carrefours. Calculé une fois par circuit, vide sans route ajoutée (tout reste alors comme avant). Culs-de-sac et passages de moins de 4 m retirés ; les stations sont contournées. `RoadLine` : une ligne à suivre (`frame`, `uv`).
- **Trajet du camion** : onglet « Camion » de l'éditeur, on tire la ligne bleue sur une autre route. Le circuit garde des étapes (`truck_via` : endroit attrapé, endroit lâché), rejouées dans l'ordre. L'angle du camion est une fraction de SON tour : toujours `truck_frame`, `truck_uv`, `truck_r`, `truck_height`, jamais `mid_r` ni `uv`. Il ralentit dans les carrefours (`TRUCK_TURN_G`).
- **PNJ et raccourcis** (`plan_route`, `ai/brain.rs`, réglages « PNJ : raccourcis ») : selon son but, un PNJ suit la piste ou un itinéraire (`Route`) ; dans le cerveau, distances et voies se demandent à `self.arc`, `self.r`, `self.lane_at`. Jamais à contresens sur la piste d'origine. Un tremplin ou un booster à contresens sur toute la largeur : sens unique (`one_way`). En course, un raccourci n'est pris que si le compteur de tours le compte (`lap_gain`).
- **Camion et tremplins** : il prend ceux que `truck_takes` accepte (centrés sur son trajet, dans son sens) ; saut dans `take_tremplin` (`truck/truck.rs`). Il passe à travers les autres. Essai : scénario `camionsaut` (`SIM_PASSAGER=1` : voiture sur le plateau).
- **Tremplin** (`world/tremplin.rs`) : modèle fabriqué par le code à la taille voulue. On roule sur UNE planche inclinée ; les blocs dessous (`ObstacleSegment.inside`) n'arrêtent que par les côtés et l'arrière, sinon ils font un effet d'escalier.
- **Booster au sol** (`world/boost_pad.rs`) : une plaque collée au terrain, sans collision ; effet dans `drive_one` (même boost que l'objet). Flèches et halo : `assets/shaders/booster.wgsl`. Au passage d'une voiture dans le bon sens, le halo grandit et la suit (`flare_boost_pads`) : calculé chez chacun, rien en réseau. Le sol ne se creuse pas dessous (`Terrain::dig`). Pour poser quelque chose par terre, `Ground::fixed_height` (plaque comprise) ; `bare_height` sans elle.
- **Mémoire vidéo** (`fx/mesh_memory.rs`) : Bevy 0.15 ne libère pas l'ancienne place d'un maillage modifié (sol, bosses, volutes) ; on le fait à sa place. À revoir au changement de version de Bevy.
- **Bords de piste** (`world/border.rs`) : muret continu, 8 morceaux par brique, qui suit le relief ; ses fondations descendent toujours plus bas que le plus profond cratère (`wall_depth`). L'herbe (`grass_mesh`) est découpée sous le milieu du muret : il n'y en a pas sous la piste. Les collisions des murs sont calculées à part (`wall_contact`).
- **Sol** : la matière est dans `world/surface.rs` et `assets/shaders/sol.wgsl`. Tout maillage du sol doit fournir UV_0 (asphalte, terre) et UV_1 (boue, usure).
- **Ornières** (`world/terrain.rs`) : `Terrain::dirty` marque les colonnes à recalculer (un bit par colonne), et `refresh_chunk_mesh` ne refait que celles-là ; un test vérifie que le maillage est le même qu'en refaisant tout. Une nouvelle donnée de sommet s'écrit dans `fill_column`.
- **Ciels** : un ciel est un PNG de 6 faces empilées, 1280 × 7680. La lumière associée est dans `world/sky.rs`.
- **Objet fumée** (`fx/smoke_field.rs` : calcul ; `fx/smoke_render.rs` et `assets/shaders/fumigene.wgsl` : affichage ; réglages `FUMI_...`) : vraie fumée en voxels, 60 pas par seconde. Seuls les paquets de 8 x 8 x 8 cases enfumés existent. Une case trop pleine déborde ; `home` est la forme que le nuage retrouve après un trou. Rien en réseau sauf `STATE_SMOKE_FLAG`. Un nuage épais (`veil`) s'efface devant sa voiture, une fumée légère s'éclaircit. Dessinée en une passe après les objets transparents : un effet transparent placé DEVANT le nuage est donc caché par lui. Pas de fumée dans le reflet de la vitrine. Les PNJ ne visent pas à travers (`Perception::hidden`).
- **Pinceau de piste** (`editor/strokes.rs`, `world/paint.rs`) : un `TrackBrush` est un rond, un trait (`to`, `radius_to`) ou un cercle (`ring`) ; `zone` donne la couleur, `tint` ne change qu'elle. L'aimant (`find_snap`) prolonge un trait : même direction (arc), même largeur, puis passage en douceur. `smooth` : coins rentrants arrondis (`round_corners`, `paint_round`) ; absent des anciens circuits, qui ne changent pas. La zone et le sol d'un point se demandent à `zone_xy` et `soil_mix_xy` (ou `zone_at_point`, `soil_mix_at`), jamais à `zone_kind(u)` seul.
- **Déployables** (onglet de l'éditeur) : poignées de taille et de rotation des tremplins, boosters et stations dans `box_handles` et `pull_handle` (`editor/canvas.rs`).
- **Fumées** (`fx/smoke.rs`) : toute source appelle `SmokeMaker::puff(SmokeKind::...)` ; l'option graphique « Fumées » choisit : volumes (voxels de `smoke_field.rs`, par défaut), images (volutes, qualité basse) ou boules (les toutes premières). Nouvelle fumée : une ligne dans `SmokeKind`, une dans `look`, ses réglages. Rien en réseau : chacun les calcule d'après ce qu'il voit ; la teinte du moteur (tiers de `SMOKE_HP`) passe dans l'état de la voiture (`STATUS_SMOKING` + 0,25 par teinte).
- **Volutes** (`fx/volutes.rs`, `assets/shaders/volutes.wgsl`) : images animées calculées d'avance par `outils/fumees.rs` (planches `assets/textures/volutes_*.png`, 64 images). Planches et shader sont mis dans le programme : recompiler après un changement. Le maillage n'est jamais caché, pour que la carte graphique prépare les flammes dès le menu. 4 explosions et 3 flammes de pot, tirées au sort. Nouvel effet : créer un composant `Volute`, tout est dessiné en un seul maillage. En mode volumes, l'explosion n'affiche que son feu ; sa fumée est un `BoomCloud`. `VOLUTE_STYLE` : 1 réaliste, 2 voxel (choix de l'auteur).
- **Pot d'échappement** (`vehicle/exhaust.rs`) : pièce `PartKind::Echappement` fabriquée par le code, hors de `PartKind::ALL` (les pièces à modèle GLB) ; place dans le champ `exhaust` du fichier de la voiture, sinon d'après le gabarit. Les dégâts tiennent maintenant sur 9 bits (`DMG_...`, u16).
- **Modèles en voxels faits par le code** : `content/voxels.rs` (`voxels_mesh`, `tube`) ; roquettes, pots, cheminées du camion (`truck/stacks.rs`, avec leur collision).
- **Mine** (`items/mine_model.rs`) : modèle en voxels d'après son icône ; le bouton est un maillage à part, qui clignote. Sa taille ne change pas le déclenchement (`MINE_TRIGGER_RADIUS`).
- **HUD de course** (`ui/race_hud.rs`, style « Rétro arcade ») : dessiné avec egui par le crayon de `ui/pen.rs`, aux mesures de la maquette (1920 × 1080), accroché aux bords de l'écran. Réglages « HUD ». Gas et Gold : valeurs fixes, sans effet. Voxels : 100 % = `VOXEL_BAG_MAX`. Les autres voitures ne sont sur la carte que si on les voit à l'écran ; initiales seulement si deux voitures ont la même couleur. PV et vies des rivaux : `Scoreboard`. `ui/hud.rs` n'est plus que le texte d'infos (touche ²).
- **Mini-carte** : image calculée une fois par circuit d'après `TrackLayout::map_point` ; routes ajoutées ou effacées au pinceau comprises.
- **Modes en équipe** (`src/teams`) : règles `buts` et `chariot` (`WinRule`), équipes et partie dans `TeamGame`. `ball.rs` (balle), `convoy.rs` (camion poussé), `marks.rs` (flèches, balle au-dessus du porteur), `ui/team_hud.rs`. Vies infinies. `ItemKind::Ball` n'est dans le sac que chez le porteur. Toute explosion à portée fait perdre la balle, même sous bouclier ; une attaque au boost subie aussi, sauf sous bouclier (`net.knocks`, demande n° 5 à l'hôte). Chariot : les deux équipes dessus = arrêt ; abandonné sur une bosse où l'on ne peut pas monter, le camion roule seul jusqu'au plat (`can_climb`, `CONVOY_CREEP`). PNJ : `think_team` (`ai/brain.rs`) ; ils n'attaquent jamais leur équipe (`foe_of`).
- **Allure d'une voiture** (`vehicle/look.rs`, `CarLook`) : couleur de la caisse, de 8 pièces (`PAINTED_PARTS`), vitres teintées ou pleines, chapeau. Dix couleurs `GARAGE_...` (F1). On repeint les couleurs de sommets des maillages, copies gardées dans `PaintedMeshes` : seule la teinte de `paint` (fichier de la voiture) change, une peinture neutre (police) est reconnue à sa clarté. La couleur d'une voiture se demande à `look.paint(modèle, place)`. En réseau : `PackedLook` (11 octets) dans le salon ; nouvelle pièce ou option : l'allonger et augmenter `NET_PROTOCOL`.
- **Chapeaux** (`vehicle/hats.rs`) : voxels faits par le code, sans collision ; place dans le champ `hat` du fichier de la voiture, sinon milieu du toit. Nouveau chapeau : un nom à la FIN de `HATS`, une forme dans `hat_cells`.
- **Garage** (`ui/garage.rs`, `content/garage.rs`) : 6 places dans `saves/garage.json`. La 3D des menus est le « studio » (`world/booth.rs`), loin au-dessus du circuit ; les vignettes y sont photographiées par une caméra à part (`ThumbCamera`).
- **Voiture de police** : fichiers écrits par `outils/voiture_police.py` (il faut numpy : celui de Python dans Blender convient).
- **Multijoueur local** (`player/couch.rs`, salon `ui/couch.rs`) : `LocalPlay.seats` vide = pas de multijoueur local. Chaque joueur a ses touches (`LocalSeat.controls`), copiées de celles du jeu et oubliées ensuite ; les paramètres modifient celles de `editing()` par `edit_controls`. Le joueur 1 reste `LocalCar` ; les autres sont des `Guest`, recréés à chaque partie par `manage_bots`. Toutes ces voitures ont un `Seat(n)`. Commandes : `play.actions(&usual, n)`, jamais `Actions` directement en course. Une caméra par part d'écran (`PlayerView(n)`) ; ce que chacune suit est dans `Views`. Fin de partie : `local_result` (`game.rs`). Pas de mélange avec le réseau.
- **Caméras** : le jeu peut en avoir quatre. Chercher `With<PlayerView>` et boucler, jamais `get_single` sur `Camera3d`.
- **Icônes des objets** : grilles de lettres dans `outils/icones_objets.py`, qui écrit `assets/textures/objets/*.png`. Elles sont mises dans le programme (`ITEM_FILES`, `race_hud.rs`) : recompiler après un changement. Nouvel objet : une grille, puis une ligne dans `ITEM_FILES` et dans `item_look`.
- **Arbitre et manches** (`teams/mod.rs`) : `run_team_game` arbitre tous les modes `refereed()`, chez l'hôte seulement. `Series` compte les manches (BO1 à BO7) ; à la manche suivante, la partie redémarre (`next_round`) mais les scores restent. `TeamGame.gauge` : la jauge de chacun (temps, essence), `out` : les éliminés, spectateurs. Classement en direct : `draw_ranking` (`ui/team_hud.rs`). Sans joueur humain en course, la manche s'arrête après `ROUND_SKIP`.
- **Maître du camion, patate chaude, baril** (`teams/mod.rs`, `potato.rs`, `barrel.rs` ; sons et effets dans `show.rs`), seul ou en équipes (`by_team`). Le baril se porte et se vole comme la balle ; sans station utilisable sur le circuit, on fait le plein sur le plateau du camion. Seul le porteur fait le plein, et il ne consomme rien. Accélérer seul consomme, sauf `BARREL_IDLE`.
- **Fléau** (`items/flail.rs`, réglages « Objet : fléau ») : la boule ne tire jamais sur la voiture (règle 1) ; son poids ne compte que dans les chocs. Le PC de la voiture calcule sa boule (`TAG_FLAIL`) ; les dégâts sont décidés par le PC de la voiture touchée. Lâcher : `Action::Detach`, ou tout seul après `FLAIL_TOW_TIME` (7 s).
- **Décors 3D** (`world/scenery`) : ville, volcan, lune, grenier, Colisée, lagon, champ de bataille, choisis par le ciel. Sans collision ni effet sur la conduite. L'option graphique « Décor 3D » (absente en qualité basse) ne garde que le sol. Grenier : le jour vient des deux vélux, de la fenêtre ronde et de la porte (`daylight`, `ATTIC_DAYLIGHT`) ; soleil et ambiance y sont baissés (`apply_lighting`), ampoules éteintes (`ATTIC_BULB_LIGHT`). Lune : ville et pylônes au coin du terrain (`build_town`), terrain aplani dessous (`relief`), étoiles filantes (`Mover::Meteor`).
- **Colisée** (`scenery/colosseum.rs`, réglages « Colisée : ... ») : l'arène épouse n'importe quel circuit. `Ring` est l'enveloppe de la piste (stations et objets proches compris) écartée de `COLISEE_GAP`, découpée en travées ; tout se pose avec `ring.spot(place, recul, hauteur)`. Deux portes aux bouts, loge de l'empereur, spina au plus grand vide. Foule et tissus : un seul matériau, tout le mouvement est dans `assets/shaders/foule.wgsl` (couleur.a = 1 : spectateur, 0 : tissu). `update_crowd` lui donne voitures et événements (explosions, chocs, voitures détruites), et joue les cris ; rien en réseau. Une voiture en élimine une autre (`Scoreboard::car_kills`) : ola complète depuis l'épave, cris qui montent (`Roar`) et musique baissée d'autant (`ambience_audio`). Essai : `BANC_HUD=1` (élimination à 4 s) et `BANC_FOULE=1` (écrit les volumes, et l'état de la bataille ; `BANC_JOUEUR=1` pour qu'ils ne soient pas à zéro). Muret aux couleurs du décor : `theme_wall`.
- **Lagon** (`scenery/lagoon.rs`, réglages « Lagon : ... ») : le circuit est un banc de sable dans une eau turquoise. Toute l'eau (vagues, écume, reflets, barrière de corail, hauts-fonds des îlots) est dans `assets/shaders/lagon.wgsl` ; elle est transparente au bord et dessinée avant les autres effets transparents (`depth_bias`). Plage : `beach`, d'après `from_track` (et non `edge_distance`, qui ignore les routes du pinceau dès qu'on s'en éloigne). Grande île en face du soleil (`island_center`), bungalows (`pier`), îlots (`islands`), voiliers à `SAILING` m. Mouvements : `Mover::Sway`, `Float`, `Sail`, `Glide`, `Leap`. Mer et mouettes : `sea_noise`. Sans le décor 3D, l'eau et la plage restent.
- **Champ de bataille** (`scenery/war.rs`, ciel « Post-apocalyptique », réglages « Guerre : ... ») : ruines, chars et hélicoptères. `battle` calcule le combat chez chacun (rien en réseau) ; jamais d'explosion à moins de `SAFE` m des murets, et ses explosions n'envoient pas `BoomSound` (elles souffleraient les fumées de la course). La plupart des chars et hélicoptères sont sur des `fronts`, places dégagées dans la ville (`WAR_FRONTS`, `WAR_FRONT_FAR`) ; un char sur quatre et un hélicoptère sur cinq longent le circuit (`Route`). Un char neuf n'apparaît que hors de la vue des joueurs. Feux, colonnes de fumée et drapeaux : une image par effet dans `assets/shaders/guerre.wgsl`. Brume dorée : `DistanceFog` posé sur les caméras (`war_haze`) ; plus dense, elle cacherait les voitures au loin. Les feux qui éclairent la piste (`WAR_LIGHTS`) coûtent cher sur une petite carte graphique. Le drapeau n'est celui d'aucun pays. Sons : `front`, `helico`, `canon`.
- **Ciel du champ de bataille** (`scenery/war_sky.rs`, `assets/shaders/ciel_guerre.wgsl`) : flammes, fumées et fenêtres en feu de la ville peinte, brume à l'horizon, explosion géante (`SkyBlast`, `WAR_BIG_BLAST`) ; la carte `skies/apocalypse_feux.png` donne la distance de chaque pixel, pour que les tours de devant cachent le feu. Si ce ciel est redessiné (`ciels3d apo cube`), refaire la carte (`ciels3d apo feux`) et recopier la liste écrite dans `FIRES`. Duels d'avions : `dogfights`, jamais au-dessus de la piste. DCA (`scenery/war_flak.rs`, `WAR_FLAK...`) : un poste près du circuit, un à mi-distance, les autres sur des tours dans la ville ; elle vise l'avion le plus proche, sans jamais l'abattre. Son : `dca`.
- **Lave du ciel volcan** (`update_sky_lava`, `scenery/lava.rs`) : la carte `skies/volcan_lave.png` (faite par `ciels3d volcan lave`) dit où est la lave peinte ; `assets/shaders/ciel_lave.wgsl` l'anime par-dessus le panorama. Si le ciel volcan est redessiné, refaire la carte.
- **Musiques de course** : composées par `outils/musiques.py` (Python de Blender), en boucle ; volume `RACE_MUSIC`. Bruits de la foule et trompes : même fichier. Ciels lune, grenier, Colisée et lagon : `outils/ciels_simples.rs`.
- **Délais réseau** : un joueur muet n'est exclu qu'après 15 s (`PEER_TIMEOUT`), car un PC lent peut se figer en chargeant le circuit.
- **Boue des rampes** (`truck/splash.rs`, réglages « Boue des rampes du camion ») : cache les planches qui s'enfoncent dans les sillons, surtout dès le 2e tour. Des mottes ; `RAMP_MUD_AMOUNT` 0 : aucune. Couleur du sol de la zone rouge ; rien en réseau. Sur le sol dur (zone neutre), gerbes d'étincelles au hasard (`ramp_scrapes`, `RAMP_SCRAPE_...`), camion invisible ou non.
- **Camion invisible** (événement `Invisible`, `hide_truck`) : seul le modèle est caché, et le camion sur la mini-carte ; bruits, fumées, boue, étincelles et collisions restent. Les PNJ savent toujours où il est. Nouvel événement : à la FIN de `TruckEventKind::ALL`, puis `enabled`, `duration`, `label`, `KEYS` (raccourcis d'essai) et `NET_PROTOCOL`.
- **Tirage des événements** (`TruckEvent::draw`) : un sac mélangé au vrai hasard, chacun sort une fois avant de revenir, jamais deux fois de suite. Le sac continue d'une manche à l'autre. L'hôte tire, les autres suivent.
- **Événement spécial ×2** (`truck/plough.rs`, réglages `DOUBLE_...`, `PLOUGH_...`) : une minute à double vitesse, annonce « SPECIAL EVENT » (`draw_special`). TOUTE récompense gagnée en tenant sur le camion se multiplie par `TruckEvent::reward()` : à faire aussi pour les prochaines (au chariot, la double vitesse suffit). La lame est un vrai bloc devant la cabine, qui suit le relief ; un choc franc envoie la voiture par-dessus le camion (`plough_cars` guide son vol), -15 PV, décidé par le PC de la voiture.
- **Événement essence** (`truck/pump.rs`, réglages `PUMP_...`) : l'hôte choisit l'arrêt et le côté (`choose_stop`), envoyés dans `TAG_NEWS` ; tout le reste s'en déduit. La borne est un obstacle `passing`, remis à chaque image en fin de liste ; les PNJ l'évitent comme une mine.
- **Klaxon du camion** : volume et bruits d'événement dans « Événements du camion » ; les cheminées crachent selon le volume du fichier son lui-même (`horn_smokes`, `TruckEvent::horn`).
- **Images générées** : `outils/ciels.c` (jour, couchant, nuit), `outils/ciels3d.c` (apocalypse, volcan, alien) et `outils/sols.c` dessinent les ciels et les textures du sol. `outils/voxlord_to_car.py` convertit une voiture voxel (GLB + JSON) pour le jeu.
- **Android** (`android/`, `config/mobile.rs`, `player/touch.rs`) : le même code que sur PC, compilé en bibliothèque par un projet à part (`android/Cargo.toml` pointe sur `src/main.rs`) ; une dépendance ajoutée au jeu s'ajoute aussi là. Outils dans `D:/AndroidOutils` (SDK, NDK, Gradle ; `ANDROID_OUTILS` pour changer). Voitures, modes, circuits et configs (ceux connus de git) voyagent dans `contenu.json` et sont recopiés sur le téléphone au premier lancement ; le reste est lu par Bevy dans l'app. Écran compté comme 720 points de haut (`fit_screen`), qualité basse par défaut. Les boutons tactiles se présentent comme une manette ; essai sur PC : `BANC_TACTILE=1` (`BANC_CLICS` : des doigts), fenêtre 1600 × 720. Bevy ne lit pas les vraies manettes sur Android. Pour la vitesse : image de 720 points de haut agrandie par le téléphone (`HAUTEUR`, `MainActivity.java`, qui remet aussi les doigts à l'échelle), et trois réglages différents sur Android seulement : `SOIL_LIGHT` (sol simplifié : fonction `simple` de `sol.wgsl`, à garder ressemblante à `fragment`), `TERRAIN_PER_FRAME`, `FUMI_CELL_MIN`. Aucun ne touche à la conduite.
- **Plein écran** : par défaut, sans bordure (`Graphics::fullscreen`, page Graphismes) ; le banc reste en fenêtre.
- **Menus** : ils doivent tenir en 1280 × 720 ; la page Graphismes est presque pleine.

## Points ouverts

- À vérifier sur une vraie carte graphique : fluidité du parallax et des phares.
- Manettes PlayStation lues directement : Bluetooth et PS4 non essayés en vrai (vibrations comprises).
- Multijoueur local : essayé par l'auteur avec deux vraies manettes ; à 3 et 4, seulement avec de fausses. Allure des voitures en réseau : non essayée entre deux PC.
- Non testés : phares des autres joueurs en réseau, bouton « Phares » à la manette.
- Android : première version, à essayer sur le téléphone de l'auteur (Redmi Note 10S) ; ni clavier à l'écran (pseudo, chat, adresse), ni manette.
- Jeu en ligne : essayé entre deux jeux du même PC, pas encore entre deux maisons ni par Tailscale.
- Foot, chariot, Maître du camion, patate et baril se jouent en équipes. En ligne, 2 PNJ au plus (`MAX_NET_BOTS`). Au chariot, une partie entre PNJ est lente : ils ratent souvent la montée.
- Le camion n'évite ni une station sur la piste d'origine, ni un tremplin mal placé, ni une partie de piste effacée : déplacer son trajet dans l'éditeur.
- Baril : qui ne roule pas ne consomme rien, une manche peut donc traîner (`BARREL_IDLE`).
- Clic droit : tourne la caméra ET lâche le fléau.
- Les phares ne suivent pas les déformations de la carrosserie.
- La caméra montre peu de ciel : la relever est une option.
- Plus tard : anti-triche, générateur de voitures, couleur des phares par joueur (`HeadlightColors` est prêt).
