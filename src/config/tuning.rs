//! Tous les réglages du jeu (physique, piste, camion, objets, réseau...).

use crate::*;

// ───────────────────────────── Réglages ─────────────────────────────

pub(crate) const PORT: u16 = 34254;
pub(crate) const INNER_R: f32 = 30.0; // rayon intérieur de la piste
pub(crate) const OUTER_R: f32 = 50.0; // rayon extérieur de la piste

pub(crate) const MAX_SPEED: f32 = 38.0; // m/s (~137 km/h)
pub(crate) const ACCEL: f32 = 22.0;
pub(crate) const BRAKE: f32 = 40.0;
pub(crate) const DRAG: f32 = 6.0;

pub(crate) const SEND_HZ: f32 = 30.0;
pub(crate) const TIMEOUT: Duration = Duration::from_secs(4);

// Frein à main : les roues arrière se bloquent et perdent beaucoup
// d'adhérence latérale, d'où le dérapage
pub(crate) const HANDBRAKE_REAR_GRIP: f32 = 0.35;

// Zones de la piste : ramassage (vert, [0, PI/2)), neutre (non peinte,
// [PI/2, PI)), utilisation (rouge, [PI, TAU))
#[allow(dead_code)]
pub(crate) const ZONE_PICKUP_START: f32 = 0.0;
pub(crate) const ZONE_PICKUP_END: f32 = FRAC_PI_2;
pub(crate) const ZONE_USE_START: f32 = PI;
#[allow(dead_code)]
pub(crate) const ZONE_USE_END: f32 = TAU;

// Booster (champignon)
pub(crate) const BOOST_DURATION: f32 = 2.0;
pub(crate) const BOOST_SPEED: f32 = 54.0;
pub(crate) const BOOST_ACCEL: f32 = 70.0;

// Flaque d'huile
pub(crate) const OIL_RADIUS: f32 = 2.4;
pub(crate) const OIL_MAX_SPEED: f32 = 9.0;
pub(crate) const OIL_LIFETIME: Duration = Duration::from_secs(20);
pub(crate) const ITEM_DROP_BEHIND: f32 = 3.0;

// Roquette
pub(crate) const ROCKET_SPEED: f32 = 85.0; // plus rapide qu'une voiture, même sous booster
pub(crate) const ROCKET_LIFETIME: Duration = Duration::from_secs(4);
pub(crate) const ROCKET_RADIUS: f32 = 2.0;
pub(crate) const ITEM_FIRE_AHEAD: f32 = 3.0;
pub(crate) const STUN_DURATION: f32 = 1.3;
/// Rayon de l'explosion : tout véhicule dedans prend les dégâts de la roquette
pub(crate) const BLAST_RADIUS: f32 = 3.0;
pub(crate) const CRATER_RADIUS: f32 = 1.8;
pub(crate) const CRATER_DEPTH: f32 = 0.5;
pub(crate) const CRATER_MAX_DEPTH: f32 = 0.8;

// Points de vie, dégâts, mort et réapparition
pub(crate) const MAX_HP: i32 = 100;
pub(crate) const ROCKET_DAMAGE: i32 = 30;
pub(crate) const BIG_IMPACT_DAMAGE: i32 = 10;
pub(crate) const SMALL_IMPACT_DAMAGE: i32 = 5;
/// Vitesse d'impact (perpendiculaire à l'obstacle, en m/s) d'un gros / petit choc
pub(crate) const BIG_IMPACT_SPEED: f32 = 12.0;
pub(crate) const SMALL_IMPACT_SPEED: f32 = 3.5;
/// Délai minimal entre deux dégâts de collision (sinon un frottement contre
/// un mur retirerait des points à chaque image)
pub(crate) const COLLISION_COOLDOWN: f32 = 0.5;
pub(crate) const RESPAWN_DELAY: f32 = 5.0; // temps immobilisé avant de réapparaître
pub(crate) const START_LIVES: u8 = 3;
pub(crate) const IMMUNITY_DURATION: f32 = 5.0;
/// État d'une voiture, transmis sur le réseau (4e valeur de `CarState`)
pub(crate) const STATUS_OK: f32 = 0.0;
pub(crate) const STATUS_IMMUNE: f32 = 1.0;
pub(crate) const STATUS_DEAD: f32 = 2.0;

