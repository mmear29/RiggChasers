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
/// Après une flaque d'huile, toutes les voitures glissent encore ce temps-là
/// (comme le camion, `TRUCK_OIL_TIME`), l'arrière chassant de gauche à
/// droite de cet angle (rad, comme `TRUCK_OIL_WOBBLE`) à ce rythme (rad/s)
pub(crate) const OIL_EFFECT_TIME: f32 = 2.5;
pub(crate) const OIL_WOBBLE: f32 = 0.22;
pub(crate) const OIL_WOBBLE_FREQ: f32 = 5.5;
pub(crate) const ITEM_DROP_BEHIND: f32 = 3.0;

// Roquette
pub(crate) const ROCKET_SPEED: f32 = 85.0; // plus rapide qu'une voiture, même sous booster
pub(crate) const ROCKET_LIFETIME: Duration = Duration::from_secs(4);
pub(crate) const ROCKET_RADIUS: f32 = 2.0;
/// Hauteur de vol des roquettes au-dessus de la piste (elles suivent le
/// relief : bosse, creux)
pub(crate) const ROCKET_HOVER: f32 = 0.6;
/// Taille d'un voxel des roquettes (m) : 0,06 = taille des modèles Blender
/// (toute la roquette grandit ou rapetisse avec)
pub(crate) const ROCKET_VOXEL: f32 = 0.06;
/// La roquette fait un tour sur elle-même tous les tant de mètres
pub(crate) const ROCKET_ROLL_DISTANCE: f32 = 10.0;
/// À l'explosion, ses voxels volent en éclats (au plus ce nombre), retombent
/// sur la piste et disparaissent au bout de ce temps (s)
pub(crate) const ROCKET_BURST_CHIPS: usize = 90;
pub(crate) const ROCKET_CHIP_LIFETIME: f32 = 5.0;
/// Taille des éclats par rapport à un voxel de la roquette, et puissance de
/// leur projection (1 = souffle normal)
pub(crate) const ROCKET_CHIP_SIZE: f32 = 2.2;
pub(crate) const ROCKET_CHIP_POWER: f32 = 1.9;
/// Fine fumée blanche du propulseur : une bouffée tous les tant de mètres,
/// qui vit ce temps-là (s)
pub(crate) const ROCKET_SMOKE_SPACING: f32 = 0.35;
pub(crate) const ROCKET_SMOKE_LIFE: f32 = 0.9;
/// Voxels arrachés par une roquette, par point de vie perdu (30 PV → 18)
/// Atterrissage sur les roues ou le ventre (pas un tonneau) : la caisse qui
/// tape le sol ne fait plus de dégâts, mais la voiture perd jusqu'à cette
/// part de sa vitesse (choc très violent)
pub(crate) const LANDING_SLOWDOWN: f32 = 0.25;
/// ... tant qu'elle est à peu près à l'endroit au moment du choc
/// (composante verticale de son toit) : c'est son ventre qui touche le sol,
/// pas son flanc ni son toit
pub(crate) const LANDING_UPRIGHT: f32 = 0.7;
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
/// Option de test « Roquette test sur la bosse » : une roquette toutes les
/// N secondes, tirée du bord extérieur (à gauche quand on roule) vers le bord
/// intérieur, au sommet de la bosse
pub(crate) const TEST_ROCKET_INTERVAL: f32 = 10.0;
/// Sons des autres voitures : distance (m) à laquelle ils sont deux fois
/// moins forts que tout près du joueur
pub(crate) const VOICE_HALF_DIST: f32 = 14.0;
/// Nombre de briques des murs de bordure (rouges aux numéros pairs)
pub(crate) const WALL_SEGMENTS: usize = 96;
/// Réapparition : la voiture ne réapparaît pas là où le camion passe (sur
/// lui, ou dans les mètres qu'il va parcourir en ~3 s) ; sinon elle
/// réapparaît derrière lui, à cette distance de ses rampes
pub(crate) const RESPAWN_TRUCK_CLEAR: f32 = 45.0;
pub(crate) const RESPAWN_BEHIND_TRUCK: f32 = 10.0;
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
pub(crate) const IMMUNITY_DURATION: f32 = 3.0;
/// État d'une voiture, transmis sur le réseau (4e valeur de `CarState`)
pub(crate) const STATUS_OK: f32 = 0.0;
pub(crate) const STATUS_IMMUNE: f32 = 1.0;
pub(crate) const STATUS_DEAD: f32 = 2.0;
/// Plus aucune vie : éliminé de la partie
pub(crate) const STATUS_OUT: f32 = 4.0;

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
/// Sillon creusé sur place par les roues arrière qui patinent pendant le
/// donut : vitesse (m/s, avant mollesse du sol) et profondeur max (m)
pub(crate) const DONUT_DIG_PER_SEC: f32 = 0.06;
pub(crate) const DONUT_DIG_MAX: f32 = 0.16;
/// Fin de donut en gardant l'accélérateur : petit boost de cette durée (s)
/// au moment où l'on relâche le frein à main (le donut doit dater de moins
/// de `DONUT_EXIT_WINDOW` s). Sa puissance, entre l'accélération normale (0)
/// et celle du booster (1) ; les roues arrière patinent (adhérence en avant
/// multipliée par `DONUT_EXIT_GRIP`), fument et marquent le sol
pub(crate) const DONUT_EXIT_BOOST: f32 = 1.0;
pub(crate) const DONUT_EXIT_WINDOW: f32 = 0.3;
pub(crate) const DONUT_EXIT_POWER: f32 = 0.35;
pub(crate) const DONUT_EXIT_GRIP: f32 = 0.55;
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

