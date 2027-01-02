//! Tous les réglages du jeu.
//!
//! - En haut : les valeurs FIXES (réseau, codes internes, géométrie liée aux
//!   modèles 3D...). Ce sont des constantes ordinaires.
//! - En bas : les RÉGLAGES modifiables en direct (macro `knobs!`), rangés par
//!   famille et par groupe : ce sont eux que montre le menu de debug (F1, en
//!   mode test) et qu'enregistrent les fichiers de config (`assets/configs`).
//!   On lit leur valeur avec `.get()` (couleur : `.col()`, vecteur : `.v3()`).
//!
//! Règle : toute nouvelle variable qui a un effet ressenti sur la conduite,
//! le gameplay ou les graphismes se déclare dans `knobs!`, avec son info-bulle.
//! Elle apparaît alors toute seule dans le menu de debug et dans les configs.

use crate::*;
use crate::config::knobs::{KB, KC, KD, KF, KI, KU, KV3, KP2, KA3};

// ───────────────────────────── Valeurs fixes ─────────────────────────────

pub(crate) const PORT: u16 = if cfg!(feature = "banc") { 34354 } else { 34254 };
pub(crate) const INNER_R: f32 = 30.0; // rayon intérieur de l'anneau de base
pub(crate) const OUTER_R: f32 = 50.0; // rayon extérieur de l'anneau de base
pub(crate) const SEND_HZ: f32 = 30.0;
pub(crate) const TIMEOUT: Duration = Duration::from_secs(4);
pub(crate) const ROCKET_DAMAGE: i32 = 30;
/// Sons des autres voitures : distance (m) à laquelle ils sont deux fois
/// moins forts que tout près du joueur
pub(crate) const VOICE_HALF_DIST: f32 = 14.0;
pub(crate) const START_LIVES: u8 = 3;
/// État d'une voiture, transmis sur le réseau (4e valeur de `CarState`)
pub(crate) const STATUS_OK: f32 = 0.0;
pub(crate) const STATUS_IMMUNE: f32 = 1.0;
pub(crate) const STATUS_DEAD: f32 = 2.0;
/// Plus aucune vie : éliminé de la partie
pub(crate) const STATUS_OUT: f32 = 4.0;
pub(crate) const BUMP_CENTER: f32 = FRAC_PI_2; // fin de la zone verte
pub(crate) const BUMP_WIDTH: f32 = 0.30; // ~17° d'arc : un peu plus raide
pub(crate) const BUMP_HEIGHT: f32 = 2.3;
pub(crate) const DIP_CENTER: f32 = 1.5 * PI; // milieu de la zone rouge ([PI, TAU))
pub(crate) const DIP_WIDTH: f32 = 0.55; // ~31° d'arc
pub(crate) const DIP_DEPTH: f32 = 1.9;
/// Hauteur du centre de gravité au-dessus du bas des roues (bas : plus stable)
pub(crate) const COM_Y: f32 = 0.55;
pub(crate) const WHEEL_RADIUS: f32 = 0.55; // la voiture est plus haute sur roues qu'avant (0.4 -> 0.55)
pub(crate) const TERRAIN_CHUNK: usize = 40; // colonnes par morceau de maillage
/// Positions (x, z locaux) des 4 roues d'une voiture : avant-gauche,
/// avant-droite, arrière-gauche, arrière-droite (z local négatif = avant).
pub(crate) const CAR_WHEELS: [(f32, f32); 4] = [(-0.95, -1.2), (0.95, -1.2), (-0.95, 1.2), (0.95, 1.2)];
pub(crate) const TRUCK_START_ANGLE: f32 = 1.9; // départ sur l'anneau de base
pub(crate) const TRUCK_RAMP_LEN: f32 = 4.0;
pub(crate) const TRUCK_BED_LEN: f32 = 5.0;
pub(crate) const TRUCK_CAB_LEN: f32 = 2.4;
pub(crate) const TRUCK_HALF_WIDTH: f32 = 1.5; // deux fois moins large qu'avant
pub(crate) const TRUCK_CAB_HEIGHT: f32 = 1.8;
pub(crate) const TRUCK_BED_HEIGHT: f32 = TRUCK_CAB_HEIGHT / 2.0; // le haut du plateau monte jusqu'à mi-hauteur de la cabine
pub(crate) const TRUCK_BED_BOTTOM: f32 = 0.24; // la base du plateau reste proche du sol, comme avant
pub(crate) const RAMP_STRIP_LEN: f32 = 4.05; // longueur des planches du modèle voxel
/// Épaisseur des planches pour la physique (un peu plus que l'affichage,
/// pour qu'aucun point de voiture ne passe au travers entre deux calculs)
pub(crate) const RAMP_PHYS_THICK: f32 = 0.25;
pub(crate) const RAMP_STRIP_X: f32 = 0.95; // centrées sous les roues des voitures
pub(crate) const TAG_STATE: u8 = 2; // client -> hôte : mon état
pub(crate) const TAG_SNAPSHOT: u8 = 3; // hôte -> clients : l'état de tous les joueurs
pub(crate) const TAG_USE_ITEM: u8 = 4; // client -> hôte : "j'utilise mon objet"
pub(crate) const TAG_ITEMS: u8 = 5; // hôte -> clients : flaques d'huile + roquettes en jeu
pub(crate) const TAG_HIT: u8 = 6; // client -> hôte : "je viens d'être touché par cette roquette"
pub(crate) const TAG_MINE: u8 = 8; // client -> hôte : "ma roue vient de toucher cette mine"
pub(crate) const TAG_BOOM: u8 = 7; // hôte -> clients : "une roquette vient d'exploser ici"
pub(crate) const TAG_JOIN: u8 = 10; // client -> hôte : "je veux rejoindre" (version, pseudo)
pub(crate) const TAG_JOIN_OK: u8 = 11; // hôte -> client : "c'est bon, tu es le joueur n°X"
pub(crate) const TAG_REFUSE: u8 = 12; // hôte -> client : refus, avec la raison
pub(crate) const TAG_LOBBY: u8 = 13; // hôte -> clients : état du salon (joueurs, circuit, mode...)
pub(crate) const TAG_ME: u8 = 14; // client -> hôte : ma voiture, prêt ou non
pub(crate) const TAG_BLOB_REQ: u8 = 15; // client -> hôte : "envoie-moi ce contenu"
pub(crate) const TAG_BLOB: u8 = 16; // hôte -> client : un morceau de contenu
pub(crate) const TAG_LEAVE: u8 = 17; // l'un ou l'autre : "je quitte"
pub(crate) const TAG_SCORES: u8 = 18; // hôte -> joueurs : tableau des scores et dernières éliminations
pub(crate) const TAG_NEWS: u8 = 20; // hôte -> joueurs : le camion, et la partie en équipes
pub(crate) const TAG_FLAIL: u8 = 21; // dans les deux sens : boules des fléaux
pub(crate) const TAG_PERKS: u8 = 22; // dans les deux sens : modificateurs des voitures (Survie 2)
pub(crate) const TAG_LOOT: u8 = 23; // dans les deux sens : voxels perdus, à ramasser par tous (Survie 2)
pub(crate) const TRUCK_WOBBLE_RATE: f32 = 5.5; // rythme (rad/s) de la chasse du camion sur l'huile
pub(crate) const TAG_PRIZES: u8 = 24; // dans les deux sens : coups portés, et l'or qu'ils rapportent (Survie 2)
pub(crate) const TAG_CHATLOG: u8 = 19; // hôte -> joueurs : dernières lignes du chat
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
pub(crate) const MENU_BUTTON_BG: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
pub(crate) const MENU_BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.25);
/// Moteur qui fume (peu de PV) : transmis aux autres joueurs comme un état ;
/// + 0,25 par teinte (clair, foncé, très foncé)
pub(crate) const STATUS_SMOKING: f32 = 3.0;

/// Teinte de la fumée du moteur d'une voiture dans cet état
pub(crate) fn smoking_tier(status: f32) -> Option<u8> {
    (STATUS_SMOKING..STATUS_OUT).contains(&status).then(|| ((status - STATUS_SMOKING) * 4.0) as u8)
}
/// Taille d'un voxel des modèles (m)
pub(crate) const VOXEL_SIZE: f32 = 0.15;
/// Points de vie récupérés par seconde avec les 4 roues sur le plateau du camion
pub(crate) const TRUCK_HEAL_PER_SEC: f32 = 10.0;
/// Auteurs d'une élimination qui ne sont pas des voitures
pub(crate) const KILLER_SELF: u8 = 254;
pub(crate) const KILLER_TRUCK: u8 = 253;
/// Pas d'auteur (roquette de test tirée depuis la bosse...)
pub(crate) const KILLER_NONE: u8 = 255;
/// Le booster est transmis aux autres joueurs dans la valeur du modèle
pub(crate) const STATE_BOOST_FLAG: f32 = 16.0;
/// Ajouté aussi à la valeur du modèle quand la voiture est sous bouclier
pub(crate) const STATE_SHIELD_FLAG: f32 = 32.0;
/// ... et quand ses phares sont allumés
pub(crate) const STATE_LIGHTS_FLAG: f32 = 64.0;
/// ... et quand elle lâche de la fumée (objet)
pub(crate) const STATE_SMOKE_FLAG: f32 = 128.0;
/// ... et quand elle accélère (elle brûle de l'essence : mode Baril)
pub(crate) const STATE_GAS_FLAG: f32 = 256.0;
/// ... et quand ses roues arrière patinent (boue projetée)
pub(crate) const STATE_SPIN_FLAG: f32 = 512.0;
/// ... et l'emote qu'elle joue (0 à 7 : trois bits)
pub(crate) const STATE_EMOTE_STEP: f32 = 1024.0;
/// ... et quand elle est garée à la boutique (Survie 2), au-dessus de tout
pub(crate) const STATE_PARKED_FLAG: f32 = 8192.0;

// ───────────────────────── Réglages modifiables ─────────────────────────