// Relief de la piste : une bosse à la fin de la zone verte, un creux au
// milieu de la zone rouge. Les deux prennent toute la largeur de la piste
// (la hauteur ne dépend que de l'angle, pas du rayon).
pub(crate) const BUMP_CENTER: f32 = FRAC_PI_2; // fin de la zone verte
pub(crate) const BUMP_WIDTH: f32 = 0.30; // ~17° d'arc : un peu plus raide
pub(crate) const BUMP_HEIGHT: f32 = 2.3;
pub(crate) const DIP_CENTER: f32 = 1.5 * PI; // milieu de la zone rouge ([PI, TAU))
pub(crate) const DIP_WIDTH: f32 = 0.55; // ~31° d'arc
pub(crate) const DIP_DEPTH: f32 = 1.9;

// ── Physique 3D de la voiture : un corps rigide (masse 1) ──
// Il a une position, une rotation complète (quaternion), une vitesse et une
// vitesse de rotation. Les forces viennent de la gravité, des 4 roues
// (ressort de suspension + adhérence des pneus) et de la caisse elle-même
// quand elle touche le sol (sur le toit, sur le flanc...). Rien n'est
// "scripté" : sauts, tonneaux et retournements en découlent.
/// Gravité forte (≈ 2,6 fois la vraie) : les véhicules paraissent plus
/// lourds, décollent moins haut et retombent plus vite
pub(crate) const GRAVITY: f32 = 26.0;
/// Appui vers le sol proportionnel au carré de la vitesse, tant que la
/// voiture est sur ses roues (comme l'aileron d'une voiture de course) :
/// elle colle mieux à la route sur les bosses et dans les creux
pub(crate) const DOWNFORCE: f32 = 0.02;
/// Gravité supplémentaire tant qu'aucune roue ne touche le sol : la
/// voiture retombe nettement plus vite après un saut
pub(crate) const AIR_EXTRA_GRAVITY: f32 = 20.0;
/// Vitesse verticale maximale (m/s) au moment où la voiture quitte le sol :
/// en montant la bosse à pleine vitesse, la voiture prend sinon une vitesse
/// verticale énorme (≈ 20 m/s) et s'envole à une dizaine de mètres
pub(crate) const MAX_TAKEOFF_VY: f32 = 6.0;
/// Vitesse de bascule avant/arrière (tangage, rad/s) maximale au décollage :
/// sur le sommet de la bosse, les roues avant quittent le sol avant les
/// roues arrière, qui poussent encore et font plonger le nez
pub(crate) const MAX_TAKEOFF_PITCH_RATE: f32 = 0.8;
/// En l'air, rappel du tangage vers l'horizontale et amortissement : la
/// voiture arrive à plat au lieu de piquer du nez et de passer par-dessus
/// son avant. Le roulis reste libre (les tonneaux restent possibles).
pub(crate) const AIR_PITCH_LEVEL: f32 = 5.0;
pub(crate) const AIR_PITCH_DAMP: f32 = 1.5;
pub(crate) const PHYS_SUBSTEPS: usize = 12; // petits pas de calcul par image (stabilité, et rien ne passe à travers à haute vitesse)
/// Hauteur du centre de gravité au-dessus du bas des roues (bas : plus stable)
pub(crate) const COM_Y: f32 = 0.55;
/// Inertie (masse 1) autour des axes x (tangage), y (lacet), z (roulis)
pub(crate) const INERTIA: Vec3 = Vec3::new(1.4, 1.6, 0.45);
pub(crate) const ANG_DAMP: f32 = 0.4; // léger frein sur les rotations
// Suspension, par roue
// (raideur augmentée avec la gravité, pour garder le même affaissement au repos)
pub(crate) const WHEEL_K: f32 = 87.0;
pub(crate) const WHEEL_C: f32 = 7.5;
pub(crate) const WHEEL_BUMP_STOP: f32 = 0.4; // compression au-delà de laquelle la butée durcit tout
// Pneus : adhérence latérale (volontairement "arcade", bien plus forte que
// la réalité, pour tourner aussi vivement qu'avant), adhérence longitudinale,
// raideur latérale
pub(crate) const MU_LAT_BASE: f32 = 2.4;
pub(crate) const MU_LAT_PER_SPEED: f32 = 0.0;
pub(crate) const MU_LONG: f32 = 1.7;
pub(crate) const TIRE_LAT_STIFF: f32 = 20.0;
/// Les forces latérales des pneus sont appliquées plus haut que le sol, vers
/// le centre de gravité (0 = au sol, 1 = au centre de gravité). Plus c'est
/// haut, moins les virages font basculer la voiture.
pub(crate) const LAT_FORCE_RAISE: f32 = 0.7;
/// Aide au braquage : vitesse de rotation visée (rad/s) à pleine direction,
/// et force avec laquelle on la rejoint quand les roues touchent le sol
pub(crate) const STEER_RATE: f32 = 2.2;
pub(crate) const YAW_ASSIST: f32 = 5.0;
/// Rappel vers l'horizontale (et amortissement du roulis/tangage) tant que
/// la voiture est sur ses roues : évite qu'elle se couche dans les virages.
/// Une fois en l'air ou sur le flanc, plus aucune aide : elle peut rouler.
pub(crate) const UPRIGHT_K: f32 = 6.0;
pub(crate) const UPRIGHT_DAMP: f32 = 2.0;
/// Choc violent contre un mur, une voiture, le camion : au-delà de cette
/// vitesse d'impact, la voiture est déséquilibrée et peut partir en tonneau.
pub(crate) const TRIP_SPEED: f32 = 16.0;
// Caisse au contact du sol
pub(crate) const BODY_K: f32 = 450.0;
pub(crate) const BODY_C: f32 = 16.0;
pub(crate) const BODY_MU: f32 = 0.4; // moins d'accroche du pare-chocs : moins de "soleils" à l'atterrissage
/// Temps sans aucune roue au sol (en touchant le sol avec la caisse) au-delà
/// duquel la voiture est considérée comme retournée
pub(crate) const FLIP_DELAY: f32 = 0.6;
pub(crate) const FLIP_IMMUNITY: f32 = 3.0;