// ───────────────────── Dégâts visibles et débris ─────────────────────

/// Profondeur d'une bosse pour un choc moyen (m), rayon de la zone cabossée
pub(crate) const DENT_DEPTH: f32 = 0.22;
pub(crate) const DENT_RADIUS: f32 = 0.7;
/// Enfoncement maximal de la carrosserie à un endroit (m)
pub(crate) const DENT_MAX: f32 = 0.5;
/// Les débris restent sur la route ce temps-là (s) — sauf les voxels qu'on
/// peut ramasser, qui restent jusqu'à la remise à neuf de leur voiture...
pub(crate) const DEBRIS_LIFETIME: f32 = 120.0;
/// ... et au plus ce nombre-là (les plus vieux disparaissent d'abord)
pub(crate) const DEBRIS_MAX: usize = 700;
/// Zone de jeu des voxels et débris : entre les murs (à cette marge près) et
/// jamais sous le sol ; celui qui en sort est ramené au point le plus proche
pub(crate) const PLAY_AREA_MARGIN: f32 = 0.2;
/// Un débris plus bas que ça au-dessus de la caisse du camion (m) est chassé
/// hors de son emprise (il ne se loge jamais sur le camion)
pub(crate) const TRUCK_DEBRIS_CLEAR_HEIGHT: f32 = 4.0;
/// Conduite d'une voiture très abîmée : perte d'accélération et de vitesse
/// de pointe (fraction, à 0 PV), adhérence perdue, et direction faussée
pub(crate) const WEAR_ACCEL_LOSS: f32 = 0.35;
pub(crate) const WEAR_SPEED_LOSS: f32 = 0.3;
pub(crate) const WEAR_GRIP_LOSS: f32 = 0.15;
pub(crate) const WEAR_PULL: f32 = 0.18;

/// Caméra : rotation (rad) par pixel de souris, clic droit maintenu
pub(crate) const CAMERA_ORBIT_SENSITIVITY: f32 = 0.006;