crate::knobs! {
    // ═══════════════ CONDUITE ET VOITURES ═══════════════

    [Driving, "Moteur et freins"]
    MAX_SPEED: KF = KF::new(38.0), [10.0, 80.0], Live,
        "Vitesse de pointe",
        "Vitesse maximale d'une voiture en ligne droite, sans booster (m/s ; 38 m/s ≈ 137 km/h). Plus haut : tout va plus vite, les virages et les rampes deviennent plus durs à négocier. Les PNJ visent une fraction de cette vitesse.";
    ACCEL: KF = KF::new(15.0), [2.0, 80.0], Live,
        "Accélération",
        "Force du moteur (m/s gagnés par seconde). Plus haut : la voiture atteint sa vitesse de pointe plus vite, en sortie de virage et après un choc.";
    ENGINE_FADE: KF = KF::new(0.0), [0.0, 1.0], Live,
        "Moteur qui s'essouffle",
        "Part de l'accélération perdue à la vitesse de pointe (elle baisse peu à peu avec la vitesse, comme sur une vraie voiture). 0 = le moteur pousse aussi fort à toute vitesse.";
    BRAKE: KF = KF::new(40.0), [5.0, 120.0], Live,
        "Freinage",
        "Puissance du frein (m/s perdus par seconde quand on freine). Sert aussi de marche arrière une fois arrêté.";
    DRAG: KF = KF::new(6.0), [0.0, 30.0], Live,
        "Frein moteur (lâcher l'accélérateur)",
        "Ralentissement quand on ne touche ni à l'accélérateur ni au frein (m/s perdus par seconde). À 0, la voiture roule en roue libre très longtemps.";

    [Driving, "Pneus et direction"]
    MU_LAT_BASE: KF = KF::new(0.65), [0.3, 6.0], Live,
        "Adhérence latérale des pneus",
        "Accroche des pneus en virage (volontairement « arcade », bien au-dessus de la réalité). Plus haut : la voiture colle à la route et tourne sec ; plus bas : elle glisse et part en dérapage facilement.";
    MU_LAT_PER_SPEED: KF = KF::new(0.003), [-0.05, 0.05], Live,
        "Adhérence latérale selon la vitesse",
        "Adhérence latérale ajoutée (ou retirée si négatif) par m/s de vitesse. Négatif : la voiture glisse davantage à haute vitesse. 0 = même accroche à toute vitesse.";
    MU_LONG: KF = KF::new(4.6), [0.2, 5.0], Live,
        "Adhérence en avant / en arrière",
        "Accroche des pneus pour accélérer et freiner. Plus bas : les roues patinent au démarrage et bloquent au freinage.";
    TIRE_SHARE: KF = KF::new(0.0), [0.0, 1.0], Live,
        "Adhérence partagée",
        "Un vrai pneu ne peut pas à la fois freiner (ou accélérer) à fond et tourner à fond : à 1, freiner fort en plein virage fait tirer tout droit. 0 = les deux à la fois sans perte.";
    TIRE_LAT_STIFF: KF = KF::new(55.0), [2.0, 80.0], Live,
        "Raideur des pneus",
        "Vitesse à laquelle le pneu « mord » quand il commence à glisser de côté. Plus haut : réactions sèches et précises ; plus bas : voiture plus molle, qui flotte en virage.";
    LAT_FORCE_RAISE: KF = KF::new(0.9), [0.0, 1.0], Live,
        "Hauteur d'application des forces de virage",
        "Où s'appliquent les forces latérales des pneus : 0 = au ras du sol (la voiture se couche et peut se retourner en virage), 1 = au centre de gravité (elle reste à plat).";
    STEER_RATE: KF = KF::new(5.0), [0.5, 6.0], Live,
        "Vitesse de rotation à pleine direction",
        "Vitesse à laquelle la voiture pivote (rad/s) quand on braque à fond. Plus haut : virages plus serrés. Les PNJ s'en servent aussi pour anticiper.";
    YAW_ASSIST: KF = KF::new(5.5), [0.0, 20.0], Live,
        "Aide au braquage",
        "Force avec laquelle le jeu amène la voiture à la vitesse de rotation voulue quand les roues touchent le sol. 0 = seuls les pneus font tourner (conduite plus réaliste, plus difficile).";
    STEER_VIS_MAX: KF = KF::new(0.7), [0.1, 1.0], Live,
        "Braquage maximal des roues",
        "Angle maximal des roues avant (rad ; 0,45 ≈ 26°), réduit automatiquement à haute vitesse. Agit sur la conduite et sur les roues qu'on voit tourner.";
    HANDBRAKE_REAR_GRIP: KF = KF::new(0.0), [0.0, 1.0], Live,
        "Adhérence arrière au frein à main",
        "Part d'adhérence latérale gardée par les roues arrière au frein à main (1 = aucune perte). Plus bas : l'arrière décroche plus facilement, d'où les dérapages.";

    [Driving, "Châssis et suspension"]
    INERTIA: KV3 = KV3::vec3(1.4, 1.6, 0.45), [0.05, 5.0], Live,
        "Inertie (tangage, lacet, roulis)",
        "Résistance de la caisse aux rotations, autour de x (tangage : piquer du nez), y (lacet : tourner) et z (roulis : se coucher sur le côté). Plus haut : rotations plus lentes et plus lourdes. Sert aussi aux chocs entre voitures.";
    ANG_DAMP: KF = KF::new(0.8), [0.0, 5.0], Live,
        "Frein des rotations",
        "Léger frein sur toutes les rotations de la caisse. Plus haut : la voiture tourne moins longtemps sur elle-même après un choc ou en l'air.";
    WHEEL_K: KF = KF::new(87.0), [10.0, 400.0], Live,
        "Raideur de la suspension",
        "Raideur du ressort de chaque roue. Plus haut : voiture plus ferme, qui rebondit plus ; plus bas : elle s'affaisse et touche le sol avec la caisse dans les creux.";
    WHEEL_C: KF = KF::new(7.5), [0.0, 40.0], Live,
        "Amortisseurs",
        "Amortissement de la suspension. Plus bas : la voiture rebondit plusieurs fois après une bosse ; plus haut : elle se stabilise tout de suite.";
    WHEEL_BUMP_STOP: KF = KF::new(0.4), [0.05, 1.0], Live,
        "Butée de suspension",
        "Compression (m) au-delà de laquelle la suspension tape en butée et devient beaucoup plus dure.";
    WHEEL_TRAVEL_MIN: KF = KF::new(-0.45), [-1.0, 0.0], Live,
        "Débattement : roue enfoncée",
        "Jusqu'où une roue peut remonter dans la caisse (m, négatif). Sert aussi pour les roues qu'on voit.";
    WHEEL_TRAVEL_MAX: KF = KF::new(0.2), [0.0, 1.0], Live,
        "Débattement : roue pendante",
        "Jusqu'où une roue peut descendre sous la caisse (m).";
    WHEEL_STEP: KF = KF::new(0.5), [0.0, 1.5], Live,
        "Marche franchie par une roue",
        "Hauteur de marche qu'une roue monte d'elle-même, en fraction de son rayon. Au-delà, c'est un mur pour elle.";
    UPRIGHT_K: KF = KF::new(6.0), [0.0, 30.0], Live,
        "Maintien à plat",
        "Rappel vers l'horizontale tant que la voiture est sur ses roues : l'empêche de se coucher en virage. Plus de rappel une fois en l'air ou sur le flanc (les tonneaux restent possibles).";
    UPRIGHT_DAMP: KF = KF::new(2.0), [0.0, 15.0], Live,
        "Amortissement du roulis",
        "Amortit le balancement gauche-droite et avant-arrière quand la voiture est sur ses roues.";
    SUSP_SQUAT: KF = KF::new(0.075), [0.0, 0.25], Live,
        "Accélération : l'arrière s'écrase",
        "De combien (m) les ressorts arrière s'écrasent, et ceux de l'avant se détendent, moteur à fond. Moins on accélère fort, moins ça s'écrase. Ne change ni l'adhérence ni le poids sur les roues : elles restent au sol.";
    SUSP_DIVE: KF = KF::new(0.06), [0.0, 0.25], Live,
        "Freinage : l'avant plonge",
        "De combien (m) les ressorts avant s'écrasent, et ceux de l'arrière se détendent, en freinant à fond.";
    SUSP_LIMIT: KF = KF::new(0.11), [0.0, 0.3], Live,
        "Accélération et freinage : au plus",
        "Écrasement (m) à ne jamais dépasser, même sous booster.";
    SUSP_HOLD: KF = KF::new(0.8), [0.0, 1.0], Live,
        "Roues toujours au sol",
        "Empêche les roues avant de décoller à l'accélération, et celles de l'arrière au freinage : part de leur poids normal sous laquelle la voiture cesse de basculer. 0 : rien ne les retient.";
    SUSP_TRUCK: KF = KF::new(6.0), [0.0, 20.0], Live,
        "À plat près du camion",
        "À cette distance (m) du camion, et dessus, la caisse ne bascule plus à l'accélération ni au freinage : monter sur ses rampes reste aussi facile qu'avant.";
    SUSP_SPEED: KF = KF::new(9.0), [1.0, 30.0], Live,
        "Accélération et freinage : vivacité",
        "Vitesse à laquelle la caisse bascule et revient. Plus haut : plus sec ; plus bas : plus mou.";
    SUSP_DAMP: KF = KF::new(0.5), [0.1, 1.5], Live,
        "Accélération et freinage : amorti",
        "1 : la caisse se pose sans rebond ; plus bas, elle se balance un peu avant de se stabiliser.";
    PHYS_SUBSTEPS: KU = KU::new(12), [2.0, 40.0], Live,
        "Pas de calcul par image",
        "Nombre de petits pas de physique par image. Plus haut : plus stable et rien ne traverse les murs à haute vitesse, mais coûte plus de calcul. Plus bas : risque de voitures qui tremblent ou passent à travers.";

    [Driving, "Gravité, sauts et vol"]
    GRAVITY: KF = KF::new(26.0), [5.0, 60.0], Live,
        "Gravité",
        "Pesanteur (m/s² ; ≈ 2,6 fois la vraie). Plus haut : voitures plus lourdes, sauts plus courts. Agit aussi sur les débris et les rampes du camion.";
    DOWNFORCE: KF = KF::new(0.02), [0.0, 0.1], Live,
        "Appui aérodynamique",
        "Plaque la voiture au sol proportionnellement au carré de la vitesse (comme un aileron), tant qu'elle est sur ses roues : elle colle mieux sur les bosses à haute vitesse.";
    AIR_EXTRA_GRAVITY: KF = KF::new(20.0), [0.0, 60.0], Live,
        "Gravité en plus en l'air",
        "Pesanteur ajoutée tant qu'aucune roue ne touche le sol : la voiture retombe nettement plus vite après un saut. 0 = sauts longs et flottants.";
    MAX_TAKEOFF_VY: KF = KF::new(6.0), [1.0, 25.0], Live,
        "Vitesse verticale max au décollage",
        "Limite de la vitesse vers le haut (m/s) quand la voiture quitte le sol. Sans elle, la bosse à pleine vitesse envoie la voiture à une dizaine de mètres de haut.";
    MAX_TAKEOFF_PITCH_RATE: KF = KF::new(0.8), [0.0, 5.0], Live,
        "Bascule max au décollage",
        "Limite de la vitesse de bascule avant/arrière (rad/s) au décollage : évite que la voiture plonge du nez en passant le sommet de la bosse.";
    AIR_PITCH_LEVEL: KF = KF::new(20.0), [0.0, 20.0], Live,
        "Remise à plat en l'air",
        "En l'air, rappel du nez vers l'horizontale : la voiture arrive à plat au lieu de piquer. Le roulis reste libre.";
    AIR_PITCH_DAMP: KF = KF::new(10.0), [0.0, 10.0], Live,
        "Amortissement du tangage en l'air",
        "En l'air, freine les rotations avant/arrière.";
    LANDING_SLOWDOWN: KF = KF::new(0.0), [0.0, 1.0], Live,
        "Perte de vitesse à l'atterrissage",
        "Part de sa vitesse que perd une voiture qui retombe sur ses roues ou son ventre lors d'un choc très violent (0 = aucune, 1 = arrêt net). La caisse ne prend alors pas de dégâts.";
    LANDING_UPRIGHT: KF = KF::new(0.7), [0.0, 1.0], Live,
        "Seuil « retombée à l'endroit »",
        "À quel point la voiture doit être droite (composante verticale du toit) pour que la retombée compte comme un atterrissage sur le ventre, et non sur le flanc ou le toit.";

    [Driving, "Caisse, chocs et tonneaux"]
    BODY_K: KF = KF::new(450.0), [50.0, 2000.0], Live,
        "Dureté de la caisse au sol",
        "Raideur de la carrosserie quand elle touche le sol (sur le toit, sur le flanc...). Plus bas : elle s'enfonce dans le sol avant de rebondir.";
    BODY_C: KF = KF::new(16.0), [0.0, 80.0], Live,
        "Amortissement de la caisse au sol",
        "Amortit les rebonds de la carrosserie qui frappe le sol.";
    BODY_MU: KF = KF::new(0.4), [0.0, 2.0], Live,
        "Frottement de la caisse au sol",
        "Accroche de la carrosserie qui frotte le sol. Plus haut : une voiture sur le toit s'arrête vite, mais l'avant qui accroche peut la faire basculer (« soleil »).";
    TRIP_SPEED: KF = KF::new(16.0), [3.0, 60.0], Live,
        "Choc qui déséquilibre",
        "Vitesse d'impact (m/s) contre un mur, une voiture ou le camion au-delà de laquelle la voiture est déséquilibrée et peut partir en tonneau.";
    FLIP_DELAY: KF = KF::new(0.6), [0.1, 5.0], Live,
        "Délai avant « retournée »",
        "Temps (s) sans aucune roue au sol, la caisse posée, avant que la voiture soit considérée comme retournée (elle est alors remise sur ses roues).";
    CONTACT_RESTITUTION: KF = KF::new(0.15), [0.0, 1.0], Live,
        "Rebond des chocs",
        "Rebond après un choc contre un mur, le camion ou une voiture (0 = la voiture s'arrête net contre l'obstacle, 1 = rebond parfait).";
    CONTACT_FRICTION: KF = KF::new(0.35), [0.0, 2.0], Live,
        "Frottement des chocs",
        "Frottement de la carrosserie contre le camion, un mur ou une autre voiture : plus haut, on « accroche » en frottant.";
    CONTACT_GLIDE_FRICTION: KF = KF::new(0.03), [0.0, 1.0], Live,
        "Glisse sur les rampes",
        "Frottement du bas de caisse qui frôle une rampe ou le plateau du camion (très faible : la voiture glisse dessus au lieu de buter comme contre une marche).";
    CONTACT_SLOP: KF = KF::new(0.005), [0.0, 0.1], Live,
        "Enfoncement toléré",
        "Enfoncement (m) toléré dans un obstacle avant de ressortir la voiture. Un peu de marge évite les tremblements.";
    CONTACT_PUSH: KF = KF::new(0.6), [0.05, 1.0], Live,
        "Correction de l'enfoncement",
        "Part de l'enfoncement corrigée à chaque pas de physique. Plus haut : la voiture ressort plus vite d'un obstacle, mais peut être éjectée sèchement.";
    WALL_MARGIN: KF = KF::new(0.05), [0.0, 1.0], Live,
        "Marge des murs de bordure",
        "Distance (m) que garde la carrosserie avec les murs de bordure du circuit.";

    [Driving, "Dérapages et donuts"]
    DRIFT_CONTROL: KF = KF::new(1.0), [0.0, 40.0], Live,
        "Contrôle du dérapage",
        "Au frein à main, multiplie l'aide au braquage : plus haut, la voiture pivote exactement comme on tourne le volant et garde son angle dès qu'on le lâche. 1 = comme en conduite normale.";
    DRIFT_PUSH: KF = KF::new(0.0), [0.0, 1.0], Live,
        "Poussée en dérapage",
        "Frein à main + accélérateur en roulant : force du moteur gardée par les roues arrière, ce qui permet de tenir un long dérapage. 0 = le frein à main bloque les roues arrière, la voiture ralentit.";
    DONUT_MAX_SPEED: KF = KF::new(9.0), [1.0, 30.0], Live,
        "Vitesse max pour un donut",
        "Sous cette vitesse (m/s), frein à main + accélérateur + direction font un donut : la voiture pivote autour de ses roues avant, les roues arrière patinent.";
    DONUT_YAW_RATE: KF = KF::new(3.2), [0.5, 10.0], Live,
        "Rotation pendant un donut",
        "Vitesse de rotation visée pendant un donut (rad/s).";
    DONUT_YAW_GAIN: KF = KF::new(10.0), [0.0, 10.0], Live,
        "Force du donut",
        "Force avec laquelle la voiture est amenée à cette rotation (multiplie l'aide au braquage).";
    DONUT_REAR_GRIP: KF = KF::new(0.12), [0.0, 1.0], Live,
        "Adhérence arrière pendant un donut",
        "Adhérence latérale restante des roues arrière pendant un donut (0 = elles glissent complètement).";
    DONUT_WHEEL_SPIN: KF = KF::new(33.0), [0.0, 80.0], Live,
        "Patinage des roues arrière",
        "Vitesse de rotation des roues arrière qui patinent (m/s) : se voit sur les roues, et règle la boue projetée et le sillon creusé.";
    DONUT_DIG_PER_SEC: KF = KF::new(0.06), [0.0, 0.5], Live,
        "Sillon creusé par seconde",
        "Profondeur creusée sur place (m/s) par les roues arrière qui patinent pendant un donut (avant mollesse du sol).";
    DONUT_DIG_MAX: KF = KF::new(0.16), [0.0, 0.6], Live,
        "Profondeur max du sillon",
        "Profondeur maximale (m) creusée par un donut.";
    DONUT_EXIT_BOOST: KF = KF::new(0.7), [0.0, 3.0], Live,
        "Durée du boost de sortie",
        "Fin de donut en gardant l'accélérateur : petit boost de cette durée (s) au moment où l'on relâche le frein à main. 0 = pas de boost.";
    DONUT_EXIT_WINDOW: KF = KF::new(0.5), [0.0, 2.0], Live,
        "Fenêtre du boost de sortie",
        "Le donut doit dater de moins de tant de secondes pour donner droit au boost de sortie.";
    DONUT_EXIT_POWER: KF = KF::new(0.51), [0.0, 1.0], Live,
        "Puissance du boost de sortie",
        "Puissance du boost de sortie, entre l'accélération normale (0) et celle du booster (1).";
    DONUT_EXIT_GRIP: KF = KF::new(0.83), [0.0, 1.0], Live,
        "Patinage au boost de sortie",
        "Adhérence vers l'avant des roues arrière pendant le boost de sortie (plus bas : elles patinent, fument et marquent le sol).";

    [Driving, "Voiture abîmée"]
    WEAR_ACCEL_LOSS: KF = KF::new(0.35), [0.0, 1.0], Live,
        "Perte d'accélération",
        "Accélération perdue par une voiture à 0 PV (fraction ; proportionnelle aux dégâts). 0 = une voiture abîmée accélère comme une neuve.";
    WEAR_SPEED_LOSS: KF = KF::new(0.3), [0.0, 1.0], Live,
        "Perte de vitesse de pointe",
        "Vitesse de pointe perdue à 0 PV (fraction).";
    WEAR_GRIP_LOSS: KF = KF::new(0.15), [0.0, 1.0], Live,
        "Perte d'adhérence",
        "Adhérence perdue à 0 PV (fraction).";
    WEAR_PULL: KF = KF::new(0.18), [0.0, 1.0], Live,
        "Direction faussée",
        "La voiture très abîmée tire d'un côté : part de direction ajoutée à 0 PV.";

    [Driving, "Sons des voitures"]
    CAR_SOUNDS: KU = KU::new(2), [1.0, 2.0], Live,
        "Sons : 1 anciens, 2 nouveaux",
        "Moteur, pneus, freins, chocs, booster et moteur du camion. 1 : les sons d'origine. 2 : les nouveaux, avec des vitesses qui passent. Change aussitôt, pendant la course.";
    CAR_ENGINE_VOLUME: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Nouveaux sons : moteur",
        "Volume du moteur et du booster (nouveaux sons seulement).";
    CAR_TYRE_VOLUME: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Nouveaux sons : pneus et freins",
        "Volume du roulement, des dérapages, des freins et de la boue (nouveaux sons seulement).";
    CAR_HIT_VOLUME: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Nouveaux sons : chocs",
        "Volume des chocs, des atterrissages et de la tôle qui racle (nouveaux sons seulement).";
    [Driving, "Carrosserie et dégâts visibles"]
    DENT_DEPTH: KF = KF::new(0.22), [0.0, 1.0], Live,
        "Profondeur des bosses",
        "Profondeur (m) de la bosse laissée par un choc moyen sur la carrosserie.";
    DENT_RADIUS: KF = KF::new(0.7), [0.1, 3.0], Live,
        "Taille des bosses",
        "Rayon (m) de la zone cabossée autour d'un choc.";
    DENT_MAX: KF = KF::new(0.5), [0.0, 1.5], Live,
        "Enfoncement max",
        "Enfoncement maximal (m) de la carrosserie à un même endroit.";
    CAR_PANELS_HP: KI = KI::new(40), [0.0, 100.0], Live,
        "PV sous lesquels capot, portes et coffre se détachent",
        "Sous ces points de vie (strictement), un choc assez fort arrache le capot, le coffre ou une porte.";
    PANEL_DETACH_SPEED: KF = KF::new(4.0), [0.0, 30.0], Live,
        "Choc qui arrache une pièce",
        "Vitesse de choc minimale (m/s) pour arracher la pièce du côté touché (capot devant, coffre derrière, porte sur le côté), une fois sous le seuil de PV.";
    PANEL_REST_OPEN: KF = KF::new(0.3), [0.0, 1.5], Live,
        "Entrebâillement des portes abîmées",
        "Ouverture au repos (rad) d'une porte très abîmée (un peu moins pour le capot).";
    PANEL_TWIST: KF = KF::new(0.1), [0.0, 1.0], Live,
        "Torsion des portes",
        "Torsion maximale (rad) d'une porte ou du capot abîmés.";
    PANEL_HIT_RADIUS: KF = KF::new(1.4), [0.0, 4.0], Live,
        "Portée des coups sur une pièce",
        "Distance (m) du choc à la pièce pour qu'il l'abîme directement.";
    PANEL_KNOCK_PER_HIT: KF = KF::new(0.35), [0.0, 1.0], Live,
        "Dégât par coup direct",
        "Dégâts ajoutés à une pièce (0..1) par coup direct.";
    PANEL_DENT_GAIN: KF = KF::new(1.6), [0.0, 5.0], Live,
        "Bosses sur capot, portes et coffre",
        "Les bosses sont plus profondes sur le capot, les portes et le coffre (multiplicateur).";
    PANEL_CRUMPLE_STEP: KF = KF::new(0.08), [0.01, 1.0], Live,
        "Tôle froissée : fréquence",
        "Un pli de plus sur le capot et les portes chaque fois que leurs dégâts (0..1) augmentent de ce pas.";
    PANEL_CRUMPLE_DEPTH: KF = KF::new(0.085), [0.0, 0.4], Live,
        "Tôle froissée : profondeur",
        "Profondeur (m) de chaque pli (grandit avec les dégâts).";
    VOXEL_LOSS_SPEED: KF = KF::new(7.0), [0.0, 40.0], Live,
        "Projection des voxels arrachés",
        "Les voxels arrachés (un par PV perdu) sont projetés d'autant plus fort que le choc dépasse cette vitesse (m/s).";
    VOXEL_LOSS_RADIUS: KF = KF::new(0.3), [0.0, 2.0], Live,
        "Zone d'arrachage des voxels",
        "Rayon (m) autour du coup où les voxels sont arrachés en premier (grandit avec la violence du choc).";
    CAR_CLEARANCE: KF = KF::new(0.4), [0.0, 1.0], Next,
        "Hauteur de la caisse affichée",
        "Garde au sol visible entre le bas de caisse et la route, voiture à l'arrêt (m). Purement visuel : la physique utilise le gabarit de la voiture.";
    WHEEL_SPRING_K: KF = KF::new(520.0), [50.0, 2000.0], Live,
        "Ressort des roues affichées",
        "Raideur du petit ressort qui fait suivre le relief à chaque roue affichée (visuel seulement).";
    WHEEL_SPRING_DAMP: KF = KF::new(32.0), [0.0, 120.0], Live,
        "Amortisseur des roues affichées",
        "Amortissement de ce ressort visuel.";

    // ═══════════════ GAMEPLAY, RÈGLES, MODES, ÉVÉNEMENTS ═══════════════

    [Gameplay, "Vie, dégâts et réapparition"]
    MAX_HP: KI = KI::new(100), [10.0, 500.0], Next,
        "Points de vie",
        "Points de vie d'une voiture neuve. Attention : chaque PV perdu fait tomber un voxel, et le sac de voxels est limité (voir « Voxels, ramassage et soins »).";
    BIG_IMPACT_SPEED: KF = KF::new(35.0), [2.0, 60.0], Live,
        "Vitesse d'un gros choc",
        "Vitesse d'impact (m/s, perpendiculaire à l'obstacle) au-delà de laquelle un choc contre le décor est un gros choc. Règle aussi les bosses, les sons et les éclats.";
    BIG_IMPACT_DAMAGE: KI = KI::new(10), [0.0, 100.0], Live,
        "Dégâts d'un gros choc",
        "PV perdus par un gros choc contre un mur, le camion...";
    SMALL_IMPACT_SPEED: KF = KF::new(20.0), [0.5, 30.0], Live,
        "Vitesse d'un petit choc",
        "Vitesse d'impact (m/s) au-delà de laquelle un choc fait des dégâts (en dessous : simple frottement).";
    SMALL_IMPACT_DAMAGE: KI = KI::new(5), [0.0, 100.0], Live,
        "Dégâts d'un petit choc",
        "PV perdus par un petit choc.";
    COLLISION_COOLDOWN: KF = KF::new(0.65), [0.0, 5.0], Live,
        "Délai entre deux dégâts de choc",
        "Délai minimal (s) entre deux dégâts de collision : évite qu'un frottement contre un mur retire des points à chaque image.";
    SMOKE_HP: KI = KI::new(18), [0.0, 100.0], Live,
        "PV sous lesquels le moteur fume",
        "Sous ces PV, le moteur de la voiture fume (et les autres joueurs le voient).";
    RESPAWN_DELAY: KF = KF::new(5.0), [0.0, 30.0], Live,
        "Temps avant réapparition",
        "Temps (s) passé immobilisé après une panne (0 PV) avant de réapparaître.";
    IMMUNITY_DURATION: KF = KF::new(3.0), [0.0, 15.0], Live,
        "Immunité après réapparition",
        "Temps (s) d'invincibilité après une réapparition (voiture clignotante).";
    FLIP_IMMUNITY: KF = KF::new(3.0), [0.0, 15.0], Live,
        "Immunité après remise sur roues",
        "Temps (s) d'invincibilité après qu'une voiture retournée a été remise sur ses roues.";
    RESPAWN_TRUCK_CLEAR: KF = KF::new(45.0), [0.0, 150.0], Live,
        "Réapparition : distance du camion",
        "La voiture ne réapparaît pas sur le camion ni sur les mètres qu'il va parcourir (≈ 3 s) : longueur de piste évitée devant lui (m).";
    RESPAWN_BEHIND_TRUCK: KF = KF::new(10.0), [0.0, 60.0], Live,
        "Réapparition derrière le camion",
        "Sinon, elle réapparaît derrière le camion, à cette distance (m) de ses rampes.";
    KILL_CREDIT_TIME: KF = KF::new(5.0), [0.0, 30.0], Live,
        "Délai d'attribution d'une élimination",
        "Une voiture touchée (par une autre, le camion, une roquette) qui tombe en panne dans ce délai (s) est éliminée par elle ; au-delà, elle meurt seule.";

    [Gameplay, "Chocs entre voitures"]
    CAR_HIT_MIN_SPEED: KF = KF::new(10.0), [0.0, 20.0], Live,
        "Vitesse minimale d'un choc",
        "Vitesse de rapprochement (m/s) en dessous de laquelle deux voitures qui se touchent ne prennent aucun dégât.";
    CAR_HIT_CLEAR_MARGIN: KF = KF::new(2.5), [0.0, 20.0], Live,
        "Écart pour savoir qui attaque",
        "Si l'une fonce vers l'autre plus vite que l'autre vers elle d'au moins tant de m/s, c'est l'attaquante. Sinon, on ne sait pas : les deux prennent les dégâts « choc indécis ».";
    CAR_HIT_ATTACKER_DAMAGE: KI = KI::new(5), [0.0, 100.0], Live,
        "Dégâts de l'attaquante",
        "PV perdus par la voiture qui rentre dans l'autre.";
    CAR_HIT_VICTIM_DAMAGE: KI = KI::new(10), [0.0, 100.0], Live,
        "Dégâts de l'attaquée",
        "PV perdus par la voiture percutée.";
    CAR_HIT_UNCLEAR_DAMAGE: KI = KI::new(10), [0.0, 100.0], Live,
        "Dégâts d'un choc indécis",
        "PV perdus par chacune quand on ne peut pas dire laquelle attaque.";
    BOOST_CLASH_DAMAGE: KI = KI::new(20), [0.0, 100.0], Live,
        "Deux boosts qui se percutent",
        "PV perdus par chacune quand deux voitures en plein boost se rentrent franchement dedans.";
    BOOST_RAM_DAMAGE_FRANC: KI = KI::new(30), [0.0, 100.0], Live,
        "Coup de boost franc : percutée",
        "PV perdus par la voiture percutée de plein fouet par une voiture sous booster.";
    BOOST_RAM_DAMAGE: KI = KI::new(15), [0.0, 100.0], Live,
        "Coup de boost de biais : percutée",
        "PV perdus par la voiture percutée de biais par une voiture sous booster.";
    BOOST_RAM_SELF_DAMAGE: KI = KI::new(5), [0.0, 100.0], Live,
        "Coup de boost : percutante",
        "PV perdus par la voiture sous booster qui percute.";
    BOOST_RAM_FRANC_AIM: KF = KF::new(0.85), [0.0, 1.0], Live,
        "Précision d'un coup franc",
        "Le cap de la voiture qui percute doit viser l'autre à ce point près pour un coup franc (1 = pile dessus, 0,85 ≈ 30°).";
    BOOST_RAM_MIN_SPEED: KF = KF::new(5.0), [0.0, 30.0], Live,
        "Vitesse minimale d'un coup de boost",
        "Vitesse de rapprochement minimale (m/s) pour qu'un coup de boost compte.";
    BOOST_RAM_PUSH: KF = KF::new(39.0), [0.0, 60.0], Live,
        "Coup de boost : poussée",
        "Vitesse (m/s) donnée à la voiture percutée dans le sens du coup.";
    BOOST_RAM_LIFT: KF = KF::new(13.0), [0.0, 40.0], Live,
        "Coup de boost : envol",
        "Vitesse vers le haut (m/s) donnée à la voiture percutée.";
    BOOST_RAM_SPIN: KF = KF::new(8.5), [0.0, 30.0], Live,
        "Coup de boost : vrille",
        "Rotation (rad/s) donnée à la voiture percutée.";
    BOOST_RAM_COOLDOWN: KF = KF::new(1.0), [0.0, 5.0], Live,
        "Délai entre deux coups de boost",
        "Délai (s) entre deux coups de boost comptés pour une même voiture.";

    [Gameplay, "Objet : booster"]
    BOOST_DURATION: KF = KF::new(1.5), [0.2, 10.0], Live,
        "Durée du booster",
        "Durée (s) du champignon.";
    BOOST_SPEED: KF = KF::new(40.0), [10.0, 120.0], Live,
        "Vitesse sous booster",
        "Vitesse de pointe (m/s) pendant le booster.";
    BOOST_ACCEL: KF = KF::new(50.0), [5.0, 200.0], Live,
        "Accélération sous booster",
        "Accélération (m/s gagnés par seconde) pendant le booster.";
    BOOST_CHARGES: KU = KU::new(3), [1.0, 9.0], Live,
        "Tier 2 : nombre de charges",
        "Combien de fois on peut se servir du booster de tier 2.";
    BOOST_FREE_TIME: KF = KF::new(7.0), [1.0, 30.0], Live,
        "Tier 3 : temps à volonté",
        "Temps (s) pendant lequel le booster de tier 3 se relance autant de fois qu'on veut, dès qu'on l'allume.";

    [Gameplay, "Tiers d'objets : tirage"]
    TIER_ODDS_1: KF = KF::new(6.0), [0.0, 10.0], Live,
        "Tier 1 (simple)",
        "Chances de recevoir une roquette ou un booster de tier 1 en entrant en zone verte. Ce sont des parts : 6, 3 et 1 font 6, 3 et 1 chances sur 10. (Les huiles ont leurs propres chances.)";
    TIER_ODDS_2: KF = KF::new(3.0), [0.0, 10.0], Live,
        "Tier 2 (rare)",
        "Roquette double, booster à plusieurs charges.";
    TIER_ODDS_3: KF = KF::new(1.0), [0.0, 10.0], Live,
        "Tier 3 (très rare)",
        "Roquette chercheuse, booster à volonté.";

    [Gameplay, "Objet : flaque d'huile"]
    OIL_RADIUS: KF = KF::new(1.8), [0.5, 8.0], Live,
        "Taille de la flaque",
        "Rayon (m) de la flaque de goudron, là où une roue se met à glisser. Les éclaboussures dessinées autour n'ont pas d'effet.";
    OIL_MAX_SPEED: KF = KF::new(9.0), [0.0, 40.0], Live,
        "Vitesse dans l'huile",
        "Vitesse maximale (m/s) d'une voiture qui roule dans la flaque.";
    OIL_LIFETIME: KD = KD::new(20.0), [1.0, 120.0], Live,
        "Durée de la flaque",
        "Temps (s) avant que la flaque posée disparaisse.";
    OIL_LINGER: KF = KF::new(1.0), [0.0, 120.0], Live,
        "Disparaît après passage",
        "Temps (s) avant que la flaque disparaisse, une fois que la première voiture qui a roulé dedans en est sortie. Qui y passe entre-temps la subit aussi.";
    OIL_EFFECT_TIME: KF = KF::new(2.5), [0.0, 10.0], Live,
        "Glissade après la flaque",
        "Temps (s) pendant lequel la voiture glisse encore après être sortie de la flaque.";
    OIL_WOBBLE: KF = KF::new(0.3), [0.0, 1.0], Live,
        "Chasse de l'arrière",
        "Angle (rad) dont l'arrière chasse de gauche à droite pendant la glissade.";
    OIL_WOBBLE_FREQ: KF = KF::new(5.5), [0.5, 20.0], Live,
        "Rythme de la chasse",
        "Rythme (rad/s) de ce balancement.";
    OIL_ODDS_TAR: KF = KF::new(3.0), [0.0, 10.0], Live,
        "Tirage : huile normale",
        "Chances de recevoir le goudron à chaque passage en zone verte. Ce sont des parts : 3, 2 et 1 font 3, 2 et 1 chances sur 6.";
    OIL_ODDS_RAINBOW: KF = KF::new(2.0), [0.0, 10.0], Live,
        "Tirage : huile multicolore",
        "Chances de recevoir l'huile multicolore, qui fait glisser et brouille la vue.";
    OIL_ODDS_GLUE: KF = KF::new(1.0), [0.0, 10.0], Live,
        "Tirage : huile collante",
        "Chances de recevoir l'huile mauve, qui colle et ralentit.";
    OIL_SOUND_VOLUME: KF = KF::new(0.7), [0.0, 2.0], Live,
        "Volume dans l'huile",
        "Volume du bruit des roues qui pataugent dans une huile.";
    RAINBOW_BLUR_TIME: KF = KF::new(4.0), [0.0, 15.0], Live,
        "Multicolore : durée du brouillage",
        "Temps (s) pendant lequel le joueur voit comme sur un vieil écran déréglé, après la flaque multicolore.";
    RAINBOW_BLUR_FORCE: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Multicolore : force du brouillage",
        "Force du flou, des couleurs décalées, de la neige et des bandes. 0 : aucun brouillage.";
    RAINBOW_BOT_SWAY: KF = KF::new(0.35), [0.0, 1.0], Live,
        "Multicolore : PNJ désorientés",
        "Un PNJ n'a pas d'écran : à la place, il zigzague de cette quantité et ne se sert plus de ses objets, aussi longtemps.";
    GLUE_MAX_SPEED: KF = KF::new(5.0), [0.0, 40.0], Live,
        "Collante : vitesse dedans",
        "Vitesse (m/s) vers laquelle l'huile mauve ramène une voiture.";
    GLUE_PULL: KF = KF::new(5.0), [0.0, 20.0], Live,
        "Collante : force",
        "Plus c'est grand, plus l'huile mauve freine fort.";
    GLUE_TIME: KF = KF::new(2.0), [0.0, 10.0], Live,
        "Collante : durée",
        "Temps (s) pour se décoller tout à fait après la flaque mauve ; la vitesse permise remonte peu à peu.";
    GLUE_COLOR: KC = KC::color(0.52, 0.16, 0.86), [0.0, 1.0], Live,
        "Collante : couleur",
        "Couleur de l'huile qui colle. Vaut pour les prochaines flaques.";
    GLUE_STRETCH: KF = KF::new(3.2), [0.0, 10.0], Live,
        "Collante : longueur des fils",
        "Longueur (m) des fils qui s'étirent entre les roues et la flaque avant de casser. 0 : aucun fil. Seulement pour l'œil.";
    TAR_STICK_TIME: KF = KF::new(6.0), [0.0, 30.0], Live,
        "Goudron collé : durée",
        "Temps (s) pendant lequel le goudron reste sur la voiture et sème des traces, après la flaque. Sans effet sur la conduite. 0 : rien ne colle.";
    TAR_TRACK_TIME: KF = KF::new(8.0), [0.0, 60.0], Live,
        "Goudron : durée des traces",
        "Temps (s) avant que les traces de goudron laissées au sol disparaissent. 0 : aucune trace.";
    TAR_BODY: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Goudron sur la caisse",
        "Quantité de goudron sur la carrosserie : plus c'est grand, plus il monte haut. 0 : seulement les roues.";
    TAR_COLOR: KC = KC::color(0.045, 0.040, 0.060), [0.0, 1.0], Live,
        "Goudron : couleur",
        "Couleur du goudron ; chaque morceau est un peu plus clair ou plus sombre. Vaut pour les prochaines flaques.";
    TAR_EDGE_A: KC = KC::color(0.62, 0.50, 0.95), [0.0, 1.0], Live,
        "Goudron : bord, première couleur",
        "Une des deux couleurs du bord irisé, qui rend la flaque visible de loin.";
    TAR_EDGE_B: KC = KC::color(0.35, 0.85, 0.95), [0.0, 1.0], Live,
        "Goudron : bord, deuxième couleur",
        "L'autre couleur du bord irisé.";
    TAR_EDGE_GLOW: KF = KF::new(0.55), [0.0, 1.0], Live,
        "Goudron : éclat du bord",
        "Clarté minimale du bord irisé, pour qu'il se voie à l'ombre et la nuit. 0 : éclairé comme le reste.";
    ITEM_DROP_BEHIND: KF = KF::new(3.0), [0.0, 10.0], Live,
        "Distance de pose derrière",
        "Distance (m) derrière la voiture où la flaque est posée.";

    [Gameplay, "Objet : roquette"]
    ROCKET_SPEED: KF = KF::new(85.0), [10.0, 200.0], Live,
        "Vitesse de la roquette",
        "Vitesse (m/s) : plus rapide qu'une voiture, même sous booster.";
    ROCKET_LIFETIME: KD = KD::new(4.0), [0.5, 20.0], Live,
        "Portée (durée de vol)",
        "Temps (s) avant que la roquette explose d'elle-même.";
    ROCKET_RADIUS: KF = KF::new(2.0), [0.2, 6.0], Live,
        "Rayon de touche",
        "Distance (m) à laquelle la roquette touche une voiture ou le camion.";
    ROCKET_HOVER: KF = KF::new(0.6), [0.0, 4.0], Live,
        "Hauteur de vol",
        "Hauteur (m) de la roquette au-dessus de la piste (elle suit le relief).";
    ITEM_FIRE_AHEAD: KF = KF::new(3.0), [0.0, 10.0], Live,
        "Départ devant la voiture",
        "Distance (m) devant la voiture où la roquette apparaît.";
    BLAST_RADIUS: KF = KF::new(3.0), [0.0, 15.0], Live,
        "Rayon de l'explosion",
        "Tout véhicule dans ce rayon (m) prend les dégâts de la roquette.";
    ROCKET_PAIR_GAP: KF = KF::new(1.7), [0.4, 6.0], Live,
        "Tier 2 : écart entre les deux",
        "Distance (m) entre les deux roquettes du tier 2, qui partent côte à côte.";
    HOMING_SPEED: KF = KF::new(58.0), [10.0, 200.0], Live,
        "Tier 3 : vitesse",
        "Vitesse (m/s) de la roquette chercheuse : moins vite que les autres, mais plus que n'importe quelle voiture.";
    HOMING_TURN: KF = KF::new(190.0), [10.0, 720.0], Live,
        "Tier 3 : virage",
        "De combien de degrés par seconde elle peut tourner vers sa cible. Plus bas : plus facile à esquiver.";
    HOMING_RANGE: KF = KF::new(130.0), [10.0, 500.0], Live,
        "Tier 3 : portée de visée",
        "Distance (m) jusqu'où elle choisit une cible.";
    HOMING_CONE: KF = KF::new(80.0), [5.0, 180.0], Live,
        "Tier 3 : angle de visée",
        "Elle ne choisit qu'une voiture à moins de tant de degrés de sa route (180 : tout autour).";
    HOMING_LIFE: KD = KD::new(6.0), [0.5, 20.0], Live,
        "Tier 3 : durée de vol",
        "Temps (s) avant qu'elle explose d'elle-même.";
    HOMING_SIZE: KF = KF::new(1.35), [0.5, 3.0], Live,
        "Tier 3 : taille",
        "Grosseur de la chercheuse, comparée à une roquette simple (pour l'œil seulement).";
    STUN_DURATION: KF = KF::new(1.3), [0.0, 10.0], Live,
        "Étourdissement",
        "Temps (s) pendant lequel une voiture touchée ne répond plus.";
    CRATER_RADIUS: KF = KF::new(1.8), [0.0, 6.0], Live,
        "Taille du cratère",
        "Rayon (m) du cratère creusé dans le sol mou.";
    CRATER_DEPTH: KF = KF::new(0.5), [0.0, 2.0], Live,
        "Profondeur du cratère",
        "Profondeur (m) d'un cratère (×mollesse du sol).";
    CRATER_MAX_DEPTH: KF = KF::new(0.8), [0.0, 3.0], Live,
        "Profondeur max des cratères",
        "Profondeur maximale (m) sous le sol d'origine, cratères cumulés.";
    TEST_ROCKET_INTERVAL: KF = KF::new(10.0), [1.0, 60.0], Live,
        "Roquettes test : intervalle",
        "Option de test « Roquettes test » : une roquette toutes les tant de secondes, en travers du haut de la bosse.";

    [Gameplay, "Objet : mine"]
    MINE_TRIGGER_DAMAGE: KI = KI::new(20), [0.0, 100.0], Live,
        "Dégâts pour qui déclenche",
        "PV perdus par la voiture dont une roue appuie sur le bouton rouge de la mine.";
    MINE_BLAST_DAMAGE: KI = KI::new(10), [0.0, 100.0], Live,
        "Dégâts autour",
        "PV perdus par les autres voitures prises dans l'explosion de la mine.";
    MINE_BLAST_RADIUS: KF = KF::new(2.8), [0.0, 15.0], Live,
        "Rayon de l'explosion",
        "Les autres voitures à moins de cette distance (m) de la mine prennent les dégâts « autour ». 2,8 m : la taille de la boule de feu de la mine (20 % plus petite que celle d'une roquette, 3,5 m).";
    MINE_BLAST_POWER: KF = KF::new(0.8), [0.1, 2.0], Live,
        "Puissance de l'explosion",
        "Puissance de l'explosion de la mine par rapport à celle d'une roquette (1 = pareil) : taille de la boule de feu, fumée, force qui soulève les voitures, volume du bruit. Les dégâts se règlent à part.";
    MINE_BLINK_PERIOD: KF = KF::new(0.65), [0.2, 5.0], Live,
        "Clignotement du bouton",
        "Le bouton rouge de la mine s'allume et bipe toutes les tant de secondes.";
    MINE_BEEP_RANGE: KF = KF::new(12.0), [0.5, 40.0], Live,
        "Portée du bip",
        "On entend le bip de la mine seulement à moins de cette distance (m) : de plus en plus fort en s'approchant.";
    MINE_BEEP_VOLUME: KF = KF::new(0.6), [0.0, 1.5], Live,
        "Volume du bip",
        "Volume du bip de la mine, tout près d'elle.";
    MINE_TRIGGER_RADIUS: KF = KF::new(0.53), [0.05, 2.0], Live,
        "Contact roue / bouton",
        "Distance (m) entre le bas d'une roue et le centre du bouton rouge en dessous de laquelle la mine saute. Plus grand : plus facile à déclencher (et à ne pas éviter).";
    MINE_BODY_RADIUS: KF = KF::new(0.45), [0.1, 1.5], Next,
        "Taille de la mine",
        "Rayon (m) de la mine ; sa hauteur suit (visuel, pour les mines posées ensuite).";
    MINE_BUTTON_SHARE: KF = KF::new(0.55), [0.2, 0.7], Next,
        "Taille du bouton",
        "Rayon du bouton rouge par rapport à celui de la mine : 0,55 = un peu plus de la moitié (visuel, pour les mines posées ensuite).";

    [Gameplay, "Objet : fumée"]
    FUMI_TIME: KF = KF::new(1.5), [0.1, 10.0], Live,
        "Durée de la traînée",
        "Temps (s) pendant lequel la voiture lâche de la fumée.";
    FUMI_LIFE: KF = KF::new(15.0), [1.0, 60.0], Live,
        "Durée de vie",
        "Temps (s) avant que la fumée lâchée ait disparu, dispersion comprise.";
    FUMI_COVER: KF = KF::new(2.5), [0.0, 30.0], Live,
        "Protection : durée en plus",
        "La voiture qui lâche de la fumée échappe aux roquettes à tête chercheuse, puis pendant encore ce temps (s). Celle qui la visait déjà est brouillée et passe à côté. 0 : la fumée ne protège pas.";
    FUMI_FADE: KF = KF::new(4.3), [0.2, 15.0], Live,
        "Durée de la dispersion",
        "Pendant ses dernières secondes, la fumée remue, monte et se défait.";
    FUMI_RATE: KF = KF::new(190.0), [10.0, 2000.0], Live,
        "Débit",
        "Volume de fumée (m³) lâché chaque seconde. Plus la voiture va vite, plus la traînée est longue et mince.";
    FUMI_SPREAD: KF = KF::new(7.0), [0.0, 30.0], Live,
        "Vitesse de sortie",
        "Vitesse (m/s) à laquelle la fumée s'écarte en sortant.";
    FUMI_NOZZLE: KF = KF::new(1.15), [0.3, 4.0], Live,
        "Largeur de sortie",
        "Rayon (m) de l'endroit d'où sort la fumée, derrière la voiture.";
    FUMI_SHAPE_TIME: KF = KF::new(3.0), [0.2, 10.0], Live,
        "Temps pour prendre sa place",
        "Pendant ce temps (s) après sa sortie, la fumée fixe la forme du nuage, celle qu'elle retrouve ensuite quand on la perce.";
    FUMI_REFILL: KF = KF::new(3.5), [0.1, 15.0], Live,
        "Temps pour se reboucher",
        "Temps (s) qu'un trou met à se refermer (aux deux tiers).";
    FUMI_CAR_PUSH: KF = KF::new(9.5), [0.0, 30.0], Live,
        "Voiture : poussée",
        "Vitesse (m/s) à laquelle une voiture lancée écarte la fumée.";
    FUMI_CAR_DRAG: KF = KF::new(0.38), [0.0, 1.0], Live,
        "Voiture : entraînement",
        "Part de la vitesse de la voiture donnée à la fumée qu'elle frôle.";
    FUMI_CAR_MARGIN: KF = KF::new(0.57), [0.0, 3.0], Live,
        "Voiture : portée",
        "Distance (m) autour de la carrosserie où la fumée est poussée.";
    FUMI_ROCKET_RADIUS: KF = KF::new(1.3), [0.0, 6.0], Live,
        "Roquette : largeur du tunnel",
        "Rayon (m) du trou percé par une roquette.";
    FUMI_ROCKET_PUSH: KF = KF::new(8.0), [0.0, 30.0], Live,
        "Roquette : poussée",
        "Vitesse (m/s) à laquelle une roquette écarte la fumée.";
    FUMI_BLAST_RADIUS: KF = KF::new(8.0), [0.0, 30.0], Live,
        "Explosion : rayon",
        "Rayon (m) dans lequel une explosion de roquette souffle la fumée. Une mine suit sa puissance.";
    FUMI_BLAST_PUSH: KF = KF::new(18.0), [0.0, 60.0], Live,
        "Explosion : poussée",
        "Vitesse (m/s) de la fumée soufflée par une explosion.";
    FUMI_SWIRL: KF = KF::new(0.5), [0.0, 8.0], Live,
        "Remous",
        "Force des remous qui font vivre la fumée.";
    FUMI_RISE: KF = KF::new(0.1), [-3.0, 8.0], Live,
        "Montée",
        "Force qui fait monter la fumée (négatif : elle s'étale au sol).";
    FUMI_DRAG: KF = KF::new(3.0), [0.1, 10.0], Live,
        "Freinage de l'air",
        "Plus c'est haut, plus vite la fumée poussée s'arrête.";
    FUMI_SOUND_VOLUME: KF = KF::new(0.5), [0.0, 1.5], Live,
        "Volume du son",
        "Volume du souffle pendant qu'une voiture lâche de la fumée.";
    FUMI_CELL: KF = KF::new(0.4), [0.25, 1.5], Live,
        "Taille des cases",
        "Côté (m) des cases de calcul (0,5). Plus petit : plus fin, mais beaucoup plus lourd. Changer ce réglage efface la fumée en cours.";
    FUMI_CELL_MIN: KF = KF::new(if cfg!(target_os = "android") { 0.8 } else { 0.2 }), [0.2, 1.5], Live,
        "Taille mini des cases (téléphone)",
        "La fumée n'est jamais calculée plus finement que ça, quelle que soit la config. 0,8 sur un téléphone : presque le même nuage, bien moins de calcul.";

    [Gameplay, "Objet : bouclier"]
    SHIELD_DURATION: KF = KF::new(4.8), [0.5, 30.0], Live,
        "Durée du bouclier",
        "Temps (s) pendant lequel la voiture ne prend aucun dégât après avoir utilisé le bouclier : ni chocs, ni roquettes, ni mines, ni caisse du camion. Elle est quand même poussée (les chocs restent des chocs).";

    [Gameplay, "Objet : fléau"]
    FLAIL_CHAIN: KF = KF::new(4.5), [1.0, 20.0], Next,
        "Longueur de la chaîne (m)",
        "Distance (m) la plus grande entre l'arrière de la voiture et la boule. Vaut pour la prochaine boule sortie.";
    FLAIL_SIZE: KF = KF::new(0.9), [0.3, 4.0], Live,
        "Taille de la boule (m)",
        "Diamètre (m) de la boule de métal, sans ses piques.";
    FLAIL_MASS: KF = KF::new(0.45), [0.05, 5.0], Live,
        "Poids de la boule",
        "Par rapport à une voiture (1 : aussi lourde). Plus elle est lourde, plus elle repousse celui qu'elle cogne. Elle ne ralentit jamais la voiture qui la tire : la conduite reste la même.";
    FLAIL_DAMAGE: KI = KI::new(10), [0.0, 100.0], Live,
        "Dégâts d'un coup",
        "PV perdus par la voiture que la boule cogne.";
    FLAIL_HIT_SPEED: KF = KF::new(3.0), [0.0, 40.0], Live,
        "Vitesse d'un vrai coup",
        "Vitesse du choc (m/s) à partir de laquelle la boule fait mal. En dessous, elle pousse seulement.";
    FLAIL_COOLDOWN: KF = KF::new(1.0), [0.1, 10.0], Live,
        "Délai entre deux coups (s)",
        "La même boule ne peut pas blesser deux fois la même voiture avant ce temps (s).";
    FLAIL_HOLD: KF = KF::new(1.0), [0.0, 10.0], Live,
        "Délai avant de la lâcher (s)",
        "Temps (s) après la sortie de la boule avant de pouvoir la détacher (clic droit, ou clic sur le stick gauche).";
    FLAIL_TOW_TIME: KF = KF::new(7.0), [0.0, 120.0], Live,
        "Temps accroché au plus (s)",
        "Au bout de ce temps (s), la boule se détache toute seule. 0 : elle reste tant qu'on ne la lâche pas.";
    FLAIL_DRAG: KF = KF::new(1.5), [0.0, 10.0], Live,
        "Frottement, accrochée",
        "À quel point le sol freine la boule tirée. Plus haut : elle reste bien derrière ; plus bas : elle balance davantage.";
    FLAIL_ROLL_DRAG: KF = KF::new(0.29), [0.05, 10.0], Live,
        "Frottement, lâchée",
        "À quel point le sol freine la boule lâchée. Plus bas : elle roule plus loin.";
    FLAIL_BOUNCE: KF = KF::new(0.08), [0.0, 0.9], Live,
        "Rebond",
        "Part de sa vitesse gardée quand elle retombe au sol.";
    FLAIL_STOP_SPEED: KF = KF::new(0.8), [0.05, 10.0], Live,
        "Vitesse d'arrêt",
        "Lâchée et plus lente que cette vitesse (m/s), la boule disparaît.";
    FLAIL_FADE: KF = KF::new(0.6), [0.05, 5.0], Live,
        "Disparition (s)",
        "Durée (s) de l'animation : elle tourne sur elle-même en rapetissant, dans une gerbe d'étincelles.";
    FLAIL_GROOVE: KF = KF::new(0.04), [0.0, 0.2], Live,
        "Sillon dans la terre",
        "Profondeur (m) creusée par mètre parcouru sur un sol meuble. 0 : aucun sillon.";
    FLAIL_SPARKS: KU = KU::new(28), [0.0, 200.0], Live,
        "Étincelles d'un coup",
        "Nombre d'étincelles projetées par un coup de boule.";
    FLAIL_VOLUME: KF = KF::new(0.73), [0.0, 1.5], Live,
        "Volume du fléau",
        "Volume des chocs, des retombées et du grondement de la boule.";
    BOT_FLAIL: KF = KF::new(0.05), [0.0, 1.0], Live,
        "PNJ : envie de s'en servir",
        "Chance, à chaque décision, qu'un PNJ sorte la boule quand un adversaire le suit de près.";

    [Gameplay, "Station essence"]
    STATION_PARK_TIME: KF = KF::new(1.0), [0.0, 5.0], Live,
        "Temps pour être garé (s)",
        "Temps (s) à passer les 4 roues sur le sol de la station, n'importe où, pour être garé. En Survie 2, l'écran de la station s'ouvre alors.";

    [Gameplay, "Tremplins"]
    TREMPLIN_LENGTH: KF = KF::new(5.4), [2.0, 20.0], Next,
        "Longueur d'un tremplin neuf",
        "Longueur au sol (m) d'un tremplin qu'on vient de poser dans l'éditeur (chacun se règle ensuite à part).";
    TREMPLIN_WIDTH: KF = KF::new(4.5), [1.5, 20.0], Next,
        "Largeur d'un tremplin neuf",
        "Largeur (m) d'un tremplin qu'on vient de poser dans l'éditeur (chacun se règle ensuite à part).";
    TREMPLIN_HEIGHT: KF = KF::new(1.8), [0.3, 8.0], Next,
        "Hauteur d'un tremplin neuf",
        "Hauteur (m) d'un tremplin qu'on vient de poser dans l'éditeur (chacun se règle ensuite à part).";
    TREMPLIN_THICK: KF = KF::new(0.25), [0.15, 0.6], Next,
        "Épaisseur de la planche (physique)",
        "Épaisseur (m) de la planche inclinée sur laquelle on roule, pour les collisions seulement. Prise en compte au prochain chargement du circuit.";
    TREMPLIN_STEEL_COLOR: KC = KC::color(0.467, 0.447, 0.424), [0.0, 1.0], Next,
        "Acier",
        "Couleur du métal des tremplins. Prise en compte au prochain chargement du circuit.";
    TREMPLIN_RUST_COLOR: KC = KC::color(0.494, 0.271, 0.161), [0.0, 1.0], Next,
        "Rouille",
        "Couleur de la rouille des tremplins (les bruns et les orangés en découlent). Prise en compte au prochain chargement du circuit.";
    TREMPLIN_STRIPE_COLOR: KC = KC::color(0.851, 0.635, 0.118), [0.0, 1.0], Next,
        "Bandes du sommet",
        "Couleur des bandes peintes au sommet des tremplins (en alternance avec du noir). Prise en compte au prochain chargement du circuit.";

    [Gameplay, "Objets importés"]
    PROP_SOLIDS_SHOWN: KB = KB::new(false), [0.0, 1.0], Live,
        "Voir les collisions",
        "Montre en rouge les collisions des objets importés (celles qu'on ajoute dans l'éditeur, onglet « Décor »). Seulement pendant un essai de circuit.";

    [Gameplay, "Boosters posés au sol"]
    BOOST_PAD_LENGTH: KF = KF::new(6.0), [1.5, 40.0], Next,
        "Longueur d'un booster neuf",
        "Longueur (m) d'un booster posé d'un simple clic dans l'éditeur (sinon : la taille du rectangle tracé).";
    BOOST_PAD_WIDTH: KF = KF::new(3.0), [1.5, 20.0], Next,
        "Largeur d'un booster neuf",
        "Largeur (m) d'un booster posé d'un simple clic dans l'éditeur (sinon : la taille du rectangle tracé).";
    BOOST_PAD_PUSH: KF = KF::new(50.0), [0.0, 150.0], Live,
        "Poussée de travers",
        "Accélération (m/s gagnés par seconde) dans le sens des flèches pour une voiture qui arrive de travers ou à l'envers. Bien alignée, elle prend le même boost que l'objet (voir « Objet : booster »).";
    BOOST_PAD_WAVES: KF = KF::new(1.5), [0.0, 6.0], Live,
        "Vitesse des flèches",
        "Nombre de vagues de lumière par seconde sur les flèches.";
    BOOST_PAD_LIGHT: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Force de la lumière",
        "Luminosité des flèches et des cases jaunes quand elles s'allument.";
    BOOST_PAD_HALO: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Force du halo",
        "Luminosité du voile de lumière sur les côtés (0 : pas de halo).";
    BOOST_PAD_HALO_HEIGHT: KF = KF::new(0.5), [0.05, 3.0], Next,
        "Hauteur du halo",
        "Hauteur (m) du voile de lumière sur les côtés. Prise en compte au prochain chargement du circuit.";
    BOOST_PAD_ARROW_COLOR: KC = KC::color(1.0, 0.557, 0.153), [0.0, 1.0], Live,
        "Couleur des flèches",
        "Couleur des flèches allumées.";
    BOOST_PAD_EDGE_COLOR: KC = KC::color(1.0, 0.767, 0.153), [0.0, 1.0], Live,
        "Couleur des cases du bord",
        "Couleur des cases jaunes du bord quand elles s'allument.";
    BOOST_PAD_HALO_COLOR: KC = KC::color(1.0, 0.557, 0.153), [0.0, 1.0], Live,
        "Couleur du halo",
        "Couleur du voile de lumière sur les côtés.";
    BOOST_PAD_FLARE_SIZE: KF = KF::new(6.0), [1.0, 12.0], Next,
        "Halo au passage : taille",
        "Le halo devient ce nombre de fois plus haut là où passe une voiture qui prend le booster dans le bon sens (1 : pas de changement). Pris en compte au prochain chargement du circuit.";
    BOOST_PAD_FLARE_LIGHT: KF = KF::new(6.0), [1.0, 12.0], Live,
        "Halo au passage : force",
        "Le halo devient ce nombre de fois plus lumineux là où passe une voiture qui prend le booster dans le bon sens (1 : pas de changement).";
    BOOST_PAD_FLARE_WIDTH: KF = KF::new(1.4), [0.3, 6.0], Live,
        "Halo au passage : étendue",
        "Distance (m) sur laquelle le halo grandit devant et derrière la voiture.";
    BOOST_PAD_FLARE_FADE: KF = KF::new(0.35), [0.02, 3.0], Live,
        "Halo au passage : durée",
        "Temps (s) que met le halo à retomber derrière la voiture.";

    [Gameplay, "Survie 2 : or et station"]
    SHOP_GOLD: KF = KF::new(10.0), [0.0, 200.0], Live,
        "Or par voxel vendu",
        "Pièces d'or gagnées pour chaque voxel vendu sur le plateau du camion, en zone rouge.";
    SHOP_SELL_TIME: KF = KF::new(0.2), [0.02, 3.0], Live,
        "Temps pour vendre un voxel",
        "Temps (s) entre deux voxels vendus (seulement si « Vente d'un coup » est à 0).";
    SHOP_SELL_HOLD: KF = KF::new(1.0), [0.0, 10.0], Live,
        "Vente d'un coup : temps sur le camion",
        "Temps (s) à tenir sur le plateau, en zone rouge, pour vendre tout son sac d'un coup : or et soins arrivent ensemble. Descendre avant ne rapporte rien. 0 : les voxels se vendent un par un.";
    SHOP_BIG_SALE: KU = KU::new(30), [1.0, 500.0], Live,
        "Grosse vente : voxels",
        "Nombre de voxels vendus d'un coup à partir duquel « Pourboire » et « Roi du marché » donnent leur bonus.";
    SHOP_GUARD_TIME: KF = KF::new(3.0), [0.0, 30.0], Live,
        "Garde du corps : durée après la vente",
        "Temps (s) où la protection de « Garde du corps » dure encore une fois le sac vendu.";
    SHOP_LOOT: KB = KB::new(true), [0.0, 1.0], Live,
        "Ramasser les voxels des autres",
        "Oui : on peut ramasser et vendre aussi les voxels tombés des autres voitures. Non : seulement les siens (une voiture intacte n'a alors rien à vendre).";
    SHOP_TIER_FIRST: KF = KF::new(150.0), [10.0, 5000.0], Live,
        "Or du premier palier",
        "Or gagné en tout (même déjà dépensé) pour atteindre le palier 1.";
    SHOP_TIER_STEP: KF = KF::new(75.0), [0.0, 5000.0], Live,
        "Or en plus à chaque palier",
        "Chaque palier demande tant d'or de plus que celui d'avant.";
    SHOP_PRICE_1: KF = KF::new(100.0), [0.0, 9999.0], Live,
        "Arbre : prix, force 1",
        "Prix d'un modificateur de force 1 (premier de chaque branche).";
    SHOP_PRICE_2: KF = KF::new(200.0), [0.0, 9999.0], Live,
        "Arbre : prix, force 2",
        "Prix d'un modificateur de force 2.";
    SHOP_PRICE_3: KF = KF::new(400.0), [0.0, 9999.0], Live,
        "Arbre : prix, force 3",
        "Prix d'un modificateur de force 3.";
    SHOP_PRICE_4: KF = KF::new(700.0), [0.0, 9999.0], Live,
        "Arbre : prix, force 4",
        "Prix d'un modificateur de force 4 (fond de l'arbre).";
    SHOP_TREE_LOOK: KU = KU::new(2), [1.0, 3.0], Live,
        "Aspect de l'arbre",
        "1 : colonnes. 2 : étoile (colonnes sur téléphone). 3 : une branche à la fois, en grand (d'office sur téléphone debout).";
    SHOP_BOT_WAIT: KF = KF::new(1.1), [0.0, 10.0], Live,
        "PNJ : temps par choix",
        "Temps (s) que met un PNJ garé à la station pour chacun de ses choix.";
    SHOP_VOLUME: KF = KF::new(0.6), [0.0, 1.5], Live,
        "Volume des sons",
        "Palier passé et modificateur pris. 0 : muet.";
    PRIZE_HIT: KI = KI::new(5), [0.0, 200.0], Live,
        "Or par voiture touchée",
        "Or gagné en touchant une autre voiture : une seule fois par flaque, par roquette et par mine, et à chaque coup de fléau. Une voiture sous bouclier ne rapporte rien, sauf dans une flaque (elle y glisse quand même).";
    PRIZE_BOOST: KI = KI::new(10), [0.0, 200.0], Live,
        "Or par coup de booster",
        "Or gagné en percutant une autre voiture au booster.";
    SALE_BEAM_TIME: KF = KF::new(3.2), [0.0, 15.0], Live,
        "Vente : durée du rayon (s)",
        "La spirale verte et dorée qui monte au ciel quand une voiture vend ses voxels sur le camion. 0 : aucune.";
    SALE_BEAM_HEIGHT: KF = KF::new(85.0), [5.0, 300.0], Live,
        "Vente : hauteur du rayon",
        "Hauteur (m) de cette spirale : plus haute, elle se voit de plus loin.";
    SALE_BEAM_WIDTH: KF = KF::new(1.0), [0.2, 5.0], Live,
        "Vente : largeur du rayon",
        "1 : 3 m de large en bas, 7 m en haut.";
    SALE_BEAM_SPIN: KF = KF::new(7.0), [0.0, 30.0], Live,
        "Vente : vitesse de rotation",
        "Vitesse (rad/s) à laquelle elle tourne.";
    SALE_BEAM_LIGHT: KF = KF::new(1.3), [0.2, 6.0], Live,
        "Vente : éclat du rayon",
        "Au-dessus de 1, elle fait naître un halo lumineux.";

    [Gameplay, "Voxels, ramassage et soins"]
    VOXEL_PICKUP_RADIUS: KF = KF::new(4.0), [0.0, 15.0], Live,
        "Rayon de ramassage",
        "Distance (m) à laquelle une voiture aspire ses voxels tombés sur la piste.";
    HP_PER_VOXEL: KF = KF::new(1.0), [0.0, 10.0], Live,
        "PV rendus par voxel",
        "PV rendus par chaque voxel rapporté au camion (chaque PV perdu fait tomber un voxel).";
    VOXEL_BAG_MAX: KU = KU::new(99), [0.0, 500.0], Live,
        "Taille du sac de voxels",
        "Nombre maximal de voxels qu'une voiture peut traîner (au-delà, elle serait à 0 PV).";
    VOXEL_CONSUME_INTERVAL: KF = KF::new(0.08), [0.01, 1.0], Live,
        "Vitesse de consommation",
        "Sur le plateau du camion, un voxel traîné est consommé toutes les tant de secondes.";
    BAG_SCATTER_PICKUP_DELAY: KF = KF::new(1.5), [0.0, 10.0], Live,
        "Sac éclaté : délai",
        "Sac éclaté par une roquette : délai (s) avant de pouvoir ramasser les voxels dispersés.";
    HEAL_GRACE: KF = KF::new(0.5), [0.0, 3.0], Live,
        "Tolérance en quittant le plateau",
        "Une roue qui quitte le plateau moins longtemps que ça (s) n'interrompt pas les soins.";
    REPAIR_FLIGHT: KF = KF::new(0.32), [0.05, 3.0], Live,
        "Réparation : vol d'un voxel",
        "Durée (s) du vol d'un voxel jusqu'à sa place sur la carrosserie.";
    REPAIR_PART_FLIGHT: KF = KF::new(0.45), [0.05, 3.0], Live,
        "Réparation : vol d'une pièce",
        "Durée (s) du vol d'une pièce réparée (pare-brise, pare-chocs...) jusqu'à sa place.";
    REPAIR_DENT_RATE: KF = KF::new(0.5), [0.0, 5.0], Live,
        "Réparation des bosses",
        "Vitesse à laquelle les bosses se résorbent pendant les soins (par seconde).";
    VOXEL_TRAIL_STIFFNESS: KF = KF::new(40.0), [1.0, 200.0], Live,
        "Grappe : raideur",
        "Les voxels ramassés suivent la voiture en grappe, tenus par un ressort : sa raideur.";
    VOXEL_TRAIL_DAMPING: KF = KF::new(7.0), [0.0, 50.0], Live,
        "Grappe : amortissement",
        "Amortissement de ce ressort.";
    VOXEL_BAG_SPACING: KF = KF::new(0.9), [0.5, 3.0], Live,
        "Grappe : espacement",
        "Espacement entre les voxels de la grappe (1 = collés).";
    VOXEL_BAG_GAP: KF = KF::new(0.5), [0.0, 3.0], Live,
        "Grappe : distance au pare-chocs",
        "Distance (m) entre la grappe et le pare-chocs arrière.";
    DEBRIS_LIFETIME: KF = KF::new(120.0), [1.0, 600.0], Live,
        "Durée de vie des débris",
        "Temps (s) avant que les débris disparaissent (sauf les voxels ramassables, qui restent jusqu'à la remise à neuf de leur voiture).";
    DEBRIS_MAX: KU = KU::new(700), [0.0, 3000.0], Live,
        "Nombre max de débris",
        "Au-delà, les plus vieux disparaissent d'abord. Plus haut : plus joli, mais plus coûteux.";
    PLAY_AREA_MARGIN: KF = KF::new(0.2), [0.0, 3.0], Live,
        "Zone de jeu des voxels",
        "Les voxels et débris restent entre les murs (à cette marge près, m) et jamais sous le sol.";
    TRUCK_DEBRIS_CLEAR_HEIGHT: KF = KF::new(4.0), [0.0, 10.0], Live,
        "Pas de débris sur le camion",
        "Un débris plus bas que ça (m) au-dessus du camion est chassé hors de son emprise.";

    [Gameplay, "Camion"]
    TRUCK_SPEED: KF = KF::new(15.0), [0.0, 40.0], Live,
        "Vitesse du camion",
        "Vitesse de croisière (m/s) du camion qui fait le tour du circuit.";
    TRUCK_TURN_G: KF = KF::new(8.0), [1.0, 40.0], Live,
        "Trajet déplacé : allure en virage",
        "Quand son trajet passe par des routes ajoutées, le camion ralentit dans les carrefours serrés pour ne pas dépasser cette accélération de côté (m/s²). Plus haut : il ralentit moins.";
    RAMP_REST_ANGLE: KF = KF::new(0.22), [0.0, 1.2], Next,
        "Angle de repos des rampes",
        "Angle de départ des rampes (rad, vers le bas par rapport au plateau).";
    RAMP_DAMP: KF = KF::new(1.2), [0.0, 10.0], Live,
        "Amortissement des rampes",
        "Freine le balancement des rampes articulées.";
    RAMP_WIDTH_SCALE: KF = KF::new(1.38), [0.8, 1.45], Next,
        "Largeur des rampes",
        "Largeur des deux planches par rapport au modèle 3D (75 cm). 1,38 : 20 % plus larges qu'à l'origine du jeu (1,15). Physique et affichage changent ensemble.";
    TRUCK_STACK_TOP: KF = KF::new(3.0), [2.3, 5.0], Next,
        "Cheminées : hauteur",
        "Hauteur (m) des deux cheminées chromées derrière la cabine ; les voitures les cognent.";
    TRUCK_SPARKS: KF = KF::new(45.0), [0.0, 200.0], Live,
        "Étincelles des rampes",
        "Étincelles quand une rampe tape puis racle le bout d'un tremplin (0 : aucune).";
    TRUCK_OIL_TIME: KF = KF::new(2.5), [0.0, 10.0], Live,
        "Camion dans l'huile : durée",
        "Le camion qui roule sur une flaque patine pendant ce temps (s)...";
    TRUCK_OIL_SPEED_FACTOR: KF = KF::new(0.45), [0.0, 1.0], Live,
        "Camion dans l'huile : vitesse",
        "... ralentit à cette fraction de sa vitesse...";
    TRUCK_OIL_WOBBLE: KF = KF::new(0.22), [0.0, 1.0], Live,
        "Camion dans l'huile : chasse",
        "... et chasse de l'arrière de cet angle au plus (rad).";
    TRUCK_GLUE_TIME: KF = KF::new(2.5), [0.0, 10.0], Live,
        "Camion dans l'huile collante : durée",
        "Le camion qui roule sur une flaque mauve est retenu pendant ce temps (s)...";
    TRUCK_GLUE_SPEED: KF = KF::new(0.7), [0.3, 1.0], Live,
        "Camion dans l'huile collante : vitesse",
        "... et roule à cette fraction de sa vitesse, sans chasser de l'arrière. Il ne s'arrête jamais.";
    TRUCK_JUMP_MAX_VY: KF = KF::new(6.0), [0.0, 25.0], Live,
        "Saut du camion : élan maximal",
        "Vitesse verticale (m/s) maximale du camion quand il décolle d'un tremplin. Plus bas : il saute moins haut et moins loin.";
    TRUCK_JUMP_NOSE: KF = KF::new(0.4), [0.05, 1.0], Live,
        "Saut du camion : nez qui plonge",
        "Quand une moitié du camion a quitté le tremplin et pas l'autre, part de la gravité qui la fait tomber. Plus haut : le nez plonge plus au sommet.";
    TRUCK_JUMP_LEVEL: KF = KF::new(14.0), [0.0, 80.0], Live,
        "Saut du camion : remise à plat",
        "Force qui remet le camion à plat pendant le vol. Plus haut : il retombe plus à plat.";
    TRUCK_WHEEL_R: KF = KF::new(0.6), [0.2, 1.5], Next,
        "Rayon des roues du camion",
        "Rayon (m) des roues affichées du camion (visuel).";
    TRUCK_WHEEL_K: KF = KF::new(300.0), [20.0, 2000.0], Live,
        "Suspension des roues du camion",
        "Raideur du ressort des roues affichées du camion (visuel).";
    TRUCK_WHEEL_DAMP: KF = KF::new(26.0), [0.0, 120.0], Live,
        "Amortisseurs du camion",
        "Amortissement des roues affichées du camion (visuel).";
    TRUCK_WHEEL_TRAVEL: KF = KF::new(0.4), [0.0, 1.5], Live,
        "Débattement des roues du camion",
        "Débattement (m) des roues affichées du camion (visuel).";

    [Gameplay, "Modes en équipe : foot"]
    BALL_FIRST: KF = KF::new(30.0), [0.0, 180.0], Next,
        "Première balle (s)",
        "Temps (s) avant que la balle arrive sur la piste, au début de la partie.";
    BALL_RESPAWN: KF = KF::new(30.0), [0.0, 180.0], Live,
        "Balle suivante (s)",
        "Temps (s) avant qu'une nouvelle balle arrive, après un but.";
    BALL_SCORE_TIME: KF = KF::new(1.0), [0.0, 15.0], Live,
        "Temps sur le camion pour marquer (s)",
        "Le porteur de la balle doit rester ce temps (s) sur le plateau du camion pour marquer.";
    BALL_SIZE: KF = KF::new(1.3), [0.4, 4.0], Live,
        "Taille de la balle (m)",
        "Diamètre (m) de la balle posée sur la piste.";
    BALL_PICKUP: KF = KF::new(2.3), [0.5, 8.0], Live,
        "Distance de ramassage (m)",
        "On prend la balle quand le milieu de la voiture passe à moins de cette distance (m).";
    BALL_LOCK: KF = KF::new(0.8), [0.0, 5.0], Live,
        "Délai pour la reprendre (s)",
        "Celui qui vient de lâcher la balle doit attendre ce temps (s) avant de pouvoir la reprendre.";
    BALL_THROW_SPEED: KF = KF::new(17.0), [0.0, 60.0], Live,
        "Passe : vitesse",
        "Vitesse (m/s) de la balle tirée, en plus de celle de la voiture.";
    BALL_THROW_UP: KF = KF::new(5.0), [0.0, 25.0], Live,
        "Passe : hauteur",
        "Vitesse (m/s) vers le haut de la balle tirée. Plus haut : elle vole plus loin.";
    BALL_SCATTER: KF = KF::new(6.5), [0.0, 25.0], Live,
        "Explosion : élan de la balle",
        "Vitesse (m/s) à laquelle une explosion fait sauter la balle du sac.";
    BALL_BOUNCE: KF = KF::new(0.55), [0.0, 0.95], Live,
        "Rebond",
        "Part de la vitesse gardée à chaque rebond.";
    BALL_ROLL_DRAG: KF = KF::new(0.7), [0.0, 6.0], Live,
        "Freinage au sol",
        "Freine la balle qui roule. Plus haut : elle s'arrête plus vite.";
    BALL_BEAM: KF = KF::new(9.0), [0.0, 40.0], Live,
        "Rayon de lumière (m)",
        "Hauteur (m) de la lumière qui montre où est la balle (0 : aucune).";
    BOT_PASS: KF = KF::new(0.06), [0.0, 1.0], Live,
        "PNJ : envie de faire une passe",
        "Chance, à chaque image, qu'un PNJ bien placé fasse une passe à un équipier.";

    [Gameplay, "Départ de la partie"]
    START_HOLD: KF = KF::new(3.0), [0.0, 10.0], Live,
        "Descente de la caméra au départ (s)",
        "Avant chaque manche, la caméra descend du ciel, d'où l'on voit tout le circuit, jusque derrière la voiture. Tout reste figé pendant ce temps ; ensuite commence le compte à rebours. 0 : pas de descente.";
    START_SKY: KF = KF::new(1.12), [0.3, 3.0], Live,
        "Hauteur de la vue du ciel",
        "1 : le circuit tient juste dans l'image. Plus grand : la caméra part de plus haut.";
    START_COUNT: KU = KU::new(3), [0.0, 10.0], Live,
        "Compte à rebours (s)",
        "Secondes comptées en grand à l'écran avant « GO !! ». Tout reste figé jusqu'au départ. 0 : pas de compte à rebours.";
    START_GO: KF = KF::new(0.8), [0.0, 3.0], Live,
        "Durée de « GO !! » (s)",
        "Temps d'affichage de « GO !! » au départ. On peut déjà rouler. 0 : pas affiché.";
    START_SIZE: KF = KF::new(1.0), [0.3, 2.0], Live,
        "Taille du compte à rebours",
        "Taille des chiffres et de « GO !! ».";

    [Gameplay, "Emotes"]
    EMOTE_TIME: KF = KF::new(4.0), [1.0, 15.0], Live,
        "Durée d'une emote (s)",
        "Temps que dure une emote en course (la voiture freine d'abord). Le dodo, lui, dure tant qu'on ne touche à rien. Toucher une commande arrête toute emote.";
    EMOTE_SMOKE: KF = KF::new(0.5), [0.0, 2.0], Live,
        "Donut : fumée",
        "Fumée des pneus pendant l'emote « Donut » (en plus de celle de la vraie conduite). 0 : aucune.";
    EMOTE_CLODS: KF = KF::new(26.0), [0.0, 100.0], Live,
        "Donut : mottes de boue",
        "Petites mottes de boue lancées chaque seconde par l'emote « Donut ». 0 : aucune.";

    [Gameplay, "Danse du vainqueur"]
    VICTORY_TITLE: KF = KF::new(2.0), [0.0, 10.0], Live,
        "Annonce « WINNER » (s)",
        "Fin de partie : temps d'affichage de « WINNER » et du pseudo du vainqueur avant sa danse.";
    VICTORY_DANCE: KF = KF::new(4.0), [0.0, 10.0], Live,
        "Durée de la danse (s)",
        "Temps que dure la danse de la voiture du vainqueur ; sa musique va au même rythme. 0 : ni annonce ni danse, l'écran de fin vient tout de suite.";
    VICTORY_JUMP: KF = KF::new(1.9), [0.0, 5.0], Live,
        "Hauteur du saut (m)",
        "Hauteur du saut pendant la danse. Au-dessus de 1,2 m, la voiture fait un tonneau en l'air.";
    VICTORY_PARADE: KF = KF::new(6.0), [0.0, 15.0], Live,
        "Équipes : durée du défilé (s)",
        "Victoire en équipe : temps que dure le défilé des gagnants ; sa musique va au même rythme. 0 : ni annonce ni défilé, l'écran de fin vient tout de suite.";
    PARADE_ROLL: KF = KF::new(22.0), [2.0, 60.0], Next,
        "Équipes : longueur du défilé (m)",
        "Distance que parcourent les voitures de l'équipe gagnante sur leur tapis (moins si la piste manque de place).";
    VICTORY_CAM: KF = KF::new(8.5), [4.0, 20.0], Live,
        "Recul de la caméra (m)",
        "Distance entre la caméra et la voiture qui danse.";
    VICTORY_CONFETTI: KI = KI::new(240), [0.0, 1000.0], Next,
        "Confettis",
        "Nombre de confettis lancés autour du podium (trois fois moins en qualité basse). 0 : aucun.";
    VICTORY_VOLUME: KF = KF::new(0.65), [0.0, 1.5], Live,
        "Volume",
        "Volume de l'annonce, de la musique et des klaxons.";

    [Gameplay, "Parties en manches"]
    ROUND_PAUSE: KF = KF::new(5.0), [0.5, 20.0], Live,
        "Pause entre deux manches (s)",
        "Temps (s) entre la fin d'une manche et le départ de la suivante.";
    ROUND_END: KF = KF::new(2.5), [0.0, 15.0], Live,
        "Pause avant l'écran de fin (s)",
        "Temps (s) entre la dernière manche gagnée et l'écran de fin.";
    ROUND_SKIP: KF = KF::new(15.0), [0.0, 120.0], Live,
        "PNJ entre eux (s)",
        "Quand tous les joueurs sont éliminés, la manche s'arrête après ce temps (s) et le PNJ le mieux placé gagne. 0 : on attend la vraie fin.";
    ROUND_VOLUME: KF = KF::new(0.55), [0.0, 1.5], Live,
        "Volume de la fin de manche",
        "Volume de la petite fanfare qui annonce la fin d'une manche.";

    [Gameplay, "Mode : patate chaude"]
    POTATO_FIRST: KF = KF::new(6.0), [0.0, 60.0], Next,
        "Première patate (s)",
        "Temps (s) avant que la patate tombe sur quelqu'un, au début de la manche.";
    POTATO_NEXT: KF = KF::new(5.0), [0.0, 60.0], Live,
        "Patate suivante (s)",
        "Temps (s) entre une explosion et la patate suivante.";
    POTATO_LUCK: KF = KF::new(0.25), [0.0, 0.9], Live,
        "Hasard de la mèche",
        "La mèche dure le temps écrit dans le mode, plus ou moins cette part (0,25 : un quart en plus ou en moins).";
    POTATO_LOCK: KF = KF::new(1.5), [0.0, 10.0], Live,
        "Délai avant de la rendre (s)",
        "Celui qui vient de recevoir la patate doit attendre ce temps (s) avant de pouvoir la refiler.";
    POTATO_REACH: KF = KF::new(0.45), [0.0, 5.0], Live,
        "Portée du contact (m)",
        "La patate passe quand deux voitures sont à moins de cette distance (m) l'une de l'autre.";
    POTATO_SIZE: KF = KF::new(1.1), [0.3, 4.0], Live,
        "Taille de la patate (m)",
        "Longueur (m) de la patate au-dessus de la voiture.";
    POTATO_VOLUME: KF = KF::new(0.6), [0.0, 1.5], Live,
        "Volume du tic-tac",
        "Volume de la mèche et du passage de la patate.";

    [Gameplay, "Mode : baril d'essence"]
    BARREL_FIRST: KF = KF::new(30.0), [0.0, 180.0], Next,
        "Premier baril (s)",
        "Temps (s) avant que le baril arrive sur la piste, au début de la manche.";
    BARREL_RESPAWN: KF = KF::new(30.0), [0.0, 180.0], Live,
        "Baril suivant (s)",
        "Temps (s) avant qu'un nouveau baril arrive, après un plein.";
    BARREL_FILL_TIME: KF = KF::new(1.0), [0.0, 15.0], Live,
        "Temps pour faire le plein (s)",
        "Temps (s) à rester arrêté sur le sol de la station, 4 roues dessus, avec le baril. Sans station sur le circuit : sur le plateau du camion.";
    BARREL_PARK_SPEED: KF = KF::new(1.5), [0.1, 10.0], Live,
        "Vitesse pour être garé",
        "En dessous de cette vitesse (m/s), les 4 roues sur le sol de la station, la voiture fait le plein.";
    BARREL_IDLE: KF = KF::new(0.0), [0.0, 1.0], Live,
        "Consommation sans accélérer",
        "Essence brûlée sans accélérer, par rapport à l'accélérateur à fond. 0 : rien du tout (rester immobile ne coûte rien).";
    BARREL_SIZE: KF = KF::new(1.4), [0.4, 4.0], Live,
        "Taille du baril (m)",
        "Hauteur (m) du baril. Il vole, roule, se ramasse et se tire comme la balle du foot (mêmes réglages).";
    BARREL_VOLUME: KF = KF::new(0.8), [0.0, 1.5], Live,
        "Volume du plein",
        "Volume du bruit de pompe quand un réservoir se remplit.";
    BARREL_ALERT: KF = KF::new(25.0), [0.0, 100.0], Live,
        "Alerte réservoir bas (%)",
        "En dessous de cette part du réservoir, la jauge du HUD passe au rouge et clignote (deux fois plus vite sous les deux cinquièmes de cette valeur).";
    BARREL_RIVALS: KB = KB::new(false), [0.0, 1.0], Live,
        "Voir l'essence des adversaires",
        "Coché : le classement montre le réservoir de chacun. Décoché : seulement qui roule encore, qui a le baril et qui est en panne.";
    BOT_FUEL_FULL: KF = KF::new(0.8), [0.0, 1.0], Live,
        "PNJ : réservoir quasi plein",
        "Au-dessus de cette part, un PNJ ne court plus après le baril (sauf s'il passe tout près) et n'attaque plus celui qui le porte.";
    BOT_FUEL_LOW: KF = KF::new(0.35), [0.0, 1.0], Live,
        "PNJ : réservoir bas",
        "En dessous, un PNJ économise : il attend garé au bord de la piste, et ne repart que pour le baril ou si le camion passe devant lui.";

    [Gameplay, "Modes en équipe : chariot"]
    CONVOY_SPEED: KF = KF::new(13.0), [1.0, 40.0], Live,
        "Vitesse du camion",
        "Vitesse (m/s) du camion quand une équipe est seule dessus. Dans les autres modes, il garde sa vitesse habituelle.";
    CONVOY_CREEP: KF = KF::new(4.0), [0.0, 15.0], Live,
        "Quitter une bosse (m/s)",
        "Abandonné sur une bosse, là où personne ne peut monter par les rampes, le camion roule tout seul à cette vitesse jusqu'à un endroit plat (sans rien rapporter). 0 = il reste perché.";
    CONVOY_START: KF = KF::new(0.4), [0.1, 10.0], Live,
        "Démarrage",
        "Vivacité avec laquelle le camion prend sa vitesse.";
    CONVOY_STOP: KF = KF::new(1.6), [0.1, 10.0], Live,
        "Arrêt",
        "Vivacité avec laquelle il s'arrête quand il n'y a plus personne dessus, ou les deux équipes.";

    [Graphics, "Modes en équipe"]
    TEAM_BLUE: KC = KC::color(0.13, 0.45, 1.0), [0.0, 1.0], Live,
        "Équipe bleue",
        "Couleur de l'équipe bleue (flèches, carte, scores).";
    TEAM_RED: KC = KC::color(1.0, 0.18, 0.2), [0.0, 1.0], Live,
        "Équipe rouge",
        "Couleur de l'équipe rouge (flèches, carte, scores).";
    TEAM_MARK_SIZE: KF = KF::new(0.5), [0.0, 2.0], Live,
        "Flèche : taille (m)",
        "Largeur (m) de la flèche d'équipe au-dessus des voitures.";
    TEAM_MARK_HEIGHT: KF = KF::new(2.5), [1.0, 8.0], Live,
        "Flèche : hauteur (m)",
        "Hauteur (m) de la flèche au-dessus de la voiture ; la balle portée est juste au-dessus.";
    TEAM_FLASH_TIME: KF = KF::new(2.6), [0.0, 10.0], Live,
        "Durée des annonces (s)",
        "Temps (s) d'affichage des annonces comme « But pour l'équipe bleue ».";

    [Gameplay, "Événements du camion"]
    TRUCK_EVENT_INTERVAL: KF = KF::new(120.0), [5.0, 600.0], Live,
        "Intervalle entre événements",
        "Un événement du camion toutes les tant de secondes.";
    TRUCK_EVENT_TEST_INTERVAL: KF = KF::new(40.0), [2.0, 600.0], Live,
        "Intervalle (option de test)",
        "Intervalle avec l'option de test « Événements camion rapides ».";
    TRUCK_EVENT_DURATION: KF = KF::new(30.0), [2.0, 300.0], Live,
        "Durée d'un événement",
        "Durée (s) d'un événement.";
    TRUCK_EVENT_SPEED_MULT: KF = KF::new(1.2), [0.2, 3.0], Live,
        "Vitesse du camion pendant l'événement",
        "Multiplie la vitesse du camion pendant un événement.";
    TRUCK_EVENT_HEAL_MULT: KF = KF::new(1.5), [0.0, 5.0], Live,
        "Soins pendant l'événement",
        "Multiplie les soins du plateau pendant un événement.";
    TRUCK_HORN_VOLUME: KF = KF::new(0.3), [0.0, 1.5], Live,
        "Volume du klaxon",
        "Volume du klaxon qui annonce un événement (on l'entend de partout). 0 : muet, mais la fumée du klaxon reste.";
    TRUCK_EVENT_VOLUME: KF = KF::new(0.5), [0.0, 1.5], Live,
        "Volume des bruits",
        "Volume des autres bruits de l'événement : souffle de la fumée, caisse qui racle et qui cogne.";
    TRUCK_EVENT_CRATE_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Événement : caisse tractée",
        "La caisse tractée par un câble peut être tirée au sort.";
    TRUCK_EVENT_SMOKE_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Événement : fumée lourde",
        "La fumée lourde peut être tirée au sort.";
    TRUCK_EVENT_OIL_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Événement : traînée d'huile",
        "La traînée d'huile peut être tirée au sort.";
    TRUCK_EVENT_GHOST_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Événement : camion invisible",
        "Le camion invisible peut être tiré au sort : on ne voit que ses fumées, la boue et les étincelles de ses rampes.";
    TRUCK_EVENT_DOUBLE_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Événement spécial : ×2",
        "L'événement spécial ×2 peut être tiré au sort : double vitesse, récompenses doublées, lame de chasse-neige.";
    TRUCK_EVENT_FUEL_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Événement : essence",
        "L'arrêt à la borne d'essence peut être tiré au sort.";
    DOUBLE_DURATION: KF = KF::new(60.0), [2.0, 300.0], Live,
        "×2 : durée",
        "Durée (s) de l'événement spécial ×2.";
    DOUBLE_SPEED: KF = KF::new(2.0), [0.5, 4.0], Live,
        "×2 : vitesse du camion",
        "Multiplie la vitesse du camion pendant l'événement ×2 (à la place de celle des autres événements).";
    DOUBLE_REWARD: KF = KF::new(2.0), [1.0, 5.0], Live,
        "×2 : récompenses",
        "Multiplie tout ce qu'on gagne en tenant sur le camion : soins, secondes du Maître du camion, buts, plein du baril. Au chariot, c'est la double vitesse qui double le chemin fait.";
    PLOUGH_DAMAGE: KI = KI::new(15), [0.0, 100.0], Live,
        "Lame : dégâts",
        "PV perdus par une voiture prise franchement par la lame de chasse-neige.";
    PLOUGH_HIT_SPEED: KF = KF::new(7.0), [0.0, 40.0], Live,
        "Lame : choc franc",
        "Vitesse de choc (m/s) à partir de laquelle la lame projette une voiture. En dessous, elle la pousse seulement.";
    PLOUGH_LIFT: KF = KF::new(17.0), [4.0, 40.0], Live,
        "Lame : envol",
        "Vitesse (m/s) à laquelle la voiture percutée monte dans les airs.";
    PLOUGH_HEIGHT: KF = KF::new(5.6), [4.5, 15.0], Live,
        "Lame : hauteur du vol",
        "Hauteur (m) à laquelle la voiture passe au-dessus du camion. Trop bas, elle accroche les cheminées.";
    PLOUGH_PULL: KF = KF::new(19.0), [5.0, 60.0], Live,
        "Lame : aspiration",
        "Vitesse (m/s, par rapport au camion) à laquelle la voiture est aspirée vers l'arrière.";
    PLOUGH_SPIN: KF = KF::new(5.0), [0.0, 20.0], Live,
        "Lame : vrille",
        "Vitesse de rotation (rad/s) de la voiture projetée.";
    PUMP_AHEAD: KF = KF::new(10.0), [4.0, 60.0], Live,
        "Essence : distance de la borne",
        "Distance (m) entre l'avant du camion et la borne quand elle sort du sol.";
    PUMP_RISE_TIME: KF = KF::new(1.5), [0.2, 10.0], Live,
        "Essence : sortie de la borne",
        "Temps (s) que met la borne à sortir du sol, puis à y rentrer.";
    PUMP_FILL_TIME: KF = KF::new(30.0), [1.0, 300.0], Live,
        "Essence : durée du plein",
        "Temps (s) que le camion passe arrêté à la borne.";
    PUMP_SHAKE: KF = KF::new(0.022), [0.0, 0.2], Live,
        "Essence : tremblement",
        "Force (m) du tremblement du camion pendant le plein.";
    PUMP_VOLUME: KF = KF::new(0.6), [0.0, 1.5], Live,
        "Essence : bruit de la pompe",
        "Volume du bruit de la pompe pendant le plein (on l'entend de près).";
    SPECIAL_VOLUME: KF = KF::new(0.6), [0.0, 1.5], Live,
        "« Special Event » : volume",
        "Volume du son qui annonce un événement spécial (on l'entend de partout).";
    SPECIAL_TIME: KF = KF::new(2.0), [0.0, 10.0], Live,
        "« Special Event » : durée",
        "Temps (s) d'affichage de l'annonce « Special Event ». 0 = pas d'annonce.";
    CRATE_SIZE: KF = KF::new(1.0), [0.3, 3.0], Next,
        "Caisse : taille",
        "Côté (m) de la caisse tractée.";
    CRATE_CABLE_LEN: KF = KF::new(7.0), [2.0, 20.0], Live,
        "Caisse : longueur du câble",
        "Longueur (m) du câble entre le camion et la caisse.";
    CRATE_CABLE_SEGMENTS: KU = KU::new(4), [1.0, 12.0], Next,
        "Caisse : morceaux de câble",
        "Nombre de morceaux du câble (plus = plus souple).";
    CRATE_CABLE_RADIUS: KF = KF::new(0.035), [0.01, 0.2], Next,
        "Caisse : épaisseur du câble",
        "Rayon (m) du câble.";
    CRATE_MASS: KF = KF::new(0.8), [0.1, 5.0], Live,
        "Caisse : masse",
        "Masse de la caisse par rapport à une voiture (1 = même masse).";
    CRATE_GROUND_DRAG: KF = KF::new(2.5), [0.0, 10.0], Live,
        "Caisse : frottement au sol",
        "Frottement de la caisse sur le sol (×mollesse du sol).";
    CRATE_GROOVE_PER_METER: KF = KF::new(0.04), [0.0, 0.3], Live,
        "Caisse : sillon",
        "Sillon creusé (m) par mètre traîné.";
    CRATE_TUMBLE: KF = KF::new(0.05), [0.0, 1.0], Live,
        "Caisse : basculement",
        "Basculement de la caisse dû au frottement du sol.";
    CRATE_SETTLE: KF = KF::new(40.0), [0.0, 200.0], Live,
        "Caisse : remise à plat",
        "Force qui remet la caisse à plat sur une face une fois posée.";
    CRATE_SPIN_DAMP_GROUND: KF = KF::new(3.0), [0.0, 20.0], Live,
        "Caisse : amortissement au sol",
        "Freine les rotations de la caisse au sol.";
    CRATE_HIT_SPEED: KF = KF::new(7.0), [0.0, 30.0], Live,
        "Caisse : choc qui blesse",
        "Vitesse de choc (m/s) à partir de laquelle la caisse fait perdre des PV à une voiture.";
    CRATE_HIT_DAMAGE: KI = KI::new(20), [0.0, 100.0], Live,
        "Caisse : dégâts",
        "PV perdus par une voiture frappée par la caisse.";
    CRATE_HIT_COOLDOWN: KF = KF::new(1.0), [0.0, 10.0], Live,
        "Caisse : délai entre deux coups",
        "Délai (s) avant que la caisse puisse frapper de nouveau la même voiture.";
    TRUCK_SMOKE_EVERY: KF = KF::new(0.05), [0.01, 1.0], Live,
        "Fumée : fréquence",
        "Une bouffée de fumée lourde toutes les tant de secondes.";
    TRUCK_SMOKE_SIZE: KF = KF::new(5.5), [0.5, 20.0], Live,
        "Fumée : taille",
        "Taille (m) d'une bouffée.";
    TRUCK_SMOKE_VOLUME: KF = KF::new(170.0), [0.0, 1000.0], Live,
        "Fumée : quantité",
        "Fumée lâchée par seconde (m³).";
    TRUCK_SMOKE_COLOR: KC = KC::color(0.3, 0.3, 0.32), [0.0, 1.0], Live,
        "Fumée : couleur",
        "Couleur du nuage lâché par le camion pendant l'événement.";
    TRUCK_SMOKE_LIFE: KF = KF::new(1.6), [0.2, 10.0], Live,
        "Fumée : durée de vie",
        "Durée de vie (s) d'une bouffée (elle se dissipe vite).";
    TRUCK_EVENT_OIL_EVERY: KF = KF::new(3.0), [0.2, 20.0], Live,
        "Huile : fréquence",
        "Une flaque posée toutes les tant de secondes pendant l'événement huile.";
    TRUCK_EVENT_OIL_LIFE: KF = KF::new(5.0), [0.5, 60.0], Live,
        "Huile : durée des flaques",
        "Les flaques de l'événement sèchent en tant de secondes.";

    [Gameplay, "Sol et terrain"]
    SOIL_GREEN: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Mollesse : zone verte",
        "Mollesse du sol de la zone verte (1 = terre ordinaire) : ornières, cratères, traces de chocs et salissure multipliés par ce facteur.";
    SOIL_GREY: KF = KF::new(0.0), [0.0, 4.0], Live,
        "Mollesse : zone grise",
        "Mollesse de la zone grise (béton : 0 = rien ne la marque).";
    SOIL_RED: KF = KF::new(1.8), [0.0, 4.0], Live,
        "Mollesse : zone rouge",
        "Mollesse de la zone rouge (boue).";
    ZONE_BLEND: KF = KF::new(4.0), [0.5, 20.0], Next,
        "Fondu entre zones",
        "Largeur (m) du passage en douceur d'une zone à l'autre (couleur, dureté).";
    RUT_PER_METER: KF = KF::new(0.045), [0.0, 0.3], Live,
        "Ornières : creusage",
        "Profondeur creusée par mètre parcouru par chaque roue (×mollesse).";
    RUT_SLIP_BONUS: KF = KF::new(0.12), [0.0, 1.0], Live,
        "Ornières : bonus en dérapage",
        "Creusage en plus quand la roue glisse.";
    RUT_RADIUS: KF = KF::new(0.32), [0.05, 1.5], Live,
        "Ornières : largeur",
        "Rayon d'action (m) d'un pneu sur le sol.";
    RUT_MAX_DEPTH: KF = KF::new(0.09), [0.0, 0.5], Live,
        "Ornières : profondeur max",
        "Profondeur maximale (m) sous le sol d'origine.";
    RUT_WEAR: KF = KF::new(8.0), [0.0, 40.0], Live,
        "Salissure du sol",
        "Vitesse à laquelle le sol prend la couleur de la boue sous les roues.";
    SIDE_DIG: KB = KB::new(true), [0.0, 1.0], Next,
        "Routes ajoutées : se creusent",
        "Les routes ajoutées au pinceau en boue ou en herbe prennent les ornières et les cratères, comme la piste. Décoché : leur sol ne bouge jamais.";
    SEAM_WALL: KB = KB::new(true), [0.0, 1.0], Next,
        "Jonctions : paroi de terre",
        "Là où une route ajoutée au pinceau touche la piste, une paroi de terre bouche le trou quand la piste se creuse. La conduite n'en dépend pas.";
    TERRAIN_PER_FRAME: KU = KU::new(if cfg!(target_os = "android") { 1 } else { 0 }), [0.0, 20.0], Live,
        "Ornières : morceaux de sol par image",
        "Nombre de morceaux de sol redessinés au plus à chaque image, les plus proches d'abord. 0 : tous, 12 fois par seconde. 1 sur un téléphone : les ornières lointaines apparaissent un peu plus tard. La conduite n'en dépend pas.";
    SLAM_MARK_SPEED: KF = KF::new(6.0), [0.0, 40.0], Live,
        "Marque d'une retombée violente",
        "Au-delà de cette vitesse de choc (m/s), une voiture qui retombe creuse le sol.";
    RAMP_GROOVE_PER_METER: KF = KF::new(0.05), [0.0, 0.3], Live,
        "Sillon des rampes",
        "Les bouts des rampes du camion qui traînent dans la boue creusent ce sillon par mètre.";
    GRASS_PUSH_RADIUS: KF = KF::new(1.5), [0.0, 5.0], Live,
        "Herbe couchée",
        "Distance (m) à laquelle une voiture couche les touffes d'herbe.";
    DIRT_PATH_HALF: KF = KF::new(2.1), [0.0, 8.0], Next,
        "Chemin de terre du camion",
        "Demi-largeur (m) du chemin de terre de la zone verte, là où passe le camion.";

    [Gameplay, "PNJ : raccourcis"]
    BOT_SHORTCUTS: KB = KB::new(true), [0.0, 1.0], Live,
        "Prendre les routes ajoutées",
        "Les PNJ passent par les routes ajoutées au pinceau quand elles raccourcissent leur chemin. Décoché : ils n'y vont que si leur but s'y trouve.";
    BOT_SHORTCUT_GAIN: KF = KF::new(0.08), [0.0, 1.0], Live,
        "Gain minimal",
        "Un mètre de route ajoutée compte pour 1 + cette valeur : plus haut, ils ne quittent la piste que pour un vrai raccourci.";
    BOT_STROLL: KF = KF::new(0.35), [0.0, 1.0], Live,
        "Envie de flâner",
        "Hors des courses en tours, chance qu'un PNJ sans but précis fasse un détour par une route ajoutée (tirée toutes les 8 s environ). 0 : jamais.";
    BOT_PICK_TIME: KF = KF::new(5.0), [1.0, 60.0], Live,
        "Patience pour un voxel",
        "Un PNJ tout près d'un voxel, mais qui n'arrive pas à le ramasser (contre un mur...), y renonce au bout de ce temps (s).";
    BOT_ROAD_GRIP: KF = KF::new(14.0), [3.0, 40.0], Live,
        "Allure dans les carrefours",
        "Accélération de côté (m/s²) que les PNJ s'autorisent dans les virages des routes ajoutées. Plus bas : ils ralentissent davantage.";

    [Gameplay, "PNJ facile"]
    BOT_EASY_REACTION: KF = KF::new(0.45), [0.0, 2.0], Live,
        "Temps de réaction",
        "Délai (s) entre ce qui arrive et sa réaction (voiture retournée, roquette qui arrive, adversaire sur le camion...).";
    BOT_EASY_THINK: KF = KF::new(0.3), [0.02, 2.0], Live,
        "Rythme des décisions",
        "Intervalle (s) entre deux décisions « stratégiques ».";
    BOT_EASY_CRUISE: KF = KF::new(0.62), [0.2, 1.0], Live,
        "Vitesse de croisière",
        "Vitesse visée, en fraction de la vitesse de pointe.";
    BOT_EASY_STEER_NOISE: KF = KF::new(0.14), [0.0, 1.0], Live,
        "Main hésitante",
        "Amplitude du flottement du volant (0 = parfaitement sûr).";
    BOT_EASY_AIM_ERROR: KF = KF::new(0.09), [0.0, 0.5], Live,
        "Erreur de visée",
        "Erreur de visée des roquettes (rad).";
    BOT_EASY_FIRE_TOLERANCE: KF = KF::new(1.0), [0.0, 5.0], Live,
        "Tolérance de tir",
        "Écart de visée accepté pour tirer (m, au niveau de la cible).";
    BOT_EASY_HEAL_BELOW: KI = KI::new(40), [0.0, 100.0], Live,
        "Va se soigner sous",
        "Part se soigner au camion sous ces PV...";
    BOT_EASY_HEAL_UNTIL: KI = KI::new(80), [0.0, 100.0], Live,
        "Se soigne jusqu'à",
        "... et y reste jusqu'à ces PV (s'il peut encore se soigner).";
    BOT_EASY_AGGRESSION: KF = KF::new(0.3), [0.0, 1.0], Live,
        "Agressivité",
        "Envie d'attaquer et de chasser les squatteurs du camion (0..1).";
    BOT_EASY_DODGE: KF = KF::new(0.1), [0.0, 1.0], Live,
        "Esquive",
        "Chance d'esquiver une roquette vue à temps (0..1).";
    BOT_EASY_RAMP_TOLERANCE: KF = KF::new(0.25), [0.0, 2.0], Live,
        "Précision sur les rampes",
        "Décalage latéral (m) accepté en arrivant sur les rampes du camion.";
    BOT_EASY_SCAVENGE_RANGE: KF = KF::new(60.0), [0.0, 600.0], Live,
        "Distance de récupération",
        "Distance (m, le long de la piste) jusqu'à laquelle il va rechercher ses voxels perdus.";
    BOT_EASY_RAM_MIN_HP: KI = KI::new(60), [0.0, 100.0], Live,
        "PV min pour foncer",
        "Ne fonce pas dans un adversaire (booster) sous ces PV.";
    BOT_EASY_BUMP_SPEED: KF = KF::new(18.0), [5.0, 60.0], Live,
        "Vitesse sur la bosse",
        "Vitesse (m/s) à laquelle il aborde la bosse.";

    [Gameplay, "PNJ moyen"]
    BOT_AVG_REACTION: KF = KF::new(0.28), [0.0, 2.0], Live,
        "Temps de réaction",
        "Délai (s) entre ce qui arrive et sa réaction (voiture retournée, roquette qui arrive, adversaire sur le camion...).";
    BOT_AVG_THINK: KF = KF::new(0.2), [0.02, 2.0], Live,
        "Rythme des décisions",
        "Intervalle (s) entre deux décisions « stratégiques ».";
    BOT_AVG_CRUISE: KF = KF::new(0.76), [0.2, 1.0], Live,
        "Vitesse de croisière",
        "Vitesse visée, en fraction de la vitesse de pointe.";
    BOT_AVG_STEER_NOISE: KF = KF::new(0.08), [0.0, 1.0], Live,
        "Main hésitante",
        "Amplitude du flottement du volant (0 = parfaitement sûr).";
    BOT_AVG_AIM_ERROR: KF = KF::new(0.045), [0.0, 0.5], Live,
        "Erreur de visée",
        "Erreur de visée des roquettes (rad).";
    BOT_AVG_FIRE_TOLERANCE: KF = KF::new(1.4), [0.0, 5.0], Live,
        "Tolérance de tir",
        "Écart de visée accepté pour tirer (m, au niveau de la cible).";
    BOT_AVG_HEAL_BELOW: KI = KI::new(55), [0.0, 100.0], Live,
        "Va se soigner sous",
        "Part se soigner au camion sous ces PV...";
    BOT_AVG_HEAL_UNTIL: KI = KI::new(95), [0.0, 100.0], Live,
        "Se soigne jusqu'à",
        "... et y reste jusqu'à ces PV (s'il peut encore se soigner).";
    BOT_AVG_AGGRESSION: KF = KF::new(0.6), [0.0, 1.0], Live,
        "Agressivité",
        "Envie d'attaquer et de chasser les squatteurs du camion (0..1).";
    BOT_AVG_DODGE: KF = KF::new(0.35), [0.0, 1.0], Live,
        "Esquive",
        "Chance d'esquiver une roquette vue à temps (0..1).";
    BOT_AVG_RAMP_TOLERANCE: KF = KF::new(0.32), [0.0, 2.0], Live,
        "Précision sur les rampes",
        "Décalage latéral (m) accepté en arrivant sur les rampes du camion.";
    BOT_AVG_SCAVENGE_RANGE: KF = KF::new(120.0), [0.0, 600.0], Live,
        "Distance de récupération",
        "Distance (m, le long de la piste) jusqu'à laquelle il va rechercher ses voxels perdus.";
    BOT_AVG_RAM_MIN_HP: KI = KI::new(40), [0.0, 100.0], Live,
        "PV min pour foncer",
        "Ne fonce pas dans un adversaire (booster) sous ces PV.";
    BOT_AVG_BUMP_SPEED: KF = KF::new(22.0), [5.0, 60.0], Live,
        "Vitesse sur la bosse",
        "Vitesse (m/s) à laquelle il aborde la bosse.";

    [Gameplay, "PNJ expert"]
    BOT_HARD_REACTION: KF = KF::new(0.16), [0.0, 2.0], Live,
        "Temps de réaction",
        "Délai (s) entre ce qui arrive et sa réaction (voiture retournée, roquette qui arrive, adversaire sur le camion...).";
    BOT_HARD_THINK: KF = KF::new(0.12), [0.02, 2.0], Live,
        "Rythme des décisions",
        "Intervalle (s) entre deux décisions « stratégiques ».";
    BOT_HARD_CRUISE: KF = KF::new(0.88), [0.2, 1.0], Live,
        "Vitesse de croisière",
        "Vitesse visée, en fraction de la vitesse de pointe.";
    BOT_HARD_STEER_NOISE: KF = KF::new(0.03), [0.0, 1.0], Live,
        "Main hésitante",
        "Amplitude du flottement du volant (0 = parfaitement sûr).";
    BOT_HARD_AIM_ERROR: KF = KF::new(0.02), [0.0, 0.5], Live,
        "Erreur de visée",
        "Erreur de visée des roquettes (rad).";
    BOT_HARD_FIRE_TOLERANCE: KF = KF::new(1.8), [0.0, 5.0], Live,
        "Tolérance de tir",
        "Écart de visée accepté pour tirer (m, au niveau de la cible).";
    BOT_HARD_HEAL_BELOW: KI = KI::new(65), [0.0, 100.0], Live,
        "Va se soigner sous",
        "Part se soigner au camion sous ces PV...";
    BOT_HARD_HEAL_UNTIL: KI = KI::new(100), [0.0, 100.0], Live,
        "Se soigne jusqu'à",
        "... et y reste jusqu'à ces PV (s'il peut encore se soigner).";
    BOT_HARD_AGGRESSION: KF = KF::new(0.85), [0.0, 1.0], Live,
        "Agressivité",
        "Envie d'attaquer et de chasser les squatteurs du camion (0..1).";
    BOT_HARD_DODGE: KF = KF::new(0.65), [0.0, 1.0], Live,
        "Esquive",
        "Chance d'esquiver une roquette vue à temps (0..1).";
    BOT_HARD_RAMP_TOLERANCE: KF = KF::new(0.38), [0.0, 2.0], Live,
        "Précision sur les rampes",
        "Décalage latéral (m) accepté en arrivant sur les rampes du camion.";
    BOT_HARD_SCAVENGE_RANGE: KF = KF::new(250.0), [0.0, 600.0], Live,
        "Distance de récupération",
        "Distance (m, le long de la piste) jusqu'à laquelle il va rechercher ses voxels perdus.";
    BOT_HARD_RAM_MIN_HP: KI = KI::new(30), [0.0, 100.0], Live,
        "PV min pour foncer",
        "Ne fonce pas dans un adversaire (booster) sous ces PV.";
    BOT_HARD_BUMP_SPEED: KF = KF::new(25.0), [5.0, 60.0], Live,
        "Vitesse sur la bosse",
        "Vitesse (m/s) à laquelle il aborde la bosse.";

    // ═══════════════ GRAPHISMES ET ÉCLAIRAGE ═══════════════

    [Graphics, "Musique"]
    RACE_MUSIC: KF = KF::new(0.18), [0.0, 1.0], Live,
        "Volume de la musique en course",
        "Volume de la musique des circuits qui ont la leur (ville de nuit, volcan, lune, grenier, colisée, lagon), par rapport au volume général. 0 : pas de musique en course.";

    [Graphics, "HUD (affichage en course)"]
    HUD_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Afficher le HUD",
        "Vie, objets, rivaux, vitesse, carte... Le chat garde son propre réglage dans les paramètres.";
    HUD_SCALE: KF = KF::new(1.0), [0.5, 1.3], Live,
        "Taille du HUD",
        "1 = taille de la maquette. Il s'adapte déjà tout seul à la taille de l'écran.";
    HUD_SPEED_MAX: KF = KF::new(200.0), [80.0, 400.0], Live,
        "Vitesse en haut du compteur",
        "Vitesse (km/h) à laquelle toutes les barres du compteur sont allumées. Ne change pas la conduite.";
    HUD_GOLD: KU = KU::new(1250), [0.0, 99999.0], Live,
        "Or affiché",
        "Valeur fixe, sans effet sur le jeu : l'or n'existe pas encore.";

    [Graphics, "Chiffres au-dessus des voitures"]
    NUMBERS_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Afficher les chiffres",
        "PV perdus en rouge, PV rendus en vert, or gagné en doré, en cubes au-dessus de chaque voiture.";
    NUMBERS_TIME: KF = KF::new(1.0), [0.2, 4.0], Live,
        "Durée",
        "Temps (s) entre l'apparition du chiffre et la disparition de ses derniers cubes.";
    NUMBERS_SIZE: KF = KF::new(0.9), [0.2, 4.0], Live,
        "Taille",
        "Hauteur (m) d'un chiffre. Un gros dégât est écrit plus gros ; de loin, il reste toujours lisible.";
    NUMBERS_HEIGHT: KF = KF::new(2.1), [0.0, 8.0], Live,
        "Hauteur au-dessus de la voiture",
        "Distance (m) entre la voiture et le bas du chiffre.";
    NUMBERS_FAR: KF = KF::new(90.0), [10.0, 400.0], Live,
        "Visibles jusqu'à",
        "Au-delà de cette distance (m), les chiffres des autres voitures ne sont pas affichés.";
    NUMBERS_HIT: KC = KC::color(1.0, 0.23, 0.23), [0.0, 1.0], Live,
        "Couleur : dégâts",
        "Couleur des PV perdus.";
    NUMBERS_HEAL: KC = KC::color(0.27, 0.88, 0.35), [0.0, 1.0], Live,
        "Couleur : soins",
        "Couleur des PV rendus.";
    NUMBERS_GOLD: KC = KC::color(1.0, 0.82, 0.24), [0.0, 1.0], Live,
        "Couleur : or",
        "Couleur de l'or gagné (Survie 2).";

    [Graphics, "Station essence : lumières"]
    STATION_SIGN_COLOR: KC = KC::color(1.0, 0.8, 0.12), [0.0, 1.0], Live,
        "Couleur de l'enseigne",
        "Couleur des lettres du toit et de leur lumière.";
    STATION_SIGN_GLOW: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Éclat de l'enseigne",
        "Luminosité des lettres du toit.";
    STATION_SIGN_POWER: KF = KF::new(0.25), [0.0, 5.0], Live,
        "Lumière de l'enseigne",
        "Puissance (millions de lumens) de chacune des 6 lampes jaunes autour du toit.";
    STATION_TWINKLE: KF = KF::new(0.8), [0.0, 1.0], Live,
        "Scintillement : ampleur",
        "Force du scintillement de l'enseigne (0 : lumière fixe).";
    STATION_TWINKLE_SPEED: KF = KF::new(1.0), [0.0, 5.0], Live,
        "Scintillement : vitesse",
        "Vitesse du scintillement de l'enseigne.";
    STATION_GREEN_COLOR: KC = KC::color(0.25, 1.0, 0.4), [0.0, 1.0], Live,
        "Couleur des prix et des pompes",
        "Couleur des chiffres du panneau et de la lumière qui sort des écrans.";
    STATION_GREEN_POWER: KF = KF::new(0.08), [0.0, 5.0], Live,
        "Lumière des prix et des pompes",
        "Puissance (millions de lumens) de la lumière verte des pompes ; le panneau des prix en a le double.";
    STATION_NEON_COLOR: KC = KC::color(0.92, 0.97, 1.0), [0.0, 1.0], Live,
        "Couleur des néons",
        "Couleur de la lumière des néons du plafond.";
    STATION_NEON_POWER: KF = KF::new(1.6), [0.0, 10.0], Live,
        "Lumière des néons",
        "Puissance (millions de lumens) de chacun des 4 néons, un au-dessus de chaque place.";
    STATION_WINDOW_COLOR: KC = KC::color(1.0, 0.8, 0.5), [0.0, 1.0], Live,
        "Couleur de la vitrine",
        "Couleur de la lumière de la boutique.";
    STATION_WINDOW_GLOW: KF = KF::new(0.55), [0.0, 3.0], Live,
        "Éclat de la vitrine",
        "Luminosité de l'intérieur de la boutique, vu à travers la vitre.";
    STATION_WINDOW_POWER: KF = KF::new(0.5), [0.0, 10.0], Live,
        "Lumière de la vitrine",
        "Puissance (millions de lumens) de la lumière qui sort de la vitrine.";
    STATION_HALO: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Force des halos",
        "Luminosité de la lueur autour des lettres, des écrans, des néons et de la vitrine (0 : pas de halo).";
    STATION_LIGHT_DISTANCE: KF = KF::new(120.0), [10.0, 1000.0], Live,
        "Lumières : distance",
        "Au-delà de cette distance (m) de la caméra, les lampes de la station sont éteintes (les lettres et les écrans restent allumés).";
    STATION_MIRROR: KF = KF::new(0.6), [0.0, 1.0], Live,
        "Reflet : force",
        "Part du reflet dans la vitrine, vue de face (0 : pas de reflet, et rien à calculer). De biais, elle reflète plus. Jamais en qualité basse.";
    STATION_MIRROR_GRAIN: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Reflet : grain",
        "Grain de la vitre (0 : verre parfait).";
    STATION_MIRROR_DISTANCE: KF = KF::new(45.0), [5.0, 300.0], Live,
        "Reflet : distance",
        "Au-delà de cette distance (m) entre la caméra et la vitrine, le reflet s'arrête.";
    STATION_MIRROR_FAR: KF = KF::new(150.0), [10.0, 1000.0], Live,
        "Reflet : profondeur",
        "Distance (m) jusqu'où le reflet montre le décor. Plus petit : plus rapide.";
    STATION_MIRROR_HZ: KF = KF::new(30.0), [5.0, 240.0], Live,
        "Reflet : images par seconde",
        "Nombre maximum de reflets dessinés par seconde. Plus petit : plus rapide, mais saccadé.";
    STATION_MIRROR_PIXELS: KF = KF::new(384.0), [64.0, 1024.0], Live,
        "Reflet : finesse",
        "Hauteur (points) de l'image du reflet ; elle est deux fois plus large.";

    [Graphics, "Soleil, ciel et lumière"]
    SUN_ILLUMINANCE: KF = KF::new(12000.0), [0.0, 60000.0], Live,
        "Force du soleil",
        "Éclairement du soleil (lux). Plus haut : scène plus lumineuse et ombres plus marquées.";
    SUN_COLOR: KC = KC::color(1.0, 1.0, 1.0), [0.0, 1.0], Live,
        "Couleur du soleil",
        "Teinte de la lumière du soleil (orangé pour un coucher de soleil...).";
    SUN_ELEVATION: KF = KF::new(58.9973), [1.0, 90.0], Live,
        "Hauteur du soleil",
        "Hauteur du soleil au-dessus de l'horizon (degrés) : bas = ombres longues, 90 = soleil au zénith.";
    SUN_AZIMUTH: KF = KF::new(56.3099), [-180.0, 180.0], Live,
        "Direction du soleil",
        "Direction d'où vient le soleil, autour du circuit (degrés).";
    AMBIENT_BRIGHTNESS: KF = KF::new(400.0), [0.0, 3000.0], Live,
        "Lumière ambiante",
        "Lumière venant de partout (éclaire les zones à l'ombre). Plus bas : ombres plus sombres et plus contrastées.";
    AMBIENT_COLOR: KC = KC::color(1.0, 1.0, 1.0), [0.0, 1.0], Live,
        "Couleur de la lumière ambiante",
        "Teinte de la lumière ambiante (bleutée pour imiter le ciel...).";
    SKY_CHOICE: KU = KU::new(SKY_FROM_CIRCUIT as _), [0.0, SKY_FROM_CIRCUIT], Live,
        "Ciel",
        "« Celui du circuit » : le ciel choisi dans l'éditeur (onglet Ciel). Les autres choix imposent un ciel à tous les circuits.";
    SKY_MATCH_LIGHT: KB = KB::new(true), [0.0, 1.0], Live,
        "Éclairage assorti au ciel",
        "La lumière suit le ciel choisi : rasante et orangée au coucher de soleil, bleue et faible la nuit, rouge dans le volcan (elle s'ajoute aux réglages du soleil ; sa hauteur est alors celle de l'astre). Décoché : seuls les réglages du soleil comptent.";
    SKY_BRIGHTNESS: KF = KF::new(1.0), [0.1, 3.0], Live,
        "Luminosité du ciel",
        "Luminosité du panorama (1 = normale). N'éclaire pas la scène.";
    SKY_COLOR: KC = KC::color(0.53, 0.75, 0.95), [0.0, 1.0], Live,
        "Couleur du ciel uni",
        "Couleur du fond quand le ciel est réglé sur « Couleur unie ».";

    [Graphics, "Décors 3D : ville, volcan, lune, grenier, colisée, lagon, guerre, vallée, Far West, cité volante"]
    SCENERY_LIGHT: KF = KF::new(1.0), [0.0, 5.0], Next,
        "Force des lampes du décor",
        "Multiplie toutes les vraies lumières des décors (lampadaires, lave, balises, ampoules) qui éclairent la piste.";
    LIGHT_SCENERY: KB = KB::new(false), [0.0, 1.0], Next,
        "Décors allégés",
        "Grenier, champ de bataille et Colisée moins coûteux à dessiner : éclairage simplifié des gradins, pas de projecteurs au grenier, immeubles lointains simplifiés et moins de fumées à la guerre, moitié moins d'objets dans la vallée, le Far West et la cité volante. Toujours actif sur téléphone. Change au prochain lancement de partie.";
    CITY_LAMPS: KU = KU::new(26), [0.0, 80.0], Next,
        "Ville : lampadaires de la piste",
        "Nombre de lampadaires au bord de la piste. Ils l'éclairent vraiment : plus il y en a, plus c'est coûteux.";
    CITY_FEWER_TOWERS: KF = KF::new(0.2), [0.0, 1.0], Next,
        "Ville : gratte-ciel en moins",
        "Part des gratte-ciel remplacés par des immeubles bas (0,2 = 20 %).";
    CITY_TRAFFIC: KF = KF::new(0.7), [0.0, 1.0], Next,
        "Ville : circulation",
        "Densité des voitures dans les rues, sur le boulevard et la voie rapide (0 = rues vides).";
    CITY_TRAFFIC_SPEED: KF = KF::new(11.0), [0.0, 40.0], Next,
        "Ville : vitesse des voitures (m/s)",
        "Vitesse sur le boulevard ; celle de la voie rapide est 1,7 fois plus grande.";
    CITY_WHEEL: KF = KF::new(1.2), [0.0, 10.0], Next,
        "Ville : grande roue (tours par minute)",
        "Vitesse de la grande roue.";
    LAVA_LEVEL: KF = KF::new(-0.9), [-4.0, -0.5], Next,
        "Volcan : niveau du lac (m)",
        "Hauteur de la lave par rapport au sol plat du circuit. Décor seulement : on ne peut pas y tomber.";
    LAVA_SHORE: KF = KF::new(5.0), [3.0, 20.0], Next,
        "Volcan : largeur de la berge (m)",
        "Largeur de roche entre les murets et la lave.";
    LAVA_LAKE_SPEED: KF = KF::new(1.0), [0.0, 8.0], Live,
        "Volcan : mouvement du lac",
        "Vitesse à laquelle la croûte du lac de lave dérive.";
    LAVA_RIVER_SPEED: KF = KF::new(5.0), [0.0, 30.0], Live,
        "Volcan : vitesse des rivières (m/s)",
        "Vitesse du magma dans les rivières et les cascades.";
    LAVA_GLOW: KF = KF::new(1.0), [0.2, 3.0], Live,
        "Volcan : éclat de la lave",
        "Luminosité de la lave à l'écran.";
    LAVA_CRUST: KF = KF::new(0.5), [0.0, 1.0], Live,
        "Volcan : croûte sombre",
        "Part de croûte refroidie sur le lac (0 = lave vive partout).";
    LAVA_LIGHTS: KU = KU::new(22), [0.0, 80.0], Next,
        "Volcan : lueurs au bord de la piste",
        "Nombre de lumières orangées qui montent du lac et éclairent la piste (plus = plus coûteux).";
    LAVA_EMBERS: KU = KU::new(140), [0.0, 1000.0], Next,
        "Volcan : étincelles",
        "Nombre de braises qui montent du lac.";
    LAVA_SKY: KB = KB::new(true), [0.0, 1.0], Live,
        "Volcan : lave du ciel animée",
        "Les coulées peintes sur les parois lointaines s'écoulent et luisent.";
    LAVA_SKY_SPEED: KF = KF::new(7.0), [0.0, 40.0], Live,
        "Volcan : vitesse des coulées du ciel",
        "Vitesse des grandes coulées des parois lointaines (en gros voxels par seconde).";
    LAVA_SKY_GLOW: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Volcan : lueur des coulées du ciel",
        "Force de la lueur orangée qui palpite sur la roche autour des coulées (0 : aucune).";
    LAVA_SOIL: KC = KC::color(0.27, 0.22, 0.22), [0.0, 1.0], Live,
        "Volcan : sol de la zone verte",
        "Couleur de la cendre qui remplace l'herbe de la piste.";
    LAVA_DIRT: KC = KC::color(0.20, 0.145, 0.13), [0.0, 1.0], Live,
        "Volcan : chemin du camion",
        "Couleur du chemin de terre sur la cendre.";
    LAVA_RED: KC = KC::color(0.44, 0.13, 0.07), [0.0, 1.0], Live,
        "Volcan : zone rouge",
        "Couleur de la terre brûlée de la zone rouge.";
    MOON_LAMPS: KU = KU::new(22), [0.0, 80.0], Next,
        "Lune : balises",
        "Nombre de balises lumineuses au bord de la piste (plus = plus coûteux).";
    MOON_METEORS: KF = KF::new(9.0), [0.0, 120.0], Next,
        "Lune : étoiles filantes (s)",
        "Temps moyen entre deux étoiles filantes, dans tout le ciel (on n'en voit qu'une partie). 0 : aucune.";
    MOON_SOIL: KC = KC::color(0.56, 0.56, 0.60), [0.0, 1.0], Live,
        "Lune : sol de la zone verte",
        "Couleur de la poussière qui remplace l'herbe de la piste.";
    MOON_DIRT: KC = KC::color(0.40, 0.40, 0.44), [0.0, 1.0], Live,
        "Lune : chemin du camion",
        "Couleur du chemin tassé dans la poussière.";
    MOON_RED: KC = KC::color(0.36, 0.29, 0.30), [0.0, 1.0], Live,
        "Lune : zone rouge",
        "Couleur du sol sombre de la zone rouge.";
    ATTIC_TRAIN_SPEED: KF = KF::new(13.0), [-40.0, 40.0], Next,
        "Grenier : vitesse du petit train (m/s)",
        "Vitesse du train électrique autour du circuit (négatif : marche arrière).";
    ATTIC_BULBS: KU = KU::new(9), [0.0, 40.0], Next,
        "Grenier : ampoules",
        "Nombre d'ampoules suspendues au-dessus de la piste (elles l'éclairent).";
    ATTIC_BULB_LIGHT: KF = KF::new(0.0), [0.0, 5.0], Next,
        "Grenier : lumière des ampoules",
        "Force des ampoules suspendues. 0 : éteintes, le jour vient seulement des vélux, de la fenêtre ronde et de la porte.";
    ATTIC_DAYLIGHT: KF = KF::new(1.0), [0.0, 5.0], Next,
        "Grenier : jour par les ouvertures",
        "Force de la lumière qui entre par les deux vélux, la fenêtre ronde et la porte vitrée.";
    ATTIC_SUN: KF = KF::new(0.3), [0.0, 2.0], Live,
        "Grenier : soleil direct",
        "Part du soleil gardée dans le grenier (il dessine les ombres des voitures). Sans effet si le décor 3D est coupé.";
    ATTIC_AMBIENT: KF = KF::new(0.55), [0.0, 2.0], Live,
        "Grenier : lumière ambiante",
        "Part de la lumière ambiante gardée dans le grenier : plus bas, les coins sont plus sombres. Sans effet si le décor 3D est coupé.";
    ATTIC_LIGHT_SUN: KF = KF::new(0.75), [0.0, 3.0], Live,
        "Grenier allégé : soleil direct",
        "Remplace « Grenier : soleil direct » quand les décors sont allégés (téléphone) : il n'y a plus de projecteurs aux fenêtres.";
    ATTIC_LIGHT_AMBIENT: KF = KF::new(1.6), [0.0, 5.0], Live,
        "Grenier allégé : lumière ambiante",
        "Remplace « Grenier : lumière ambiante » quand les décors sont allégés (téléphone).";
    ATTIC_DUST: KU = KU::new(160), [0.0, 1000.0], Next,
        "Grenier : poussière",
        "Nombre de grains de poussière qui flottent dans la lumière.";
    ATTIC_SOIL: KC = KC::color(0.62, 0.42, 0.24), [0.0, 1.0], Live,
        "Grenier : sol de la zone verte",
        "Couleur du bois qui remplace l'herbe de la piste.";
    ATTIC_DIRT: KC = KC::color(0.44, 0.28, 0.155), [0.0, 1.0], Live,
        "Grenier : chemin du camion",
        "Couleur du bois usé où passe le camion.";
    ATTIC_RED: KC = KC::color(0.45, 0.10, 0.12), [0.0, 1.0], Live,
        "Grenier : zone rouge",
        "Couleur du vieux tapis de la zone rouge.";
    COLISEE_GAP: KF = KF::new(7.0), [3.0, 40.0], Next,
        "Colisée : sable autour de la piste (m)",
        "Distance entre le muret de la piste et le premier mur des gradins.";
    COLISEE_CROWD: KF = KF::new(0.86), [0.0, 1.0], Next,
        "Colisée : foule",
        "Part des places occupées dans les gradins (0 = arène vide). Moins de monde = plus d'images par seconde.";
    COLISEE_MOOD: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Colisée : réactions de la foule",
        "À quel point la foule se lève au passage des voitures, aux chocs et aux explosions (0 = elle reste assise).";
    COLISEE_OLA: KF = KF::new(26.0), [0.0, 300.0], Live,
        "Colisée : une ola toutes les (s)",
        "Temps entre deux petites olas, sans raison particulière. 0 : jamais. (Chaque élimination lance la sienne, bien plus bruyante.)";
    COLISEE_OLA_TIME: KF = KF::new(9.0), [3.0, 40.0], Live,
        "Colisée : durée d'une ola (s)",
        "Temps que met une ola pour faire le tour complet de l'arène. Après une élimination, les cris montent pendant ce temps jusqu'à couvrir la musique.";
    COLISEE_MUSIC: KF = KF::new(2.4), [0.0, 6.0], Live,
        "Colisée : force de la musique",
        "Multiplie le volume de la musique en course, dans ce décor seulement.";
    COLISEE_CROWD_VOLUME: KF = KF::new(0.8), [0.0, 3.0], Live,
        "Colisée : volume de la foule",
        "Grondement, cris et trompes du départ, par rapport au volume des bruitages.";
    COLISEE_PETALS: KU = KU::new(130), [0.0, 1000.0], Next,
        "Colisée : pétales",
        "Nombre de pétales qui tombent des gradins sur la piste.";
    COLISEE_SOIL: KC = KC::color(0.80, 0.63, 0.41), [0.0, 1.0], Live,
        "Colisée : sol de la zone verte",
        "Couleur du sable qui remplace l'herbe de la piste.";
    COLISEE_DIRT: KC = KC::color(0.60, 0.43, 0.26), [0.0, 1.0], Live,
        "Colisée : chemin du camion",
        "Couleur du sable tassé où passe le camion.";
    COLISEE_STONE: KC = KC::color(0.46, 0.42, 0.37), [0.0, 1.0], Live,
        "Colisée : zone neutre",
        "Couleur des pavés romains qui remplacent le béton.";
    COLISEE_RED: KC = KC::color(0.60, 0.20, 0.12), [0.0, 1.0], Live,
        "Colisée : zone rouge",
        "Couleur du sable rouge de la zone rouge.";
    LAGOON_LEVEL: KF = KF::new(-0.75), [-2.0, -0.5], Next,
        "Lagon : niveau de l'eau (m)",
        "Hauteur de l'eau par rapport au sol plat du circuit. Décor seulement : on ne peut pas y tomber.";
    LAGOON_BEACH: KF = KF::new(8.0), [4.0, 14.0], Next,
        "Lagon : largeur de la plage (m)",
        "Largeur moyenne de sable entre les murets et l'eau.";
    LAGOON_WATER: KC = KC::color(0.05, 0.76, 0.76), [0.0, 1.0], Live,
        "Lagon : couleur de l'eau",
        "Le turquoise du lagon (plus clair au bord du sable).";
    LAGOON_OCEAN: KC = KC::color(0.03, 0.36, 0.62), [0.0, 1.0], Live,
        "Lagon : couleur du large",
        "Le bleu profond, derrière la barrière de corail.";
    LAGOON_WAVES: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Lagon : mouvement de l'eau",
        "Vitesse des vagues et des reflets (0 : eau figée).";
    LAGOON_FOAM: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Lagon : écume",
        "Force de l'écume au bord du sable et sur la barrière de corail (0 : aucune).";
    LAGOON_SPARKLE: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Lagon : paillettes de soleil",
        "Éclat des reflets du soleil sur l'eau (0 : aucun).";
    LAGOON_WIND: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Lagon : vent dans les palmes",
        "À quel point les cocotiers se balancent (0 : pas de vent).";
    LAGOON_DOLPHINS: KU = KU::new(7), [0.0, 40.0], Next,
        "Lagon : bandes de dauphins",
        "Nombre de groupes de dauphins qui sautent près de la plage.";
    LAGOON_BIRDS: KU = KU::new(30), [0.0, 200.0], Next,
        "Lagon : mouettes",
        "Nombre de mouettes au-dessus du circuit.";
    LAGOON_BOATS: KU = KU::new(6), [0.0, 30.0], Next,
        "Lagon : voiliers",
        "Nombre de voiliers qui font le tour du circuit.";
    LAGOON_PLANE: KF = KF::new(24.0), [0.0, 80.0], Next,
        "Lagon : vitesse de l'hydravion (m/s)",
        "Vitesse de l'hydravion qui tourne autour du circuit (0 : pas d'hydravion).";
    LAGOON_MUSIC: KF = KF::new(2.8), [0.0, 6.0], Live,
        "Lagon : force de la musique",
        "Multiplie le volume de la musique en course, dans ce décor seulement.";
    LAGOON_SEA_VOLUME: KF = KF::new(0.45), [0.0, 3.0], Live,
        "Lagon : volume de la mer",
        "Vagues et mouettes, par rapport au volume des bruitages.";
    LAGOON_SOIL: KC = KC::color(0.90, 0.78, 0.56), [0.0, 1.0], Live,
        "Lagon : sol de la zone verte",
        "Couleur du sable qui remplace l'herbe de la piste.";
    LAGOON_DIRT: KC = KC::color(0.66, 0.50, 0.32), [0.0, 1.0], Live,
        "Lagon : chemin du camion",
        "Couleur du sable mouillé où passe le camion.";
    LAGOON_STONE: KC = KC::color(0.50, 0.49, 0.46), [0.0, 1.0], Live,
        "Lagon : zone neutre",
        "Couleur des dalles de corail qui remplacent le béton.";
    LAGOON_RED: KC = KC::color(0.80, 0.34, 0.26), [0.0, 1.0], Live,
        "Lagon : zone rouge",
        "Couleur du sable corail de la zone rouge.";
    WAR_TANKS: KU = KU::new(12), [0.0, 40.0], Next,
        "Guerre : chars",
        "Nombre de chars autour du circuit. Décor seulement : ils n'approchent jamais de la piste.";
    WAR_CHOPPERS: KU = KU::new(7), [0.0, 20.0], Next,
        "Guerre : hélicoptères",
        "Nombre d'hélicoptères qui attaquent les chars.";
    WAR_FRONTS: KU = KU::new(3), [0.0, 8.0], Next,
        "Guerre : fronts au loin",
        "Places dans la ville où se battent la plupart des chars et des hélicoptères (0 : tous au bord du circuit).";
    WAR_FRONT_FAR: KF = KF::new(92.0), [80.0, 200.0], Next,
        "Guerre : distance des fronts (m)",
        "Distance entre le circuit et le milieu de chaque front.";
    WAR_DOGFIGHTS: KU = KU::new(2), [0.0, 6.0], Next,
        "Guerre : combats d'avions",
        "Nombre de duels d'avions de chasse au-dessus de la ville.";
    WAR_FLAK_GUNS: KU = KU::new(4), [0.0, 10.0], Next,
        "Guerre : postes de DCA",
        "Canons antiaériens : le premier près du circuit, le deuxième à mi-distance, les autres au loin dans la ville.";
    WAR_FLAK: KF = KF::new(1.0), [0.0, 5.0], Live,
        "Guerre : cadence de la DCA",
        "Multiplie le nombre de rafales des canons antiaériens (0 : ils se taisent).";
    WAR_BIG_BLAST: KF = KF::new(55.0), [0.0, 600.0], Live,
        "Guerre : explosion géante (toutes les ... s)",
        "Temps moyen entre deux explosions géantes dans la ville au loin (0 : aucune).";
    WAR_BIG_BLAST_SIZE: KF = KF::new(1.0), [0.3, 2.5], Live,
        "Guerre : taille de l'explosion géante",
        "Multiplie la hauteur et la largeur du champignon.";
    WAR_SKY_FIRE: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Guerre : incendies du ciel",
        "Éclat des flammes et des fenêtres en feu de la ville au loin (0 : éteints).";
    WAR_INTENSITY: KF = KF::new(1.0), [0.1, 5.0], Live,
        "Guerre : cadence des tirs",
        "Multiplie le nombre de tirs des chars et des hélicoptères.";
    WAR_HIT: KF = KF::new(0.3), [0.0, 1.0], Live,
        "Guerre : adresse des chars",
        "Part des obus qui touchent leur hélicoptère (il tombe au 3e).";
    WAR_BARRAGE: KF = KF::new(22.0), [0.0, 200.0], Live,
        "Guerre : artillerie (explosions par minute)",
        "Explosions au hasard autour du circuit, toujours loin des murets (0 : aucune).";
    WAR_PROPS: KU = KU::new(60), [0.0, 200.0], Next,
        "Guerre : objets au bord de la piste",
        "Voitures brûlées, sacs de sable, barbelés, fûts en feu...";
    WAR_FLAGS: KU = KU::new(6), [0.0, 40.0], Next,
        "Guerre : drapeaux",
        "Nombre de drapeaux déchirés au bord de la piste.";
    WAR_LIGHTS: KU = KU::new(6), [0.0, 60.0], Next,
        "Guerre : feux qui éclairent la piste",
        "Nombre de feux dont la lumière tremble sur la piste (plus = plus coûteux).";
    WAR_FIRE_GLOW: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Guerre : éclat des feux",
        "Luminosité des flammes, et de leur lumière sur la piste.";
    WAR_SMOKE: KF = KF::new(1.0), [0.0, 1.5], Live,
        "Guerre : épaisseur des fumées",
        "Opacité des colonnes de fumée (0 : aucune).";
    WAR_WIND: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Guerre : vent",
        "À quel point les colonnes de fumée penchent.";
    WAR_ASH: KU = KU::new(160), [0.0, 1000.0], Next,
        "Guerre : cendres et braises",
        "Nombre de cendres et de braises qui volent au-dessus du circuit.";
    WAR_HAZE: KF = KF::new(620.0), [0.0, 3000.0], Live,
        "Guerre : brume dorée (m)",
        "Distance où la poussière cache le décor (0 : pas de brume). Plus petit = plus dense.";
    WAR_HAZE_COLOR: KC = KC::color(0.66, 0.50, 0.33), [0.0, 1.0], Live,
        "Guerre : couleur de la brume",
        "Couleur de la poussière au loin.";
    WAR_MUSIC: KF = KF::new(2.6), [0.0, 6.0], Live,
        "Guerre : force de la musique",
        "Multiplie le volume de la musique en course, dans ce décor seulement.";
    WAR_VOLUME: KF = KF::new(0.6), [0.0, 3.0], Live,
        "Guerre : volume de la bataille",
        "Explosions, canons, hélicoptères et front au loin, par rapport au volume des bruitages.";
    WAR_SOIL: KC = KC::color(0.27, 0.255, 0.215), [0.0, 1.0], Live,
        "Guerre : sol de la zone verte",
        "Couleur de la terre brûlée qui remplace l'herbe de la piste.";
    WAR_DIRT: KC = KC::color(0.20, 0.165, 0.13), [0.0, 1.0], Live,
        "Guerre : chemin du camion",
        "Couleur de la boue où passe le camion.";
    WAR_STONE: KC = KC::color(0.27, 0.265, 0.26), [0.0, 1.0], Live,
        "Guerre : zone neutre",
        "Couleur de la route défoncée.";
    WAR_RED: KC = KC::color(0.36, 0.15, 0.11), [0.0, 1.0], Live,
        "Guerre : zone rouge",
        "Couleur de la terre rougie de la zone rouge.";
    MEADOW_TREES: KU = KU::new(46), [0.0, 200.0], Next,
        "Vallée : arbres",
        "Chênes, peupliers et cerisiers en fleurs autour de la piste (ceux du circuit restent).";
    MEADOW_FLOWERS: KU = KU::new(90), [0.0, 400.0], Next,
        "Vallée : massifs de fleurs",
        "Coquelicots, tournesols, lavande et blé au bord de la piste.";
    MEADOW_ANIMALS: KU = KU::new(30), [0.0, 120.0], Next,
        "Vallée : animaux",
        "Vaches et moutons qui broutent près de la piste.";
    MEADOW_BUTTERFLIES: KU = KU::new(36), [0.0, 200.0], Next,
        "Vallée : papillons",
        "Nombre de papillons au-dessus des fleurs.";
    MEADOW_BIRDS: KU = KU::new(30), [0.0, 200.0], Next,
        "Vallée : hirondelles",
        "Nombre d'hirondelles au-dessus du circuit.";
    MEADOW_BALLOONS: KU = KU::new(6), [0.0, 20.0], Next,
        "Vallée : montgolfières",
        "Nombre de montgolfières autour du circuit.";
    MEADOW_TRAIN: KF = KF::new(11.0), [-40.0, 40.0], Next,
        "Vallée : vitesse du train (m/s)",
        "Vitesse du train à vapeur qui fait le tour du circuit (0 : arrêté, négatif : marche arrière).";
    MEADOW_MILLS: KF = KF::new(0.07), [0.0, 1.0], Next,
        "Vallée : moulins (tours par seconde)",
        "Vitesse des ailes des moulins à vent.";
    MEADOW_WIND: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Vallée : vent",
        "À quel point les fleurs et le blé se balancent (0 : pas de vent).";
    MEADOW_HAZE: KF = KF::new(1500.0), [0.0, 5000.0], Live,
        "Vallée : air bleuté (m)",
        "Distance où l'air cache les collines (0 : aucun). Plus petit = plus dense.";
    MEADOW_HAZE_COLOR: KC = KC::color(0.70, 0.86, 0.97), [0.0, 1.0], Live,
        "Vallée : couleur de l'air",
        "Couleur que prennent les collines au loin.";
    MEADOW_MUSIC: KF = KF::new(2.6), [0.0, 6.0], Live,
        "Vallée : force de la musique",
        "Multiplie le volume de la musique en course, dans ce décor seulement.";
    MEADOW_VOLUME: KF = KF::new(0.55), [0.0, 3.0], Live,
        "Vallée : volume de la campagne",
        "Oiseaux, cloches des vaches et vent, par rapport au volume des bruitages.";
    WEST_CACTI: KU = KU::new(80), [0.0, 400.0], Next,
        "Far West : cactus",
        "Nombre de cactus autour de la piste.";
    WEST_BRUSH: KU = KU::new(130), [0.0, 600.0], Next,
        "Far West : herbes sèches et buissons",
        "Nombre de touffes au bord de la piste.";
    WEST_WEEDS: KU = KU::new(16), [0.0, 100.0], Next,
        "Far West : boules d'herbes sèches",
        "Nombre de boules qui roulent dans le vent. Une voiture qui les touche les envoie valser ; elles ne la freinent jamais.";
    WEST_WEED_WIND: KF = KF::new(6.0), [0.0, 30.0], Live,
        "Far West : vent (m/s)",
        "Vitesse à laquelle le vent pousse les boules d'herbes sèches.";
    WEST_WIND: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Far West : vent dans les herbes",
        "À quel point les herbes se balancent (0 : pas de vent).";
    WEST_TRAIN: KF = KF::new(12.0), [1.0, 40.0], Next,
        "Far West : vitesse du train (m/s)",
        "Vitesse de la locomotive à vapeur, d'un tunnel à l'autre par le pont en bois.";
    WEST_TRAIN_GAP: KF = KF::new(5.0), [0.0, 120.0], Next,
        "Far West : attente du train (s)",
        "Temps entre deux passages du train sur le pont.";
    WEST_RIDERS: KU = KU::new(5), [0.0, 30.0], Next,
        "Far West : cavaliers",
        "Nombre de cow-boys qui galopent autour du circuit, derrière la diligence.";
    WEST_CATTLE: KU = KU::new(14), [0.0, 80.0], Next,
        "Far West : bétail",
        "Nombre de vaches à longues cornes près de la piste.";
    WEST_BIRDS: KU = KU::new(12), [0.0, 100.0], Next,
        "Far West : vautours",
        "Nombre de vautours qui tournent au-dessus du circuit.";
    WEST_LAMPS: KU = KU::new(18), [0.0, 80.0], Next,
        "Far West : lanternes au bord de la piste",
        "Nombre de lanternes qui éclairent la piste (plus = plus coûteux).";
    WEST_HAZE: KF = KF::new(900.0), [0.0, 5000.0], Live,
        "Far West : brume dorée (m)",
        "Distance où la poussière du soir cache le décor (0 : aucune). Plus petit = plus dense.";
    WEST_HAZE_COLOR: KC = KC::color(0.90, 0.50, 0.36), [0.0, 1.0], Live,
        "Far West : couleur de la brume",
        "Couleur de la poussière au loin.";
    WEST_MUSIC: KF = KF::new(2.6), [0.0, 6.0], Live,
        "Far West : force de la musique",
        "Multiplie le volume de la musique en course, dans ce décor seulement.";
    WEST_VOLUME: KF = KF::new(0.55), [0.0, 3.0], Live,
        "Far West : volume du désert",
        "Vent, grillons, coyotes et train au loin, par rapport au volume des bruitages.";
    WEST_SOIL: KC = KC::color(0.80, 0.52, 0.27), [0.0, 1.0], Live,
        "Far West : sol de la zone verte",
        "Couleur du sable qui remplace l'herbe de la piste.";
    WEST_DIRT: KC = KC::color(0.54, 0.30, 0.16), [0.0, 1.0], Live,
        "Far West : chemin du camion",
        "Couleur de la terre où passe le camion.";
    WEST_STONE: KC = KC::color(0.45, 0.37, 0.32), [0.0, 1.0], Live,
        "Far West : zone neutre",
        "Couleur de la pierre qui remplace le béton.";
    WEST_RED: KC = KC::color(0.62, 0.16, 0.08), [0.0, 1.0], Live,
        "Far West : zone rouge",
        "Couleur de la terre rouge de la zone rouge.";
    ALIEN_EDGE: KF = KF::new(7.5), [4.0, 20.0], Next,
        "Cité volante : largeur de l'île (m)",
        "Largeur de plateforme entre les murets et le vide. Décor seulement : on ne peut pas y tomber.";
    ALIEN_CLOUDS: KF = KF::new(-5.0), [-10.0, -2.5], Next,
        "Cité volante : niveau des nuages (m)",
        "Hauteur de la mer de nuages par rapport au sol du circuit.";
    ALIEN_CLOUD_SPEED: KF = KF::new(1.0), [0.0, 5.0], Live,
        "Cité volante : vitesse des nuages",
        "Vitesse de la mer de nuages (0 : figée).";
    ALIEN_CLOUD_LIGHT: KC = KC::color(0.98, 0.76, 0.88), [0.0, 1.0], Live,
        "Cité volante : nuages au soleil",
        "Couleur du dessus des nuages.";
    ALIEN_CLOUD_DARK: KC = KC::color(0.42, 0.33, 0.70), [0.0, 1.0], Live,
        "Cité volante : nuages à l'ombre",
        "Couleur des creux entre les nuages.";
    ALIEN_ISLES: KU = KU::new(15), [0.0, 40.0], Next,
        "Cité volante : îles et tours",
        "Nombre d'îles flottantes autour du circuit, avec leurs tours à néons.";
    ALIEN_SAUCERS: KU = KU::new(18), [0.0, 100.0], Next,
        "Cité volante : soucoupes",
        "Nombre de soucoupes qui circulent autour du circuit.";
    ALIEN_JELLYFISH: KU = KU::new(12), [0.0, 60.0], Next,
        "Cité volante : méduses",
        "Nombre de méduses du ciel.";
    ALIEN_WHALES: KU = KU::new(3), [0.0, 12.0], Next,
        "Cité volante : baleines",
        "Nombre de baleines qui nagent dans les nuages.";
    ALIEN_PEOPLE: KU = KU::new(30), [0.0, 200.0], Next,
        "Cité volante : habitants",
        "Nombre de petits aliens qui regardent la course.";
    ALIEN_LAMPS: KU = KU::new(22), [0.0, 80.0], Next,
        "Cité volante : néons au bord de la piste",
        "Nombre de néons qui éclairent la piste (plus = plus coûteux).";
    ALIEN_HAZE: KF = KF::new(1100.0), [0.0, 5000.0], Live,
        "Cité volante : brume mauve (m)",
        "Distance où la brume cache la ville (0 : aucune). Plus petit = plus dense.";
    ALIEN_HAZE_COLOR: KC = KC::color(0.62, 0.45, 0.76), [0.0, 1.0], Live,
        "Cité volante : couleur de la brume",
        "Couleur de la ville au loin.";
    ALIEN_MUSIC: KF = KF::new(2.6), [0.0, 6.0], Live,
        "Cité volante : force de la musique",
        "Multiplie le volume de la musique en course, dans ce décor seulement.";
    ALIEN_VOLUME: KF = KF::new(0.55), [0.0, 3.0], Live,
        "Cité volante : volume de la cité",
        "Ronronnement des machines, soucoupes et chant des baleines, par rapport au volume des bruitages.";
    ALIEN_SOIL: KC = KC::color(0.12, 0.56, 0.50), [0.0, 1.0], Live,
        "Cité volante : sol de la zone verte",
        "Couleur de la mousse extraterrestre qui remplace l'herbe de la piste.";
    ALIEN_DIRT: KC = KC::color(0.33, 0.24, 0.50), [0.0, 1.0], Live,
        "Cité volante : chemin du camion",
        "Couleur du sol violet où passe le camion.";
    ALIEN_STONE: KC = KC::color(0.33, 0.32, 0.46), [0.0, 1.0], Live,
        "Cité volante : zone neutre",
        "Couleur des plaques de métal qui remplacent le béton.";
    ALIEN_RED: KC = KC::color(0.70, 0.12, 0.38), [0.0, 1.0], Live,
        "Cité volante : zone rouge",
        "Couleur du sol magenta de la zone rouge.";

    [Graphics, "Couleurs du ciel et flou de vitesse"]
    GRADE_TINT: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Couleurs du ciel : teinte",
        "Avec l'option graphique « Couleurs du ciel » : chaque ciel teinte un peu les ombres et les lumières de l'image (nuit bleutée, volcan chaud...). 0 : aucune teinte.";
    GRADE_CONTRAST: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Couleurs du ciel : contraste",
        "Contraste ajouté par chaque ciel. 0 : aucun.";
    GRADE_VIVID: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Couleurs du ciel : vivacité",
        "Couleurs plus vives, selon le ciel. 0 : comme avant.";
    BLUR_FORCE: KF = KF::new(0.075), [0.0, 0.4], Live,
        "Flou de vitesse : force",
        "Avec l'option graphique « Flou de vitesse » : longueur du flou au bord de l'image, à pleine vitesse. 0 : aucun.";
    BLUR_FROM: KF = KF::new(20.0), [0.0, 80.0], Live,
        "Flou de vitesse : début",
        "Vitesse (m/s) à partir de laquelle le flou apparaît.";
    BLUR_FULL: KF = KF::new(40.0), [1.0, 120.0], Live,
        "Flou de vitesse : plein",
        "Vitesse (m/s) à laquelle il est complet.";
    BLUR_BOOST: KF = KF::new(1.7), [1.0, 4.0], Live,
        "Flou de vitesse : sous booster",
        "Flou multiplié d'autant pendant le booster. 1 : comme sans.";
    BLUR_CLEAR: KF = KF::new(0.22), [0.0, 0.9], Live,
        "Flou de vitesse : milieu net",
        "Rayon (part de la hauteur de l'image) qui reste net autour de l'endroit où l'on va. La voiture suivie est toujours nette.";

    [Graphics, "Style néon"]
    NEON_LINE: KF = KF::new(2.4), [0.5, 8.0], Live,
        "Épaisseur des contours",
        "Avec l'option graphique « Style néon » : épaisseur des traits lumineux, en points d'un écran de 1080 points de haut.";
    NEON_GRID: KF = KF::new(4.0), [0.0, 20.0], Live,
        "Carreaux au sol",
        "Côté (m) des carreaux lumineux dessinés au sol. 0 : aucun.";
    NEON_GLOW: KF = KF::new(1.6), [0.0, 5.0], Live,
        "Lueur",
        "Lueur autour des contours. 0 : aucune.";
    NEON_GROUND: KF = KF::new(0.5), [0.1, 1.5], Live,
        "Clarté du sol et du décor",
        "Les voitures restent claires ; le reste est assombri d'autant. 1 : presque comme sans le néon.";

    [Graphics, "Résolution automatique"]
    RES_FPS: KF = KF::new(60.0), [30.0, 240.0], Live,
        "Images par seconde voulues",
        "Avec l'option graphique « Résolution auto » (PC) : si le jeu n'y arrive pas, la 3D est dessinée plus petite puis agrandie. Le HUD reste net.";
    RES_LEAST: KF = KF::new(60.0), [30.0, 100.0], Live,
        "Finesse minimale (%)",
        "La 3D n'est jamais dessinée plus petite que cette part de la hauteur de l'écran. Plus bas : plus rapide mais plus flou.";

    [Graphics, "Halo lumineux"]
    HALO_STRENGTH: KF = KF::new(0.2), [0.0, 1.0], Live,
        "Force du halo",
        "Avec l'option graphique « Halo lumineux » : lumière qui déborde autour des phares, feux, laves, néons et boosters. 0 : aucun halo.";
    HALO_SPREAD: KF = KF::new(0.5), [0.0, 1.0], Live,
        "Étendue du halo",
        "Petit : la lumière reste tout près de sa source. Grand : elle s'étale en large voile autour.";
    HALO_SOURCE: KF = KF::new(2.0), [0.0, 8.0], Live,
        "Éclat de ce qui brille",
        "De combien les feux, laves, néons et phares dépassent le blanc de l'écran : plus c'est haut, plus leur halo est fort. Leur couleur ne change pas.";
    HALO_THRESHOLD: KF = KF::new(3.0), [0.5, 20.0], Live,
        "Seuil des objets éclairés",
        "Lumière à partir de laquelle un objet ordinaire (carrosserie au soleil, reflet, verre de phare) commence à faire un halo. Trop bas : tout devient brumeux.";
    HALO_DECOR: KF = KF::new(0.9), [0.0, 1.25], Live,
        "Halo des enseignes et fenêtres",
        "Éclat des néons, fenêtres et lampes du décor 3D. 0,25 ou moins : aucun halo.";
    HALO_WHITE: KF = KF::new(0.0), [0.0, 1.0], Live,
        "Cœur blanc",
        "Le milieu des lumières les plus fortes tire vers le blanc. 0 : il garde sa couleur.";

    [Graphics, "Ombres douces et reflets"]
    HOLLOW_SHADE: KF = KF::new(2.4), [0.0, 5.0], Live,
        "Ombres des creux : force",
        "Avec l'option graphique « Ombres des creux » : angles rentrants, passages de roues et dessous plus sombres. 0 : aucune.";
    BLOB_SHADOW: KF = KF::new(0.7), [0.0, 1.0], Live,
        "Ombre sous les voitures : force",
        "Seulement quand l'option « Ombres » est éteinte (qualité basse, téléphone) : ombre douce sous les voitures et le camion. 0 : aucune.";
    BLOB_DISTANCE: KF = KF::new(90.0), [10.0, 400.0], Live,
        "Ombre sous les voitures : distance",
        "Au-delà de cette distance (m) de la caméra, elle n'est pas dessinée.";
    SKY_REFLECT: KF = KF::new(1.3), [0.0, 3.0], Live,
        "Reflets du ciel : force",
        "Avec l'option graphique « Reflets du ciel » : le ciel du circuit se reflète sur la peinture, les vitres, le chrome et les flaques. 0 : aucun.";
    CAR_SHINE: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Reflets du ciel : vernis de la peinture",
        "Avec l'option graphique « Reflets du ciel » : la peinture des voitures et du camion renvoie le ciel comme un vernis. 0 : peinture d'origine.";
    GLASS_SHINE: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Reflets du ciel : vitres et chromes",
        "Avec l'option graphique « Reflets du ciel » : vitres en miroir et chromes polis. 0 : matière d'origine.";

    [Graphics, "Ombres et distances d'affichage"]
    SHADOW_CASCADES: KU = KU::new(2), [1.0, 4.0], Live,
        "Ombres allégées : couches",
        "Avec l'option « Ombres allégées » : nombre de couches d'ombre (plus = ombres nettes plus loin, mais plus coûteux).";
    SHADOW_DISTANCE: KF = KF::new(90.0), [10.0, 1000.0], Live,
        "Ombres allégées : distance",
        "Avec l'option « Ombres allégées » : distance (m) jusqu'à laquelle les ombres sont dessinées.";
    SHADOW_FIRST_CASCADE: KF = KF::new(20.0), [2.0, 200.0], Live,
        "Ombres allégées : première couche",
        "Distance (m) couverte par la couche d'ombre la plus précise (autour de la caméra).";
    VIEW_DIST_TREE: KF = KF::new(160.0), [20.0, 1000.0], Live,
        "Distance d'affichage : arbres",
        "Avec l'option « Distance d'affichage » : les arbres disparaissent au-delà (m).";
    VIEW_DIST_GRASS: KF = KF::new(45.0), [5.0, 500.0], Live,
        "Distance d'affichage : herbe",
        "Avec l'option « Distance d'affichage » : l'herbe disparaît au-delà (m).";
    VIEW_DIST_SMALL: KF = KF::new(70.0), [5.0, 500.0], Live,
        "Distance d'affichage : petit décor",
        "Avec l'option « Distance d'affichage » : traces de pneus et petit décor disparaissent au-delà (m).";
    VIEW_FADE: KF = KF::new(12.0), [0.0, 60.0], Live,
        "Fondu en bord de distance",
        "Largeur (m) du fondu d'apparition / disparition en bord de distance d'affichage.";

    [Graphics, "Caméra"]
    CAM_FOV: KF = KF::new(60.0), [20.0, 110.0], Live,
        "Champ de vision",
        "Angle de vue de la caméra (degrés). Plus large : plus de sensation de vitesse, mais les objets paraissent plus loin.";
    BOOST_FOV_EXTRA: KF = KF::new(12.6051), [0.0, 45.0], Live,
        "Champ de vision en plus sous booster",
        "Élargissement (degrés) du champ de vision pendant le booster (un peu moins pendant le boost de sortie de donut).";
    CAM_FOV_SMOOTH: KF = KF::new(6.0), [0.5, 30.0], Live,
        "Douceur du changement de champ",
        "Vitesse à laquelle le champ de vision s'élargit ou revient (plus haut = plus sec).";
    CAM_HEIGHT: KF = KF::new(4.5), [0.0, 20.0], Live,
        "Hauteur de la caméra",
        "Hauteur (m) de la caméra au-dessus de la voiture, en vue normale (touche C).";
    CAM_BACK: KF = KF::new(10.0), [2.0, 40.0], Live,
        "Recul de la caméra",
        "Distance (m) de la caméra derrière la voiture, en vue normale.";
    CAM_LOOK_HEIGHT: KF = KF::new(1.2), [0.0, 5.0], Live,
        "Point visé",
        "Hauteur (m) au-dessus de la voiture du point que regarde la caméra.";
    CAM_FOLLOW: KF = KF::new(10.0), [1.0, 40.0], Live,
        "Réactivité de la caméra",
        "Vitesse à laquelle la caméra rattrape la voiture (plus bas : caméra plus souple qui traîne derrière).";
    CAM_FLOOR: KF = KF::new(0.5), [0.0, 3.0], Live,
        "Hauteur min au-dessus du sol",
        "La caméra reste au moins à cette hauteur (m) au-dessus du sol.";
    CAMERA_ORBIT_SENSITIVITY: KF = KF::new(0.006), [0.001, 0.03], Live,
        "Sensibilité de la souris",
        "Rotation de la caméra (rad) par pixel de souris, clic droit maintenu.";

    [Graphics, "Caméra : vue de haut"]
    TOP_SPAN: KF = KF::new(36.0), [10.0, 150.0], Live,
        "Terrain visible",
        "Ce qu'on voit du terrain, voiture à l'arrêt (m, sur le plus petit côté de l'image). La voiture reste au milieu.";
    TOP_SPEED_ZOOM: KF = KF::new(0.35), [0.0, 2.0], Live,
        "Recul avec la vitesse",
        "Part de terrain en plus à 30 m/s (0 : aucun recul) : la caméra monte pour voir venir.";
    TOP_PITCH: KF = KF::new(74.0), [45.0, 90.0], Live,
        "Hauteur de vue",
        "Angle (degrés) de la caméra : 90, tout droit vers le bas ; plus petit, on voit mieux le côté des voitures.";
    TOP_TURN_SPEED: KF = KF::new(3.0), [0.5, 20.0], Live,
        "Vitesse de rotation",
        "Pour qui a coché « La vue tourne » dans ses paramètres : vitesse à laquelle elle suit la voiture (plus bas : plus doux).";
    TOP_CLEAR: KF = KF::new(2.6), [0.0, 10.0], Live,
        "Trou dans la fumée",
        "Rayon (m) autour de ta voiture où la fumée s'éclaircit, pour que tu la voies toujours (0 : aucun).";
    TOP_SWITCH: KF = KF::new(0.6), [0.0, 3.0], Live,
        "Durée du changement de vue",
        "Temps (s) que met la caméra pour passer d'une vue à l'autre.";
    STATION_ROOF_ALPHA: KF = KF::new(0.15), [0.0, 1.0], Live,
        "Toit de la station",
        "Ce qui reste du toit de la station essence quand on passe dessous en vue de haut (0 : invisible, 1 : opaque).";
    BOOST_STREAKS_PER_SEC: KF = KF::new(70.0), [0.0, 400.0], Live,
        "Traits de vitesse",
        "Traits blancs de vitesse par seconde pendant le booster.";

    [Graphics, "Couleurs du sol et du décor"]
    GROUND_GRASS: KC = KC::color(0.17, 0.62, 0.22), [0.0, 1.0], Live,
        "Herbe (zone verte)",
        "Couleur de l'herbe de la piste.";
    GROUND_DIRT: KC = KC::color(0.42, 0.29, 0.16), [0.0, 1.0], Live,
        "Chemin de terre",
        "Couleur du chemin de terre où passe le camion.";
    GROUND_CONCRETE: KC = KC::color(0.180, 0.196, 0.207), [0.0, 1.0], Live,
        "Asphalte (zone grise)",
        "Couleur de l'asphalte de la zone grise (et des routes ajoutées au pinceau).";
    GROUND_ROAD_LINE: KC = KC::color(0.93, 0.93, 0.9), [0.0, 1.0], Live,
        "Lignes de la route",
        "Couleur des bandes peintes sur l'asphalte de la zone grise (milieu et côtés, comme sur une autoroute).";
    ROAD_LINE_WIDTH: KF = KF::new(0.4), [0.1, 1.5], Live,
        "Lignes : largeur",
        "Largeur (m) des bandes blanches de la zone grise.";
    ROAD_SIDE_INSET: KF = KF::new(0.9), [0.0, 5.0], Live,
        "Lignes de côté : retrait",
        "Distance (m) entre le mur et la bande blanche continue de chaque côté.";
    ROAD_DASH_LEN: KF = KF::new(4.0), [0.5, 20.0], Live,
        "Ligne du milieu : tiret",
        "Longueur (m) de chaque tiret de la ligne du milieu.";
    ROAD_DASH_GAP: KF = KF::new(5.0), [0.0, 30.0], Live,
        "Ligne du milieu : espace",
        "Espace (m) entre deux tirets de la ligne du milieu (0 = ligne continue).";
    GROUND_RED: KC = KC::color(0.5, 0.15, 0.11), [0.0, 1.0], Live,
        "Terre rouge (zone rouge)",
        "Couleur de la terre rouge boueuse.";
    GROUND_START: KC = KC::color(0.92, 0.92, 0.92), [0.0, 1.0], Live,
        "Ligne de départ",
        "Couleur de la ligne de départ peinte au sol.";
    GROUND_PLOWED: KC = KC::color(0.2, 0.13, 0.07), [0.0, 1.0], Live,
        "Sol labouré",
        "Couleur du sol labouré par les roues.";
    GROUND_PLOWED_WET: KC = KC::color(0.13, 0.07, 0.04), [0.0, 1.0], Live,
        "Sol labouré mouillé",
        "Couleur du sol labouré dans la zone rouge (plus sombre).";
    OUTER_GRASS_COLOR: KC = KC::color(0.25, 0.55, 0.25), [0.0, 1.0], Next,
        "Herbe autour du circuit",
        "Couleur du terrain autour de la piste.";
    WALL_RED_COLOR: KC = KC::color(0.85, 0.1, 0.1), [0.0, 1.0], Next,
        "Bordures : rouge",
        "Couleur des segments rouges des murs de bordure.";
    WALL_WHITE_COLOR: KC = KC::color(0.9, 0.9, 0.9), [0.0, 1.0], Next,
        "Bordures : blanc",
        "Couleur des segments blancs des murs de bordure.";
    WALL_BASE_COLOR: KC = KC::color(0.42, 0.38, 0.35), [0.0, 1.0], Next,
        "Bordures : fondations",
        "Couleur des pierres enterrées sous les bordures, visibles quand une explosion creuse le sol à côté.";
    WALL_DEPTH: KF = KF::new(1.8), [0.5, 8.0], Next,
        "Bordures : profondeur (m)",
        "Profondeur des fondations des bordures. Elles descendent toujours plus bas que le plus profond des cratères, même si ce réglage est plus petit.";
    TREE_TRUNK_COLOR: KC = KC::color(0.4, 0.25, 0.1), [0.0, 1.0], Next,
        "Troncs",
        "Couleur des troncs d'arbres.";
    TREE_LEAVES_COLOR: KC = KC::color(0.1, 0.4, 0.15), [0.0, 1.0], Next,
        "Feuillage",
        "Couleur du feuillage des arbres.";
    DOLLAR_COLOR: KC = KC::color(0.1, 0.75, 0.25), [0.0, 1.0], Next,
        "« $ » peints",
        "Couleur des « $ » peints sur le béton.";
    GRASS_TUFTS: KU = KU::new(380), [0.0, 3000.0], Next,
        "Touffes d'herbe",
        "Nombre de touffes d'herbe de la zone verte (plus = plus joli, plus coûteux).";
    DOLLAR_SPACING: KF = KF::new(10.0), [2.0, 100.0], Next,
        "Espacement des « $ »",
        "Un « $ » peint sur le béton tous les tant de mètres.";

    [Graphics, "Matière du sol (relief, boue)"]
    SOIL_TILE: KF = KF::new(2.4), [0.3, 10.0], Live,
        "Taille de la texture",
        "Taille (m) du carreau de texture qui se répète : plus grand = plus gros cailloux.";
    SOIL_BUMP: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Force du relief",
        "À quel point cailloux, mottes et brins accrochent la lumière (0 = sol lisse).";
    SOIL_CONTRAST: KF = KF::new(1.25), [0.0, 2.0], Live,
        "Contraste",
        "Différence de clarté entre les pierres et les creux (0 = couleur unie, comme avant).";
    SOIL_WET: KF = KF::new(1.0), [0.0, 2.0], Live,
        "Boue mouillée",
        "Humidité de la boue : flaques dans les creux, sol sombre et brillant, surtout là où on a roulé (0 = sec). N'agit pas sur l'adhérence.";
    SOIL_REFLECT: KF = KF::new(0.0), [0.0, 3.0], Live,
        "Voile couleur du ciel",
        "Ajoute à la boue mouillée un voile uni de la couleur de l'horizon, même sans l'option « Reflets du ciel ».";
    SOIL_MUD_SKY: KF = KF::new(2.2), [0.0, 4.0], Live,
        "Boue : force des reflets du ciel",
        "Avec l'option graphique « Reflets du ciel » : force du ciel reflété par la boue mouillée. 0 : aucun reflet du ciel sur la boue.";
    SOIL_MUD_SKY_COLOR: KC = KC::color(0.42, 0.27, 0.18), [0.0, 1.0], Live,
        "Boue : couleur des reflets du ciel",
        "Avec l'option graphique « Reflets du ciel » : teinte que prend le ciel dans la boue mouillée. Blanc : reflet clair, comme un miroir.";
    SOIL_LIGHT: KB = KB::new(cfg!(target_os = "android")), [0.0, 1.0], Live,
        "Sol simplifié (téléphone)",
        "Même dessin et mêmes lumières, mais sans reflets brillants ni parallax : bien plus rapide à dessiner. Coché d'office sur un téléphone.";
    PHONE_3D_HEIGHT: KU = KU::new(480), [0.0, 1080.0], Live,
        "Téléphone couché : finesse de la 3D",
        "Hauteur (en points) de l'image 3D, agrandie ensuite à l'écran, quand le téléphone est tenu couché. Plus petit : plus rapide mais plus flou. 0 : aussi fine que l'écran. Boutons et textes restent nets. Sans effet sur PC.";
    SOIL_POM_DEPTH: KF = KF::new(1.6), [0.0, 5.0], Live,
        "Parallax : profondeur",
        "Profondeur apparente du relief quand l'option « Parallax du sol » est cochée dans Paramètres > Graphismes.";
    SOIL_POM_DISTANCE: KF = KF::new(22.0), [3.0, 80.0], Live,
        "Parallax : distance",
        "Le parallax s'efface jusqu'à cette distance (m) de la caméra. Plus loin = plus coûteux.";
    SOIL_POM_LAYERS: KU = KU::new(20), [4.0, 64.0], Live,
        "Parallax : précision",
        "Nombre de couches testées par pixel : plus = relief plus net, mais plus coûteux.";

    [Graphics, "Phares des voitures"]
    HEADLIGHT_COLOR: KC = KC::color(1.0, 0.93, 0.78), [0.0, 1.0], Live,
        "Couleur des phares avant",
        "Couleur du verre et du faisceau (sauf pour une voiture qui a sa propre couleur dans son fichier).";
    HEADLIGHT_POWER: KF = KF::new(9.0), [0.0, 30.0], Live,
        "Puissance des phares avant",
        "Force du faisceau de chaque phare (millions de lumens). 0 = le verre brille sans éclairer.";
    HEADLIGHT_RANGE: KF = KF::new(50.0), [5.0, 120.0], Live,
        "Portée des phares avant",
        "Distance (m) au bout de laquelle le faisceau s'éteint.";
    HEADLIGHT_ANGLE: KF = KF::new(22.0), [5.0, 80.0], Live,
        "Ouverture du faisceau",
        "Demi-angle du cône de lumière (degrés) : petit = faisceau serré.";
    HEADLIGHT_TILT: KF = KF::new(2.0), [-10.0, 40.0], Live,
        "Inclinaison du faisceau",
        "De combien les phares visent vers le sol (degrés). 0 = tout droit.";
    TAILLIGHT_COLOR: KC = KC::color(1.0, 0.03, 0.02), [0.0, 1.0], Live,
        "Couleur des feux arrière",
        "Couleur des phares arrière et de leur lueur sur le sol.";
    TAILLIGHT_POWER: KF = KF::new(0.15), [0.0, 2.0], Live,
        "Puissance des feux arrière",
        "Force de la lueur derrière la voiture (millions de lumens).";
    LIGHT_LENS_GLOW: KF = KF::new(3.0), [0.0, 20.0], Live,
        "Éclat des verres",
        "Brillance des phares allumés, avant et arrière.";
    BEACON_RATE: KF = KF::new(1.4), [0.0, 5.0], Live,
        "Gyrophare : rythme",
        "Allers-retours par seconde entre les deux couleurs (voiture de police). 0 = allumé sans clignoter.";
    BEACON_GLOW: KF = KF::new(4.0), [0.0, 20.0], Live,
        "Gyrophare : éclat",
        "Brillance du gyrophare quand il s'allume.";
    BEACON_POWER: KF = KF::new(0.9), [0.0, 6.0], Live,
        "Gyrophare : lumière autour",
        "Force de la lueur rouge et bleue autour de la voiture (millions de lumens). 0 = il brille sans éclairer.";

    [Graphics, "Traces de dérapage par zone"]
    SKID_GREEN_ON: KB = KB::new(false), [0.0, 1.0], Live,
        "Zone verte : traces",
        "Les pneus laissent-ils des traces noires sur l'herbe de la zone verte ?";
    SKID_GREEN_WIDTH: KF = KF::new(1.0), [0.2, 3.0], Live,
        "Zone verte : largeur",
        "Largeur des traces dans la zone verte (1 = normale).";
    SKID_GREEN_LIFETIME: KF = KF::new(10.0), [0.5, 300.0], Live,
        "Zone verte : durée",
        "Temps (s) avant qu'une trace s'efface dans la zone verte.";
    SKID_GREY_ON: KB = KB::new(true), [0.0, 1.0], Live,
        "Zone grise : traces",
        "Les pneus laissent-ils des traces noires sur le béton (zones sans peinture) ?";
    SKID_GREY_WIDTH: KF = KF::new(1.0), [0.2, 3.0], Live,
        "Zone grise : largeur",
        "Largeur des traces sur le béton (1 = normale).";
    SKID_LIFETIME: KD = KD::new(10.0), [0.5, 120.0], Live,
        "Zone grise : durée",
        "Temps (s) avant qu'une trace de pneu s'efface sur le béton.";
    SKID_RED_ON: KB = KB::new(false), [0.0, 1.0], Live,
        "Zone rouge : traces",
        "Les pneus laissent-ils des traces (sombres, creusées) dans la boue de la zone rouge ? (les ornières du sol, elles, restent)";
    SKID_RED_WIDTH: KF = KF::new(1.35), [0.2, 3.0], Live,
        "Zone rouge : largeur",
        "Largeur des traces dans la boue (1 = normale ; 1,35 : plus larges, la roue s'enfonce).";
    MUD_SKID_LIFETIME: KF = KF::new(0.5), [0.5, 300.0], Live,
        "Zone rouge : durée",
        "Temps (s) avant qu'une trace s'efface dans la boue.";

    [Graphics, "Traces, fumée et étincelles"]
    SKID_INTERVAL: KF = KF::new(0.06), [0.01, 1.0], Live,
        "Traces : fréquence",
        "Temps (s) entre deux traces de pneus pendant un dérapage prolongé.";
    SKID_HANDBRAKE_SPEED: KF = KF::new(9.0), [0.0, 40.0], Live,
        "Traces : frein à main",
        "Vitesse (m/s) au-delà de laquelle le frein à main laisse des traces.";
    SKID_BRAKE_SPEED: KF = KF::new(16.0), [0.0, 60.0], Live,
        "Traces : freinage",
        "Vitesse (m/s) au-delà de laquelle un freinage laisse des traces.";
    SKID_SLIP_SPEED: KF = KF::new(8.0), [0.0, 40.0], Live,
        "Traces : glissade",
        "Vitesse de glissade latérale (m/s) au-delà de laquelle un dérapage laisse des traces.";
    TIRE_SMOKE_INTERVAL: KF = KF::new(0.03), [0.01, 1.0], Live,
        "Fumée de pneus",
        "Temps (s) entre deux bouffées de fumée de pneus (dérapage, donut, camion). La quantité par seconde ne change pas.";
    SPARK_SPEED: KF = KF::new(8.0), [0.0, 40.0], Live,
        "Étincelles de choc",
        "Chocs contre le camion ou une voiture plus rapides que ça (m/s) : des étincelles jaillissent.";
    SCRAPE_SPARK_SPEED: KF = KF::new(2.5), [0.0, 20.0], Live,
        "Étincelles de frottement",
        "Frottement flanc contre flanc : étincelles au-delà de cette vitesse de glissement (m/s).";
    RESTORE_GLOW_TIME: KF = KF::new(1.0), [0.0, 5.0], Live,
        "Éclat vert de remise à neuf",
        "Durée (s) de l'éclat vert d'une voiture remise à neuf.";

    [Graphics, "Fumées et flammes en volutes"]
    VOLUTE_STYLE: KI = KI::new(2), [1.0, 2.0], Live,
        "Style",
        "1 : réaliste ; 2 : voxel (gros carrés, peu de teintes). Explosions, flammes, et fumées en images. (Volumes, images ou boules : Paramètres > Graphismes.)";
    VOLUTE_BOOM_SIZE: KF = KF::new(9.0), [2.0, 25.0], Live,
        "Explosion : taille",
        "Largeur et hauteur (m) de l'image d'une explosion de roquette ; le nuage en occupe les trois quarts à la fin. Une mine suit sa puissance.";
    VOLUTE_BOOM_LIFE: KF = KF::new(1.9), [0.3, 6.0], Live,
        "Explosion : durée",
        "Temps (s) avant que le nuage d'une explosion ait disparu.";
    VOLUTE_BOOM_LIGHT: KF = KF::new(8.0), [0.0, 40.0], Live,
        "Explosion : lueur",
        "Lumière jetée sur le décor par la boule de feu (millions de lumens ; 0 : aucune).";
    VOLUTE_SMOKE_SIZE: KF = KF::new(3.0), [0.5, 10.0], Live,
        "Fumée de moteur en images : taille",
        "Option « images » : largeur (m) de l'image d'une bouffée à la fin de sa vie ; la fumée en occupe les deux tiers.";
    VOLUTE_PIXEL: KF = KF::new(0.1), [0.05, 1.0], Live,
        "Style voxel : taille des blocs",
        "Côté (m) des gros carrés du style voxel (0,15 : un voxel de voiture).";

    [Graphics, "Projections de boue"]
    MUD_SIZE: KF = KF::new(0.058), [0.01, 0.3], Live,
        "Taille d'une motte",
        "Taille (m) d'une motte de boue.";
    MUD_MAX: KU = KU::new(880), [0.0, 3000.0], Live,
        "Mottes à l'écran",
        "Nombre maximal de mottes en même temps.";
    MUD_PER_SEC: KF = KF::new(335.0), [0.0, 500.0], Live,
        "Débit de boue",
        "Mottes par seconde par voiture qui patine à fond (×mollesse du sol).";
    MUD_SLAM_SPEED: KF = KF::new(20.5), [0.0, 40.0], Live,
        "Gerbe à la retombée",
        "Vitesse de choc au sol (m/s) à partir de laquelle une gerbe de boue part.";
    MUD_ZONE_AMOUNT: KA3 = KA3::triple(0.03, 0.0, 1.0), [0.0, 3.0], Live,
        "Boue selon la zone (verte, grise, rouge)",
        "Quantité de boue projetée dans chaque zone : quelques gouttes dans l'herbe, rien sur le béton, plein dans la boue.";
    MUD_BOOM: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Explosion dans la boue",
        "Force de la gerbe de boue que soulève une explosion (0 : aucune).";
    MUD_DUST_VOLUME: KF = KF::new(24.0), [0.0, 100.0], Live,
        "Poussière en zone verte",
        "Quantité de poussière brune que soulèvent les roues dans l'herbe (0 : aucune).";
    MUD_DUST_LIFE: KF = KF::new(1.1), [0.2, 6.0], Live,
        "Poussière : durée",
        "Temps (s) que met une bouffée de poussière à disparaître.";
    MUD_DUST_COLOR: KC = KC::color(0.40, 0.26, 0.14), [0.0, 1.0], Live,
        "Poussière : couleur",
        "Couleur de la poussière de la zone verte.";
    MUD_SPREAD_SIDE: KF = KF::new(1.4), [0.0, 10.0], Live,
        "Dispersion sur le côté",
        "Ouverture du jet de boue sur le côté (m/s).";
    MUD_SPREAD_UP: KP2 = KP2::pair(1.5, 3.5), [0.0, 15.0], Live,
        "Jet vers le haut (min, max)",
        "Vitesse vers le haut des mottes (m/s), entre ces deux valeurs.";
    MUD_STICK_TIME: KF = KF::new(9.5), [0.0, 30.0], Live,
        "Collée sur une voiture",
        "Temps (s) qu'une motte reste collée sur une voiture...";
    MUD_DRIP_SPEED: KF = KF::new(1.65), [0.0, 3.0], Live,
        "Coulure",
        "... puis elle coule à cette vitesse (m/s) avant de tomber.";
    MUD_SPLAT_TIME: KF = KF::new(10.5), [0.0, 20.0], Live,
        "Au sol",
        "Au sol, une motte s'efface en ce temps (s).";

    [Graphics, "Belle boue (voxels, lisse, nappes)"]
    MUD2_AMOUNT: KF = KF::new(1.0), [0.1, 2.0], Live,
        "Quantité",
        "Quantité de boue que lâchent les roues (1 = normale).";
    MUD2_FORCE: KF = KF::new(1.0), [0.3, 2.5], Live,
        "Force du jet",
        "Vitesse à laquelle la boue part des roues (1 = normale).";
    MUD2_SHADE: KF = KF::new(0.29), [0.1, 1.5], Live,
        "Clarté",
        "Clarté de la boue, comparée au sol de la zone rouge.";
    MUD2_VOXEL: KF = KF::new(0.075), [0.03, 0.2], Live,
        "1 : taille des voxels",
        "Côté (m) des cubes de la boue en voxels.";
    MUD2_SMOOTH: KF = KF::new(0.07), [0.04, 0.2], Live,
        "2 : finesse",
        "Finesse (m) de la boue lisse : plus petit, plus détaillé et plus lourd à calculer.";
    MUD2_SPLAT_TIME: KF = KF::new(6.0), [0.5, 30.0], Live,
        "Au sol",
        "Temps (s) que met une éclaboussure à disparaître.";
    MUD2_STUCK_TIME: KF = KF::new(60.0), [1.0, 600.0], Live,
        "Collée là où elle frappe",
        "Temps (s) que met la boue reçue par une voiture ou le camion à sécher et disparaître.";
    MUD2_DRIP: KF = KF::new(0.12), [0.0, 1.0], Live,
        "Coulures",
        "Vitesse (m/s) à laquelle la boue trop épaisse coule le long des tôles.";
    MUD2_COAT_TIME: KF = KF::new(7.0), [0.5, 60.0], Live,
        "Voiture couverte en",
        "Temps (s) de donut pour couvrir la voiture de boue.";
    MUD2_DRY_TIME: KF = KF::new(25.0), [1.0, 300.0], Live,
        "Voiture propre en",
        "Temps (s) hors de la boue pour que la voiture redevienne propre.";

    [Graphics, "Étincelles des rampes en zone neutre"]
    RAMP_SCRAPE_EVERY: KP2 = KP2::pair(0.3, 1.5), [0.0, 20.0], Live,
        "Attente (min, max)",
        "Les rampes du camion raclent le sol dur de la zone neutre et font une gerbe d'étincelles après une attente (s) tirée au sort entre ces deux valeurs, chacune de son côté.";
    RAMP_SCRAPE_TIME: KF = KF::new(0.3), [0.0, 5.0], Live,
        "Durée d'une gerbe",
        "Durée moyenne (s) d'une gerbe d'étincelles.";
    RAMP_SCRAPE_SPARKS: KF = KF::new(150.0), [0.0, 500.0], Live,
        "Quantité",
        "Étincelles par seconde et par rampe pendant une gerbe (0 = aucune).";

    [Graphics, "Boue des rampes du camion"]
    RAMP_MUD_AMOUNT: KF = KF::new(0.6), [0.0, 4.0], Live,
        "Quantité",
        "Quantité de boue soulevée par les rampes dans la zone rouge (1 = normale, 0 = aucune).";
    RAMP_MUD_HEIGHT: KF = KF::new(1.0), [0.0, 4.0], Live,
        "Hauteur",
        "Hauteur des projections (1 = normale).";
    RAMP_MUD_SIZE: KF = KF::new(0.13), [0.02, 0.5], Live,
        "Taille des blocs",
        "Taille (m) des blocs lancés.";
    RAMP_MUD_MAX: KU = KU::new(1100), [0.0, 3000.0], Live,
        "Blocs à l'écran",
        "Nombre maximal de blocs en même temps.";

    [Graphics, "Fumées : toutes"]
    CROWD_FX: KU = KU::new(12), [2.0, 200.0], Live,
        "Foule : voitures qui fument et projettent de la boue",
        "Quand il y a plus de voitures que cela, seules les plus proches de la caméra fument (pneus, pot, poussière) et projettent de la boue ; le moteur abîmé fume chez deux fois plus. La conduite n'en dépend pas.";
    FUMI_RANGE: KF = KF::new(110.0), [10.0, 400.0], Live,
        "Distance maximale",
        "Au-delà de cette distance (m) de la caméra, les sources ne fument plus (elles coûteraient pour rien).";
    FUMI_NEAR_OPACITY: KF = KF::new(0.45), [0.0, 1.0], Live,
        "Fumée légère devant sa voiture",
        "Opacité des fumées légères (pneus, pot, moteur...) quand elles passent entre la caméra et sa voiture (1 : pleine).";
    FUMI_HEAT_RISE: KF = KF::new(11.0), [0.0, 60.0], Live,
        "Montée de la fumée chaude",
        "Force qui soulève une fumée brûlante (m/s²) : explosion, moteur, cheminées.";
    FUMI_HEAT_COOL: KF = KF::new(1.9), [0.1, 10.0], Live,
        "Refroidissement",
        "Vitesse à laquelle la fumée chaude refroidit (elle rougeoie d'abord, puis monte moins).";

    [Graphics, "Fumées : moteur abîmé"]
    ENGINE_SMOKE_COLOR_1: KC = KC::color(0.72, 0.73, 0.75), [0.0, 1.0], Live,
        "Premier tiers : claire",
        "Le moteur fume sous « PV sous lesquels le moteur fume » (Vie, dégâts). Ce qui reste est coupé en trois : avec 30 PV, celle-ci va de 30 à 20.";
    ENGINE_SMOKE_COLOR_2: KC = KC::color(0.33, 0.33, 0.35), [0.0, 1.0], Live,
        "Deuxième tiers : foncée",
        "Fumée du deuxième tiers (20 à 10 PV si le moteur fume à partir de 30).";
    ENGINE_SMOKE_COLOR_3: KC = KC::color(0.05, 0.05, 0.055), [0.0, 1.0], Live,
        "Dernier tiers : très foncée",
        "Fumée du dernier tiers (10 à 0 PV), et d'une voiture hors service.";
    ENGINE_SMOKE_VOLUME: KF = KF::new(9.0), [0.0, 80.0], Live,
        "Quantité",
        "Fumée par seconde (m³) au premier tiers ; un peu plus aux suivants, et bien plus hors service.";
    ENGINE_SMOKE_LIFE: KF = KF::new(1.7), [0.2, 10.0], Live,
        "Durée",
        "Temps (s) que met la fumée du moteur à disparaître.";
    ENGINE_SMOKE_EVERY: KF = KF::new(0.06), [0.02, 1.0], Live,
        "Temps entre deux bouffées",
        "En secondes. La quantité par seconde ne change pas.";

    [Graphics, "Fumées : pneus"]
    TIRE_SMOKE_COLOR: KC = KC::color(0.8, 0.8, 0.8), [0.0, 1.0], Live,
        "Couleur",
        "Fumée des donuts, des dérapages et des roues sur l'huile.";
    TIRE_SMOKE_VOLUME: KF = KF::new(26.0), [0.0, 200.0], Live,
        "Quantité en donut",
        "Fumée par seconde (m³) des deux roues arrière qui patinent à fond.";
    SKID_SMOKE_AMOUNT: KF = KF::new(0.6), [0.0, 2.0], Live,
        "Part en dérapage",
        "Fumée d'un dérapage par rapport à un donut (0 : aucune). Seulement sur le béton de la zone grise.";
    TIRE_SMOKE_LIFE: KF = KF::new(1.5), [0.2, 10.0], Live,
        "Durée",
        "Temps (s) que met la fumée des pneus à disparaître.";

    [Graphics, "Pot d'échappement"]
    ECHAP_COLOR: KC = KC::color(0.5, 0.5, 0.52), [0.0, 1.0], Live,
        "Fumée : couleur",
        "Petits nuages qui sortent du pot de toutes les voitures.";
    ECHAP_RATE: KF = KF::new(9.0), [0.0, 40.0], Live,
        "Fumée : nuages selon la vitesse",
        "Nuages par seconde à 20 m/s ; deux fois plus vite, deux fois plus (camion compris).";
    ECHAP_IDLE: KF = KF::new(1.5), [0.0, 20.0], Live,
        "Fumée : nuages à l'arrêt",
        "Nuages par seconde moteur au ralenti ; s'ajoutent aux précédents.";
    ECHAP_VOLUME: KF = KF::new(1.1), [0.0, 10.0], Live,
        "Fumée : taille d'un nuage",
        "Fumée d'un nuage (m³), partagée entre les deux sorties du pot.";
    ECHAP_LIFE: KF = KF::new(0.8), [0.1, 6.0], Live,
        "Fumée : durée",
        "Temps (s) que met un nuage à disparaître.";
    ECHAP_FLAME_SIZE: KF = KF::new(3.6), [0.0, 10.0], Live,
        "Flamme : longueur",
        "Longueur (m) des flammes sous booster (objet ou plaque au sol).";
    ECHAP_FLAME_WIDTH: KF = KF::new(0.8), [0.2, 2.0], Live,
        "Flamme : largeur",
        "Par rapport à la longueur (0,5 : l'image d'origine, plus fine).";
    ECHAP_FLAME_PIXEL: KF = KF::new(0.05), [0.02, 0.4], Live,
        "Flamme : taille des carrés",
        "Côté (m) des carrés de la flamme (style voxel) : plus petit, plus détaillé.";
    ECHAP_FLAME_TILT: KF = KF::new(22.0), [-20.0, 80.0], Live,
        "Flamme : inclinaison",
        "Angle vers le haut (degrés) : plus c'est haut, mieux on la voit derrière sa voiture.";
    ECHAP_FLAME_FADE: KF = KF::new(0.25), [0.02, 2.0], Live,
        "Flamme : extinction",
        "Temps (s) que met la flamme à se rétracter à la fin du booster.";
    ECHAP_FLAME_LIGHT: KF = KF::new(0.6), [0.0, 10.0], Live,
        "Flamme : lueur",
        "Lumière jetée autour par chaque flamme (millions de lumens).";

    [Graphics, "Fumées : camion (cheminées)"]
    TRUCK_ECHAP_COLOR: KC = KC::color(0.32, 0.32, 0.34), [0.0, 1.0], Live,
        "Nuages : couleur",
        "Petits nuages réguliers des cheminées (leur rythme : « Pot d'échappement »).";
    TRUCK_ECHAP_VOLUME: KF = KF::new(2.2), [0.0, 20.0], Live,
        "Nuages : taille",
        "Fumée d'un nuage (m³).";
    TRUCK_SOOT_COLOR: KC = KC::color(0.03, 0.03, 0.032), [0.0, 1.0], Live,
        "Montée : couleur",
        "Gros nuage craché quand le camion attaque une bosse ou un tremplin.";
    TRUCK_SOOT_VOLUME: KF = KF::new(75.0), [0.0, 500.0], Live,
        "Montée : quantité",
        "Fumée par seconde (m³) des deux cheminées.";
    TRUCK_SOOT_TIME: KF = KF::new(1.0), [0.0, 10.0], Live,
        "Montée : temps",
        "Durée (s) pendant laquelle il la crache.";
    TRUCK_SOOT_LIFE: KF = KF::new(2.4), [0.2, 15.0], Live,
        "Montée : durée de vie",
        "Temps (s) que met ce nuage à disparaître.";
    TRUCK_SOOT_SLOPE: KF = KF::new(0.06), [0.01, 0.6], Live,
        "Montée : pente",
        "Pente du camion (0,06 : 6 cm par mètre) à partir de laquelle il force.";
    TRUCK_HORN_COLOR: KC = KC::color(0.16, 0.16, 0.17), [0.0, 1.0], Live,
        "Klaxon : couleur",
        "Fumée crachée par les cheminées au rythme du klaxon qui annonce un événement.";
    TRUCK_HORN_SMOKE: KF = KF::new(80.0), [0.0, 500.0], Live,
        "Klaxon : quantité",
        "Fumée par seconde (m³) quand le klaxon est au plus fort (0 : pas de fumée). Elle suit le volume du son.";
    TRUCK_HORN_LIFE: KF = KF::new(1.0), [0.2, 15.0], Live,
        "Klaxon : durée de vie",
        "Temps (s) que met cette fumée à disparaître. Court : les coups se voient mieux séparés.";
    TRUCK_HORN_PUSH: KF = KF::new(9.0), [0.0, 30.0], Live,
        "Klaxon : force du jet",
        "Vitesse (m/s) à laquelle la fumée sort des cheminées à chaque coup.";

    [Graphics, "Fumées : explosions, roquettes, choc au booster"]
    BOOM_SMOKE_COLOR: KC = KC::color(0.2, 0.2, 0.2), [0.0, 1.0], Live,
        "Explosion : couleur",
        "Nuage qui se mêle aux flammes d'une explosion.";
    BOOM_SMOKE_VOLUME: KF = KF::new(300.0), [0.0, 1000.0], Live,
        "Explosion : quantité",
        "Fumée (m³) d'une explosion de roquette ; une mine en fait selon sa puissance.";
    BOOM_SMOKE_LIFE: KF = KF::new(3.0), [0.2, 15.0], Live,
        "Explosion : durée",
        "Temps (s) que met ce nuage à disparaître.";
    BOOM_SMOKE_HEAT: KF = KF::new(1.0), [0.0, 1.0], Live,
        "Explosion : braises",
        "Chaleur de la fumée à la sortie : elle rougeoie et monte (0 : froide).";
    ROCKET_SMOKE_COLOR: KC = KC::color(0.86, 0.86, 0.87), [0.0, 1.0], Live,
        "Roquette : couleur",
        "Sillage des roquettes (son espacement et sa durée : « Roquettes »).";
    ROCKET_SMOKE_VOLUME: KF = KF::new(0.5), [0.0, 20.0], Live,
        "Roquette : quantité",
        "Fumée par mètre parcouru (m³).";
    RAM_SMOKE_COLOR: KC = KC::color(0.3372549, 0.3372549, 0.35686275), [0.0, 1.0], Live,
        "Choc au booster : couleur",
        "Anneau de fumée d'un choc au booster (rayon et durée : « Bouclier et onde de choc »).";
    RAM_SMOKE_VOLUME: KF = KF::new(130.0), [0.0, 200.0], Live,
        "Choc au booster : quantité",
        "Fumée de l'anneau (m³).";

    [Graphics, "Objet : fumée (aspect)"]
    FUMI_COLOR: KC = KC::color(0.72941178, 0.73333335, 0.74509805), [0.0, 1.0], Live,
        "Couleur",
        "Couleur de la fumée lâchée par les voitures (la lumière du ciel s'y ajoute).";
    FUMI_OPACITY: KF = KF::new(5.2), [0.2, 30.0], Live,
        "Opacité",
        "Épaisseur de la fumée : plus c'est haut, moins on voit au travers.";
    FUMI_DETAIL: KI = KI::new(2), [1.0, 4.0], Live,
        "Finesse des blocs",
        "Blocs affichés par case de calcul, dans chaque sens (2 : blocs de 25 cm pour des cases de 50 cm). Plus fin : plus lourd à dessiner.";
    FUMI_ROUGH: KF = KF::new(0.8), [0.0, 0.8], Live,
        "Bords irréguliers",
        "0 : nuage bien lisse ; plus haut : des blocs manquent sur les bords.";
    FUMI_BEVEL: KF = KF::new(0.0), [0.0, 1.0], Live,
        "Arêtes des blocs",
        "Force du trait sombre qui dessine le bord de chaque bloc (0 : aucun).";
    FUMI_CLEAR: KF = KF::new(1.8), [-20.0, 20.0], Live,
        "Vue dégagée jusqu'à sa voiture",
        "La fumée est presque transparente de la caméra jusqu'à cette distance (m) après sa propre voiture, pour la voir encore dedans (-20 : jamais).";

    [Graphics, "Bouclier et onde de choc"]
    SHIELD_COLOR: KC = KC::color(0.3, 0.65, 1.0), [0.0, 1.0], Live,
        "Couleur du bouclier",
        "Teinte de la bulle d'hexagones autour de la voiture.";
    SHIELD_OPACITY: KF = KF::new(0.55), [0.05, 1.0], Live,
        "Opacité du bouclier",
        "À quel point la bulle se voit (les bords des hexagones sont plus marqués que leur centre).";
    SHIELD_SIZE: KF = KF::new(0.87), [0.3, 3.0], Live,
        "Taille du bouclier",
        "Taille de la bulle : 1 = juste autour de la voiture (rayon calculé pour chaque voiture), 1,5 = moitié plus grosse...";
    SHIELD_MARGIN: KF = KF::new(0.3), [0.0, 2.0], Live,
        "Marge autour de la voiture",
        "Espace (m) entre la voiture et la bulle (le rayon suit la taille de chaque voiture).";
    SHIELD_SPIN: KF = KF::new(0.6), [0.0, 5.0], Live,
        "Rotation de la bulle",
        "Vitesse (rad/s) à laquelle la bulle tourne lentement sur elle-même.";
    SHIELD_WARN_TIME: KF = KF::new(3.1), [0.0, 5.0], Live,
        "Clignotement de fin",
        "La bulle clignote pendant ces dernières secondes, pour prévenir qu'elle va disparaître.";
    SHIELD_POP_TIME: KF = KF::new(0.25), [0.05, 1.5], Live,
        "Éclatement de la bulle",
        "Durée (s) de l'animation de bulle qui éclate quand le bouclier disparaît.";
    SHIELD_SOUND_VOLUME: KF = KF::new(0.8), [0.0, 1.5], Live,
        "Bouclier : volume du son",
        "Volume du son électronique joué à l'activation et à la fin du bouclier.";
    SHIELD_HUM_VOLUME: KF = KF::new(0.35), [0.0, 1.5], Live,
        "Bouclier : volume du bourdonnement",
        "Volume du son continu pendant que le bouclier est actif (pris en compte aux prochaines bulles).";
    SHOCKWAVE_DURATION: KF = KF::new(0.7), [0.5, 1.0], Live,
        "Onde de choc : durée",
        "Durée (s) de l'anneau de fumée blanche d'un coup de booster carrosserie contre carrosserie (entre 0,5 et 1 s).";
    SHOCKWAVE_RADIUS: KF = KF::new(4.5), [0.5, 15.0], Live,
        "Onde de choc : taille finale",
        "Rayon (m) atteint par l'anneau de fumée : il part tout petit du point d'impact, grandit très vite puis ralentit.";
    SHOCKWAVE_THICKNESS: KF = KF::new(1.1), [0.05, 2.0], Live,
        "Onde de choc : épaisseur",
        "Épaisseur (m) du boudin de fumée à sa taille finale.";
    SHOCKWAVE_OPACITY: KF = KF::new(1.0), [0.05, 1.0], Live,
        "Onde de choc : opacité",
        "Opacité de la fumée au début (elle s'efface jusqu'à disparaître).";

    [Graphics, "Commandes tactiles (téléphone)"]
    TOUCH_SIZE: KF = KF::new(1.0), [0.7, 1.15], Live,
        "Taille des commandes, téléphone couché",
        "Joystick, gaz, dérapage et frein : ils grandissent depuis leur coin de l'écran. Sans effet téléphone debout, ni sur PC.";
    TOUCH_OPACITY: KF = KF::new(0.6), [0.05, 1.0], Live,
        "Opacité des commandes, téléphone couché",
        "0,05 : à peine visibles ; 1 : pleines. Téléphone debout, la console est toujours pleine. Sans effet sur PC.";
    TOUCH_FPS: KB = KB::new(true), [0.0, 1.0], Live,
        "Afficher les images par seconde",
        "Petit compteur violet en haut de l'image, pour mesurer la fluidité sur un téléphone. Sans effet sur PC.";
    TOUCH_CAM_HEIGHT: KF = KF::new(5.0), [0.0, 20.0], Live,
        "Hauteur de la caméra, téléphone couché",
        "Remplace « Hauteur de la caméra » (m) sur un téléphone tenu couché : un peu plus haute, la piste reste visible entre les pouces.";
    TOUCH_CAM_BACK: KF = KF::new(9.2), [2.0, 40.0], Live,
        "Recul de la caméra, téléphone couché",
        "Remplace « Recul de la caméra » (m) sur un téléphone tenu couché : plus près, car l'écran est petit.";
    TOUCH_CAM_LOOK: KF = KF::new(1.6), [0.0, 5.0], Live,
        "Point visé, téléphone couché",
        "Remplace « Point visé » (m) sur un téléphone tenu couché. Plus haut : la voiture descend dans l'image et on voit plus loin.";
    TOUCH_CAM_FOV: KF = KF::new(62.0), [20.0, 110.0], Live,
        "Champ de vision, téléphone couché",
        "Remplace « Champ de vision » (degrés) sur un téléphone tenu couché.";

    [Graphics, "Multijoueur local (écran partagé)"]
    LOCAL_HUD_SCALE: KF = KF::new(1.35), [0.6, 2.0], Live,
        "HUD : taille",
        "Agrandit le HUD de chaque joueur quand l'écran est partagé.";
    LOCAL_MAP_SCALE: KF = KF::new(2.1), [0.5, 4.0], Live,
        "Grande carte (vue du camion)",
        "Taille de la carte dans le quatrième quart de l'écran, à trois joueurs.";
    LOCAL_FOV_MAX: KF = KF::new(105.0), [60.0, 150.0], Live,
        "Champ de vision en largeur (degrés)",
        "Limite la largeur de vue, utile surtout à deux joueurs (deux bandes très larges).";
    LOCAL_TRUCK_DISTANCE: KF = KF::new(17.0), [6.0, 50.0], Live,
        "Vue du camion : distance (m)",
        "Distance de la caméra qui suit le camion.";
    LOCAL_TRUCK_ASIDE: KF = KF::new(4.5), [0.1, 15.0], Live,
        "Vue du camion : décalage (m)",
        "Range le camion vers la gauche de l'image, pour laisser la place à la grande carte.";
    LOCAL_TRUCK_TURN: KF = KF::new(0.12), [-1.0, 1.0], Live,
        "Vue du camion : rotation",
        "Vitesse (rad/s) à laquelle cette caméra tourne autour du camion.";

    [Graphics, "Pneus"]
    TYRE_COLOR: KC = KC::color(0.170, 0.175, 0.190), [0.0, 1.0], Live,
        "Couleur de la gomme",
        "Gris foncé des pneus ; chaque morceau est un peu plus clair ou plus sombre. (Le liseré se choisit au Garage.)";
    TYRE_DIRT: KF = KF::new(0.7), [0.0, 1.0], Live,
        "Terre sur les pneus : maximum",
        "Part du pneu couverte de terre après avoir roulé dans la boue (moins dans l'herbe). 0 : pneus toujours propres. Sans effet sur la conduite.";
    TYRE_DIRT_SHADE: KF = KF::new(0.5), [0.1, 1.5], Live,
        "Terre : clarté",
        "Clarté de la boue collée, comparée au sol de la zone rouge (1 : la même couleur ; moins : mouillée, plus sombre).";
    TYRE_DIRT_DISTANCE: KF = KF::new(25.0), [1.0, 300.0], Live,
        "Terre : vite salis (m)",
        "Distance à rouler dans la boue pour que les pneus soient presque aussi sales que possible. Une roue qui patine se salit aussi.";
    TYRE_CLEAN_DISTANCE: KF = KF::new(60.0), [1.0, 500.0], Live,
        "Terre : vite partie (m)",
        "Distance à rouler sur le dur pour que la terre s'en aille en grande partie.";

    [Graphics, "Garage : couleurs et chapeaux"]
    GARAGE_RED: KC = KC::color(0.804, 0.110, 0.094), [0.0, 1.0], Next,
        "Rouge",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_ORANGE: KC = KC::color(0.925, 0.424, 0.071), [0.0, 1.0], Next,
        "Orange",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_YELLOW: KC = KC::color(0.941, 0.729, 0.086), [0.0, 1.0], Next,
        "Jaune",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_GREEN: KC = KC::color(0.204, 0.557, 0.212), [0.0, 1.0], Next,
        "Vert",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_TEAL: KC = KC::color(0.078, 0.675, 0.651), [0.0, 1.0], Next,
        "Turquoise",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_BLUE: KC = KC::color(0.125, 0.337, 0.816), [0.0, 1.0], Next,
        "Bleu",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_PURPLE: KC = KC::color(0.439, 0.180, 0.714), [0.0, 1.0], Next,
        "Violet",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_PINK: KC = KC::color(0.933, 0.361, 0.627), [0.0, 1.0], Next,
        "Rose",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_WHITE: KC = KC::color(0.894, 0.894, 0.878), [0.0, 1.0], Next,
        "Blanc",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_BLACK: KC = KC::color(0.118, 0.118, 0.137), [0.0, 1.0], Next,
        "Noir",
        "Une des dix couleurs du Garage (voitures et pièces).";
    GARAGE_LIGHT: KF = KF::new(9000.0), [0.0, 40000.0], Live,
        "Garage : lumière",
        "Force de la lumière du Garage (et des vignettes des voitures).";
    GARAGE_AMBIENT: KF = KF::new(500.0), [0.0, 3000.0], Live,
        "Garage : lumière d'ambiance",
        "Éclaire les ombres du Garage.";
    GARAGE_SHOW: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Garage : lumières de salon",
        "Force des tubes en nid d'abeille, des spots et de l'anneau du plateau. 0 : éteints.";
    GARAGE_SHOW_COLOR: KC = KC::color(0.88, 0.95, 1.0), [0.0, 1.0], Live,
        "Garage : couleur des lumières de salon",
        "Couleur des tubes, des spots et de l'anneau. Presque blanc : les couleurs des voitures restent justes.";
    GARAGE_SHINE: KF = KF::new(2.0), [0.0, 4.0], Live,
        "Garage : reflets sur la carrosserie",
        "Avec l'option graphique « Reflets du ciel » : force du reflet des tubes du plafond sur la voiture et sur le sol. 0 : aucun.";
    GARAGE_TURN: KF = KF::new(0.35), [-3.0, 3.0], Live,
        "Garage : vitesse du plateau",
        "Vitesse (rad/s) à laquelle la voiture tourne toute seule tant qu'on n'y touche pas.";
    GARAGE_SPIN: KF = KF::new(2.0), [0.0, 6.0], Live,
        "Garage : élan maximum",
        "Lâcher la souris (ou le doigt) en plein mouvement lance la voiture sur son plateau : au plus tant de tours par seconde. 0 : pas d'élan.";
    GARAGE_SPIN_TIME: KF = KF::new(1.4), [0.2, 6.0], Live,
        "Garage : durée de l'élan",
        "La voiture lancée ralentit petit à petit : elle perd les deux tiers de sa vitesse en tant de secondes.";
    SPRAY_TIME: KF = KF::new(1.1), [0.0, 4.0], Live,
        "Garage : durée de la fumée de peinture",
        "Temps (s) du nuage de couleur quand on peint une pièce ; la nouvelle couleur apparaît dedans. 0 : tout de suite, sans fumée.";
    SPRAY_AMOUNT: KF = KF::new(1.0), [0.0, 3.0], Live,
        "Garage : quantité de fumée de peinture",
        "Nombre de bouffées de couleur quand on peint une pièce (moitié moins en qualité basse).";
    SPRAY_SIZE: KF = KF::new(0.6), [0.1, 2.0], Live,
        "Garage : taille des bouffées de peinture",
        "Taille (m) d'une bouffée de couleur, à son plus gros.";
    SPRAY_VOLUME: KF = KF::new(0.6), [0.0, 1.5], Live,
        "Garage : son du pistolet à peinture",
        "Volume du sifflement du pistolet à peinture. 0 : muet.";
    DROPPER_VOLUME: KF = KF::new(0.5), [0.0, 1.5], Live,
        "Garage : son de la pipette",
        "Volume du petit bruit quand la pipette prend une couleur. 0 : muet.";
    LADDER_TIME: KF = KF::new(2.2), [0.1, 10.0], Live,
        "Garage : durée de sortie de l'échelle",
        "Temps (s) que met l'échelle des pompiers à se lever et à coulisser au Garage.";
    HAT_VOXEL: KF = KF::new(0.06), [0.02, 0.15], Next,
        "Taille des chapeaux",
        "Taille (m) d'un voxel des chapeaux : tout le chapeau grandit avec. Un chapeau ne compte pas dans les collisions.";
    HAT_SWAY: KF = KF::new(1.0), [0.0, 5.0], Live,
        "Balancement des chapeaux",
        "À quel point le chapeau penche quand la voiture accélère, freine ou tape (0 : fixe).";
    HAT_PROPELLER_SPIN: KF = KF::new(1.6), [0.0, 10.0], Live,
        "Vitesse de l'hélice",
        "Vitesse de l'hélice de la casquette selon celle de la voiture.";

    [Graphics, "Roquettes (visuel)"]
    ROCKET_VOXEL: KF = KF::new(0.06), [0.02, 0.2], Launch,
        "Taille des voxels de la roquette",
        "Taille d'un voxel des roquettes (m) : toute la roquette grandit ou rapetisse avec. Les modèles sont fabriqués au lancement du jeu.";
    ROCKET_ROLL_DISTANCE: KF = KF::new(10.0), [0.0, 60.0], Live,
        "Vrille",
        "La roquette fait un tour sur elle-même tous les tant de mètres (0 = pas de vrille).";
    ROCKET_FLAME_SIZE: KF = KF::new(3.0), [0.0, 10.0], Live,
        "Flamme : longueur",
        "Longueur (m) de la flamme derrière la roquette : la même que celle du booster (sa largeur et ses carrés se règlent dans « Pot d'échappement »). 0 : aucune.";
    ROCKET_FLAME_TILT: KF = KF::new(15.0), [-20.0, 80.0], Live,
        "Flamme : inclinaison",
        "Angle vers le haut (degrés) : plus c'est haut, mieux on la voit derrière la roquette.";
    ROCKET_FLAME_LIGHT: KF = KF::new(0.6), [0.0, 10.0], Live,
        "Flamme : lueur",
        "Lumière jetée autour par la flamme (millions de lumens).";
    ROCKET_BURST_CHIPS: KU = KU::new(90), [0.0, 600.0], Live,
        "Éclats à l'explosion",
        "Nombre maximal d'éclats de voxels projetés à l'explosion.";
    ROCKET_CHIP_LIFETIME: KF = KF::new(5.0), [0.0, 60.0], Live,
        "Durée des éclats",
        "Temps (s) avant que les éclats retombés disparaissent.";
    ROCKET_CHIP_SIZE: KF = KF::new(2.2), [0.2, 8.0], Live,
        "Taille des éclats",
        "Taille des éclats par rapport à un voxel de la roquette.";
    ROCKET_CHIP_POWER: KF = KF::new(1.9), [0.0, 6.0], Live,
        "Souffle des éclats",
        "Puissance de la projection des éclats (1 = souffle normal).";
    ROCKET_SMOKE_SPACING: KF = KF::new(0.35), [0.05, 5.0], Live,
        "Fumée du propulseur : espacement",
        "Une bouffée de fumée tous les tant de mètres.";
    ROCKET_SMOKE_LIFE: KF = KF::new(0.9), [0.05, 10.0], Live,
        "Fumée du propulseur : durée",
        "Durée de vie (s) d'une bouffée.";

    [Gameplay, "Niveaux du joueur (solo)"]
    LEVEL_WIN: KF = KF::new(30.0), [0.0, 500.0], Live,
        "Points d'une victoire",
        "Contre trois PNJ ou plus. Contre deux : les trois quarts. Contre un seul : la moitié.";
    LEVEL_LOSS: KF = KF::new(10.0), [0.0, 500.0], Live,
        "Points d'une défaite",
        "Pour avoir joué jusqu'à la fin. Une partie quittée avant ne rapporte rien.";
    LEVEL_TEAM: KF = KF::new(0.5), [0.0, 2.0], Live,
        "Part gagnée en équipe",
        "Dans un mode en équipes, les points sont multipliés par ce nombre.";
    LEVEL_ROUND: KF = KF::new(0.5), [0.0, 2.0], Live,
        "Bonus par manche en plus",
        "Une partie en plusieurs manches est plus longue : chaque manche jouée après la première ajoute cette part de points.";
    LEVEL_MIN_TIME: KF = KF::new(45.0), [0.0, 600.0], Live,
        "Durée minimum d'une partie",
        "Une partie plus courte (s) ne donne pas de points.";
    LEVEL_FIRST: KF = KF::new(100.0), [1.0, 2000.0], Live,
        "Points du premier niveau",
        "Points à gagner pour atteindre le niveau 1.";
    LEVEL_STEP: KF = KF::new(20.0), [0.0, 1000.0], Live,
        "Points en plus à chaque niveau",
        "Chaque niveau demande tant de points de plus que celui d'avant.";
    LEVEL_BAR_TIME: KF = KF::new(1.8), [0.1, 10.0], Live,
        "Durée de la barre de points",
        "Temps (s) que met la barre de l'écran de fin à se remplir.";
    LEVEL_VOLUME: KF = KF::new(0.6), [0.0, 1.5], Live,
        "Son d'un niveau gagné",
        "Volume du petit air joué quand on passe un niveau. 0 : muet.";

    [Gameplay, "Sphère (ébauche)"]
    SPHERE_RADIUS: KF = KF::new(250.0), [100.0, 2000.0], Live,
        "Rayon de la sphère",
        "Rayon (m) de la planète (250 : 500 m de diamètre). Plus grand : l'horizon s'éloigne et le tour est plus long. La conduite ne change pas.";
    SPHERE_ZONE_RADIUS: KF = KF::new(200.0), [20.0, 500.0], Live,
        "Taille des zones des pôles",
        "Distance (m, au sol) du pôle au bord de la zone verte (nord) ou rouge (sud).";
    SPHERE_ROAD_WIDTH: KF = KF::new(50.0), [6.0, 80.0], Live,
        "Largeur des routes",
        "Largeur (m) de la route rouge et de la route verte. Elles comptent comme zone rouge et zone verte.";
    SPHERE_SKY_FOLLOWS: KB = KB::new(false), [0.0, 1.0], Live,
        "Ciel qui suit la voiture",
        "Non : le soleil et la Terre restent à leur place, il fait donc jour d'un côté de la planète et nuit de l'autre. Oui : ils tournent avec la voiture, même lumière partout.";
    SPHERE_GREEN: KC = KC::color(0.20, 0.56, 0.26), [0.0, 1.0], Live,
        "Couleur verte",
        "Couleur de la zone du pôle nord et de la route verte.";
    SPHERE_RED: KC = KC::color(0.62, 0.17, 0.13), [0.0, 1.0], Live,
        "Couleur rouge",
        "Couleur de la zone du pôle sud et de la route rouge.";

    [Graphics, "Bac à sable du menu"]
    SANDBOX_PITCH: KF = KF::new(69.0), [30.0, 90.0], Live,
        "Hauteur de vue",
        "Angle (degrés) de la caméra au-dessus du bac à sable : 90, tout droit vers le bas ; plus petit, on voit mieux le côté des voitures.";
    SANDBOX_FADE: KF = KF::new(0.6), [0.0, 5.0], Live,
        "Durée du fondu",
        "Temps (s) que met l'image de fond du menu à s'effacer devant le bac à sable.";
    SANDBOX_VOLUME: KF = KF::new(0.35), [0.0, 1.0], Live,
        "Volume des voitures",
        "Force des bruits de voiture dans le bac à sable, derrière la musique du menu. 1 : comme en course.";
    SANDBOX_MUD: KC = KC::color(0.36, 0.24, 0.15), [0.0, 1.0], Live,
        "Couleur de la terre",
        "Couleur de la terre du bac à sable, la même dans tous les décors.";
    SANDBOX_UPRIGHT: KF = KF::new(2.5), [0.5, 20.0], Live,
        "Voiture retournée : attente",
        "Temps (s) sur le toit avant que le bac à sable remette la voiture sur ses roues. La touche habituelle le fait tout de suite.";
    SANDBOX_TOUCH_SPEED: KF = KF::new(11.0), [2.0, 40.0], Live,
        "Au doigt : vitesse",
        "Sur téléphone, dans le bac à sable, la voiture roule vers le doigt posé : au plus à cette vitesse (m/s).";
    SANDBOX_3D: KF = KF::new(0.67), [0.3, 1.0], Live,
        "Téléphone : finesse de la 3D",
        "Part de la finesse de l'écran avec laquelle le bac à sable est dessiné, sur téléphone seulement. Plus petit : plus rapide mais plus flou. 1 : aussi fin que l'écran. Boutons et textes restent nets.";
    SANDBOX_3D_HEAVY: KF = KF::new(0.5), [0.3, 1.0], Live,
        "Téléphone : finesse, lune et lagon",
        "Pareil pour ces deux décors, plus lourds : le sol de la lune et l'eau du lagon remplissent tout l'écran.";
    SANDBOX_BEAM: KF = KF::new(0.55), [0.0, 2.0], Live,
        "Téléphone : phares au sol",
        "Force de la tache de lumière qui remplace les phares dans le bac à sable, sur téléphone seulement (de vrais phares y coûtent trop cher). 0 : aucune.";
}