// Suspension visuelle par roue : chaque roue de la voiture du joueur local
// échantillonne le relief à SA propre position (et pas seulement au centre
// de la voiture) et la suit avec son propre petit ressort amorti - c'est
// purement visuel, la physique de la voiture reste gérée par le ressort
// unique du châssis vu plus haut.
pub(crate) const WHEEL_RADIUS: f32 = 0.55; // la voiture est plus haute sur roues qu'avant (0.4 -> 0.55)
pub(crate) const WHEEL_SPRING_K: f32 = 520.0; // plus raide : roues plus "fermes"
pub(crate) const WHEEL_SPRING_DAMP: f32 = 32.0;
/// Garde au sol voulue entre le bas de caisse et la route, voiture à l'arrêt.
pub(crate) const CAR_CLEARANCE: f32 = 0.4; // environ le double d'avant
// Camion : grosses roues avec leur propre suspension
pub(crate) const TRUCK_WHEEL_R: f32 = 0.6; // rayon des roues du modèle voxel
pub(crate) const TRUCK_WHEEL_K: f32 = 300.0;
pub(crate) const TRUCK_WHEEL_DAMP: f32 = 26.0;
pub(crate) const TRUCK_WHEEL_TRAVEL: f32 = 0.4;
pub(crate) const WHEEL_TRAVEL_MIN: f32 = -0.45;
pub(crate) const WHEEL_TRAVEL_MAX: f32 = 0.2;