/// Taille d'un voxel des modèles (m)
pub(crate) const VOXEL_SIZE: f32 = 0.15;
/// Sous ces PV (strictement), le capot et les deux portes se détachent
pub(crate) const CAR_PANELS_HP: i32 = 40;
/// Capot et portes sur charnières : entrebâillement au repos d'une porte
/// très abîmée (radians ; un peu moins pour le capot), torsion maximale,
/// et coups directs (distance du choc à la pièce, dégâts ajoutés par coup)
pub(crate) const PANEL_REST_OPEN: f32 = 0.3;
pub(crate) const PANEL_TWIST: f32 = 0.1;
pub(crate) const PANEL_HIT_RADIUS: f32 = 1.4;
pub(crate) const PANEL_KNOCK_PER_HIT: f32 = 0.35;
/// Sous `CAR_PANELS_HP`, vitesse de choc minimale pour arracher la pièce du
/// côté touché (frontal : capot, côté gauche / droit : la porte)
pub(crate) const PANEL_DETACH_SPEED: f32 = 4.0;
/// Les bosses des chocs sont plus profondes sur le capot et les portes
pub(crate) const PANEL_DENT_GAIN: f32 = 1.6;
/// Tôle froissée : un pli ou une bosse de plus sur le capot et les portes
/// chaque fois que les dégâts (0..1) augmentent de ce pas...
pub(crate) const PANEL_CRUMPLE_STEP: f32 = 0.08;
/// ... de cette profondeur (m, grandit avec les dégâts)
pub(crate) const PANEL_CRUMPLE_DEPTH: f32 = 0.085;
/// Voxels arrachés à la carrosserie (un par PV perdu) : projetés d'autant
/// plus fort que le choc dépasse cette vitesse (m/s)...
pub(crate) const VOXEL_LOSS_SPEED: f32 = 7.0;
/// ... pris d'abord dans ce rayon autour du coup (m, grandit avec la
/// violence du choc, puis tant qu'il en manque)
pub(crate) const VOXEL_LOSS_RADIUS: f32 = 0.3;

/// Réparation sur le plateau : durée du vol d'un voxel jusqu'à sa place (s)...
pub(crate) const REPAIR_FLIGHT: f32 = 0.32;
/// ... et vitesse à laquelle les bosses se résorbent (par seconde)
pub(crate) const REPAIR_DENT_RATE: f32 = 0.5;

/// Points de vie récupérés par seconde avec les 4 roues sur le plateau du camion
pub(crate) const TRUCK_HEAL_PER_SEC: f32 = 10.0;
/// Durée du vol d'une pièce réparée (pare-brise, pare-chocs...) jusqu'à sa place (s)
pub(crate) const REPAIR_PART_FLIGHT: f32 = 0.45;
/// Soins : une roue qui quitte le plateau moins longtemps que ça (s) ne les interrompt pas
pub(crate) const HEAL_GRACE: f32 = 0.5;

// ───────────────────── Ramassage des voxels perdus ─────────────────────

/// Distance à laquelle notre voiture aspire ses voxels tombés sur la piste (m)
pub(crate) const VOXEL_PICKUP_RADIUS: f32 = 4.0;
/// Règle des voxels : chaque PV perdu fait tomber un voxel au sol, et chaque
/// voxel rapporté au camion rend ce nombre de PV. Le sac d'une voiture en
/// contient au plus `VOXEL_BAG_MAX` (au-delà, elle serait à 0 PV)
pub(crate) const HP_PER_VOXEL: f32 = 1.0;
pub(crate) const VOXEL_BAG_MAX: usize = 99;
/// Les voxels ramassés s'agglutinent en grappe derrière la voiture : raideur
/// et amortissement du « ressort » qui les traîne
pub(crate) const VOXEL_TRAIL_STIFFNESS: f32 = 40.0;
pub(crate) const VOXEL_TRAIL_DAMPING: f32 = 7.0;
/// Sur le plateau, un voxel traîné est consommé toutes les ... (s)
pub(crate) const VOXEL_CONSUME_INTERVAL: f32 = 0.08;

/// Voiture remise à neuf (100 PV, réapparition) : durée de l'éclat vert (s)
pub(crate) const RESTORE_GLOW_TIME: f32 = 1.0;
/// Sac de voxels : espacement entre les voxels de la grappe (1 = collés, plus
/// grand = grappe plus lâche) et distance derrière le pare-chocs (m)
pub(crate) const VOXEL_BAG_SPACING: f32 = 1.05;
pub(crate) const VOXEL_BAG_GAP: f32 = 0.35;
/// Sac éclaté par une roquette : délai avant de pouvoir ramasser les voxels dispersés (s)
pub(crate) const BAG_SCATTER_PICKUP_DELAY: f32 = 1.5;