// Valeurs fixes montrées dans le menu de debug (grisées, avec la raison)
crate::fixed_knobs! {
    [Driving, "Carrosserie et dégâts visibles"]
    VOXEL_SIZE, "Taille d'un voxel des voitures",
        "Taille (m) d'un voxel des modèles 3D des voitures. Fixée : elle doit rester celle des fichiers .glb faits dans Blender, sinon les voxels arrachés ne correspondraient plus à la carrosserie.";

    [Gameplay, "Camion"]
    TRUCK_RAMP_LEN, "Longueur des rampes (physique)", "Fixée : correspond au modèle 3D du camion (models/camion_caisse.glb). La changer ferait rouler les voitures dans le vide ou à travers le camion.";
    TRUCK_BED_LEN, "Longueur du plateau", "Fixée : correspond au modèle 3D du camion.";
    TRUCK_CAB_LEN, "Longueur de la cabine", "Fixée : correspond au modèle 3D du camion.";
    TRUCK_HALF_WIDTH, "Demi-largeur du camion", "Fixée : correspond au modèle 3D du camion.";
    TRUCK_CAB_HEIGHT, "Hauteur de la cabine", "Fixée : correspond au modèle 3D du camion.";
    TRUCK_BED_HEIGHT, "Hauteur du plateau", "Fixée : correspond au modèle 3D du camion (mi-hauteur de la cabine).";
    TRUCK_BED_BOTTOM, "Bas du plateau", "Fixée : correspond au modèle 3D du camion.";
    RAMP_STRIP_LEN, "Longueur des planches", "Fixée : correspond au modèle 3D des rampes.";
    RAMP_PHYS_THICK, "Épaisseur des planches (physique)", "Fixée : un peu plus que l'affichage, pour qu'aucun point de voiture ne passe au travers entre deux calculs.";
    RAMP_STRIP_X, "Écart des planches", "Fixée : centrées sous les roues des voitures, comme sur le modèle 3D.";
}