// Traces de pneus : à l'atterrissage d'un saut, et en continu pendant un dérapage
pub(crate) const SKID_INTERVAL: f32 = 0.06; // temps entre deux traces pendant un dérapage prolongé
pub(crate) const SKID_LIFETIME: Duration = Duration::from_secs(10);
/// Vitesses (m/s) au-delà desquelles les pneus laissent des traces : frein à
/// main, frein normal, et glissade latérale (dérapage)
pub(crate) const SKID_HANDBRAKE_SPEED: f32 = 9.0;
pub(crate) const SKID_BRAKE_SPEED: f32 = 16.0;
pub(crate) const SKID_SLIP_SPEED: f32 = 8.0;

// ───────────────────────── Terrain déformable (grille de hauteurs) ─────────────────────────
//
// La piste est un vrai maillage continu : une grille de points en coordonnées
// polaires (NA colonnes autour de l'anneau × NR rangées du bord intérieur au
// bord extérieur), avec une hauteur par point. On y range la bosse, le
// creux, de petites irrégularités, et les ornières creusées par les roues.
// La physique lit exactement ces mêmes hauteurs (interpolation bilinéaire),
// donc ce qu'on voit est ce que les roues sentent.
//
// Le maillage est découpé en morceaux (chunks) le long de l'anneau : quand
// on creuse quelque part, seuls les morceaux touchés sont reconstruits.

pub(crate) const TERRAIN_NA: usize = 960; // points autour de l'anneau (≈ 26 cm au rayon moyen)
pub(crate) const TERRAIN_NR: usize = 81; // points en travers de la piste (25 cm)
pub(crate) const TERRAIN_CHUNK: usize = 40; // colonnes par morceau de maillage
pub(crate) const TERRAIN_CHUNKS: usize = TERRAIN_NA / TERRAIN_CHUNK;
// Ornières : profondeur creusée par mètre parcouru, bonus quand ça glisse
// (dérapage), rayon d'action d'un pneu, profondeur max sous le sol d'origine.
pub(crate) const RUT_PER_METER: f32 = 0.045;
pub(crate) const RUT_SLIP_BONUS: f32 = 0.12;
pub(crate) const RUT_RADIUS: f32 = 0.32;
pub(crate) const RUT_MAX_DEPTH: f32 = 0.09;
pub(crate) const RUT_WEAR: f32 = 8.0; // vitesse à laquelle le sol "salit" (couleur boue)

/// Positions (x, z locaux) des 4 roues d'une voiture : avant-gauche,
/// avant-droite, arrière-gauche, arrière-droite (z local négatif = avant).
pub(crate) const CAR_WHEELS: [(f32, f32); 4] = [(-0.95, -1.2), (0.95, -1.2), (-0.95, 1.2), (0.95, 1.2)];