// ───────────── Sol des trois zones ─────────────
/// Largeur (m) du fondu entre deux zones : le sol passe en douceur de l'une
/// à l'autre (couleur, dureté), sans marche ni trou
pub(crate) const ZONE_BLEND: f32 = 4.0;
/// Mollesse du sol (1 = terre ordinaire) : ornières, cratères, traces de
/// chocs et salissure y sont multipliés par ce facteur. La zone grise est en
/// béton : rien ne la marque.
pub(crate) const SOIL_GREEN: f32 = 1.0;
pub(crate) const SOIL_GREY: f32 = 0.0;
pub(crate) const SOIL_RED: f32 = 1.8;
/// Zone verte : touffes d'herbe éparses (nombre), qui se couchent quand une
/// voiture roule dessus (à cette distance, m) puis se redressent
pub(crate) const GRASS_TUFTS: usize = 380;
pub(crate) const GRASS_PUSH_RADIUS: f32 = 1.5;
/// Zone verte : demi-largeur du chemin de terre là où passe le camion (m)
pub(crate) const DIRT_PATH_HALF: f32 = 2.1;
/// Zone grise : un « $ » vert peint au sol tous les tant de mètres
pub(crate) const DOLLAR_SPACING: f32 = 10.0;
/// Voiture qui retombe violemment : au-delà de cette vitesse de choc (m/s),
/// elle marque le sol (creux d'autant plus gros que le choc est fort)
pub(crate) const SLAM_MARK_SPEED: f32 = 6.0;
/// Bouts des rampes du camion qui traînent dans la boue : sillon creusé par
/// mètre parcouru
pub(crate) const RAMP_GROOVE_PER_METER: f32 = 0.05;
/// Traces de pneus dans la boue (zone rouge) : plus larges, plus sombres, et
/// elles restent plus longtemps (s)
pub(crate) const MUD_SKID_LIFETIME: f32 = 30.0;

// ───────────── Choc au booster ─────────────
/// Une voiture sous booster qui en percute une autre la projette : dégâts
/// pour la percutée (coup franc = droit dessus, sinon de biais), et pour celle
/// qui percute
pub(crate) const BOOST_RAM_DAMAGE_FRANC: i32 = 30;
pub(crate) const BOOST_RAM_DAMAGE: i32 = 15;
pub(crate) const BOOST_RAM_SELF_DAMAGE: i32 = 5;
/// Coup franc : le cap de celle qui percute vise l'autre à ce point près
/// (1 = pile dessus, 0,85 ≈ 30°)
pub(crate) const BOOST_RAM_FRANC_AIM: f32 = 0.85;
/// Vitesse de rapprochement minimale pour que le choc compte (m/s)
pub(crate) const BOOST_RAM_MIN_SPEED: f32 = 5.0;
/// Projection de la percutée : poussée (m/s), envol (m/s), vrille (rad/s)
pub(crate) const BOOST_RAM_PUSH: f32 = 16.0;
pub(crate) const BOOST_RAM_LIFT: f32 = 11.0;
pub(crate) const BOOST_RAM_SPIN: f32 = 5.0;
/// Délai entre deux chocs au boost comptés pour une même voiture (s)
pub(crate) const BOOST_RAM_COOLDOWN: f32 = 1.0;
/// Le booster est transmis aux autres joueurs dans la valeur du modèle
pub(crate) const STATE_BOOST_FLAG: f32 = 16.0;

/// Effet de vitesse du booster : champ de vision (rad) normal et en plus
/// sous boost, et traits de vitesse par seconde
pub(crate) const BOOST_FOV_BASE: f32 = std::f32::consts::FRAC_PI_4;
pub(crate) const BOOST_FOV_EXTRA: f32 = 0.22;
pub(crate) const BOOST_STREAKS_PER_SEC: f32 = 70.0;

// ───────────── Projections de boue (ébauche) ─────────────
/// Taille d'une motte (m), nombre max à l'écran, mottes par seconde et par
/// voiture qui patine à fond (×mollesse du sol), vitesse de choc au sol à
/// partir de laquelle une gerbe part
pub(crate) const MUD_SIZE: f32 = 0.04;
pub(crate) const MUD_MAX: usize = 450;
pub(crate) const MUD_PER_SEC: f32 = 70.0;
pub(crate) const MUD_SLAM_SPEED: f32 = 6.0;
/// Collée sur une voiture : reste ce temps-là (s), puis coule à cette
/// vitesse (m/s) avant de tomber ; au sol, s'efface en ce temps (s)
pub(crate) const MUD_STICK_TIME: f32 = 3.0;
pub(crate) const MUD_DRIP_SPEED: f32 = 0.25;
pub(crate) const MUD_SPLAT_TIME: f32 = 1.5;
/// Quantité de boue projetée selon la zone (verte, grise, rouge), en plus de
/// la mollesse du sol : peu dans l'herbe, rien sur le béton, plein dans la boue
pub(crate) const MUD_ZONE_AMOUNT: [f32; 3] = [0.25, 0.0, 1.0];
/// Ouverture du jet : dispersion sur le côté (m/s) et vers le haut (min, max)
pub(crate) const MUD_SPREAD_SIDE: f32 = 1.4;
pub(crate) const MUD_SPREAD_UP: (f32, f32) = (1.5, 3.5);

// ───────────── Événements camion ─────────────
/// Un événement toutes les tant de secondes (et avec l'option de test), qui
/// dure tant de secondes
pub(crate) const TRUCK_EVENT_INTERVAL: f32 = 120.0;
pub(crate) const TRUCK_EVENT_TEST_INTERVAL: f32 = 40.0;
pub(crate) const TRUCK_EVENT_DURATION: f32 = 30.0;
/// Pendant l'événement : vitesse du camion et soins du plateau multipliés
pub(crate) const TRUCK_EVENT_SPEED_MULT: f32 = 1.2;
pub(crate) const TRUCK_EVENT_HEAL_MULT: f32 = 1.5;
/// Événements possibles au tirage au sort
pub(crate) const TRUCK_EVENT_CRATE_ON: bool = true;
pub(crate) const TRUCK_EVENT_SMOKE_ON: bool = true;
pub(crate) const TRUCK_EVENT_OIL_ON: bool = true;
/// Caisse tractée : côté (m), longueur du câble (m), masse par rapport à une
/// voiture, frottement au sol (×mollesse du sol), sillon creusé par mètre
pub(crate) const CRATE_SIZE: f32 = 1.0;
pub(crate) const CRATE_CABLE_LEN: f32 = 7.0;
/// Rotation libre de la caisse : basculement dû au frottement du sol, force
/// qui la remet à plat sur une face une fois posée, amortissement au sol
pub(crate) const CRATE_TUMBLE: f32 = 0.05;
pub(crate) const CRATE_SETTLE: f32 = 40.0;
pub(crate) const CRATE_SPIN_DAMP_GROUND: f32 = 3.0;
pub(crate) const CRATE_MASS: f32 = 0.8;
pub(crate) const CRATE_GROUND_DRAG: f32 = 2.5;
pub(crate) const CRATE_GROOVE_PER_METER: f32 = 0.04;
/// Coup franc de caisse : à partir de cette vitesse de choc (m/s), la
/// voiture perd ces PV (puis pas avant ce délai, s)
pub(crate) const CRATE_HIT_SPEED: f32 = 7.0;
pub(crate) const CRATE_HIT_DAMAGE: i32 = 20;
pub(crate) const CRATE_HIT_COOLDOWN: f32 = 1.0;
/// Fumée lourde : une bouffée tous les tant de secondes, taille (m), durée
/// de vie (s : elle se dissipe vite)
pub(crate) const TRUCK_SMOKE_EVERY: f32 = 0.05;
pub(crate) const TRUCK_SMOKE_SIZE: f32 = 5.5;
pub(crate) const TRUCK_SMOKE_LIFE: f32 = 1.6;
/// Huile : une flaque toutes les tant de secondes, qui sèche en tant de secondes
pub(crate) const TRUCK_EVENT_OIL_EVERY: f32 = 3.0;
pub(crate) const TRUCK_EVENT_OIL_LIFE: f32 = 5.0;