// ───────────────────────── Camion-PNJ avec rampe ─────────────────────────
// Il suit en continu le centre de la piste (rayon moyen), à vitesse
// constante : sa position tourne donc avec le temps, d'où le composant
// `Truck` (son angle courant) et le système `update_truck` plus bas, qui
// avancent cet angle et replacent à la fois le maillage ET l'entrée
// correspondante dans `Obstacles` (utilisée pour la physique).
pub(crate) const TRUCK_RADIUS: f32 = (INNER_R + OUTER_R) / 2.0; // suit le centre de la piste
pub(crate) const TRUCK_START_ANGLE: f32 = 1.9; // position de départ, peu importe laquelle
pub(crate) const TRUCK_SPEED: f32 = 15.0; // m/s, vitesse de croisière du PNJ
pub(crate) const TRUCK_RAMP_LEN: f32 = 4.0;
pub(crate) const TRUCK_BED_LEN: f32 = 5.0;
pub(crate) const TRUCK_CAB_LEN: f32 = 2.4;
pub(crate) const TRUCK_HALF_WIDTH: f32 = 1.5; // deux fois moins large qu'avant
pub(crate) const TRUCK_CAB_HEIGHT: f32 = 1.8;
pub(crate) const TRUCK_BED_HEIGHT: f32 = TRUCK_CAB_HEIGHT / 2.0; // le haut du plateau monte jusqu'à mi-hauteur de la cabine
pub(crate) const TRUCK_BED_BOTTOM: f32 = 0.24; // la base du plateau reste proche du sol, comme avant
// Les deux rampes : de simples planches, chacune articulée à l'arrière du
// plateau autour d'un axe horizontal (x local), libres de pivoter.
// Même longueur que l'ancienne rampe, et assez larges pour les pneus.
pub(crate) const RAMP_STRIP_LEN: f32 = 4.05; // longueur des planches du modèle voxel
/// Largeur des planches : celle du modèle voxel (0,75 m) + 15 %
pub(crate) const RAMP_STRIP_W: f32 = 0.75 * RAMP_WIDTH_SCALE;
pub(crate) const RAMP_WIDTH_SCALE: f32 = 1.15;
/// Épaisseur des planches pour la physique (un peu plus que l'affichage,
/// pour qu'aucun point de voiture ne passe au travers entre deux calculs)
pub(crate) const RAMP_PHYS_THICK: f32 = 0.25;
pub(crate) const RAMP_STRIP_X: f32 = 0.95; // centrées sous les roues des voitures
/// Angle de repos initial (vers le bas, par rapport au plateau)
pub(crate) const RAMP_REST_ANGLE: f32 = 0.22;
pub(crate) const RAMP_DAMP: f32 = 1.2;

pub(crate) const TAG_HELLO: u8 = 0; // client -> hôte : "je veux jouer"
pub(crate) const TAG_WELCOME: u8 = 1; // hôte -> client : "tu es le joueur n°X"
pub(crate) const TAG_STATE: u8 = 2; // client -> hôte : mon état
pub(crate) const TAG_SNAPSHOT: u8 = 3; // hôte -> clients : l'état de tous les joueurs
pub(crate) const TAG_USE_ITEM: u8 = 4; // client -> hôte : "j'utilise mon objet"
pub(crate) const TAG_ITEMS: u8 = 5; // hôte -> clients : flaques d'huile + roquettes en jeu
pub(crate) const TAG_HIT: u8 = 6; // client -> hôte : "je viens d'être touché par cette roquette"
pub(crate) const TAG_BOOM: u8 = 7; // hôte -> clients : "une roquette vient d'exploser ici"

/// Angle de braquage maximal affiché pour les roues avant (≈ 26°)
pub(crate) const STEER_VIS_MAX: f32 = 0.45;

pub(crate) const VOXEL_CARS: [VoxelCarDef; 3] = [
    VoxelCarDef { file: "bolide", wheel_x: 0.825, wheel_y: 0.45, front_z: -1.2, rear_z: 1.35 },
    VoxelCarDef { file: "4x4", wheel_x: 0.9, wheel_y: 0.6, front_z: -1.2, rear_z: 1.35 },
    VoxelCarDef { file: "taxi", wheel_x: 0.75, wheel_y: 0.45, front_z: -0.9, rear_z: 1.05 },
];
pub(crate) const BODY_POINT_COUNT: usize = 18;
/// Mode de contact d'un point de la voiture avec un obstacle (camion),
/// décidé au moment où il y entre puis conservé tant qu'il y reste :
/// posé dessus, ou entré par une paroi.
pub(crate) const CONTACT_NONE: u8 = 0;
pub(crate) const CONTACT_TOP: u8 = 1;
pub(crate) const CONTACT_SIDE: u8 = 2;
/// entré par-dessous (une planche qui retombe sur la voiture) : c'est la
/// planche qui doit se soulever, pas la voiture qui doit être poussée
pub(crate) const CONTACT_BELOW: u8 = 3;

pub(crate) const CAR_MODEL_COUNT: u8 = 4;
pub(crate) const CAR_MODEL_NAMES: [&str; 4] = ["Origine", "Bolide", "4x4", "Taxi"];
pub(crate) const CAR_ICONS: [&str; 4] = [
    "icons/voiture_origine.png",
    "icons/voiture_bolide.png",
    "icons/voiture_4x4.png",
    "icons/voiture_taxi.png",
];

pub(crate) const MENU_BUTTON_BG: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
pub(crate) const MENU_BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.25);

pub(crate) const HP_GREEN: Color = Color::srgb(0.2, 0.85, 0.25);
pub(crate) const HP_RED: Color = Color::srgb(0.75, 0.1, 0.1);

// ───────────────────── Ajouts : donuts, étincelles, camion huilé ─────────────────────

/// Donuts (frein à main + accélérateur + direction, à basse vitesse) :
/// la voiture pivote autour de ses roues avant, les roues arrière patinent
pub(crate) const DONUT_MAX_SPEED: f32 = 9.0;
/// Vitesse de rotation visée pendant un donut (rad/s)
pub(crate) const DONUT_YAW_RATE: f32 = 3.2;
/// Force avec laquelle la voiture est amenée à cette rotation (× l'aide au braquage)
pub(crate) const DONUT_YAW_GAIN: f32 = 3.0;
/// Adhérence latérale restante des roues arrière pendant un donut
pub(crate) const DONUT_REAR_GRIP: f32 = 0.12;
/// Vitesse de rotation affichée des roues arrière qui patinent (m/s)
pub(crate) const DONUT_WHEEL_SPIN: f32 = 28.0;
/// Temps entre deux bouffées de fumée de pneus
pub(crate) const TIRE_SMOKE_INTERVAL: f32 = 0.07;

/// Une voiture commence à fumer sous ce nombre de points de vie (10 %)
pub(crate) const SMOKE_HP: i32 = MAX_HP / 10;
/// Moteur qui fume (peu de PV) : transmis aux autres joueurs comme un état
pub(crate) const STATUS_SMOKING: f32 = 3.0;

/// Étincelles : chocs contre le camion ou une autre voiture plus rapides que ça (m/s)
pub(crate) const SPARK_SPEED: f32 = 8.0;

/// Le camion qui roule sur une flaque d'huile patine pendant ce temps (s)...
pub(crate) const TRUCK_OIL_TIME: f32 = 2.5;
/// ... ralentit à cette fraction de sa vitesse...
pub(crate) const TRUCK_OIL_SPEED_FACTOR: f32 = 0.45;
/// ... et chasse de l'arrière de cet angle au plus (rad)
pub(crate) const TRUCK_OIL_WOBBLE: f32 = 0.22;

/// Frottement flanc contre flanc (voiture/voiture ou voiture/camion) : des
/// étincelles jaillissent au-delà de cette vitesse de glissement (m/s)
pub(crate) const SCRAPE_SPARK_SPEED: f32 = 2.5;

// ───────────────────── Collisions entre boîtes (voitures, camion, murs) ─────────────────────

/// Rebond d'un choc (0 = la voiture s'arrête net contre l'obstacle)
pub(crate) const CONTACT_RESTITUTION: f32 = 0.15;
/// Frottement au contact (carrosserie contre camion, mur, autre voiture)
pub(crate) const CONTACT_FRICTION: f32 = 0.35;
/// Frottement du bas de caisse qui frôle une rampe ou le plateau (très faible :
/// la voiture glisse dessus au lieu de buter comme contre une marche)
pub(crate) const CONTACT_GLIDE_FRICTION: f32 = 0.03;
/// Enfoncement toléré avant de ressortir la voiture (m)
pub(crate) const CONTACT_SLOP: f32 = 0.005;
/// Part de l'enfoncement corrigée à chaque pas de physique
pub(crate) const CONTACT_PUSH: f32 = 0.6;
/// Les murs de bordure : la carrosserie ne peut pas aller au-delà de ces rayons
pub(crate) const WALL_INNER: f32 = INNER_R + 0.05;
pub(crate) const WALL_OUTER: f32 = OUTER_R - 0.05;
/// Hauteur de marche qu'une roue franchit d'elle-même (fraction de son rayon) ;
/// au-delà, c'est un mur pour elle
pub(crate) const WHEEL_STEP: f32 = 0.5;
