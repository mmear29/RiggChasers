//! Ring Racers : ébauche de jeu de course multijoueur en 3D (Bevy 0.15 + UDP).
//!
//! Héberger une partie :  cargo run --release
//! Rejoindre une partie : cargo run --release -- join 192.168.1.20
//!
//! Architecture réseau (volontairement minimale) :
//! - l'hôte est aussi un joueur, il écoute sur le port UDP 34254 ;
//! - chaque client simule SA voiture et envoie sa position à l'hôte (30 Hz) ;
//! - l'hôte renvoie à tout le monde la position de tous les joueurs (30 Hz) ;
//! - les voitures distantes sont lissées (interpolation) côté affichage.
//!
//! Note : le texte du HUD est en ASCII car la police par défaut de Bevy
//! ne contient pas tous les caractères accentués.

use bevy::audio::Volume;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::io::ErrorKind;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

// ───────────────────────────── Réglages ─────────────────────────────

const PORT: u16 = 34254;
const INNER_R: f32 = 30.0; // rayon intérieur de la piste
const OUTER_R: f32 = 50.0; // rayon extérieur de la piste
const CAR_MARGIN: f32 = 1.2; // distance voiture/mur

const MAX_SPEED: f32 = 38.0; // m/s (~137 km/h)
const ACCEL: f32 = 22.0;
const BRAKE: f32 = 40.0;
const DRAG: f32 = 6.0;

const SEND_HZ: f32 = 30.0;
const TIMEOUT: Duration = Duration::from_secs(4);

// Frein à main : les roues arrière se bloquent et perdent beaucoup
// d'adhérence latérale, d'où le dérapage
const HANDBRAKE_REAR_GRIP: f32 = 0.35;

// Zones de la piste : ramassage (vert, [0, PI/2)), neutre (non peinte,
// [PI/2, PI)), utilisation (rouge, [PI, TAU))
#[allow(dead_code)]
const ZONE_PICKUP_START: f32 = 0.0;
const ZONE_PICKUP_END: f32 = FRAC_PI_2;
const ZONE_USE_START: f32 = PI;
#[allow(dead_code)]
const ZONE_USE_END: f32 = TAU;

// Booster (champignon)
const BOOST_DURATION: f32 = 2.0;
const BOOST_SPEED: f32 = 54.0;
const BOOST_ACCEL: f32 = 70.0;

// Flaque d'huile
const OIL_RADIUS: f32 = 2.4;
const OIL_MAX_SPEED: f32 = 9.0;
const OIL_LIFETIME: Duration = Duration::from_secs(20);
const ITEM_DROP_BEHIND: f32 = 3.0;

// Roquette
const ROCKET_SPEED: f32 = 85.0; // plus rapide qu'une voiture, même sous booster
const ROCKET_LIFETIME: Duration = Duration::from_secs(4);
const ROCKET_RADIUS: f32 = 2.0;
const ITEM_FIRE_AHEAD: f32 = 3.0;
const STUN_DURATION: f32 = 1.3;
/// Rayon de l'explosion : tout véhicule dedans prend les dégâts de la roquette
const BLAST_RADIUS: f32 = 3.0;
const CRATER_RADIUS: f32 = 1.8;
const CRATER_DEPTH: f32 = 0.5;
const CRATER_MAX_DEPTH: f32 = 0.8;

// Points de vie, dégâts, mort et réapparition
const MAX_HP: i32 = 100;
const ROCKET_DAMAGE: i32 = 30;
const BIG_IMPACT_DAMAGE: i32 = 10;
const SMALL_IMPACT_DAMAGE: i32 = 5;
/// Vitesse d'impact (perpendiculaire à l'obstacle, en m/s) d'un gros / petit choc
const BIG_IMPACT_SPEED: f32 = 12.0;
const SMALL_IMPACT_SPEED: f32 = 3.5;
/// Délai minimal entre deux dégâts de collision (sinon un frottement contre
/// un mur retirerait des points à chaque image)
const COLLISION_COOLDOWN: f32 = 0.5;
const RESPAWN_DELAY: f32 = 5.0; // temps immobilisé avant de réapparaître
const START_LIVES: u8 = 3;
const IMMUNITY_DURATION: f32 = 5.0;
/// Distance minimale entre les centres de deux voitures
const CAR_COLLIDE_DIST: f32 = 2.6;
/// État d'une voiture, transmis sur le réseau (4e valeur de `State`)
const STATUS_OK: f32 = 0.0;
const STATUS_IMMUNE: f32 = 1.0;
const STATUS_DEAD: f32 = 2.0;

// Relief de la piste : une bosse à la fin de la zone verte, un creux au
// milieu de la zone rouge. Les deux prennent toute la largeur de la piste
// (la hauteur ne dépend que de l'angle, pas du rayon).
const BUMP_CENTER: f32 = FRAC_PI_2; // fin de la zone verte
const BUMP_WIDTH: f32 = 0.30; // ~17° d'arc : un peu plus raide
const BUMP_HEIGHT: f32 = 2.3;
const DIP_CENTER: f32 = 1.5 * PI; // milieu de la zone rouge ([PI, TAU))
const DIP_WIDTH: f32 = 0.55; // ~31° d'arc
const DIP_DEPTH: f32 = 1.9;

// ── Physique 3D de la voiture : un corps rigide (masse 1) ──
// Il a une position, une rotation complète (quaternion), une vitesse et une
// vitesse de rotation. Les forces viennent de la gravité, des 4 roues
// (ressort de suspension + adhérence des pneus) et de la caisse elle-même
// quand elle touche le sol (sur le toit, sur le flanc...). Rien n'est
// "scripté" : sauts, tonneaux et retournements en découlent.
/// Gravité forte (≈ 2,6 fois la vraie) : les véhicules paraissent plus
/// lourds, décollent moins haut et retombent plus vite
const GRAVITY: f32 = 26.0;
/// Appui vers le sol proportionnel au carré de la vitesse, tant que la
/// voiture est sur ses roues (comme l'aileron d'une voiture de course) :
/// elle colle mieux à la route sur les bosses et dans les creux
const DOWNFORCE: f32 = 0.02;
/// Gravité supplémentaire tant qu'aucune roue ne touche le sol : la
/// voiture retombe nettement plus vite après un saut
const AIR_EXTRA_GRAVITY: f32 = 20.0;
/// Vitesse verticale maximale (m/s) au moment où la voiture quitte le sol :
/// en montant la bosse à pleine vitesse, la voiture prend sinon une vitesse
/// verticale énorme (≈ 20 m/s) et s'envole à une dizaine de mètres
const MAX_TAKEOFF_VY: f32 = 6.0;
/// Vitesse de bascule avant/arrière (tangage, rad/s) maximale au décollage :
/// sur le sommet de la bosse, les roues avant quittent le sol avant les
/// roues arrière, qui poussent encore et font plonger le nez
const MAX_TAKEOFF_PITCH_RATE: f32 = 0.8;
/// En l'air, rappel du tangage vers l'horizontale et amortissement : la
/// voiture arrive à plat au lieu de piquer du nez et de passer par-dessus
/// son avant. Le roulis reste libre (les tonneaux restent possibles).
const AIR_PITCH_LEVEL: f32 = 5.0;
const AIR_PITCH_DAMP: f32 = 1.5;
const PHYS_SUBSTEPS: usize = 12; // petits pas de calcul par image (stabilité, et rien ne passe à travers à haute vitesse)
/// Hauteur du centre de gravité au-dessus du bas des roues (bas : plus stable)
const COM_Y: f32 = 0.55;
/// Inertie (masse 1) autour des axes x (tangage), y (lacet), z (roulis)
const INERTIA: Vec3 = Vec3::new(1.4, 1.6, 0.45);
const ANG_DAMP: f32 = 0.4; // léger frein sur les rotations
// Suspension, par roue
// (raideur augmentée avec la gravité, pour garder le même affaissement au repos)
const WHEEL_K: f32 = 87.0;
const WHEEL_C: f32 = 7.5;
const WHEEL_BUMP_STOP: f32 = 0.4; // compression au-delà de laquelle la butée durcit tout
const WHEEL_MAX_STEP: f32 = 0.75; // marche trop haute pour une roue : c'est un mur
// Pneus : adhérence latérale (volontairement "arcade", bien plus forte que
// la réalité, pour tourner aussi vivement qu'avant), adhérence longitudinale,
// raideur latérale
const MU_LAT_BASE: f32 = 2.4;
const MU_LAT_PER_SPEED: f32 = 0.0;
const MU_LONG: f32 = 1.7;
const TIRE_LAT_STIFF: f32 = 20.0;
/// Les forces latérales des pneus sont appliquées plus haut que le sol, vers
/// le centre de gravité (0 = au sol, 1 = au centre de gravité). Plus c'est
/// haut, moins les virages font basculer la voiture.
const LAT_FORCE_RAISE: f32 = 0.7;
/// Aide au braquage : vitesse de rotation visée (rad/s) à pleine direction,
/// et force avec laquelle on la rejoint quand les roues touchent le sol
const STEER_RATE: f32 = 2.2;
const YAW_ASSIST: f32 = 5.0;
/// Rappel vers l'horizontale (et amortissement du roulis/tangage) tant que
/// la voiture est sur ses roues : évite qu'elle se couche dans les virages.
/// Une fois en l'air ou sur le flanc, plus aucune aide : elle peut rouler.
const UPRIGHT_K: f32 = 6.0;
const UPRIGHT_DAMP: f32 = 2.0;
/// Choc violent contre un mur, une voiture, le camion : au-delà de cette
/// vitesse d'impact, la voiture est déséquilibrée et peut partir en tonneau.
const TRIP_SPEED: f32 = 16.0;
// Caisse au contact du sol
const BODY_K: f32 = 450.0;
const BODY_C: f32 = 16.0;
const BODY_MU: f32 = 0.4; // moins d'accroche du pare-chocs : moins de "soleils" à l'atterrissage
/// Temps sans aucune roue au sol (en touchant le sol avec la caisse) au-delà
/// duquel la voiture est considérée comme retournée
const FLIP_DELAY: f32 = 0.6;
const FLIP_IMMUNITY: f32 = 3.0;

// Suspension visuelle par roue : chaque roue de la voiture du joueur local
// échantillonne le relief à SA propre position (et pas seulement au centre
// de la voiture) et la suit avec son propre petit ressort amorti - c'est
// purement visuel, la physique de la voiture reste gérée par le ressort
// unique du châssis vu plus haut.
const WHEEL_RADIUS: f32 = 0.55; // la voiture est plus haute sur roues qu'avant (0.4 -> 0.55)
const WHEEL_SPRING_K: f32 = 520.0; // plus raide : roues plus "fermes"
const WHEEL_SPRING_DAMP: f32 = 32.0;
/// Garde au sol voulue entre le bas de caisse et la route, voiture à l'arrêt.
const CAR_CLEARANCE: f32 = 0.4; // environ le double d'avant
// Camion : grosses roues avec leur propre suspension
const TRUCK_WHEEL_R: f32 = 0.6; // rayon des roues du modèle voxel
const TRUCK_WHEEL_K: f32 = 300.0;
const TRUCK_WHEEL_DAMP: f32 = 26.0;
const TRUCK_WHEEL_TRAVEL: f32 = 0.4;
const WHEEL_TRAVEL_MIN: f32 = -0.45;
const WHEEL_TRAVEL_MAX: f32 = 0.2;

// Traces de pneus : à l'atterrissage d'un saut, et en continu pendant un dérapage
const SKID_INTERVAL: f32 = 0.06; // temps entre deux traces pendant un dérapage prolongé
const SKID_LIFETIME: Duration = Duration::from_secs(10);
/// Vitesses (m/s) au-delà desquelles les pneus laissent des traces : frein à
/// main, frein normal, et glissade latérale (dérapage)
const SKID_HANDBRAKE_SPEED: f32 = 9.0;
const SKID_BRAKE_SPEED: f32 = 16.0;
const SKID_SLIP_SPEED: f32 = 8.0;

/// Ramène un angle quelconque dans [0, TAU).
fn normalize_angle(a: f32) -> f32 {
    let a = a % TAU;
    if a < 0.0 {
        a + TAU
    } else {
        a
    }
}

/// Bosse lisse (profil en cosinus) centrée sur `center`, de largeur angulaire
/// `width` et de hauteur `height` (négative pour un creux).
fn smooth_bump(angle: f32, center: f32, width: f32, height: f32) -> f32 {
    let mut d = angle - center;
    d = (d + PI).rem_euclid(TAU) - PI; // ramène d dans [-PI, PI]
    if d.abs() >= width / 2.0 {
        return 0.0;
    }
    let t = d / (width / 2.0);
    height * 0.5 * (1.0 + (t * PI).cos())
}

/// Hauteur du sol de la piste à un angle donné.
fn track_height(angle: f32) -> f32 {
    let a = normalize_angle(angle);
    smooth_bump(a, BUMP_CENTER, BUMP_WIDTH, BUMP_HEIGHT)
        - smooth_bump(a, DIP_CENTER, DIP_WIDTH, DIP_DEPTH)
}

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

const TERRAIN_NA: usize = 960; // points autour de l'anneau (≈ 26 cm au rayon moyen)
const TERRAIN_NR: usize = 81; // points en travers de la piste (25 cm)
const TERRAIN_CHUNK: usize = 40; // colonnes par morceau de maillage
const TERRAIN_CHUNKS: usize = TERRAIN_NA / TERRAIN_CHUNK;
// Ornières : profondeur creusée par mètre parcouru, bonus quand ça glisse
// (dérapage), rayon d'action d'un pneu, profondeur max sous le sol d'origine.
const RUT_PER_METER: f32 = 0.045;
const RUT_SLIP_BONUS: f32 = 0.12;
const RUT_RADIUS: f32 = 0.32;
const RUT_MAX_DEPTH: f32 = 0.09;
const RUT_WEAR: f32 = 8.0; // vitesse à laquelle le sol "salit" (couleur boue)

fn terrain_radius(ir: usize) -> f32 {
    INNER_R + (OUTER_R - INNER_R) * ir as f32 / (TERRAIN_NR - 1) as f32
}

/// Petites irrégularités de la piste : quelques ondulations douces et des
/// bosses/creux isolés "par ci par là". Elles s'annulent près des bords
/// pour rester raccord avec les murs.
fn irregularity(a: f32, r: f32) -> f32 {
    let e = ((r - INNER_R).min(OUTER_R - r) / 1.5).clamp(0.0, 1.0);
    let edge = e * e * (3.0 - 2.0 * e);
    let mut h = 0.06 * (7.0 * a + 1.3).sin() * (0.9 * r).sin()
        + 0.045 * (23.0 * a + 0.4 * r).sin()
        + 0.025 * (41.0 * a - 1.7 * r + 2.0).sin();
    // (angle, rayon, hauteur, taille) : bosses (+) et nids-de-poule (-)
    const LUMPS: [(f32, f32, f32, f32); 7] = [
        (0.35, 36.0, 0.22, 1.8),
        (1.15, 44.0, -0.18, 2.2),
        (2.30, 41.0, 0.25, 1.6),
        (2.95, 34.5, 0.18, 2.0),
        (3.70, 46.0, 0.20, 1.7),
        (5.20, 38.0, -0.20, 2.4),
        (5.90, 43.0, 0.20, 1.8),
    ];
    let p = Vec2::new(r * a.cos(), r * a.sin());
    for (la, lr, lh, ls) in LUMPS {
        let q = Vec2::new(lr * la.cos(), lr * la.sin());
        h += lh * (-p.distance_squared(q) / (ls * ls)).exp();
    }
    h * edge
}

struct Terrain {
    heights: Vec<f32>,
    original: Vec<f32>,
    /// Usure du sol, 0..1 : sert à le teinter couleur boue là où on a roulé
    wear: Vec<f32>,
    /// Morceaux de maillage à reconstruire
    dirty: Vec<bool>,
}

impl Terrain {
    fn new() -> Self {
        let mut heights = Vec::with_capacity(TERRAIN_NA * TERRAIN_NR);
        for ia in 0..TERRAIN_NA {
            let a = ia as f32 * TAU / TERRAIN_NA as f32;
            for ir in 0..TERRAIN_NR {
                heights.push(track_height(a) + irregularity(a, terrain_radius(ir)));
            }
        }
        Terrain {
            original: heights.clone(),
            wear: vec![0.0; heights.len()],
            heights,
            dirty: vec![false; TERRAIN_CHUNKS],
        }
    }

    fn idx(ia: usize, ir: usize) -> usize {
        (ia % TERRAIN_NA) * TERRAIN_NR + ir
    }

    /// Hauteur du sol en (x, z), interpolée entre les 4 points voisins.
    /// Hors de la piste, on prolonge la valeur du bord.
    /// Usure du sol (0..1) au point de la grille le plus proche de (x, z)
    fn wear_at(&self, x: f32, z: f32) -> f32 {
        let r = (x * x + z * z).sqrt();
        let a = normalize_angle(z.atan2(x));
        let ia = ((a / TAU * TERRAIN_NA as f32).round() as usize) % TERRAIN_NA;
        let fr = ((r - INNER_R) / (OUTER_R - INNER_R) * (TERRAIN_NR - 1) as f32)
            .round()
            .clamp(0.0, (TERRAIN_NR - 1) as f32);
        self.wear[Self::idx(ia, fr as usize)]
    }

    fn height(&self, x: f32, z: f32) -> f32 {
        let r = (x * x + z * z).sqrt();
        let a = normalize_angle(z.atan2(x));
        let fa = a / TAU * TERRAIN_NA as f32;
        let ia0 = (fa.floor() as usize) % TERRAIN_NA;
        let ia1 = (ia0 + 1) % TERRAIN_NA;
        let ta = (fa - fa.floor()).clamp(0.0, 1.0);
        let fr = ((r - INNER_R) / (OUTER_R - INNER_R) * (TERRAIN_NR - 1) as f32)
            .clamp(0.0, (TERRAIN_NR - 1) as f32);
        let ir0 = (fr.floor() as usize).min(TERRAIN_NR - 2);
        let tr = (fr - ir0 as f32).clamp(0.0, 1.0);
        let h = |ia: usize, ir: usize| self.heights[Self::idx(ia, ir)];
        let h0 = h(ia0, ir0) * (1.0 - ta) + h(ia1, ir0) * ta;
        let h1 = h(ia0, ir0 + 1) * (1.0 - ta) + h(ia1, ir0 + 1) * ta;
        h0 * (1.0 - tr) + h1 * tr
    }

    /// Position monde d'un point de la grille. `ia` peut dépasser NA (on
    /// garde alors l'angle "déroulé", utile pour fermer l'anneau proprement).
    fn point(&self, ia: usize, ir: usize) -> Vec3 {
        let a = ia as f32 * TAU / TERRAIN_NA as f32;
        let r = terrain_radius(ir);
        Vec3::new(r * a.cos(), self.heights[Self::idx(ia, ir)], r * a.sin())
    }

    /// Normale calculée sur la grille entière (et pas par morceau) : pas de
    /// cassure d'éclairage à la jonction entre deux morceaux.
    fn normal(&self, ia: usize, ir: usize) -> Vec3 {
        let t_a = self.point(ia + 1, ir) - self.point(ia + TERRAIN_NA - 1, ir);
        let t_r = self.point(ia, (ir + 1).min(TERRAIN_NR - 1)) - self.point(ia, ir.saturating_sub(1));
        // (sens de l'angle) × (sens du rayon) pointe vers le haut
        t_a.cross(t_r).try_normalize().unwrap_or(Vec3::Y)
    }

    /// Couleur d'un point : zone (verte / grise / rouge), ligne de départ
    /// blanche, légères variations, et teinte boue là où le sol est usé.
    fn color(&self, ia: usize, ir: usize) -> [f32; 4] {
        let a = (ia % TERRAIN_NA) as f32 * TAU / TERRAIN_NA as f32;
        let r = terrain_radius(ir);
        let signed_a = (a + PI).rem_euclid(TAU) - PI;
        let base = if (signed_a * r).abs() < 0.5 {
            Color::srgb(0.92, 0.92, 0.92)
        } else {
            match zone_at(a) {
                Zone::Pickup => Color::srgb(0.15, 0.75, 0.25),
                Zone::Neutral => Color::srgb(0.22, 0.22, 0.25),
                Zone::Use => Color::srgb(0.55, 0.13, 0.13),
            }
        };
        let c = base.to_linear();
        let mud = Color::srgb(0.20, 0.13, 0.07).to_linear();
        let tint = 0.94 + 0.06 * ((31.0 * a).sin() * (1.3 * r).cos());
        let w = (self.wear[Self::idx(ia, ir)] * 0.8).min(0.8);
        let mix = |x: f32, m: f32| (x * tint) * (1.0 - w) + m * w;
        [mix(c.red, mud.red), mix(c.green, mud.green), mix(c.blue, mud.blue), 1.0]
    }

    /// Creuse le sol autour de (x, z) : profondeur max `amount` au centre,
    /// décroissant jusqu'à RUT_RADIUS, sans jamais descendre plus de
    /// RUT_MAX_DEPTH sous le sol d'origine.
    fn carve(&mut self, x: f32, z: f32, amount: f32) {
        if amount > 0.0 {
            self.dig(x, z, RUT_RADIUS, amount, RUT_MAX_DEPTH, amount * RUT_WEAR, 0.0);
        }
    }

    /// Cratère d'explosion : une cuvette profonde, un petit bourrelet de
    /// terre tout autour, et un sol noirci/boueux.
    fn crater(&mut self, x: f32, z: f32) {
        self.dig(x, z, CRATER_RADIUS, CRATER_DEPTH, CRATER_MAX_DEPTH, 1.0, 0.12);
    }

    /// Creuse une cuvette de rayon `radius` et de profondeur `depth` au
    /// centre (sans descendre à plus de `max_depth` sous le sol d'origine),
    /// salit le sol de `wear`, et remonte un bourrelet de hauteur `rim`
    /// juste autour (0 = pas de bourrelet).
    fn dig(&mut self, x: f32, z: f32, radius: f32, depth: f32, max_depth: f32, wear: f32, rim: f32) {
        let r = (x * x + z * z).sqrt();
        if r < INNER_R - radius || r > OUTER_R + radius {
            return;
        }
        let outer = if rim > 0.0 { radius * 1.4 } else { radius };
        let a = normalize_angle(z.atan2(x));
        let step_a = TAU / TERRAIN_NA as f32;
        let dr = (OUTER_R - INNER_R) / (TERRAIN_NR - 1) as f32;
        let ca = (a / step_a).round() as i64;
        let cr = ((r - INNER_R) / dr).round() as i64;
        let na = (outer / (r.max(INNER_R) * step_a)).ceil() as i64 + 1;
        let nr = (outer / dr).ceil() as i64 + 1;
        for da in -na..=na {
            for di in -nr..=nr {
                let ir = cr + di;
                if ir < 0 || ir >= TERRAIN_NR as i64 {
                    continue;
                }
                let ir = ir as usize;
                let ia = (ca + da).rem_euclid(TERRAIN_NA as i64) as usize;
                let va = ia as f32 * step_a;
                let vr = terrain_radius(ir);
                let d = Vec2::new(vr * va.cos() - x, vr * va.sin() - z).length();
                if d >= outer {
                    continue;
                }
                let k = Self::idx(ia, ir);
                if d < radius {
                    // cuvette arrondie : profonde au centre, nulle au bord
                    let t = d / radius;
                    let w = 1.0 - t * t;
                    let floor = self.original[k] - max_depth;
                    self.heights[k] = (self.heights[k] - depth * w).max(floor);
                    self.wear[k] = (self.wear[k] + wear * w).min(1.0);
                } else {
                    // bourrelet : bosse en cloche entre radius et outer
                    let t = (d - radius) / (outer - radius);
                    self.heights[k] += rim * (t * PI).sin();
                    self.wear[k] = (self.wear[k] + wear * 0.4 * (1.0 - t)).min(1.0);
                }
                // Ce point appartient à son morceau, et influe sur les normales
                // des voisins : on marque aussi les morceaux adjacents.
                let c = ia / TERRAIN_CHUNK;
                self.dirty[c] = true;
                self.dirty[(c + 1) % TERRAIN_CHUNKS] = true;
                self.dirty[(c + TERRAIN_CHUNKS - 1) % TERRAIN_CHUNKS] = true;
            }
        }
    }
}

/// Construit le maillage d'un morceau de piste à partir de la grille.
fn build_chunk_mesh(t: &Terrain, chunk: usize) -> Mesh {
    let i0 = chunk * TERRAIN_CHUNK;
    let cols = TERRAIN_CHUNK + 1; // +1 : la dernière colonne rejoint le morceau suivant
    let n = cols * TERRAIN_NR;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n);
    for ci in 0..cols {
        let ia = i0 + ci;
        for ir in 0..TERRAIN_NR {
            positions.push(t.point(ia, ir).to_array());
            normals.push(t.normal(ia, ir).to_array());
            colors.push(t.color(ia, ir));
        }
    }
    let mut indices: Vec<u32> = Vec::with_capacity(TERRAIN_CHUNK * (TERRAIN_NR - 1) * 6);
    for ci in 0..TERRAIN_CHUNK {
        for ir in 0..TERRAIN_NR - 1 {
            let v00 = (ci * TERRAIN_NR + ir) as u32;
            let v01 = v00 + 1; // rayon + 1
            let v10 = v00 + TERRAIN_NR as u32; // angle + 1
            let v11 = v10 + 1;
            // Ordre choisi pour que la face visible regarde vers le haut
            indices.extend_from_slice(&[v00, v10, v01, v10, v11, v01]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// Un morceau de maillage de la piste (son numéro).
#[derive(Component)]
struct TerrainChunk(usize);

/// Reconstruit les morceaux de piste modifiés depuis la dernière frame.
/// (Au plus ~12 fois par seconde : largement assez pour voir les ornières
/// se former, et ça évite de tout reconstruire à chaque image.)
fn update_terrain_meshes(
    time: Res<Time>,
    mut since_last: Local<f32>,
    mut ground: ResMut<Ground>,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Query<(&TerrainChunk, &Mesh3d)>,
) {
    *since_last += time.delta_secs();
    if *since_last < 0.08 || !ground.terrain.dirty.iter().any(|d| *d) {
        return;
    }
    *since_last = 0.0;
    for (chunk, mesh3d) in &q {
        if ground.terrain.dirty[chunk.0] {
            if let Some(mesh) = meshes.get_mut(&mesh3d.0) {
                *mesh = build_chunk_mesh(&ground.terrain, chunk.0);
            }
        }
    }
    for d in ground.terrain.dirty.iter_mut() {
        *d = false;
    }
}

/// Mémorise la position précédente d'un véhicule, pour creuser des ornières
/// le long de son trajet (voitures locale ET distantes : chaque client
/// creuse sous toutes les voitures qu'il voit, sans rien envoyer au réseau).
#[derive(Component)]
struct RutTracker {
    last: Vec3,
}

/// Creuse des ornières sous les 4 roues de chaque voiture posée au sol.
/// Plus la voiture glisse de côté (dérapage), plus ça creuse et salit.
fn carve_ruts(mut ground: ResMut<Ground>, mut cars: Query<(&Transform, &mut RutTracker)>) {
    for (tf, mut tracker) in &mut cars {
        let pos = tf.translation;
        let delta = Vec2::new(pos.x - tracker.last.x, pos.z - tracker.last.z);
        tracker.last = pos;
        let dist = delta.length();
        if dist < 1e-4 || dist > 3.0 {
            continue; // immobile, ou téléportée (replacement sur la grille)
        }
        let terrain_h = ground.terrain.height(pos.x, pos.z);
        if pos.y - terrain_h > 0.3 {
            continue; // en l'air
        }

        let fwd3 = tf.rotation * Vec3::NEG_Z;
        let fwd = Vec2::new(fwd3.x, fwd3.z).normalize_or_zero();
        let right = Vec2::new(-fwd.y, fwd.x);
        let slip = 1.0 - (delta / dist).dot(fwd).abs();
        let amount = dist * (RUT_PER_METER + RUT_SLIP_BONUS * slip);
        for (wx, wz) in CAR_WHEELS {
            // z local négatif = avant de la voiture
            let p = Vec2::new(pos.x, pos.z) + right * wx - fwd * wz;
            // Roue posée sur le camion (plateau, rampe) : on ne creuse pas dessous
            if ground_height_at(&ground, p.x, p.y) > ground.terrain.height(p.x, p.y) + 0.05 {
                continue;
            }
            ground.terrain.carve(p.x, p.y, amount);
        }
    }
}

// ───────────────────────── Obstacles (système générique) ─────────────────────────
//
// Un `Obstacle` est une plateforme orientée, posée quelque part sur la piste :
// une bande de largeur `half_width*2`, le long d'un axe `forward` partant
// d'un point `anchor`. Le long de cet axe (coordonnée `u`), une suite de
// `segments` décrit le profil de hauteur (sol -> rampe -> plateau...) et si
// le segment est "solide" (bloque comme un mur) ou "franchissable" (on peut
// rouler dessus, comme une rampe ou un plateau). C'est volontairement générique
// pour accueillir d'autres obstacles plus tard sans retoucher cette logique.

struct ObstacleSegment {
    u_start: f32,
    u_end: f32,
    /// Étendue latérale du segment (v), dans [-half_width, half_width] :
    /// permet des segments étroits, comme les deux rampes du camion.
    v_min: f32,
    v_max: f32,
    h_start: f32,
    h_end: f32, // hauteur interpolée linéairement entre les deux bouts
    solid: bool,
}

struct Obstacle {
    anchor: Vec2,
    yaw: f32,
    half_width: f32,
    segments: Vec<ObstacleSegment>,
    /// Vitesse angulaire de l'obstacle, s'il tourne en continu autour du
    /// centre de la piste (0 s'il est immobile). On en déduit la vitesse
    /// EXACTE en tout point de l'obstacle (pas seulement à son pivot) via
    /// v(x,z) = angular_velocity * (-z, x) : un point éloigné du pivot (par
    /// exemple l'avant du plateau) ne va pas tout à fait dans la même
    /// direction que le pivot lui-même, et utiliser une seule vitesse pour
    /// tout l'obstacle provoquait une lente glissade lors de nos premiers
    /// essais.
    angular_velocity: f32,
    /// Hauteur absolue (monde) de l'obstacle à u = 0, et sa pente le long de
    /// u : un obstacle peut ainsi être incliné (le camion qui chevauche une
    /// bosse). La hauteur de chaque segment s'ajoute à cette ligne de base.
    base_y: f32,
    slope: f32,
    /// Vitesse verticale de la ligne de base (m/s) et vitesse de variation de
    /// la pente : le plateau du camion monte et descend sur les bosses, et ce
    /// mouvement doit compter dans les contacts (sinon il "lance" la voiture)
    base_vy: f32,
    slope_rate: f32,
}

impl Obstacle {
    /// Vitesse verticale du dessus de l'obstacle en (x, z)
    fn vertical_velocity_at(&self, x: f32, z: f32) -> f32 {
        let (u, _) = self.local(x, z);
        self.base_vy + self.slope_rate * u
    }
    fn forward(&self) -> Vec2 {
        Vec2::new(-self.yaw.sin(), -self.yaw.cos())
    }
    fn right(&self) -> Vec2 {
        let f = self.forward();
        Vec2::new(-f.y, f.x)
    }
    /// Convertit une position monde (x, z) en coordonnées locales (u, v) de l'obstacle.
    fn local(&self, x: f32, z: f32) -> (f32, f32) {
        let d = Vec2::new(x, z) - self.anchor;
        (d.dot(self.forward()), d.dot(self.right()))
    }
    /// Longueur totale de l'obstacle le long de u
    fn length(&self) -> f32 {
        self.segments.last().map_or(0.0, |s| s.u_end)
    }
    /// Hauteur ABSOLUE du dessus de l'obstacle en (x, z), ou None si ce point
    /// est hors de son emprise.
    fn top_at(&self, x: f32, z: f32) -> Option<f32> {
        let (u, v) = self.local(x, z);
        if v.abs() > self.half_width {
            return None;
        }
        // Plusieurs segments peuvent se chevaucher (deux rampes côte à côte) :
        // on garde le plus haut à cet endroit.
        let mut best: Option<f32> = None;
        for seg in &self.segments {
            if u >= seg.u_start && u <= seg.u_end && v >= seg.v_min && v <= seg.v_max {
                let span = (seg.u_end - seg.u_start).max(0.001);
                let t = ((u - seg.u_start) / span).clamp(0.0, 1.0);
                let h = seg.h_start + (seg.h_end - seg.h_start) * t;
                let top = self.base_y + self.slope * u + h;
                best = Some(best.map_or(top, |b: f32| b.max(top)));
            }
        }
        best
    }
}

/// Tout ce qui fait le sol : le terrain déformable de la piste + les
/// obstacles posés dessus (le camion...).
#[derive(Resource)]
struct Ground {
    obstacles: Vec<Obstacle>,
    terrain: Terrain,
}

/// Hauteur du sol à une position donnée, piste ET obstacles compris. C'est la
/// fonction à utiliser partout à la place de `track_height` seule, pour que
/// la suspension des voitures réagisse aussi à ce qui est posé sur la piste.
fn ground_height_at(ground: &Ground, x: f32, z: f32) -> f32 {
    ground_support_at(ground, x, z).0
}

/// Comme `ground_height_at`, mais renvoie en plus la vitesse de l'obstacle
/// qui porte le sol à cet endroit (ZERO si c'est juste la piste, immobile).
/// Sert à faire avancer avec lui tout ce qui est posé dessus (ex. une
/// voiture arrêtée sur le plateau d'un camion en mouvement).
/// Le 3e élément est la vitesse de rotation (rad/s) de cet obstacle autour
/// du centre de la piste : un objet posé dessus doit aussi tourner avec lui.
fn ground_support_at(ground: &Ground, x: f32, z: f32) -> (f32, Vec2, f32) {
    let mut best_h = ground.terrain.height(x, z);
    let mut best_vel = Vec2::ZERO;
    let mut best_ang = 0.0_f32;
    for obs in &ground.obstacles {
        if let Some(top) = obs.top_at(x, z) {
            if top > best_h {
                best_h = top;
                // Vitesse réelle au point (x, z) précis, pas seulement au pivot.
                best_vel = Vec2::new(-z, x) * obs.angular_velocity;
                best_ang = obs.angular_velocity;
            }
        }
    }
    (best_h, best_vel, best_ang)
}

/// Positions (x, z locaux) des 4 roues d'une voiture : avant-gauche,
/// avant-droite, arrière-gauche, arrière-droite (z local négatif = avant).
const CAR_WHEELS: [(f32, f32); 4] = [(-0.95, -1.2), (0.95, -1.2), (-0.95, 1.2), (0.95, 1.2)];

/// Hauteur de marche maximale qu'une voiture peut escalader d'un coup
const MAX_STEP: f32 = 0.4;
/// Demi-largeur d'une voiture (pour que la caisse ne rentre pas dans le flanc)
const CAR_HALF_WIDTH: f32 = 0.9;

/// Flancs des obstacles : une voiture qui n'est PAS déjà dessus ne peut pas
/// y monter par le côté si le bord est plus haut qu'une petite marche
/// (MAX_STEP) au-dessus d'elle. Elle doit passer par la rampe, à l'arrière.
/// Une voiture déjà dessus peut en revanche redescendre par le côté.
/// Renvoie la normale (vers l'extérieur) du flanc touché, s'il y en a un.
fn block_side_entry(ground: &Ground, old: Vec2, new: &mut Vec2, ref_y: f32) -> Option<Vec2> {
    let mut normal = None;
    for obs in &ground.obstacles {
        let len = obs.length();
        let (u0, v0) = obs.local(old.x, old.y);
        // Déjà sur l'obstacle (son centre est dans l'emprise) : libre de bouger
        if v0.abs() <= obs.half_width && (0.0..=len).contains(&u0) {
            continue;
        }
        let (u1, v1) = obs.local(new.x, new.y);
        let reach = obs.half_width + CAR_HALF_WIDTH;
        if v1.abs() >= reach || !(0.0..=len).contains(&u1) {
            continue; // pas contre le flanc
        }
        let side = if v0.abs() > 1e-4 { v0.signum() } else { v1.signum() };
        // Hauteur du bord du flanc à cet endroit (bas de la rampe = faible :
        // on peut y grimper de biais ; plateau = trop haut)
        // (on sonde un peu vers l'intérieur : les segments étroits, comme les
        // rampes du camion, ne touchent pas forcément le bord extérieur)
        let mut edge_top: Option<f32> = None;
        for frac in [0.99_f32, 0.9, 0.8, 0.7] {
            let edge = obs.anchor + obs.forward() * u1 + obs.right() * (side * obs.half_width * frac);
            if let Some(t) = obs.top_at(edge.x, edge.y) {
                edge_top = Some(edge_top.map_or(t, |b: f32| b.max(t)));
            }
        }
        let Some(top) = edge_top else { continue };
        if top <= ref_y + MAX_STEP {
            continue;
        }
        *new = obs.anchor + obs.forward() * u1 + obs.right() * (side * reach);
        normal = Some(obs.right() * side);
    }
    normal
}

/// Vitesse verticale du sol en (x, z) : celle du dessus de l'obstacle qui
/// porte ce point (plateau du camion qui monte ou descend), 0 sur la piste
fn ground_vertical_velocity(ground: &Ground, x: f32, z: f32) -> f32 {
    let terrain = ground.terrain.height(x, z);
    let mut best = (terrain, 0.0);
    for obs in &ground.obstacles {
        if let Some(top) = obs.top_at(x, z) {
            if top > best.0 {
                best = (top, obs.vertical_velocity_at(x, z));
            }
        }
    }
    best.1
}

/// Contact d'un point (de la caisse ou d'une roue) avec les obstacles vus
/// comme de vrais blocs : si le point est DANS un segment (sous son dessus),
/// renvoie de combien il est sous le dessus, et la poussée horizontale (à
/// plat) qui le ferait sortir par le côté le plus proche de ce segment.
/// L'appelant choisit la sortie la plus courte : par le dessus (le point est
/// posé dessus) ou par le côté (il est entré dans la paroi). Sans ça, un
/// obstacle n'était qu'un "sol" vu de dessus, et la caisse pouvait traverser
/// le plateau ou la cabine du camion par le côté.
fn obstacle_box_contact(ground: &Ground, p: Vec3) -> Option<(f32, Vec2)> {
    let mut best: Option<(f32, Vec2)> = None;
    for obs in &ground.obstacles {
        let (u, v) = obs.local(p.x, p.z);
        if v.abs() > obs.half_width {
            continue;
        }
        for seg in &obs.segments {
            if u < seg.u_start || u > seg.u_end || v < seg.v_min || v > seg.v_max {
                continue;
            }
            let span = (seg.u_end - seg.u_start).max(0.001);
            let t = ((u - seg.u_start) / span).clamp(0.0, 1.0);
            let top = obs.base_y + obs.slope * u + seg.h_start + (seg.h_end - seg.h_start) * t;
            let depth = top - p.y;
            if depth <= 0.0 {
                continue;
            }
            let candidates = [
                (seg.v_max - v, obs.right()),
                (v - seg.v_min, -obs.right()),
                (u - seg.u_start, -obs.forward()),
                (seg.u_end - u, obs.forward()),
            ];
            let (d, dir) = candidates
                .into_iter()
                .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap();
            let push = dir * d.max(0.0);
            // le segment le plus haut à cet endroit l'emporte
            if best.map_or(true, |(bd, _)| depth > bd) {
                best = Some((depth, push));
            }
        }
    }
    best
}

/// Repousse `pos` hors de toute portion "solide" d'un obstacle (comme la
/// cabine du camion), avec une petite marge, et renvoie si ça a eu lieu.
fn resolve_obstacle_collisions(ground: &Ground, pos: &mut Vec2) -> bool {
    let mut hit = false;
    for obs in &ground.obstacles {
        for seg in &obs.segments {
            if !seg.solid {
                continue;
            }
            let (u, v) = obs.local(pos.x, pos.y);
            let u_lo = seg.u_start - CAR_MARGIN;
            let u_hi = seg.u_end + CAR_MARGIN;
            let v_lim = obs.half_width + CAR_MARGIN;
            if u >= u_lo && u <= u_hi && v.abs() <= v_lim {
                hit = true;
                let du_in = u - u_lo;
                let du_out = u_hi - u;
                let dv = v_lim - v.abs();
                let (new_u, new_v) = if du_in.min(du_out) < dv {
                    (if du_in < du_out { u_lo } else { u_hi }, v)
                } else {
                    (u, if v >= 0.0 { v_lim } else { -v_lim })
                };
                *pos = obs.anchor + obs.forward() * new_u + obs.right() * new_v;
            }
        }
    }
    hit
}

// ───────────────────────── Camion-PNJ avec rampe ─────────────────────────
// Il suit en continu le centre de la piste (rayon moyen), à vitesse
// constante : sa position tourne donc avec le temps, d'où le composant
// `Truck` (son angle courant) et le système `update_truck` plus bas, qui
// avancent cet angle et replacent à la fois le maillage ET l'entrée
// correspondante dans `Obstacles` (utilisée pour la physique).
const TRUCK_RADIUS: f32 = (INNER_R + OUTER_R) / 2.0; // suit le centre de la piste
const TRUCK_START_ANGLE: f32 = 1.9; // position de départ, peu importe laquelle
const TRUCK_SPEED: f32 = 15.0; // m/s, vitesse de croisière du PNJ
const TRUCK_RAMP_LEN: f32 = 4.0;
const TRUCK_BED_LEN: f32 = 5.0;
const TRUCK_CAB_LEN: f32 = 2.4;
const TRUCK_HALF_WIDTH: f32 = 1.5; // deux fois moins large qu'avant
const TRUCK_CAB_HEIGHT: f32 = 1.8;
const TRUCK_BED_HEIGHT: f32 = TRUCK_CAB_HEIGHT / 2.0; // le haut du plateau monte jusqu'à mi-hauteur de la cabine
const TRUCK_BED_BOTTOM: f32 = 0.24; // la base du plateau reste proche du sol, comme avant
// Les deux rampes : de simples planches, chacune articulée à l'arrière du
// plateau autour d'un axe horizontal (x local), libres de pivoter.
// Même longueur que l'ancienne rampe, et assez larges pour les pneus.
const RAMP_STRIP_LEN: f32 = 4.05; // longueur des planches du modèle voxel
const RAMP_STRIP_W: f32 = 0.75;
const RAMP_STRIP_X: f32 = 0.95; // centrées sous les roues des voitures
/// Angle de repos initial (vers le bas, par rapport au plateau)
const RAMP_REST_ANGLE: f32 = 0.22;
const RAMP_DAMP: f32 = 1.2;

#[derive(Component)]
struct Truck {
    angle: f32,
    /// Angle de chaque rampe (gauche, droite), vers le bas par rapport au
    /// plateau : mis à jour par `update_truck_ramps`, lu pour la physique.
    ramp_angles: [f32; 2],
    /// Hauteur à l'arrière (u = 0) et pente de la caisse, lissées dans le temps
    base_y: f32,
    slope: f32,
}

/// Roue du camion avec sa propre suspension (voir `update_truck_wheels`).
#[derive(Component)]
struct TruckWheel {
    /// Position locale (x, z) de la roue sur le camion
    local_xz: Vec2,
    offset: f32,
    vel: f32,
}

/// Position (u, h) du bout d'une rampe, dans le repère du camion (u le long
/// du camion, h au-dessus de sa ligne de base), pour un angle donné.
fn ramp_tip(angle: f32) -> (f32, f32) {
    (
        TRUCK_RAMP_LEN - RAMP_STRIP_LEN * angle.cos(),
        TRUCK_BED_HEIGHT - RAMP_STRIP_LEN * angle.sin(),
    )
}

fn build_truck_obstacle(angle: f32, base_y: f32, slope: f32, ramp_angles: [f32; 2]) -> Obstacle {
    let hw = TRUCK_HALF_WIDTH;
    let mut segments = Vec::new();
    // Les deux rampes étroites (gauche v<0, droite v>0), chacune avec son angle
    for (k, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let (u_tip, h_tip) = ramp_tip(ramp_angles[k]);
        let c = side * RAMP_STRIP_X;
        segments.push(ObstacleSegment {
            u_start: u_tip,
            u_end: TRUCK_RAMP_LEN,
            v_min: c - RAMP_STRIP_W / 2.0,
            v_max: c + RAMP_STRIP_W / 2.0,
            h_start: h_tip,
            h_end: TRUCK_BED_HEIGHT,
            solid: false,
        });
    }
    // Le plateau, plat, qu'on peut traverser
    segments.push(ObstacleSegment {
        u_start: TRUCK_RAMP_LEN,
        u_end: TRUCK_RAMP_LEN + TRUCK_BED_LEN,
        v_min: -hw,
        v_max: hw,
        h_start: TRUCK_BED_HEIGHT,
        h_end: TRUCK_BED_HEIGHT,
        solid: false,
    });
    // La cabine : un bloc plein, aussi haut que la vraie cabine
    segments.push(ObstacleSegment {
        u_start: TRUCK_RAMP_LEN + TRUCK_BED_LEN,
        u_end: TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN,
        v_min: -hw,
        v_max: hw,
        h_start: TRUCK_CAB_HEIGHT,
        h_end: TRUCK_CAB_HEIGHT,
        solid: true,
    });
    Obstacle {
        anchor: Vec2::new(TRUCK_RADIUS * angle.cos(), TRUCK_RADIUS * angle.sin()),
        yaw: PI - angle,
        half_width: hw,
        angular_velocity: TRUCK_SPEED / TRUCK_RADIUS,
        base_y,
        slope,
        base_vy: 0.0,
        slope_rate: 0.0,
        segments,
    }
}

/// Une des deux rampes articulées du camion (côté -1 = gauche, +1 = droite)
#[derive(Component)]
struct TruckRamp {
    index: usize,
    side: f32,
    angle: f32,
    ang_vel: f32,
}

/// Transform local d'une rampe pour un angle donné : la planche (modèle
/// voxel dont l'origine est la charnière, s'étendant vers l'arrière, dessus
/// à hauteur de la charnière) pivote autour de l'arrière du plateau.
/// rotation_x(a) envoie +Z local (vers l'arrière) sur (0, -sin a, cos a) : vers le bas.
fn ramp_transform(side: f32, angle: f32) -> Transform {
    let hinge = Vec3::new(side * RAMP_STRIP_X, TRUCK_BED_HEIGHT, -TRUCK_RAMP_LEN);
    Transform::from_translation(hinge).with_rotation(Quat::from_rotation_x(angle))
}

/// Physique propre à chaque rampe : un levier articulé qui tombe sous son
/// propre poids, et dont le bout ne peut pas s'enfoncer dans le sol. Quand
/// le camion passe une bosse, le sol soulève les rampes ; dans un creux,
/// elles retombent et se balancent un peu avant de se reposer.
fn update_truck_ramps(
    time: Res<Time>,
    ground: Res<Ground>,
    mut truck_q: Query<(Entity, &Transform, &mut Truck), Without<TruckRamp>>,
    mut ramps: Query<(&Parent, &mut Transform, &mut TruckRamp)>,
) {
    let Ok((truck_entity, truck_tf, mut truck)) = truck_q.get_single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    let pitch = truck.slope.atan(); // caisse inclinée vers le haut à l'avant = rampes plus basses
    for (parent, mut tf, mut ramp) in &mut ramps {
        if parent.get() != truck_entity {
            continue;
        }
        // Gravité : couple maximal quand la planche est horizontale dans le
        // monde, nul quand elle pend à la verticale (barre articulée à un bout).
        let world_angle = ramp.angle + pitch;
        let alpha = 1.5 * GRAVITY / RAMP_STRIP_LEN * world_angle.cos() - RAMP_DAMP * ramp.ang_vel;
        ramp.ang_vel += alpha * dt;
        ramp.angle = (ramp.angle + ramp.ang_vel * dt).clamp(-0.4, 1.45);

        // Le bout de la planche ne traverse pas le sol : s'il est dessous, on
        // cherche (par dichotomie) l'angle où il touche juste le sol.
        let side = ramp.side;
        let tip_gap = |a: f32| {
            let local = Vec3::new(
                side * RAMP_STRIP_X,
                TRUCK_BED_HEIGHT - RAMP_STRIP_LEN * a.sin(),
                -TRUCK_RAMP_LEN + RAMP_STRIP_LEN * a.cos(),
            );
            let w = truck_tf.transform_point(local);
            w.y - ground.terrain.height(w.x, w.z)
        };
        if tip_gap(ramp.angle) < 0.0 {
            let (mut lo, mut hi) = (-0.4_f32, ramp.angle);
            if tip_gap(lo) >= 0.0 {
                for _ in 0..14 {
                    let mid = (lo + hi) / 2.0;
                    if tip_gap(mid) >= 0.0 {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                ramp.angle = lo;
            } else {
                ramp.angle = lo;
            }
            if ramp.ang_vel > 0.0 {
                ramp.ang_vel *= -0.15; // petit rebond en touchant le sol
            }
        }
        *tf = ramp_transform(ramp.side, ramp.angle);
        truck.ramp_angles[ramp.index] = ramp.angle;
    }
}

/// Construit le camion bleu : rampe inclinée, plateau sur 4 roues, cabine sur
/// 2 roues et pare-brise. Tout est posé en coordonnées LOCALES, enfant d'une
/// entité parente dont `update_truck` fait tourner la position et
/// l'orientation chaque frame — donc pas besoin ici de calculer la moindre
/// direction dans le monde.
/// Le camion porte-voitures bleu modélisé en voxels dans Blender : la caisse
/// (plateau + cabine), une roue réutilisée 6 fois et une planche réutilisée 2 fois.
fn spawn_truck(commands: &mut Commands, asset_server: &AssetServer) {
    let body_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_caisse.glb"));
    let wheel_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_roue.glb"));
    let ramp_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_rampe.glb"));
    // Grosses roues, placées à l'extérieur de la caisse pour rester visibles.
    let wheel_r = TRUCK_WHEEL_R;
    let wheel_x = TRUCK_HALF_WIDTH + 0.17;
    // L'avant du camion (direction de marche) correspond aux z locaux
    // négatifs : u croissant <=> z = -u (cohérent avec le "forward" utilisé
    // partout ailleurs dans ce fichier pour une entité tournée de `yaw`).
    let cab_z = -(TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN / 2.0);
    // Le camion tourne en permanence sur un cercle de rayon TRUCK_RADIUS, vers
    // la droite (son cap diminue). Ses roues avant (cabine) gardent donc un
    // braquage constant : angle = atan(empattement / rayon), négatif = à droite.
    let rear_axle_z = -(TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.5); // milieu des 2 essieux du plateau
    let wheelbase = rear_axle_z - cab_z;
    let truck_steer = -(wheelbase / TRUCK_RADIUS).atan();

    let start_pos = Vec3::new(
        TRUCK_RADIUS * TRUCK_START_ANGLE.cos(),
        track_height(TRUCK_START_ANGLE),
        TRUCK_RADIUS * TRUCK_START_ANGLE.sin(),
    );

    commands
        .spawn((
            Transform::from_translation(start_pos)
                .with_rotation(Quat::from_rotation_y(PI - TRUCK_START_ANGLE)),
            Visibility::default(),
            SpinSpeed(TRUCK_SPEED),
            Truck {
                angle: TRUCK_START_ANGLE,
                ramp_angles: [RAMP_REST_ANGLE; 2],
                base_y: track_height(TRUCK_START_ANGLE),
                slope: 0.0,
            },
        ))
        .with_children(|p| {
            // La caisse : plateau et cabine (origine du modèle = bout arrière, au sol)
            p.spawn((SceneRoot(body_scene), Transform::default()));

            // Les deux rampes articulées (planches), une par côté
            for (index, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
                p.spawn((
                    SceneRoot(ramp_scene.clone()),
                    ramp_transform(side, RAMP_REST_ANGLE),
                    TruckRamp { index, side, angle: RAMP_REST_ANGLE, ang_vel: 0.0 },
                ));
            }

            // 4 roues sous le plateau (deux essieux) et 2 sous la cabine
            let bed_axles = [-(TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.2), -(TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.8)];
            for (dz, steer) in [(bed_axles[0], 0.0), (bed_axles[1], 0.0), (cab_z, truck_steer)] {
                for sx in [-1.0_f32, 1.0] {
                    p.spawn((
                        SceneRoot(wheel_scene.clone()),
                        Transform::from_xyz(sx * wheel_x, wheel_r, dz),
                        TruckWheel { local_xz: Vec2::new(sx * wheel_x, dz), offset: 0.0, vel: 0.0 },
                        WheelRot { fixed_steer: steer, ..WheelRot::new(Quat::IDENTITY, false, wheel_r) },
                    ));
                }
            }
        });
}

/// Suspension indépendante des roues du camion, même principe que pour la
/// voiture : chaque roue regarde le relief de la piste exactement sous elle.
/// Le camion étant un long corps rigide incliné d'un bout à l'autre, ses
/// roues du milieu "pendent" dans le creux et se compriment sur la bosse.
/// (On n'utilise que le terrain : le camion ne roule pas sur lui-même.)
fn update_truck_wheels(
    time: Res<Time>,
    ground: Res<Ground>,
    truck_q: Query<(Entity, &Transform), (With<Truck>, Without<TruckWheel>)>,
    mut wheel_q: Query<(&Parent, &mut Transform, &mut TruckWheel)>,
) {
    let Ok((truck_entity, truck_tf)) = truck_q.get_single() else { return };
    let dt = time.delta_secs().min(0.05);
    for (parent, mut tf, mut wheel) in &mut wheel_q {
        if parent.get() != truck_entity {
            continue;
        }
        // Point de contact "au repos" de la roue (bas de roue), en monde
        let contact = truck_tf.transform_point(Vec3::new(wheel.local_xz.x, 0.0, wheel.local_xz.y));
        let ground_h = ground.terrain.height(contact.x, contact.z);
        let target = (ground_h - contact.y).clamp(-TRUCK_WHEEL_TRAVEL, TRUCK_WHEEL_TRAVEL);
        let a = TRUCK_WHEEL_K * (target - wheel.offset) - TRUCK_WHEEL_DAMP * wheel.vel;
        wheel.vel += a * dt;
        wheel.offset = (wheel.offset + wheel.vel * dt).clamp(-TRUCK_WHEEL_TRAVEL, TRUCK_WHEEL_TRAVEL);
        tf.translation.y = TRUCK_WHEEL_R + wheel.offset;
    }
}

/// Fait avancer le camion le long de la piste et tient `Obstacles` à jour
/// (seule l'entrée d'indice 0 est le camion pour l'instant).
fn update_truck(time: Res<Time>, mut ground: ResMut<Ground>, mut q: Query<(&mut Transform, &mut Truck)>) {
    let Ok((mut tf, mut truck)) = q.get_single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    truck.angle = normalize_angle(truck.angle + (TRUCK_SPEED / TRUCK_RADIUS) * dt);

    // Le camion repose sur ses roues. On cherche la ligne de caisse
    // (hauteur à l'arrière + pente) qui passe par les essieux, puis on la
    // remonte juste assez pour qu'aucun point du dessous du camion (roues,
    // bout de rampe, bas du plateau, cabine) ne s'enfonce dans le sol.
    // Avant, on ne regardait que l'avant et l'arrière : au sommet de la
    // bosse, le milieu du camion passait sous le sol.
    let probe = build_truck_obstacle(truck.angle, 0.0, 0.0, truck.ramp_angles);
    let total_len = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN;
    let ground_at = |u: f32| {
        let p = probe.anchor + probe.forward() * u;
        ground.terrain.height(p.x, p.y)
    };
    let axle_a = TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.2;
    let axle_b = TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.8;
    let axle_cab = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN / 2.0;
    let rear_u = (axle_a + axle_b) / 2.0;
    let rear_h = ground_at(axle_a).max(ground_at(axle_b));
    let slope = (ground_at(axle_cab) - rear_h) / (axle_cab - rear_u);
    let mut base = rear_h - slope * rear_u;
    // Garde au sol du dessous de la caisse selon l'endroit (u) : le plateau
    // est surélevé, la cabine touche presque. Les rampes, articulées, ne
    // comptent pas : elles pivotent d'elles-mêmes au contact du sol.
    let clearance = |u: f32| {
        if u < TRUCK_RAMP_LEN + TRUCK_BED_LEN {
            TRUCK_BED_BOTTOM
        } else {
            0.0
        }
    };
    let mut lift = 0.0_f32;
    for k in 0..=((total_len / 0.5) as usize) {
        let u = (k as f32 * 0.5).min(total_len);
        if u < TRUCK_RAMP_LEN {
            continue;
        }
        lift = lift.max(ground_at(u) - clearance(u) - (base + slope * u));
    }
    for u in [axle_a, axle_b, axle_cab] {
        lift = lift.max(ground_at(u) - (base + slope * u));
    }
    base += lift;

    // Petit lissage, pour que les irrégularités ne fassent pas trembler la caisse
    let k = 1.0 - (-12.0 * dt).exp();
    let (old_base, old_slope) = (truck.base_y, truck.slope);
    truck.base_y += (base - truck.base_y) * k;
    truck.slope += (slope - truck.slope) * k;
    let (base_y, body_slope) = (truck.base_y, truck.slope);

    if let Some(obs) = ground.obstacles.get_mut(0) {
        *obs = build_truck_obstacle(truck.angle, base_y, body_slope, truck.ramp_angles);
        if dt > 0.0 {
            obs.base_vy = (base_y - old_base) / dt;
            obs.slope_rate = (body_slope - old_slope) / dt;
        }
    }

    tf.translation = Vec3::new(probe.anchor.x, base_y, probe.anchor.y);
    tf.rotation = Quat::from_rotation_y(PI - truck.angle) * Quat::from_rotation_x(body_slope.atan());
}

const TAG_HELLO: u8 = 0; // client -> hôte : "je veux jouer"
const TAG_WELCOME: u8 = 1; // hôte -> client : "tu es le joueur n°X"
const TAG_STATE: u8 = 2; // client -> hôte : mon état
const TAG_SNAPSHOT: u8 = 3; // hôte -> clients : l'état de tous les joueurs
const TAG_USE_ITEM: u8 = 4; // client -> hôte : "j'utilise mon objet"
const TAG_ITEMS: u8 = 5; // hôte -> clients : flaques d'huile + roquettes en jeu
const TAG_HIT: u8 = 6; // client -> hôte : "je viens d'être touché par cette roquette"
const TAG_BOOM: u8 = 7; // hôte -> clients : "une roquette vient d'exploser ici"

// ───────────────────────────── Réseau ─────────────────────────────

/// État d'une voiture : [x, z, angle de lacet]
/// Position (x, y, z), rotation (quaternion x, y, z, w), état
/// (STATUS_OK / STATUS_IMMUNE / STATUS_DEAD), modèle de voiture
type State = [f32; 9];

#[derive(Clone, Copy)]
enum Role {
    Host,
    Client(SocketAddr),
}

struct Peer {
    index: u8,
    last_seen: Instant,
}

/// Les trois objets ramassables dans la zone verte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ItemKind {
    Booster,
    Oil,
    Rocket,
}

/// Dans quel quart de la piste se trouve la voiture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Zone {
    /// Zone verte : on y reçoit automatiquement les trois objets
    Pickup,
    /// Pas de peinture au sol : rien à y faire
    Neutral,
    /// Zone rouge : seul endroit où l'on peut utiliser ses objets (touches 1/2/3)
    Use,
}

fn zone_at(angle: f32) -> Zone {
    if angle < ZONE_PICKUP_END {
        Zone::Pickup
    } else if angle < ZONE_USE_START {
        Zone::Neutral
    } else {
        Zone::Use
    }
}

struct OilSlick {
    id: u32,
    pos: Vec2,
    spawned: Instant,
}

struct RocketObj {
    id: u32,
    pos: Vec2,
    dir: Vec2, // utilisé uniquement par l'hôte pour simuler la trajectoire
    spawned: Instant,
}

#[derive(Resource)]
struct Net {
    socket: UdpSocket,
    role: Role,
    my_index: Option<u8>,
    my_state: State,
    /// Hôte uniquement : les clients connectés
    peers: HashMap<SocketAddr, Peer>,
    next_index: u8,
    /// Les autres joueurs (index -> dernier état reçu)
    remote: HashMap<u8, (State, Instant)>,
    send_timer: Timer,
    /// Objets en jeu sur la piste : simulés par l'hôte, répliqués aux clients
    oil: Vec<OilSlick>,
    rockets: Vec<RocketObj>,
    next_item_id: u32,
    /// Explosions à traiter localement (cratère, effet, dégâts éventuels)
    booms: Vec<Vec2>,
    /// Réseau actif : seulement en partie multijoueur (rien n'est envoyé ni
    /// reçu dans les menus ou en solo)
    enabled: bool,
    /// Rôle donné au lancement (hôte, ou client avec `join <ip>`)
    launch_role: Role,
}

impl Net {
    fn new() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let (role, bind_addr) = match args.get(1).map(String::as_str) {
            Some("join") => {
                let host = args
                    .get(2)
                    .expect("usage : cargo run --release -- join <ip-de-l-hote>");
                let target = if host.contains(':') {
                    host.clone()
                } else {
                    format!("{host}:{PORT}")
                };
                let server: SocketAddr = target.parse().expect("adresse IP invalide");
                (Role::Client(server), "0.0.0.0:0".to_string())
            }
            _ => (Role::Host, format!("0.0.0.0:{PORT}")),
        };

        let socket = UdpSocket::bind(&bind_addr).expect("impossible d'ouvrir le port UDP");
        socket.set_nonblocking(true).expect("socket non bloquante");

        Net {
            socket,
            role,
            my_index: if matches!(role, Role::Host) { Some(0) } else { None },
            my_state: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            peers: HashMap::new(),
            next_index: 1,
            remote: HashMap::new(),
            send_timer: Timer::from_seconds(1.0 / SEND_HZ, TimerMode::Repeating),
            oil: Vec::new(),
            rockets: Vec::new(),
            next_item_id: 0,
            booms: Vec::new(),
            enabled: false,
            launch_role: role,
        }
    }
}

fn write_state(out: &mut Vec<u8>, s: &State) {
    for v in s {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn read_state(b: &[u8]) -> State {
    let f = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    [f(0), f(4), f(8), f(12), f(16), f(20), f(24), f(28), f(32)]
}

/// Crée une flaque d'huile (subtype 1) ou une roquette (subtype 2). Appelée
/// par l'hôte, que la demande vienne du réseau ou de son propre joueur.
fn spawn_item(net: &mut Net, subtype: u8, pos: Vec2, dir: Vec2) {
    let id = net.next_item_id;
    net.next_item_id = net.next_item_id.wrapping_add(1);
    match subtype {
        1 => net.oil.push(OilSlick { id, pos, spawned: Instant::now() }),
        2 => net.rockets.push(RocketObj {
            id,
            pos,
            dir: dir.normalize_or_zero(),
            spawned: Instant::now(),
        }),
        _ => {}
    }
}

/// Demande l'utilisation d'un objet qui crée un objet dans le monde (huile ou
/// roquette) : envoyée à l'hôte si on est client, ou traitée directement si
/// on est l'hôte soi-même.
fn request_item_use(net: &mut Net, subtype: u8, pos: Vec2, dir: Vec2) {
    match net.role {
        Role::Host => spawn_item(net, subtype, pos, dir),
        Role::Client(server) => {
            let mut msg = vec![TAG_USE_ITEM, subtype];
            msg.extend_from_slice(&pos.x.to_le_bytes());
            msg.extend_from_slice(&pos.y.to_le_bytes());
            msg.extend_from_slice(&dir.x.to_le_bytes());
            msg.extend_from_slice(&dir.y.to_le_bytes());
            let _ = net.socket.send_to(&msg, server);
        }
    }
}

/// Hôte uniquement : une roquette explose en `pos`. On la traite localement
/// et on prévient tous les clients, qui feront de même chez eux.
fn host_explode(net: &mut Net, pos: Vec2) {
    net.booms.push(pos);
    let mut msg = vec![TAG_BOOM];
    msg.extend_from_slice(&pos.x.to_le_bytes());
    msg.extend_from_slice(&pos.y.to_le_bytes());
    for addr in net.peers.keys() {
        let _ = net.socket.send_to(&msg, addr);
    }
}

fn handle_packet(net: &mut Net, data: &[u8], from: SocketAddr) {
    let Some(&tag) = data.first() else { return };
    let body = &data[1..];
    let is_host = matches!(net.role, Role::Host);

    match (is_host, tag) {
        // ── Hôte : un client dit bonjour ──
        (true, TAG_HELLO) => {
            if !net.peers.contains_key(&from) {
                let index = net.next_index;
                net.next_index = net.next_index.wrapping_add(1).max(1);
                net.peers.insert(from, Peer { index, last_seen: Instant::now() });
            }
            let peer = net.peers.get_mut(&from).unwrap();
            peer.last_seen = Instant::now();
            let index = peer.index;
            let _ = net.socket.send_to(&[TAG_WELCOME, index], from);
        }
        // ── Hôte : un client envoie sa position ──
        (true, TAG_STATE) if body.len() >= 36 => {
            if let Some(peer) = net.peers.get_mut(&from) {
                peer.last_seen = Instant::now();
                let index = peer.index;
                net.remote.insert(index, (read_state(body), Instant::now()));
            }
        }
        // ── Client : l'hôte nous attribue un numéro ──
        (false, TAG_WELCOME) if !body.is_empty() => {
            net.my_index = Some(body[0]);
        }
        // ── Client : positions de tous les joueurs ──
        (false, TAG_SNAPSHOT) => {
            for chunk in body.chunks_exact(37) {
                let index = chunk[0];
                if Some(index) != net.my_index {
                    net.remote
                        .insert(index, (read_state(&chunk[1..]), Instant::now()));
                }
            }
        }
        // ── Hôte : un joueur utilise un objet (huile ou roquette) ──
        (true, TAG_USE_ITEM) if body.len() >= 17 => {
            let subtype = body[0];
            let f = |i: usize| f32::from_le_bytes(body[i..i + 4].try_into().unwrap());
            let pos = Vec2::new(f(1), f(5));
            let dir = Vec2::new(f(9), f(13));
            spawn_item(net, subtype, pos, dir);
        }
        // ── Hôte : un joueur signale qu'il vient d'être touché par une roquette ──
        (true, TAG_HIT) if body.len() >= 4 => {
            let id = u32::from_le_bytes(body[0..4].try_into().unwrap());
            net.rockets.retain(|r| r.id != id);
        }
        // ── Client : une roquette a explosé ──
        (false, TAG_BOOM) if body.len() >= 8 => {
            let f = |i: usize| f32::from_le_bytes(body[i..i + 4].try_into().unwrap());
            net.booms.push(Vec2::new(f(0), f(4)));
        }
        // ── Client : liste à jour des flaques d'huile et des roquettes ──
        (false, TAG_ITEMS) => {
            let mut i = 0usize;
            let f = |b: &[u8], i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());

            let Some(&oil_count) = body.get(i) else { return };
            i += 1;
            let mut oil = Vec::new();
            for _ in 0..oil_count {
                if body.len() < i + 12 {
                    break;
                }
                let id = u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
                let pos = Vec2::new(f(body, i + 4), f(body, i + 8));
                oil.push(OilSlick { id, pos, spawned: Instant::now() });
                i += 12;
            }
            net.oil = oil;

            let Some(&rocket_count) = body.get(i) else { return };
            i += 1;
            let mut rockets = Vec::new();
            for _ in 0..rocket_count {
                if body.len() < i + 12 {
                    break;
                }
                let id = u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
                let pos = Vec2::new(f(body, i + 4), f(body, i + 8));
                rockets.push(RocketObj { id, pos, dir: Vec2::ZERO, spawned: Instant::now() });
                i += 12;
            }
            net.rockets = rockets;
        }
        _ => {}
    }
}

/// Hôte uniquement : fait avancer les roquettes et supprime les objets expirés
/// ou sortis de la piste.
/// L'hôte décide seul des explosions : une roquette explose au contact d'un
/// mur, du camion ou de n'importe quelle voiture (sauf une voiture
/// invulnérable, que les roquettes traversent).
fn host_simulate_items(time: Res<Time>, mut net: ResMut<Net>, ground: Res<Ground>) {
    let net = &mut *net;
    if !matches!(net.role, Role::Host) {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for r in net.rockets.iter_mut() {
        r.pos += r.dir * ROCKET_SPEED * dt;
    }
    // Voitures pouvant être touchées : la nôtre + celles des clients
    let mut cars: Vec<Vec2> = Vec::new();
    if net.my_state[7] != STATUS_IMMUNE {
        cars.push(Vec2::new(net.my_state[0], net.my_state[2]));
    }
    for (s, _) in net.remote.values() {
        if s[7] != STATUS_IMMUNE {
            cars.push(Vec2::new(s[0], s[2]));
        }
    }
    let now = Instant::now();
    let mut booms: Vec<Vec2> = Vec::new();
    net.rockets.retain(|r| {
        let radius = r.pos.length();
        let hit_wall = radius < INNER_R + 0.2 || radius > OUTER_R - 0.2;
        let hit_car = cars.iter().any(|c| c.distance(r.pos) < ROCKET_RADIUS);
        let hit_truck = ground.obstacles.iter().any(|o| o.top_at(r.pos.x, r.pos.y).is_some());
        if hit_wall || hit_car || hit_truck {
            booms.push(r.pos);
            false
        } else {
            now.duration_since(r.spawned) < ROCKET_LIFETIME
        }
    });
    for b in booms {
        host_explode(net, b);
    }
    net.oil.retain(|o| now.duration_since(o.spawned) < OIL_LIFETIME);
}

/// Effets visuels : boule de feu qui gonfle puis disparaît, et fumée.
#[derive(Component)]
struct Explosion {
    age: f32,
}

#[derive(Component)]
struct Smoke {
    age: f32,
    drift: Vec3,
}

#[derive(Resource)]
struct FxAssets {
    boom_mesh: Handle<Mesh>,
    boom_mat: Handle<StandardMaterial>,
    smoke_mesh: Handle<Mesh>,
    smoke_mat: Handle<StandardMaterial>,
}

fn spawn_smoke(commands: &mut Commands, fx: &FxAssets, pos: Vec3, drift: Vec3) {
    commands.spawn((
        Mesh3d(fx.smoke_mesh.clone()),
        MeshMaterial3d(fx.smoke_mat.clone()),
        Transform::from_translation(pos),
        Smoke { age: 0.0, drift },
    ));
}

/// Traite les explosions (chez l'hôte comme chez les clients) : cratère dans
/// la boue, boule de feu, fumée, et dégâts si NOTRE voiture est dans le souffle.
fn apply_booms(
    mut commands: Commands,
    mut net: ResMut<Net>,
    mut ground: ResMut<Ground>,
    fx: Res<FxAssets>,
    mut q: Query<(&Transform, &mut LocalCar)>,
) {
    if net.booms.is_empty() {
        return;
    }
    let booms: Vec<Vec2> = net.booms.drain(..).collect();
    for b in booms {
        ground.terrain.crater(b.x, b.y);
        let h = ground_height_at(&ground, b.x, b.y);
        commands.spawn((
            Mesh3d(fx.boom_mesh.clone()),
            MeshMaterial3d(fx.boom_mat.clone()),
            Transform::from_xyz(b.x, h + 0.6, b.y),
            Explosion { age: 0.0 },
        ));
        for k in 0..8 {
            let ang = k as f32 * TAU / 8.0;
            let drift = Vec3::new(ang.cos() * 1.5, 2.5, ang.sin() * 1.5);
            spawn_smoke(&mut commands, &fx, Vec3::new(b.x, h + 0.5, b.y), drift);
        }
        if let Ok((tf, mut car)) = q.get_single_mut() {
            let me = Vec2::new(tf.translation.x, tf.translation.z);
            if me.distance(b) < BLAST_RADIUS && car.can_take_damage() {
                car.damage(ROCKET_DAMAGE);
                car.stun_timer = Some(Timer::from_seconds(STUN_DURATION, TimerMode::Once));
                // Le souffle soulève la voiture et la fait basculer : de quoi
                // partir en tonneau si l'explosion est sur le côté
                let away = (me - b).normalize_or_zero();
                car.vel = car.vel * 0.3 + Vec3::new(away.x * 6.0, 10.0, away.y * 6.0);
                car.ang_vel += Vec3::new(away.y, 0.0, -away.x) * 4.0;
            }
        }
    }
}

/// Anime les boules de feu et la fumée, puis les retire.
fn animate_fx(
    time: Res<Time>,
    mut commands: Commands,
    mut booms: Query<(Entity, &mut Explosion, &mut Transform), Without<Smoke>>,
    mut smokes: Query<(Entity, &mut Smoke, &mut Transform), Without<Explosion>>,
) {
    let dt = time.delta_secs();
    for (e, mut boom, mut tf) in &mut booms {
        boom.age += dt;
        if boom.age > 0.35 {
            commands.entity(e).despawn();
        } else {
            tf.scale = Vec3::splat(1.0 + boom.age * 14.0);
        }
    }
    for (e, mut smoke, mut tf) in &mut smokes {
        smoke.age += dt;
        if smoke.age > 1.6 {
            commands.entity(e).despawn();
        } else {
            tf.translation += smoke.drift * dt;
            smoke.drift *= (-1.5 * dt).exp();
            tf.translation.y += 0.8 * dt;
            tf.scale = Vec3::splat(0.6 + smoke.age * 1.4);
        }
    }
}

/// État visible de chaque voiture (locale ou distante) : clignote pendant
/// l'invulnérabilité, fume du moteur quand elle est hors service.
#[derive(Component)]
struct CarStatus(f32);

/// Vitesse estimée d'une voiture distante (pour la force des collisions)
#[derive(Component)]
struct RemoteMotion {
    vel: Vec2,
}

fn car_fx(
    time: Res<Time>,
    mut commands: Commands,
    fx: Res<FxAssets>,
    mut puff_timer: Local<f32>,
    mut q: Query<(&Transform, &CarStatus, &mut Visibility)>,
) {
    let t = time.elapsed_secs();
    *puff_timer += time.delta_secs();
    let puff = *puff_timer > 0.07;
    if puff {
        *puff_timer = 0.0;
    }
    for (tf, status, mut vis) in &mut q {
        // Clignotement : cachée une moitié du temps, 5 fois par seconde
        let hidden = status.0 == STATUS_IMMUNE && (t * 5.0).fract() < 0.5;
        let want = if hidden { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
        if status.0 == STATUS_DEAD && puff {
            // Le moteur est à l'avant (z local négatif), sous le capot
            let engine = tf.transform_point(Vec3::new(0.0, 1.05, -1.4));
            let wobble = Vec3::new((t * 7.3).sin() * 0.3, 1.2, (t * 5.1).cos() * 0.3);
            spawn_smoke(&mut commands, &fx, engine, wobble);
        }
    }
}

fn net_receive(mut net: ResMut<Net>) {
    let net = &mut *net;
    if !net.enabled {
        return;
    }
    let mut buf = [0u8; 2048];
    for _ in 0..256 {
        match net.socket.recv_from(&mut buf) {
            Ok((n, from)) => handle_packet(net, &buf[..n], from),
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(_) => continue, // ex. "connection reset" sous Windows
        }
    }
}

fn net_send(time: Res<Time>, mut net: ResMut<Net>) {
    let net = &mut *net;
    if !net.enabled {
        return;
    }
    if !net.send_timer.tick(time.delta()).just_finished() {
        return;
    }
    let my_state = net.my_state;
    let role = net.role;

    match role {
        Role::Client(server) => {
            let msg = match net.my_index {
                None => vec![TAG_HELLO],
                Some(_) => {
                    let mut m = vec![TAG_STATE];
                    write_state(&mut m, &my_state);
                    m
                }
            };
            let _ = net.socket.send_to(&msg, server);
        }
        Role::Host => {
            net.peers.retain(|_, p| p.last_seen.elapsed() < TIMEOUT);

            let mut msg = vec![TAG_SNAPSHOT, 0]; // joueur 0 = l'hôte
            write_state(&mut msg, &my_state);
            for (&index, (state, _)) in net.remote.iter() {
                msg.push(index);
                write_state(&mut msg, state);
            }
            let mut items_msg = vec![TAG_ITEMS];
            items_msg.push(net.oil.len().min(255) as u8);
            for o in net.oil.iter().take(255) {
                items_msg.extend_from_slice(&o.id.to_le_bytes());
                items_msg.extend_from_slice(&o.pos.x.to_le_bytes());
                items_msg.extend_from_slice(&o.pos.y.to_le_bytes());
            }
            items_msg.push(net.rockets.len().min(255) as u8);
            for r in net.rockets.iter().take(255) {
                items_msg.extend_from_slice(&r.id.to_le_bytes());
                items_msg.extend_from_slice(&r.pos.x.to_le_bytes());
                items_msg.extend_from_slice(&r.pos.y.to_le_bytes());
            }

            for addr in net.peers.keys() {
                let _ = net.socket.send_to(&msg, addr);
                let _ = net.socket.send_to(&items_msg, addr);
            }
        }
    }
}

// ───────────────────────────── Jeu ─────────────────────────────

#[derive(Component)]
struct LocalCar {
    speed: f32,
    yaw: f32,
    /// Vitesse du centre de gravité dans le monde
    vel: Vec3,
    /// Rotation complète de la voiture (tangage, roulis, lacet)
    rot: Quat,
    /// Vitesse de rotation (monde, rad/s)
    ang_vel: Vec3,
    /// Débattement de chaque roue calculé par la physique (pour l'affichage)
    wheel_offset: [f32; 4],
    /// Temps passé sans aucune roue au sol
    no_wheel_time: f32,
    /// Retournée (sur le toit ou le flanc, immobilisée) : Espace pour la remettre
    flipped: bool,
    last_angle: f32,
    progress: f32, // angle parcouru depuis le dernier tour (0..TAU)
    laps: u32,
    lap_time: f32,
    last: Option<f32>,
    best: Option<f32>,
    placed_as: Option<u8>,
    body: Handle<StandardMaterial>,
    /// Inventaire : un emplacement par type d'objet (0 ou 1, pas d'empilement)
    inv_booster: u8,
    inv_oil: u8,
    inv_rocket: u8,
    /// Objet actuellement sélectionné (molette / 1-2-3), utilisé au clic gauche
    selected: ItemKind,
    /// Décompte du boost en cours, s'il y en a un
    boost_timer: Option<Timer>,
    /// Décompte de l'étourdissement après avoir pris une roquette
    stun_timer: Option<Timer>,
    /// Zone de la piste où se trouve la voiture (pour le HUD et les règles)
    zone: Zone,
    /// Vrai si on est entré dans la zone rouge en venant de la fin de la zone
    /// grise (sens normal de course) : seule condition pour utiliser les objets.
    use_armed: bool,
    /// Décompte avant la prochaine trace de pneu pendant un dérapage prolongé
    skid_timer: f32,
    /// Dernier point posé de la traînée de dérapage, roue gauche et droite
    skid_prev: Option<[Vec3; 2]>,
    /// Points de vie (0..MAX_HP)
    hp: i32,
    /// Temps d'invulnérabilité restant après une réapparition
    immune: f32,
    /// Hors service (plus de points de vie) : en attente de réapparition
    dead: bool,
    /// Temps passé immobilisé depuis la mise hors service
    dead_wait: f32,
    /// Délai avant de pouvoir reprendre des dégâts de collision
    hit_cooldown: f32,
    /// Fraction de point de vie accumulée en stationnant sur le plateau
    heal_acc: f32,
    /// Vies restantes : une de perdue à chaque mise hors service
    lives: u8,
    /// Ce que la physique laisse aux sons pour cette image (voir `car_audio`) :
    /// intensité du crissement et du frottement (0..1), plus forte vitesse de
    /// choc, vitesse d'atterrissage, et accélérateur enfoncé
    snd_skid: f32,
    snd_scrape: f32,
    snd_impact: f32,
    snd_land: f32,
    snd_throttle: bool,
    /// Intensité du bruit de roulage dans la boue (0..1)
    snd_mud: f32,
    /// Mode de contact de chaque point (caisse puis 4 roues) avec les obstacles
    contact_modes: [u8; BODY_POINT_COUNT + 4],
}

impl LocalCar {
    fn can_take_damage(&self) -> bool {
        !self.dead && self.immune <= 0.0
    }

    fn damage(&mut self, amount: i32) {
        if !self.can_take_damage() {
            return;
        }
        self.hp = (self.hp - amount).max(0);
        if self.hp == 0 {
            self.dead = true;
            self.dead_wait = 0.0;
            self.boost_timer = None;
            self.lives = self.lives.saturating_sub(1);
        }
    }

    /// Choc contre un mur ou un véhicule, `speed` = vitesse d'impact
    /// perpendiculaire à la surface touchée (m/s).
    fn impact(&mut self, speed: f32) {
        // le son du choc, lui, se joue même sans dégâts (invulnérable, délai)
        self.snd_impact = self.snd_impact.max(speed);
        if self.hit_cooldown > 0.0 {
            return;
        }
        let dmg = if speed >= BIG_IMPACT_SPEED {
            BIG_IMPACT_DAMAGE
        } else if speed >= SMALL_IMPACT_SPEED {
            SMALL_IMPACT_DAMAGE
        } else {
            0
        };
        if dmg > 0 && self.can_take_damage() {
            self.damage(dmg);
            self.hit_cooldown = COLLISION_COOLDOWN;
        }
    }

    fn status(&self) -> f32 {
        if self.dead {
            STATUS_DEAD
        } else if self.immune > 0.0 {
            STATUS_IMMUNE
        } else {
            STATUS_OK
        }
    }
}

#[derive(Component)]
struct RemoteCar {
    index: u8,
    model: u8,
}

/// Braquage visuel des roues avant d'une voiture (locale ou distante).
/// `last_yaw` sert aux voitures distantes, dont on déduit le braquage de la
/// vitesse à laquelle leur cap change (l'info n'est pas transmise par le réseau).
#[derive(Component)]
struct CarSteer {
    angle: f32,
    last_yaw: f32,
}

/// Rotation d'une roue (voitures et camion), recalculée chaque image par
/// `update_wheel_rotation` : braquage éventuel autour de l'axe vertical, puis
/// rotation autour de l'essieu selon la vitesse du véhicule.
#[derive(Component)]
struct WheelRot {
    /// Orientation au repos du maillage (cylindre couché pour les roues
    /// simples ; rien pour les roues voxel, déjà dans le bon sens)
    lying: Quat,
    /// Roue avant qui suit le volant (CarSteer du véhicule)
    steers: bool,
    /// Braquage fixe (roues de cabine du camion, qui tourne en rond)
    fixed_steer: f32,
    /// Angle de rotation accumulé autour de l'essieu
    spin: f32,
    radius: f32,
}

impl WheelRot {
    fn new(lying: Quat, steers: bool, radius: f32) -> Self {
        WheelRot { lying, steers, fixed_steer: 0.0, spin: 0.0, radius }
    }
}

/// Vitesse d'avancement d'un véhicule (m/s, négative en marche arrière),
/// lue par ses roues pour tourner sur leur essieu
#[derive(Component, Default)]
struct SpinSpeed(f32);

/// Angle de braquage maximal affiché pour les roues avant (≈ 26°)
const STEER_VIS_MAX: f32 = 0.45;

/// Une roue de la voiture du joueur local, avec son propre petit ressort de
/// suspension visuel (voir `update_wheel_suspension`). Les roues des autres
/// joueurs n'ont pas ce composant : elles restent simplement fixées à la
/// voiture, sans suspension individuelle.
#[derive(Component)]
struct Wheel {
    /// Décalage (x = latéral, z = avant/arrière) par rapport au centre de la voiture
    local_xz: Vec2,
    is_front: bool,
    offset: f32,
    vel: f32,
    /// Hauteur du centre de la roue au repos (dépend du modèle de voiture)
    base_y: f32,
}

#[derive(Component)]
struct OilVisual {
    id: u32,
}

#[derive(Component)]
struct RocketVisual {
    id: u32,
}

/// Une trace de pneu posée au sol (atterrissage ou dérapage), disparaît après un moment.
#[derive(Component)]
struct SkidMark {
    spawned: Instant,
}

/// Maillage et matériau des traces de pneus, créés une seule fois.
#[derive(Resource)]
struct SkidAssets {
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Hud;

/// Un des trois compteurs d'inventaire affichés en bas à droite.
#[derive(Component)]
struct InvCounter(ItemKind);

/// Polices du HUD : la grasse sert à mettre en avant l'objet sélectionné.
/// (Fichiers dans `assets/fonts/`, à côté de Cargo.toml.)
#[derive(Resource)]
struct HudFonts {
    regular: Handle<Font>,
    bold: Handle<Font>,
}

fn color_for(index: u8) -> Color {
    const PALETTE: [(f32, f32, f32); 8] = [
        (0.15, 0.40, 0.95),
        (0.90, 0.15, 0.15),
        (0.95, 0.80, 0.10),
        (0.20, 0.80, 0.30),
        (0.90, 0.40, 0.90),
        (0.10, 0.85, 0.85),
        (1.00, 0.50, 0.10),
        (0.90, 0.90, 0.90),
    ];
    let (r, g, b) = PALETTE[index as usize % PALETTE.len()];
    Color::srgb(r, g, b)
}

/// Position de départ sur la grille (4 couloirs, plusieurs rangées).
/// On roule dans le sens des angles croissants (atan2(z, x)).
fn start_slot(index: u8) -> (Vec3, f32) {
    let lane = (index % 4) as f32;
    let row = (index / 4) as f32;
    let r = INNER_R + 4.0 + lane * 4.5;
    let a = -0.03 - 0.045 * (row + (lane % 2.0) * 0.5);
    let pos = Vec3::new(r * a.cos(), 0.0, r * a.sin());
    (pos, PI - a) // yaw qui oriente la voiture le long de la piste
}

// ───────────────────────── Modèles de voitures ─────────────────────────
// 0 = voiture d'origine (formes simples), 1..3 = voitures voxel modélisées
// dans Blender et exportées en .glb (caisse + une roue, réutilisée 4 fois).

/// Placement des roues d'un modèle voxel, dans le repère de la voiture
struct VoxelCarDef {
    file: &'static str,
    wheel_x: f32,  // écart latéral des roues (±)
    wheel_y: f32,  // hauteur du centre des roues (= leur rayon)
    front_z: f32,  // position des roues avant (avant = -z)
    rear_z: f32,
}

const VOXEL_CARS: [VoxelCarDef; 3] = [
    VoxelCarDef { file: "bolide", wheel_x: 0.825, wheel_y: 0.45, front_z: -1.2, rear_z: 1.35 },
    VoxelCarDef { file: "4x4", wheel_x: 0.9, wheel_y: 0.6, front_z: -1.2, rear_z: 1.35 },
    VoxelCarDef { file: "taxi", wheel_x: 0.75, wheel_y: 0.45, front_z: -0.9, rear_z: 1.05 },
];
const BODY_POINT_COUNT: usize = 18;
/// Mode de contact d'un point de la voiture avec un obstacle (camion),
/// décidé au moment où il y entre puis conservé tant qu'il y reste :
/// posé dessus, ou entré par une paroi.
const CONTACT_NONE: u8 = 0;
const CONTACT_TOP: u8 = 1;
const CONTACT_SIDE: u8 = 2;

/// Dimensions PHYSIQUES d'un modèle de voiture : elles doivent coller à son
/// apparence, sinon la caisse affichée peut s'enfoncer dans le sol ou le
/// plateau du camion alors que la physique la croit encore au-dessus.
struct CarDims {
    wheel_r: f32,
    /// (x, z) des roues : avant-gauche, avant-droite, arrière-gauche, arrière-droite
    wheels: [(f32, f32); 4],
    /// Hauteur du centre de gravité
    com_y: f32,
    /// Caisse : demi-largeur, bas, haut, avant (z), arrière (z)
    body: (f32, f32, f32, f32, f32),
    /// Toit : demi-largeur, hauteur, avant (z), arrière (z)
    roof: (f32, f32, f32, f32),
}

impl CarDims {
    /// Les 18 points de la caisse qui peuvent toucher le sol : coins bas et
    /// hauts, milieux des flancs, dessous (pour qu'une voiture à cheval sur un
    /// bord soit bien portée), et coins du toit
    fn body_points(&self) -> [Vec3; BODY_POINT_COUNT] {
        let (hw, bot, top, zf, zr) = self.body;
        let (rw, ry, rf, rr) = self.roof;
        let zm = (zf + zr) / 2.0;
        [
            Vec3::new(-hw, bot, zm),
            Vec3::new(hw, bot, zm),
            Vec3::new(0.0, bot, zf),
            Vec3::new(0.0, bot, zr),
            Vec3::new(-hw, top, zm),
            Vec3::new(hw, top, zm),
            Vec3::new(-hw, bot, zf),
            Vec3::new(hw, bot, zf),
            Vec3::new(-hw, bot, zr),
            Vec3::new(hw, bot, zr),
            Vec3::new(-hw, top, zf),
            Vec3::new(hw, top, zf),
            Vec3::new(-hw, top, zr),
            Vec3::new(hw, top, zr),
            Vec3::new(-rw, ry, rf),
            Vec3::new(rw, ry, rf),
            Vec3::new(-rw, ry, rr),
            Vec3::new(rw, ry, rr),
        ]
    }
}

fn car_dims(model: u8) -> CarDims {
    let wheels = |x: f32, zf: f32, zr: f32| [(-x, zf), (x, zf), (-x, zr), (x, zr)];
    match model {
        // Bolide : bas, roues de 0,45 m
        1 => CarDims {
            wheel_r: 0.45,
            wheels: wheels(0.825, -1.2, 1.35),
            com_y: 0.45,
            body: (0.85, 0.15, 0.75, -2.1, 2.1),
            roof: (0.65, 1.2, -0.6, 0.75),
        },
        // 4x4 : haut, grosses roues de 0,6 m, centre de gravité plus haut
        2 => CarDims {
            wheel_r: 0.6,
            wheels: wheels(0.9, -1.2, 1.35),
            com_y: 0.7,
            body: (0.9, 0.3, 1.2, -2.35, 2.25),
            roof: (0.75, 1.8, -0.9, 0.3),
        },
        // Taxi : court et haut
        3 => CarDims {
            wheel_r: 0.45,
            wheels: wheels(0.75, -0.9, 1.05),
            com_y: 0.6,
            body: (0.75, 0.15, 0.9, -1.65, 1.65),
            roof: (0.6, 1.7, -0.75, 1.05),
        },
        // Voiture d'origine
        _ => CarDims {
            wheel_r: WHEEL_RADIUS,
            wheels: wheels(0.95, -1.2, 1.2),
            com_y: COM_Y,
            body: (0.9, 0.4, 1.0, -1.8, 1.8),
            roof: (0.7, 1.45, -0.6, 1.0),
        },
    }
}

const CAR_MODEL_COUNT: u8 = 4;
const CAR_MODEL_NAMES: [&str; 4] = ["Origine", "Bolide", "4x4", "Taxi"];
const CAR_ICONS: [&str; 4] = [
    "icons/voiture_origine.png",
    "icons/voiture_bolide.png",
    "icons/voiture_4x4.png",
    "icons/voiture_taxi.png",
];

/// Scènes glTF chargées pour les voitures voxel (caisse et roue de chaque modèle)
#[derive(Resource)]
struct CarModels {
    bodies: Vec<Handle<Scene>>,
    wheels: Vec<Handle<Scene>>,
}

/// Modèle choisi au menu de départ (None tant que le joueur n'a pas choisi)
#[derive(Resource, Default)]
struct CarChoice(Option<u8>);

/// Modèle affiché par une voiture (pour la changer si le joueur en choisit un autre)
#[derive(Component)]
struct CarModel(u8);

/// Construit les parties visibles d'une voiture (enfants de son entité).
/// Renvoie le matériau de la caisse (utilisé pour la colorer selon le joueur).
fn car_visuals(
    p: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    color: Color,
    is_local: bool,
) -> Handle<StandardMaterial> {
    let body_mat = materials.add(StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.4,
        ..default()
    });
    if model == 0 || model >= CAR_MODEL_COUNT {
        let dark = materials.add(Color::srgb(0.08, 0.08, 0.10));
        let light = materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.95, 0.6),
            emissive: LinearRgba::rgb(2.0, 1.8, 0.8),
            ..default()
        });
        // La caisse (0.6 de haut) est posée à CAR_CLEARANCE au-dessus de la route ;
        // cabine et phares sont placés par rapport à elle.
        let body_y = CAR_CLEARANCE + 0.3;
        p.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.8, 0.6, 3.6))),
            MeshMaterial3d(body_mat.clone()),
            Transform::from_xyz(0.0, body_y, 0.0),
        ));
        p.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.4, 0.5, 1.6))),
            MeshMaterial3d(dark.clone()),
            Transform::from_xyz(0.0, body_y + 0.5, 0.2),
        ));
        p.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.4, 0.15, 0.1))),
            MeshMaterial3d(light),
            Transform::from_xyz(0.0, body_y + 0.05, -1.8), // l'avant est vers -Z
        ));
        let wheel = meshes.add(Cylinder::new(WHEEL_RADIUS, 0.32));
        let lying = Quat::from_rotation_z(FRAC_PI_2);
        for (sx, sz) in [(-1.0, -1.2), (1.0, -1.2), (-1.0, 1.2), (1.0, 1.2)] {
            let mut w = p.spawn((
                Mesh3d(wheel.clone()),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(sx * 0.95, WHEEL_RADIUS, sz).with_rotation(lying),
            ));
            w.insert(WheelRot::new(lying, sz < 0.0, WHEEL_RADIUS));
            // Seule la voiture du joueur local a une suspension animée par roue
            if is_local {
                w.insert(Wheel {
                    local_xz: Vec2::new(sx * 0.95, sz),
                    is_front: sz < 0.0,
                    offset: 0.0,
                    vel: 0.0,
                    base_y: WHEEL_RADIUS,
                });
            }
        }
    } else {
        let k = (model - 1) as usize;
        let def = &VOXEL_CARS[k];
        p.spawn((SceneRoot(models.bodies[k].clone()), Transform::default()));
        for (sx, z) in [(-1.0, def.front_z), (1.0, def.front_z), (-1.0, def.rear_z), (1.0, def.rear_z)] {
            let x = sx * def.wheel_x;
            let front = z < 0.0;
            let mut w = p.spawn((SceneRoot(models.wheels[k].clone()), Transform::from_xyz(x, def.wheel_y, z)));
            w.insert(WheelRot::new(Quat::IDENTITY, front, def.wheel_y));
            if is_local {
                w.insert(Wheel {
                    local_xz: Vec2::new(x, z),
                    is_front: front,
                    offset: 0.0,
                    vel: 0.0,
                    base_y: def.wheel_y,
                });
            }
        }
    }
    body_mat
}

fn spawn_car(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    color: Color,
    transform: Transform,
    is_local: bool,
) -> (Entity, Handle<StandardMaterial>) {
    let mut body_mat = Handle::default();
    let entity = commands
        .spawn((
            transform,
            Visibility::default(),
            CarSteer { angle: 0.0, last_yaw: transform.rotation.to_euler(EulerRot::YXZ).0 },
            RutTracker { last: transform.translation },
            CarStatus(STATUS_OK),
            CarModel(model),
            SpinSpeed(0.0),
        ))
        .with_children(|p| {
            body_mat = car_visuals(p, meshes, materials, models, model, color, is_local);
        })
        .id();
    (entity, body_mat)
}

// ───────────────────────── Sons de la voiture ─────────────────────────
// Sons générés par programme (assets/sounds) : moteur, crissement et
// frottement en boucle (volume et hauteur réglés en continu), chocs et
// atterrissage joués une fois.

#[derive(Resource)]
struct CarSounds {
    impact_small: Handle<AudioSource>,
    impact_big: Handle<AudioSource>,
    landing: Handle<AudioSource>,
}

#[derive(Component)]
struct EngineSound;
#[derive(Component)]
struct SkidSound;
#[derive(Component)]
struct ScrapeSound;

fn setup_car_sounds(commands: &mut Commands, asset_server: &AssetServer) {
    // Les boucles démarrent muettes ; `car_audio` règle leur volume
    let looped = |path: &'static str| {
        (
            AudioPlayer::new(asset_server.load(path)),
            PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
        )
    };
    commands.spawn((looped("sounds/moteur.ogg"), EngineSound));
    commands.spawn((looped("sounds/crissement.ogg"), SkidSound));
    commands.spawn((looped("sounds/frottement.ogg"), ScrapeSound));
    commands.insert_resource(CarSounds {
        impact_small: asset_server.load("sounds/choc_petit.ogg"),
        impact_big: asset_server.load("sounds/choc_gros.ogg"),
        landing: asset_server.load("sounds/atterrissage.ogg"),
    });
}

fn car_audio(
    mut commands: Commands,
    time: Res<Time>,
    sounds: Res<CarSounds>,
    screen: Res<Screen>,
    mut car_q: Query<(&mut LocalCar, &SpinSpeed)>,
    engine: Query<&AudioSink, With<EngineSound>>,
    skid: Query<&AudioSink, With<SkidSound>>,
    scrape: Query<&AudioSink, With<ScrapeSound>>,
    // volumes et hauteurs lissés : [moteur vol, moteur hauteur, crissement, frottement]
    mut smooth: Local<[f32; 4]>,
    mut cooldown: Local<f32>,
) {
    let Ok((mut car, spin)) = car_q.get_single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    let playing = *screen == Screen::Playing;
    *cooldown -= dt;

    // Moteur : sa hauteur suit la vitesse (par rapport au sol), plus haute
    // quand on accélère ; coupé hors partie et quand la voiture est hors service
    let ratio = (spin.0.abs() / MAX_SPEED).clamp(0.0, 1.5);
    let throttle = if car.snd_throttle { 1.0 } else { 0.0 };
    let engine_on = playing && !car.dead;
    let target_vol = if engine_on { 0.25 + 0.15 * throttle + 0.15 * ratio.min(1.0) } else { 0.0 };
    let target_pitch = 0.65 + 1.25 * ratio + 0.08 * throttle;
    let k_vol = 1.0 - (-6.0 * dt).exp();
    let k_pitch = 1.0 - (-4.0 * dt).exp();
    if smooth[1] == 0.0 {
        smooth[1] = 0.65;
    }
    smooth[0] += (target_vol - smooth[0]) * k_vol;
    smooth[1] += (target_pitch - smooth[1]) * k_pitch;
    // crissement et frottement réagissent vite
    let k_fast = 1.0 - (-14.0 * dt).exp();
    let skid_target = if playing { car.snd_skid * 0.45 } else { 0.0 };
    let scrape_target = if playing { car.snd_scrape * 0.5 } else { 0.0 };
    smooth[2] += (skid_target - smooth[2]) * k_fast;
    smooth[3] += (scrape_target - smooth[3]) * k_fast;

    if let Ok(sink) = engine.get_single() {
        sink.set_volume(smooth[0]);
        sink.set_speed(smooth[1].max(0.3));
    }
    if let Ok(sink) = skid.get_single() {
        sink.set_volume(smooth[2]);
        sink.set_speed(0.9 + 0.25 * car.snd_skid);
    }
    if let Ok(sink) = scrape.get_single() {
        sink.set_volume(smooth[3]);
        sink.set_speed(0.75 + 0.5 * car.snd_scrape);
    }

    // Sons joués une fois : chocs (petit / gros, comme les dégâts) et atterrissage
    if playing && *cooldown <= 0.0 {
        let hit = car.snd_impact;
        if hit >= SMALL_IMPACT_SPEED * 0.8 {
            let (handle, vol) = if hit >= BIG_IMPACT_SPEED {
                (sounds.impact_big.clone(), 0.9)
            } else {
                (sounds.impact_small.clone(), 0.35 + 0.4 * (hit / BIG_IMPACT_SPEED))
            };
            commands.spawn((
                AudioPlayer::new(handle),
                PlaybackSettings::DESPAWN
                    .with_volume(Volume::new(vol))
                    .with_speed(0.9 + 0.2 * (time.elapsed_secs() * 7.3).sin().abs()),
            ));
            *cooldown = 0.15;
        } else if car.snd_land > 3.0 {
            commands.spawn((
                AudioPlayer::new(sounds.landing.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::new((car.snd_land / 14.0).clamp(0.25, 1.0))),
            ));
            *cooldown = 0.15;
        }
    }
    car.snd_impact = 0.0;
    car.snd_land = 0.0;
}

// ───────────────────────── Sons d'ambiance et des menus ─────────────────────────

#[derive(Resource)]
struct UiSounds {
    hover: Handle<AudioSource>,
    click: Handle<AudioSource>,
    toggle: Handle<AudioSource>,
}

#[derive(Component)]
struct MenuMusic;
#[derive(Component)]
struct RaceMusic;
#[derive(Component)]
struct AmbientSound;
#[derive(Component)]
struct MudSound;

fn setup_ambience_sounds(commands: &mut Commands, asset_server: &AssetServer) {
    let looped = |path: &'static str| {
        (
            AudioPlayer::new(asset_server.load(path)),
            PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
        )
    };
    commands.spawn((looped("sounds/musique_menu.ogg"), MenuMusic));
    commands.spawn((looped("sounds/musique_course.ogg"), RaceMusic));
    commands.spawn((looped("sounds/ambiance.ogg"), AmbientSound));
    commands.spawn((looped("sounds/boue.ogg"), MudSound));
    commands.insert_resource(UiSounds {
        hover: asset_server.load("sounds/ui_survol.ogg"),
        click: asset_server.load("sounds/ui_clic.ogg"),
        toggle: asset_server.load("sounds/ui_case.ogg"),
    });
}

fn play_ui(commands: &mut Commands, sound: &Handle<AudioSource>, volume: f32) {
    commands.spawn((AudioPlayer::new(sound.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::new(volume))));
}

/// Musique (menu ou course, en fondu enchaîné), ambiance extérieure et boue
fn ambience_audio(
    time: Res<Time>,
    screen: Res<Screen>,
    car_q: Query<&LocalCar>,
    menu_music: Query<&AudioSink, With<MenuMusic>>,
    race_music: Query<&AudioSink, With<RaceMusic>>,
    ambient: Query<&AudioSink, With<AmbientSound>>,
    mud: Query<&AudioSink, With<MudSound>>,
    // volumes lissés : [musique menu, musique course, ambiance, boue]
    mut smooth: Local<[f32; 4]>,
) {
    let dt = time.delta_secs().min(0.05);
    let playing = *screen == Screen::Playing;
    let mud_amount = car_q.get_single().map_or(0.0, |c| c.snd_mud);
    let targets = [
        if playing { 0.0 } else { 0.4 },
        if playing { 0.18 } else { 0.0 },
        if playing { 0.3 } else { 0.15 },
        if playing { mud_amount * 0.5 } else { 0.0 },
    ];
    let slow = 1.0 - (-1.5 * dt).exp(); // fondu de musique d'environ une seconde
    let fast = 1.0 - (-10.0 * dt).exp();
    for i in 0..4 {
        let k = if i == 3 { fast } else { slow };
        smooth[i] += (targets[i] - smooth[i]) * k;
    }
    if let Ok(s) = menu_music.get_single() {
        s.set_volume(smooth[0]);
    }
    if let Ok(s) = race_music.get_single() {
        s.set_volume(smooth[1]);
    }
    if let Ok(s) = ambient.get_single() {
        s.set_volume(smooth[2]);
    }
    if let Ok(s) = mud.get_single() {
        s.set_volume(smooth[3]);
        s.set_speed(0.8 + 0.5 * mud_amount);
    }
}

// ───────────────────────── Écrans et menus ─────────────────────────
// Menu principal -> (Paramètres) -> Mode de jeu -> Choix de la voiture ->
// Partie -> (Fin de partie : rejouer ou revenir au menu principal).

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    MainMenu,
    Settings,
    ModeSelect,
    CarSelect,
    Playing,
    GameOver,
}

#[derive(Resource)]
struct Settings {
    hide_hud: bool,
}

impl Default for Settings {
    fn default() -> Self {
        // Le HUD blanc est masqué par défaut à chaque lancement
        Settings { hide_hud: true }
    }
}

/// Racine de l'interface de l'écran en cours (retirée à chaque changement d'écran)
#[derive(Component)]
struct ScreenUi;

#[derive(Component, Clone, Copy)]
enum MenuAction {
    Play,
    OpenSettings,
    Quit,
    CloseSettings,
    ToggleHud,
    Solo,
    Multi,
    BackToMain,
    BackToModes,
    Replay,
}

fn menu_root<'a>(commands: &'a mut Commands) -> EntityCommands<'a> {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(16.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.03, 0.04, 0.08, 0.82)),
        GlobalZIndex(10),
        ScreenUi,
    ))
}

fn menu_title(p: &mut ChildBuilder, fonts: &HudFonts, text: &str, size: f32) {
    p.spawn((
        Text::new(text),
        TextFont { font: fonts.bold.clone(), font_size: size, ..default() },
        TextColor(Color::WHITE),
        Node { margin: UiRect::bottom(Val::Px(14.0)), ..default() },
    ));
}

fn menu_note(p: &mut ChildBuilder, fonts: &HudFonts, text: &str) {
    p.spawn((
        Text::new(text),
        TextFont { font: fonts.regular.clone(), font_size: 17.0, ..default() },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.65)),
    ));
}

fn menu_button(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, action: MenuAction) {
    p.spawn((
        Button,
        Node {
            width: Val::Px(300.0),
            padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: Val::Px(12.0),
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
        BorderRadius::all(Val::Px(12.0)),
        BackgroundColor(MENU_BUTTON_BG),
        action,
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont { font: fonts.bold.clone(), font_size: 26.0, ..default() },
            TextColor(Color::WHITE),
        ));
    });
}

/// Reconstruit l'interface quand l'écran change
fn rebuild_screen_ui(
    mut commands: Commands,
    screen: Res<Screen>,
    settings: Res<Settings>,
    net: Res<Net>,
    fonts: Res<HudFonts>,
    asset_server: Res<AssetServer>,
    old: Query<Entity, With<ScreenUi>>,
) {
    if !screen.is_changed() && !settings.is_changed() {
        return;
    }
    for e in &old {
        commands.entity(e).despawn_recursive();
    }
    let f = &*fonts;
    match *screen {
        Screen::MainMenu => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Ring Racers", 64.0);
                menu_button(p, f, "Jouer", MenuAction::Play);
                menu_button(p, f, "Paramètres", MenuAction::OpenSettings);
                menu_button(p, f, "Quitter", MenuAction::Quit);
            });
        }
        Screen::Settings => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Paramètres", 48.0);
                let mark = if settings.hide_hud { "☑" } else { "☐" };
                menu_button(p, f, &format!("{mark}  Masquer le HUD"), MenuAction::ToggleHud);
                menu_note(p, f, "La barre de vie et les objets restent affichés");
                menu_button(p, f, "Fermer", MenuAction::CloseSettings);
            });
        }
        Screen::ModeSelect => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Mode de jeu", 48.0);
                menu_button(p, f, "Solo", MenuAction::Solo);
                menu_note(p, f, "Toi et le camion");
                menu_button(p, f, "Multijoueur", MenuAction::Multi);
                let how = match net.launch_role {
                    Role::Host => format!("Tu héberges la partie (port UDP {PORT})"),
                    Role::Client(addr) => format!("Connexion à l'hôte {addr}"),
                };
                menu_note(p, f, &how);
                menu_button(p, f, "Retour", MenuAction::BackToMain);
            });
        }
        Screen::CarSelect => spawn_car_menu(&mut commands, &asset_server, f),
        Screen::GameOver => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Plus de vies !", 56.0);
                menu_button(p, f, "Rejouer", MenuAction::Replay);
                menu_button(p, f, "Menu principal", MenuAction::BackToMain);
            });
        }
        Screen::Playing => {}
    }
}

/// Clics sur les boutons des menus (et effet de survol)
fn menu_actions(
    mut commands: Commands,
    ui: Res<UiSounds>,
    mut screen: ResMut<Screen>,
    mut settings: ResMut<Settings>,
    mut net: ResMut<Net>,
    mut choice: ResMut<CarChoice>,
    mut exit: EventWriter<AppExit>,
    mut buttons: Query<(&Interaction, &MenuAction, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>,
    mut local: Query<&mut LocalCar>,
) {
    for (interaction, action, mut bg, mut border) in &mut buttons {
        match *interaction {
            Interaction::Hovered => {
                bg.0 = MENU_BUTTON_HOVER;
                border.0 = Color::WHITE;
                play_ui(&mut commands, &ui.hover, 0.35);
            }
            Interaction::None => {
                bg.0 = MENU_BUTTON_BG;
                border.0 = Color::srgba(1.0, 1.0, 1.0, 0.3);
            }
            Interaction::Pressed => {
                // son de clic (ou de case à cocher) pour tous les boutons
                let snd = if matches!(*action, MenuAction::ToggleHud) { &ui.toggle } else { &ui.click };
                play_ui(&mut commands, snd, 0.6);
                match *action {
                MenuAction::Play => *screen = Screen::ModeSelect,
                MenuAction::OpenSettings => *screen = Screen::Settings,
                MenuAction::CloseSettings => *screen = Screen::MainMenu,
                MenuAction::ToggleHud => settings.hide_hud = !settings.hide_hud,
                MenuAction::Quit => {
                    exit.send(AppExit::Success);
                }
                MenuAction::Solo => {
                    // Partie locale : pas de réseau, on est "l'hôte" de sa propre partie
                    // (c'est lui qui fait vivre roquettes et flaques d'huile)
                    net.enabled = false;
                    net.role = Role::Host;
                    net.my_index = Some(0);
                    net.remote.clear();
                    *screen = Screen::CarSelect;
                }
                MenuAction::Multi => {
                    net.role = net.launch_role;
                    net.my_index = if matches!(net.role, Role::Host) { Some(0) } else { None };
                    net.enabled = true;
                    *screen = Screen::CarSelect;
                }
                MenuAction::BackToModes => *screen = Screen::ModeSelect,
                MenuAction::BackToMain => {
                    // On quitte la partie : réseau coupé, plus d'autres joueurs ni d'objets
                    net.enabled = false;
                    net.remote.clear();
                    net.peers.clear();
                    net.oil.clear();
                    net.rockets.clear();
                    choice.0 = None;
                    *screen = Screen::MainMenu;
                }
                MenuAction::Replay => {
                    if let Ok(mut car) = local.get_single_mut() {
                        car.placed_as = None; // retour sur la grille, 3 vies, chrono à zéro
                    }
                    *screen = Screen::Playing;
                }
                }
            }
        }
    }
}

// ───────────────────────── Menu de choix de la voiture ─────────────────────────

#[derive(Component)]
struct CarMenu;

#[derive(Component)]
struct CarButton(u8);

const MENU_BUTTON_BG: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const MENU_BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.25);

fn spawn_car_menu(commands: &mut Commands, asset_server: &AssetServer, fonts: &HudFonts) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(28.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.08, 0.88)),
            GlobalZIndex(10),
            CarMenu,
            ScreenUi,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("Choisis ta voiture"),
                TextFont { font: fonts.bold.clone(), font_size: 44.0, ..default() },
                TextColor(Color::WHITE),
            ));
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(22.0),
                ..default()
            })
            .with_children(|row| {
                for m in 0..CAR_MODEL_COUNT {
                    row.spawn((
                        Button,
                        Node {
                            width: Val::Px(210.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect::all(Val::Px(10.0)),
                            border: UiRect::all(Val::Px(3.0)),
                            ..default()
                        },
                        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
                        BorderRadius::all(Val::Px(14.0)),
                        BackgroundColor(MENU_BUTTON_BG),
                        CarButton(m),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            ImageNode::new(asset_server.load(CAR_ICONS[m as usize])),
                            Node { width: Val::Px(180.0), height: Val::Px(180.0), ..default() },
                        ));
                        b.spawn((
                            Text::new(CAR_MODEL_NAMES[m as usize]),
                            TextFont { font: fonts.bold.clone(), font_size: 26.0, ..default() },
                            TextColor(Color::WHITE),
                        ));
                    });
                }
            });
            root.spawn((
                Text::new("Clique sur une voiture pour lancer la partie"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
            ));
            menu_button(root, fonts, "Retour", MenuAction::BackToModes);
        });
}

/// Survol / clic sur les icônes du menu. Au clic : on retire le menu et on
/// remplace l'apparence de notre voiture par le modèle choisi.
fn car_menu_buttons(
    mut commands: Commands,
    ui: Res<UiSounds>,
    mut choice: ResMut<CarChoice>,
    mut screen: ResMut<Screen>,
    models: Res<CarModels>,
    net: Res<Net>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut buttons: Query<(&Interaction, &CarButton, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>,
    mut local: Query<(Entity, &mut LocalCar, &mut CarModel)>,
) {
    for (interaction, button, mut bg, mut border) in &mut buttons {
        match *interaction {
            Interaction::Hovered => {
                bg.0 = MENU_BUTTON_HOVER;
                border.0 = Color::WHITE;
                play_ui(&mut commands, &ui.hover, 0.35);
            }
            Interaction::None => {
                bg.0 = MENU_BUTTON_BG;
                border.0 = Color::srgba(1.0, 1.0, 1.0, 0.3);
            }
            Interaction::Pressed => {
                if *screen != Screen::CarSelect {
                    continue;
                }
                play_ui(&mut commands, &ui.click, 0.6);
                choice.0 = Some(button.0);
                // Le menu disparaît avec le changement d'écran ; la partie démarre
                *screen = Screen::Playing;
                if let Ok((entity, mut car, mut car_model)) = local.get_single_mut() {
                    car.placed_as = None; // partie neuve : retour sur la grille, 3 vies
                    car_model.0 = button.0;
                    let color = color_for(net.my_index.unwrap_or(0));
                    let mut body = Handle::default();
                    commands.entity(entity).despawn_descendants().with_children(|p| {
                        body = car_visuals(p, &mut meshes, &mut materials, &models, button.0, color, true);
                    });
                    car.body = body;
                }
            }
        }
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let fonts = HudFonts {
        regular: asset_server.load("fonts/DejaVuSans.ttf"),
        bold: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    // Caméra, lumière
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(40.0, 6.0, -12.0).looking_at(Vec3::new(40.0, 1.0, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(60.0, 120.0, 40.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(AmbientLight {
        color: Color::WHITE,
        brightness: 400.0,
    });

    // Herbe : un disque au centre + une couronne à l'extérieur, mais RIEN sous
    // l'anneau de la piste. Un grand plan d'herbe unique recouvrait le creux
    // (plus bas que l'herbe) et le masquait vu de loin : voitures et camion
    // semblaient alors traverser le sol.
    let grass_mat = materials.add(Color::srgb(0.25, 0.55, 0.25));
    // Les formes 2D sont dans le plan XY, face vers +Z : on les couche à plat.
    let lay_flat = Quat::from_rotation_x(-FRAC_PI_2);
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(INNER_R - 0.6).mesh().resolution(96))),
        MeshMaterial3d(grass_mat.clone()),
        Transform::from_xyz(0.0, -0.1, 0.0).with_rotation(lay_flat),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(OUTER_R + 0.6, 250.0).mesh().resolution(96))),
        MeshMaterial3d(grass_mat),
        Transform::from_xyz(0.0, -0.1, 0.0).with_rotation(lay_flat),
    ));

    // Piste : un vrai maillage continu, construit depuis la grille de hauteurs
    // du terrain (bosse, creux, irrégularités), coloré par zone via la
    // couleur de chaque sommet (la ligne de départ y est peinte aussi).
    let terrain = Terrain::new();
    let terrain_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE, // la couleur vient des sommets
        perceptual_roughness: 0.95,
        ..default()
    });
    for c in 0..TERRAIN_CHUNKS {
        commands.spawn((
            Mesh3d(meshes.add(build_chunk_mesh(&terrain, c))),
            MeshMaterial3d(terrain_mat.clone()),
            Transform::default(),
            TerrainChunk(c),
        ));
    }

    // Murs/vibreurs rouge et blanc, intérieur et extérieur, suivant eux aussi le relief
    const SEGMENTS: usize = 96;
    let red = materials.add(Color::srgb(0.85, 0.1, 0.1));
    let white = materials.add(Color::srgb(0.9, 0.9, 0.9));
    for (radius, offset) in [(INNER_R, -0.3), (OUTER_R, 0.3)] {
        let wall_r = radius + offset;
        let chord = 2.0 * wall_r * (PI / SEGMENTS as f32).sin() * 1.02;
        let mesh = meshes.add(Cuboid::new(0.6, 0.8, chord));
        for i in 0..SEGMENTS {
            let a = TAU * i as f32 / SEGMENTS as f32;
            let h = track_height(a);
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(if i % 2 == 0 { red.clone() } else { white.clone() }),
                Transform::from_xyz(wall_r * a.cos(), 0.4 + h, wall_r * a.sin())
                    .with_rotation(Quat::from_rotation_y(-a)),
            ));
        }
    }

    // Quelques arbres pour donner une impression de vitesse
    let trunk = meshes.add(Cylinder::new(0.4, 3.0));
    let leaves = meshes.add(Sphere::new(2.0));
    let trunk_mat = materials.add(Color::srgb(0.4, 0.25, 0.1));
    let leaves_mat = materials.add(Color::srgb(0.1, 0.4, 0.15));
    for i in 0..40 {
        let t = i as f32;
        let angle = t * 2.399_963; // angle d'or : répartition régulière
        let radius = if i % 2 == 0 {
            OUTER_R + 8.0 + (t * 7.13).sin().abs() * 30.0
        } else {
            (INNER_R - 8.0) - (t * 3.7).cos().abs() * 16.0
        };
        let pos = Vec3::new(radius * angle.cos(), 0.0, radius * angle.sin());
        commands.spawn((
            Mesh3d(trunk.clone()),
            MeshMaterial3d(trunk_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * 1.5),
        ));
        commands.spawn((
            Mesh3d(leaves.clone()),
            MeshMaterial3d(leaves_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * 4.0),
        ));
    }

    // Voiture locale (placée sur la grille dès que son numéro est connu)
    // Voitures voxel exportées depuis Blender (caisse + roue pour chaque modèle)
    let models = CarModels {
        bodies: VOXEL_CARS
            .iter()
            .map(|d| asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{}_caisse.glb", d.file))))
            .collect(),
        wheels: VOXEL_CARS
            .iter()
            .map(|d| asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{}_roue.glb", d.file))))
            .collect(),
    };
    // En attendant le choix au menu, notre voiture a l'apparence d'origine
    let (entity, body) = spawn_car(
        &mut commands,
        &mut meshes,
        &mut materials,
        &models,
        0,
        color_for(0),
        Transform::from_translation(start_slot(0).0),
        true,
    );
    commands.entity(entity).insert(LocalCar {
        speed: 0.0,
        yaw: PI,
        vel: Vec3::ZERO,
        rot: Quat::from_rotation_y(PI),
        ang_vel: Vec3::ZERO,
        wheel_offset: [0.0; 4],
        no_wheel_time: 0.0,
        flipped: false,
        last_angle: 0.0,
        progress: 0.0,
        laps: 0,
        lap_time: 0.0,
        last: None,
        best: None,
        placed_as: None,
        body,
        inv_booster: 0,
        inv_oil: 0,
        inv_rocket: 0,
        selected: ItemKind::Booster,
        boost_timer: None,
        stun_timer: None,
        zone: Zone::Pickup,
        use_armed: false,
        skid_timer: 0.0,
        skid_prev: None,
        hp: MAX_HP,
        immune: 0.0,
        dead: false,
        dead_wait: 0.0,
        hit_cooldown: 0.0,
        heal_acc: 0.0,
        lives: START_LIVES,
        snd_skid: 0.0,
        snd_scrape: 0.0,
        snd_impact: 0.0,
        snd_land: 0.0,
        snd_throttle: false,
        snd_mud: 0.0,
        contact_modes: [CONTACT_NONE; BODY_POINT_COUNT + 4],
    });

    // HUD
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 22.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            left: Val::Px(14.0),
            ..default()
        },
        Hud,
    ));

    // Compteurs d'inventaire, en bas à droite
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.0),
            right: Val::Px(16.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|p| {
            p.spawn((
                Text::new("Booster x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.25, 0.45, 0.95)), // bleu
                InvCounter(ItemKind::Booster),
            ));
            p.spawn((
                Text::new("Huile x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.65, 0.25, 0.85)), // violet
                InvCounter(ItemKind::Oil),
            ));
            p.spawn((
                Text::new("Roquette x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.85, 0.15, 0.15)), // rouge
                InvCounter(ItemKind::Rocket),
            ));
        });

    commands.insert_resource(models);
    setup_car_sounds(&mut commands, &asset_server);
    setup_ambience_sounds(&mut commands, &asset_server);

    // Traces de pneus : un seul maillage/matériau réutilisé pour chaque trace posée
    // Cube unité aplati : on l'étire à la bonne taille via `scale` à chaque trace.
    let skid_mesh = meshes.add(Cuboid::new(1.0, 0.02, 1.0));
    let skid_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.04, 0.04, 0.04),
        perceptual_roughness: 1.0,
        ..default()
    });
    commands.insert_resource(SkidAssets { mesh: skid_mesh, mat: skid_mat });

    // Effets : boule de feu (lumineuse) et fumée (grise, semi-transparente)
    commands.insert_resource(FxAssets {
        boom_mesh: meshes.add(Sphere::new(0.6)),
        boom_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.55, 0.1),
            emissive: LinearRgba::rgb(8.0, 3.0, 0.4),
            unlit: true,
            ..default()
        }),
        smoke_mesh: meshes.add(Sphere::new(0.35)),
        smoke_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.22, 0.22, 0.22, 0.55),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            ..default()
        }),
    });

    // Barre de vie : 100 petits carrés en haut au centre de l'écran
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|p| {
            p.spawn((
                Node {
                    column_gap: Val::Px(1.0),
                    padding: UiRect::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            ))
            .with_children(|row| {
                for i in 0..MAX_HP {
                    row.spawn((
                        Node {
                            width: Val::Px(5.0),
                            height: Val::Px(14.0),
                            ..default()
                        },
                        BackgroundColor(HP_GREEN),
                        HpPip(i),
                    ));
                }
            });
            // Vies restantes, sous la barre de vie
            p.spawn((
                Text::new(""),
                TextFont { font: fonts.bold.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.95, 0.2, 0.25)),
                LivesText,
            ));
        });
    commands.insert_resource(fonts);

    // Camion-PNJ avec rampe, posé dans la zone neutre
    spawn_truck(&mut commands, &asset_server);
    commands.insert_resource(Ground {
        obstacles: vec![build_truck_obstacle(
            TRUCK_START_ANGLE,
            track_height(TRUCK_START_ANGLE),
            0.0,
            [RAMP_REST_ANGLE; 2],
        )],
        terrain,
    });
}

/// Pose une paire de traces de pneus (gauche/droite) autour d'un point.
/// La hauteur de chaque trace est prise sur le relief réel SOUS elle (piste
/// ou plateau du camion), légèrement au-dessus : avant, elle était calée sur
/// l'altitude de la caisse, qui au repos est un peu sous la route — les
/// traces étaient donc dessinées sous le bitume, invisibles.
fn spawn_skid_pair(
    commands: &mut Commands,
    skid: &SkidAssets,
    ground: &Ground,
    center: Vec3,
    right: Vec3,
    rotation: Quat,
) {
    for side in [-1.0_f32, 1.0] {
        let mut p = center + right * 0.85 * side;
        p.y = ground_height_at(ground, p.x, p.z) + 0.03;
        commands.spawn((
            Mesh3d(skid.mesh.clone()),
            MeshMaterial3d(skid.mat.clone()),
            Transform::from_translation(p)
                .with_rotation(rotation)
                .with_scale(Vec3::new(0.32, 1.0, 0.32)),
            SkidMark { spawned: Instant::now() },
        ));
    }
}

/// Pose un morceau de traînée continue entre deux points au sol : une bande
/// noire étirée de `a` à `b` et inclinée selon le relief. Mises bout à bout
/// frame après frame, ces bandes forment une trace de dérapage continue.
fn spawn_skid_strip(commands: &mut Commands, skid: &SkidAssets, ground: &Ground, a: Vec3, b: Vec3) {
    let ha = ground_height_at(ground, a.x, a.z);
    let hb = ground_height_at(ground, b.x, b.z);
    let dx = b.x - a.x;
    let dz = b.z - a.z;
    let len = (dx * dx + dz * dz).sqrt();
    if len < 0.01 {
        return;
    }
    // rotation_y(θ) envoie le +Z local sur (sin θ, 0, cos θ) : on aligne la
    // longueur de la bande sur le segment ; rotation_x(-p) relève +Z de p.
    let yaw = dx.atan2(dz);
    let pitch = ((hb - ha) / len).atan();
    let center = Vec3::new((a.x + b.x) / 2.0, (ha + hb) / 2.0 + 0.03, (a.z + b.z) / 2.0);
    commands.spawn((
        Mesh3d(skid.mesh.clone()),
        MeshMaterial3d(skid.mat.clone()),
        Transform::from_translation(center)
            .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch))
            // un léger recouvrement (+0.06) évite les jours entre deux bandes
            .with_scale(Vec3::new(0.3, 1.0, len + 0.06)),
        SkidMark { spawned: Instant::now() },
    ));
}

/// Suspension visuelle indépendante par roue (voiture du joueur local
/// uniquement — voir le commentaire sur `Wheel`).
///
/// Chaque roue connaît sa position locale (`local_xz`) sur la caisse ; on en
/// déduit sa position monde via la caisse + l'avant/droite de la voiture,
/// on échantillonne le relief à cet endroit précis (donc chaque roue "voit"
/// la bosse/le creux/la rampe du camion un peu avant ou après les autres
/// selon sa place sur la caisse), puis un ressort amorti indépendant fait
/// suivre la roue à ce relief. Le frein à main ajoute un petit "plongeon"
/// de l'avant, légèrement compensé à l'arrière.
fn update_wheel_suspension(
    time: Res<Time>,
    car_q: Query<(Entity, &LocalCar), Without<Wheel>>,
    mut wheel_q: Query<(&Parent, &mut Transform, &mut Wheel)>,
) {
    let Ok((car_entity, car)) = car_q.get_single() else { return };
    let dt = time.delta_secs().min(0.05);
    for (parent, mut tf, mut wheel) in &mut wheel_q {
        if parent.get() != car_entity {
            continue;
        }
        // Débattement calculé par la physique pour cette roue (ordre de
        // CAR_WHEELS : avant-gauche, avant-droite, arrière-gauche, arrière-droite),
        // suivi par un petit ressort purement visuel pour l'adoucir.
        let k = (if wheel.local_xz.y < 0.0 { 0 } else { 2 }) + (if wheel.local_xz.x < 0.0 { 0 } else { 1 });
        let target = car.wheel_offset[k];
        let a = WHEEL_SPRING_K * (target - wheel.offset) - WHEEL_SPRING_DAMP * wheel.vel;
        wheel.vel += a * dt;
        wheel.offset = (wheel.offset + wheel.vel * dt).clamp(WHEEL_TRAVEL_MIN, WHEEL_TRAVEL_MAX);
        tf.translation.y = wheel.base_y + wheel.offset;
    }
}

/// Oriente toutes les roues : braquage (roues avant des voitures, roues de
/// cabine du camion) puis rotation autour de l'essieu (x local), d'un angle
/// égal à la distance parcourue divisée par le rayon de la roue. À l'arrêt,
/// la vitesse est nulle : les roues ne tournent pas.
fn update_wheel_rotation(
    time: Res<Time>,
    vehicles: Query<(&SpinSpeed, Option<&CarSteer>)>,
    mut wheels: Query<(&Parent, &mut Transform, &mut WheelRot)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (parent, mut tf, mut wheel) in &mut wheels {
        let Ok((speed, steer)) = vehicles.get(parent.get()) else { continue };
        // En avançant (vers -z), le haut de la roue part vers l'avant :
        // rotation négative autour de +x
        wheel.spin = (wheel.spin - speed.0 / wheel.radius.max(0.05) * dt).rem_euclid(TAU);
        let steer_angle = if wheel.steers { steer.map_or(0.0, |s| s.angle) } else { wheel.fixed_steer };
        tf.rotation = Quat::from_rotation_y(steer_angle) * Quat::from_rotation_x(wheel.spin) * wheel.lying;
    }
}

/// Retire les traces de pneus les plus anciennes, et garde les autres
/// collées au sol (qui peut s'être creusé d'ornières depuis leur pose).
fn despawn_old_skids(
    mut commands: Commands,
    ground: Res<Ground>,
    mut q: Query<(Entity, &SkidMark, &mut Transform)>,
) {
    let now = Instant::now();
    for (entity, mark, mut tf) in &mut q {
        if now.duration_since(mark.spawned) > SKID_LIFETIME {
            commands.entity(entity).despawn();
        } else {
            let p = tf.translation;
            tf.translation.y = ground_height_at(&ground, p.x, p.z) + 0.03;
        }
    }
}

/// Remet la voiture à plat sur ses roues, à une position et un cap donnés,
/// sans vitesse.
fn place_car(tf: &mut Transform, car: &mut LocalCar, pos: Vec3, yaw: f32) {
    car.yaw = yaw;
    car.rot = Quat::from_rotation_y(yaw);
    car.vel = Vec3::ZERO;
    car.ang_vel = Vec3::ZERO;
    car.speed = 0.0;
    car.no_wheel_time = 0.0;
    car.flipped = false;
    car.skid_prev = None;
    car.contact_modes = [CONTACT_NONE; BODY_POINT_COUNT + 4];
    car.last_angle = pos.z.atan2(pos.x);
    tf.translation = pos;
    tf.rotation = car.rot;
}

fn drive(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut net: ResMut<Net>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    skid: Res<SkidAssets>,
    ground: Res<Ground>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel_events: EventReader<MouseWheel>,
    choice: Res<CarChoice>,
    mut screen: ResMut<Screen>,
    mut q: Query<(&mut Transform, &mut LocalCar, &mut CarSteer, &mut CarStatus, &mut SpinSpeed)>,
    others: Query<(&Transform, &CarStatus, &RemoteMotion), (With<RemoteCar>, Without<LocalCar>)>,
) {
    // Molette : on lit TOUS les évènements de la frame (même si on sort plus
    // tôt), et on ne garde que le sens global du défilement.
    let scroll: f32 = wheel_events.read().map(|e| e.y).sum();
    let Ok((mut tf, mut car, mut car_steer, mut car_status, mut spin_speed)) = q.get_single_mut() else { return };
    let Some(index) = net.my_index else { return };
    // Rien ne bouge en dehors d'une partie (menus, écran de fin)
    if *screen != Screen::Playing {
        return;
    }
    let Some(model) = choice.0 else { return };
    let dt = time.delta_secs().min(0.05);

    // (Re)placement sur la grille quand on connait notre numéro de joueur
    if car.placed_as != Some(index) {
        let (pos, yaw) = start_slot(index);
        let h = ground_height_at(&ground, pos.x, pos.z);
        place_car(&mut tf, &mut car, Vec3::new(pos.x, h, pos.z), yaw);
        car.progress = 0.0;
        car.laps = 0;
        car.lap_time = 0.0;
        car.last = None;
        car.best = None;
        car.placed_as = Some(index);
        car.inv_booster = 0;
        car.inv_oil = 0;
        car.inv_rocket = 0;
        car.selected = ItemKind::Booster;
        car.boost_timer = None;
        car.stun_timer = None;
        car.zone = Zone::Pickup;
        car.use_armed = false;
        car.skid_timer = 0.0;
        car.hp = MAX_HP;
        car.immune = 0.0;
        car.dead = false;
        car.dead_wait = 0.0;
        car.hit_cooldown = 0.0;
        car.lives = START_LIVES;
        if let Some(m) = materials.get_mut(&car.body) {
            m.base_color = color_for(index);
        }
        return;
    }

    // ── Points de vie : minuteries, et réapparition après une mise hors service ──
    car.immune = (car.immune - dt).max(0.0);
    car.hit_cooldown = (car.hit_cooldown - dt).max(0.0);
    if car.dead {
        if car.vel.length() < 0.5 {
            car.dead_wait += dt;
        }
        // Espace : on passe la "cinématique" de la voiture qui fume
        if (car.dead_wait >= RESPAWN_DELAY || keys.just_pressed(KeyCode::Space)) && car.lives == 0 {
            // Plus aucune vie : fin de partie
            *screen = Screen::GameOver;
            return;
        }
        if car.dead_wait >= RESPAWN_DELAY || keys.just_pressed(KeyCode::Space) {
            // Réapparition au milieu de la ligne d'arrivée, dans le sens de la course
            let (x, z) = ((INNER_R + OUTER_R) / 2.0, 0.0);
            let h = ground_height_at(&ground, x, z);
            place_car(&mut tf, &mut car, Vec3::new(x, h, z), PI);
            car.progress = 0.0; // le tour en cours repart de la ligne
            car.stun_timer = None;
            car.boost_timer = None;
            car.hp = MAX_HP;
            car.dead = false;
            car.dead_wait = 0.0;
            car.immune = IMMUNITY_DURATION;
            car_status.0 = car.status();
            net.my_state = make_state(&tf, car_status.0, model);
            return;
        }
    }

    // ── Voiture retournée : Espace la remet sur ses roues au centre de la piste ──
    if car.flipped && keys.just_pressed(KeyCode::Space) {
        let a = tf.translation.z.atan2(tf.translation.x);
        let r = (INNER_R + OUTER_R) / 2.0;
        let (x, z) = (r * a.cos(), r * a.sin());
        let h = ground_height_at(&ground, x, z);
        place_car(&mut tf, &mut car, Vec3::new(x, h + 0.3, z), PI - a);
        car.immune = car.immune.max(FLIP_IMMUNITY);
        car_status.0 = car.status();
        net.my_state = make_state(&tf, car_status.0, model);
        return;
    }

    let forward = Vec3::new(-car.yaw.sin(), 0.0, -car.yaw.cos());

    // ── Zone de la piste : vert = ramassage, neutre = rien, rouge = utilisation ──
    let pos2 = Vec2::new(tf.translation.x, tf.translation.z);
    let zone_angle = normalize_angle(pos2.y.atan2(pos2.x));
    let prev_zone = car.zone;
    car.zone = zone_at(zone_angle);
    // Les objets ne s'activent que si l'on entre dans la zone rouge par la
    // fin de la zone grise. Y entrer à reculons depuis la zone verte (l'autre
    // bord de la zone rouge) ne compte pas ; ressortir de la zone rouge
    // désarme, il faudra y rentrer de nouveau par la zone grise.
    if car.zone == Zone::Use && prev_zone == Zone::Neutral {
        car.use_armed = true;
    } else if car.zone != Zone::Use {
        car.use_armed = false;
    }

    match car.zone {
        Zone::Pickup => {
            // Dans la zone verte, on reçoit automatiquement un exemplaire de
            // chacun des trois objets (au plus un de chaque type).
            car.inv_booster = 1;
            car.inv_oil = 1;
            car.inv_rocket = 1;
        }
        Zone::Use => {
            // Sélection : molette (haut = précédent, bas = suivant) ou 1/2/3.
            const ORDER: [ItemKind; 3] = [ItemKind::Booster, ItemKind::Oil, ItemKind::Rocket];
            let cur = ORDER.iter().position(|k| *k == car.selected).unwrap_or(0);
            if scroll < 0.0 {
                car.selected = ORDER[(cur + 1) % 3];
            } else if scroll > 0.0 {
                car.selected = ORDER[(cur + 2) % 3];
            }
            if keys.just_pressed(KeyCode::Digit1) {
                car.selected = ItemKind::Booster;
            }
            if keys.just_pressed(KeyCode::Digit2) {
                car.selected = ItemKind::Oil;
            }
            if keys.just_pressed(KeyCode::Digit3) {
                car.selected = ItemKind::Rocket;
            }

            // Utilisation : clic gauche sur l'objet sélectionné
            if car.use_armed && !car.dead && mouse.just_pressed(MouseButton::Left) {
                match car.selected {
                    ItemKind::Booster if car.inv_booster > 0 => {
                        car.inv_booster -= 1;
                        car.boost_timer = Some(Timer::from_seconds(BOOST_DURATION, TimerMode::Once));
                    }
                    ItemKind::Oil if car.inv_oil > 0 => {
                        car.inv_oil -= 1;
                        let drop_pos = pos2 - Vec2::new(forward.x, forward.z) * ITEM_DROP_BEHIND;
                        request_item_use(&mut net, 1, drop_pos, Vec2::ZERO);
                    }
                    ItemKind::Rocket if car.inv_rocket > 0 => {
                        car.inv_rocket -= 1;
                        let fire_pos = pos2 + Vec2::new(forward.x, forward.z) * ITEM_FIRE_AHEAD;
                        request_item_use(&mut net, 2, fire_pos, Vec2::new(forward.x, forward.z));
                    }
                    _ => {} // rien en stock pour cet objet
                }
            }
        }
        Zone::Neutral => {}
    }

    // ── Effet "flaque d'huile" : on glisse et on ralentit tant qu'on est dedans ──
    let in_oil = net.oil.iter().any(|o| o.pos.distance(pos2) < OIL_RADIUS);

    // (Roquettes : c'est l'hôte qui décide des explosions, voir
    // `host_simulate_items` ; les dégâts sont appliqués dans `apply_booms`.)
    let stunned = car
        .stun_timer
        .as_mut()
        .map(|t| !t.tick(Duration::from_secs_f32(dt)).finished())
        .unwrap_or(false);
    if car.stun_timer.as_ref().is_some_and(Timer::finished) {
        car.stun_timer = None;
    }

    // Commandes (KeyCode = position physique : WASD sur QWERTY = ZQSD sur AZERTY)
    // Hors service : plus d'accélérateur ni de marche arrière, la voiture
    // roule sur son élan puis s'immobilise.
    let dead = car.dead;
    let throttle = !dead && !stunned && (keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp));
    let brake = !dead && !stunned && (keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown));
    let left = keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft);
    let right_key = keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight);
    let handbrake = keys.pressed(KeyCode::Space) && !car.flipped;

    let boosting = !dead
        && car
            .boost_timer
            .as_mut()
            .map(|t| !t.tick(Duration::from_secs_f32(dt)).finished())
            .unwrap_or(false);
    if car.boost_timer.as_ref().is_some_and(Timer::finished) {
        car.boost_timer = None;
    }

    // Braquage des roues avant : moins fort à haute vitesse (comme un vrai
    // volant qu'on tourne moins vite), lissé dans le temps.
    let steer = if stunned { 0.0 } else { (left as i32 - right_key as i32) as f32 };
    let max_steer = STEER_VIS_MAX / (1.0 + car.speed.abs() / 18.0);
    car_steer.angle += (steer * max_steer - car_steer.angle) * (1.0 - (-10.0 * dt).exp());
    let steer_a = car_steer.angle;

    // ───────────── Physique 3D : corps rigide ─────────────
    // dimensions physiques du modèle choisi (voir `car_dims`)
    let dims = car_dims(model);
    let com_y = dims.com_y;
    let wheel_r = dims.wheel_r;
    let body_points = dims.body_points();
    let mut modes = car.contact_modes;
    let com_local = Vec3::new(0.0, com_y, 0.0);
    let mut rot = car.rot;
    let mut com = tf.translation + rot * com_local;
    let mut v = car.vel;
    let mut w = car.ang_vel;
    let x_rest = GRAVITY / (4.0 * WHEEL_K); // compression au repos de chaque ressort
    let h = dt / PHYS_SUBSTEPS as f32;
    let mut wheel_contact = [false; 4];
    let mut wheel_on_platform = [false; 4];
    let mut wheel_x = [0.0_f32; 4];
    let mut body_contact = false;
    let mut body_impact = 0.0_f32;
    let mut was_grounded = car.no_wheel_time == 0.0;
    let vy_before = car.vel.y; // pour le son d'atterrissage

    for _ in 0..PHYS_SUBSTEPS {
        let mut force = Vec3::new(0.0, -GRAVITY, 0.0);
        let mut torque = Vec3::ZERO;
        let up = rot * Vec3::Y;
        let car_fwd = rot * Vec3::NEG_Z;
        let flat_fwd = Vec3::new(car_fwd.x, 0.0, car_fwd.z).normalize_or_zero();
        // Si la voiture est sur le camion, tout se mesure par rapport à lui :
        // sa vitesse, et sa rotation (il tourne en rond, son cap change sans cesse)
        let (_, pv2, pw) = ground_support_at(&ground, com.x, com.z);
        let platform_v = Vec3::new(pv2.x, 0.0, pv2.y);
        let platform_yaw_rate = -pw; // cap du camion = PI - angle : il diminue
        let speed_now = (v - platform_v).dot(flat_fwd);
        wheel_contact = [false; 4];
        wheel_on_platform = [false; 4];

        // ── Roues : ressort de suspension + adhérence des pneus ──
        for (k, (wx, wz)) in dims.wheels.into_iter().enumerate() {
            let r = rot * Vec3::new(wx, wheel_r - com_y, wz);
            let center = com + r;
            let (gh, gvel2, _) = ground_support_at(&ground, center.x, center.z);
            let x = wheel_r + x_rest - (center.y - gh);
            wheel_x[k] = x;
            // Pas de contact : roue en l'air, voiture couchée/retournée, ou
            // sol beaucoup trop haut d'un coup (c'est un mur, pas une pente)
            // Sur un obstacle (camion) : si la roue est entrée dans sa paroi plus
            // qu'elle n'est posée dessus, on l'en ressort par le côté au lieu de
            // la porter. (Sur la piste, jamais : le relief n'a pas de paroi, la
            // roue est toujours portée, même très enfoncée à haute vitesse.)
            let mi = BODY_POINT_COUNT + k;
            match obstacle_box_contact(&ground, center - Vec3::Y * wheel_r) {
                None => modes[mi] = CONTACT_NONE,
                Some((depth, push)) => {
                    if modes[mi] == CONTACT_NONE {
                        // elle vient d'y entrer : par le dessus ou par une paroi ?
                        modes[mi] = if push.length() * 2.0 < depth { CONTACT_SIDE } else { CONTACT_TOP };
                    }
                    if modes[mi] == CONTACT_SIDE {
                        let pv = v + w.cross(r);
                        let n = Vec3::new(push.x, 0.0, push.y).normalize_or_zero();
                        let f = n * (BODY_K * push.length() - BODY_C * pv.dot(n)).max(0.0);
                        force += f;
                        torque += r.cross(f);
                        continue;
                    }
                }
            }
            if up.y < 0.3 || x <= 0.0 {
                continue;
            }
            wheel_contact[k] = true;
            // (le sol bouge sous cette roue : elle est sur le camion)
            wheel_on_platform[k] = gvel2 != Vec2::ZERO;
            let contact = Vec3::new(center.x, gh, center.z);
            let rc = contact - com;
            // Vitesse du point de contact par rapport au sol (qui peut bouger : le camion)
            let gvy = if gvel2 != Vec2::ZERO { ground_vertical_velocity(&ground, center.x, center.z) } else { 0.0 };
            let vp = v + w.cross(rc) - Vec3::new(gvel2.x, gvy, gvel2.y);

            let mut n_force = WHEEL_K * x - WHEEL_C * vp.y;
            if x > WHEEL_BUMP_STOP {
                n_force += WHEEL_K * 12.0 * (x - WHEEL_BUMP_STOP);
            }
            let n_force = n_force.max(0.0);

            // Directions du pneu (à plat) : avant de la roue, et sa droite
            let is_front = wz < 0.0;
            let wheel_dir = if is_front { rot * (Quat::from_rotation_y(steer_a) * Vec3::NEG_Z) } else { car_fwd };
            let f = Vec3::new(wheel_dir.x, 0.0, wheel_dir.z).normalize_or_zero();
            let side = f.cross(Vec3::Y);
            let v_long = vp.dot(f);
            let v_lat = vp.dot(side);

            // Adhérence
            let mut mu_lat = MU_LAT_BASE + MU_LAT_PER_SPEED * speed_now.abs();
            let mut mu_long = MU_LONG;
            if in_oil {
                mu_lat *= 0.3;
                mu_long *= 0.3;
            }
            if handbrake && !is_front {
                mu_lat *= HANDBRAKE_REAR_GRIP;
            }
            if stunned {
                mu_lat *= 0.4;
            }
            let f_lat = (-v_lat * TIRE_LAT_STIFF).clamp(-mu_lat * n_force, mu_lat * n_force);

            // Moteur / freins (4 roues motrices)
            let f_long = if boosting {
                BOOST_ACCEL / 4.0 * ((BOOST_SPEED - v_long) / 3.0).clamp(0.0, 1.0)
            } else if handbrake && !is_front {
                -v_long * 30.0 // roues arrière bloquées
            } else if throttle {
                ACCEL / 4.0 * ((MAX_SPEED - v_long) / 3.0).clamp(0.0, 1.0)
            } else if brake && speed_now > 1.0 {
                -(BRAKE / 4.0).min(v_long.abs() * 20.0) * v_long.signum()
            } else if brake {
                // marche arrière, limitée à 30 % de la vitesse max
                -ACCEL / 4.0 * 0.6 * ((MAX_SPEED * 0.3 + v_long) / 2.0).clamp(0.0, 1.0)
            } else {
                // roue libre (moteur mort : ça freine nettement plus)
                let drag = (if dead { DRAG * 2.5 } else { DRAG }) / 4.0;
                -drag.min(v_long.abs() * 10.0) * v_long.signum()
            };
            let f_long = f_long.clamp(-mu_long * n_force, mu_long * n_force);

            let fw = Vec3::Y * n_force + f * f_long;
            force += fw;
            torque += rc.cross(fw);
            // force latérale appliquée plus haut (voir LAT_FORCE_RAISE)
            let fl = side * f_lat;
            force += fl;
            torque += (rc + up * (com_y * LAT_FORCE_RAISE)).cross(fl);
        }

        let grounded = wheel_contact.iter().filter(|c| **c).count();
        if grounded >= 2 {
            force -= up * (DOWNFORCE * speed_now * speed_now);
        }
        if grounded == 0 {
            force.y -= AIR_EXTRA_GRAVITY;
            let pitch_axis = rot * Vec3::X;
            // Décollage : on bride la vitesse verticale vers le haut, et la
            // vitesse de bascule avant/arrière
            if was_grounded {
                if v.y > MAX_TAKEOFF_VY {
                    v.y = MAX_TAKEOFF_VY;
                }
                let wp = w.dot(pitch_axis);
                let clamped = wp.clamp(-MAX_TAKEOFF_PITCH_RATE, MAX_TAKEOFF_PITCH_RATE);
                w += pitch_axis * (clamped - wp);
            }
            // En vol : le tangage revient doucement à plat (seulement le tangage)
            let level = up.cross(Vec3::Y).dot(pitch_axis);
            torque += pitch_axis * (level * AIR_PITCH_LEVEL - w.dot(pitch_axis) * AIR_PITCH_DAMP);
        }
        was_grounded = grounded > 0;
        if grounded >= 2 && !stunned {
            // Aide au braquage : on amène la vitesse de rotation autour de
            // l'axe vertical de la voiture vers celle demandée par le volant
            let dir = if speed_now >= 0.0 { 1.0 } else { -1.0 };
            let ramp = (speed_now.abs() / 8.0).min(1.0);
            let boost = if handbrake { 1.6 } else { 1.0 };
            // (sur le camion, "ne pas tourner" veut dire tourner avec lui)
            let target = steer * STEER_RATE * ramp * dir * boost + platform_yaw_rate;
            torque += up * ((target - w.dot(up)) * YAW_ASSIST * INERTIA.y);
        }
        if grounded >= 3 {
            // Rappel vers l'horizontale + amortissement du roulis/tangage
            torque += up.cross(Vec3::Y) * UPRIGHT_K;
            let w_tilt = w - up * w.dot(up);
            torque -= w_tilt * UPRIGHT_DAMP;
        }

        // ── Caisse au contact du sol (toit, flancs, pare-chocs...) ──
        for (pk, pl) in body_points.into_iter().enumerate() {
            let r = rot * (pl - com_local);
            let pt = com + r;
            let (gh, gvel2, _) = ground_support_at(&ground, pt.x, pt.z);
            let depth = gh - pt.y;
            // Point de la caisse dans un obstacle (camion) : on regarde PAR OÙ il
            // y est entré, au moment où il y entre (enfoncement encore minime) :
            // par le dessus, il est porté comme sur le sol ; par une paroi, il est
            // repoussé à plat vers l'extérieur. Ce choix est gardé tant que le
            // point reste dedans : une voiture qui retombe à cheval sur le bord
            // du plateau reste portée par la partie posée dessus, au lieu d'être
            // poussée de côté et de traverser le plateau.
            match obstacle_box_contact(&ground, pt) {
                None => modes[pk] = CONTACT_NONE,
                Some((odepth, push)) => {
                    if modes[pk] == CONTACT_NONE {
                        modes[pk] = if push.length() * 2.0 < odepth { CONTACT_SIDE } else { CONTACT_TOP };
                    }
                    if modes[pk] == CONTACT_SIDE {
                        let pv = v + w.cross(r) - Vec3::new(gvel2.x, 0.0, gvel2.y);
                        let n = Vec3::new(push.x, 0.0, push.y).normalize_or_zero();
                        let f = n * (BODY_K * push.length() - BODY_C * pv.dot(n)).max(0.0);
                        force += f;
                        torque += r.cross(f);
                        continue;
                    }
                }
            }
            if depth <= 0.0 {
                continue;
            }
            body_contact = true;
            let gvy = if gvel2 != Vec2::ZERO { ground_vertical_velocity(&ground, pt.x, pt.z) } else { 0.0 };
            let vp = v + w.cross(r) - Vec3::new(gvel2.x, gvy, gvel2.y);
            body_impact = body_impact.max(-vp.y);
            let n = (BODY_K * depth - BODY_C * vp.y).max(0.0);
            let vt = Vec3::new(vp.x, 0.0, vp.z);
            let vt_len = vt.length();
            let ft = if vt_len > 1e-4 { -vt / vt_len * (BODY_MU * n).min(vt_len * 20.0) } else { Vec3::ZERO };
            let fb = Vec3::Y * n + ft;
            force += fb;
            torque += r.cross(fb);
        }

        // Flaque d'huile : on perd de la vitesse au-delà d'un seuil
        if in_oil && speed_now > OIL_MAX_SPEED {
            force -= flat_fwd * (speed_now - OIL_MAX_SPEED) * 3.0;
        }
        // Roquette : la voiture part en toupie
        if stunned {
            torque += up * 3.0;
        }

        // Intégration (vitesse puis position) ; l'inertie est donnée dans le
        // repère de la voiture, on y ramène donc le couple
        v += force * h;
        let tl = rot.inverse() * torque;
        let al = Vec3::new(tl.x / INERTIA.x, tl.y / INERTIA.y, tl.z / INERTIA.z);
        w += (rot * al) * h;
        // léger frein sur les rotations, mesurées par rapport au camion si on est dessus
        let w_base = Vec3::Y * platform_yaw_rate;
        w = w_base + (w - w_base) * (-ANG_DAMP * h).exp();
        com += v * h;
        rot = (Quat::from_scaled_axis(w * h) * rot).normalize();
    }

    car.contact_modes = modes;

    // ── Murs : on repousse la voiture dans la piste ──
    let r = Vec2::new(com.x, com.z).length();
    let (r_min, r_max) = (INNER_R + CAR_MARGIN, OUTER_R - CAR_MARGIN);
    if r < r_min || r > r_max {
        let radial = Vec2::new(com.x, com.z) / r.max(0.001);
        let vr = v.x * radial.x + v.z * radial.y;
        let into = if r > r_max { vr } else { -vr };
        car.impact(into);
        let toward_wall = if r > r_max { radial } else { -radial };
        trip(&mut w, rot, Vec3::new(toward_wall.x, 0.0, toward_wall.y), into);
        let k = r.clamp(r_min, r_max) / r;
        com.x *= k;
        com.z *= k;
        if into > 0.0 {
            // on annule la vitesse vers le mur (petit rebond), et frottement
            v.x -= radial.x * vr * 1.2;
            v.z -= radial.y * vr * 1.2;
        }
        let damp = (-2.0 * dt).exp();
        v.x *= damp;
        v.z *= damp;
    }

    // Vitesse du camion à un endroit donné (pour mesurer un choc avec lui)
    let truck_vel_at = |p: Vec2| -> Vec2 {
        ground.obstacles.first().map_or(Vec2::ZERO, |o| Vec2::new(-p.y, p.x) * o.angular_velocity)
    };

    // ── Parties solides des obstacles (cabine du camion) ──
    let mut pos_xz = Vec2::new(com.x, com.z);
    let before_xz = pos_xz;
    if resolve_obstacle_collisions(&ground, &mut pos_xz) {
        let n = (pos_xz - before_xz).normalize_or_zero(); // vers l'extérieur
        let rel = Vec2::new(v.x, v.z) - truck_vel_at(pos_xz);
        let vn = rel.dot(n);
        car.impact(-vn);
        trip(&mut w, rot, Vec3::new(-n.x, 0.0, -n.y), -vn);
        if vn < 0.0 {
            v.x -= n.x * vn;
            v.z -= n.y * vn;
        }
        com.x = pos_xz.x;
        com.z = pos_xz.y;
    }

    // ── Flancs du camion : on ne monte que par les rampes (on peut redescendre
    // par le côté). La voiture glisse le long du flanc comme le long d'un mur.
    let old_com = tf.translation + car.rot * com_local;
    let old_xz = Vec2::new(old_com.x, old_com.z);
    let mut pos_xz = Vec2::new(com.x, com.z);
    let bottom_y = com.y - com_y;
    if let Some(n) = block_side_entry(&ground, old_xz, &mut pos_xz, bottom_y) {
        com.x = pos_xz.x;
        com.z = pos_xz.y;
        let rel = Vec2::new(v.x, v.z) - truck_vel_at(pos_xz);
        car.impact(-rel.dot(n));
        let vn = v.x * n.x + v.z * n.y;
        if vn < 0.0 {
            v.x -= n.x * vn;
            v.z -= n.y * vn;
        }
    }

    // ── Collisions entre voitures ──
    // Chaque joueur gère SA voiture : il se fait repousser par les autres et
    // encaisse les dégâts du choc ; l'autre joueur fait de même de son côté.
    // Une voiture invulnérable traverse les autres (et inversement).
    if car.immune <= 0.0 {
        for (otf, ostatus, omotion) in &others {
            if ostatus.0 == STATUS_IMMUNE {
                continue;
            }
            let d = Vec2::new(com.x - otf.translation.x, com.z - otf.translation.z);
            let dist = d.length();
            if dist >= CAR_COLLIDE_DIST || dist < 1e-3 {
                continue;
            }
            let n = d / dist; // de l'autre voiture vers la nôtre
            com.x += n.x * (CAR_COLLIDE_DIST - dist);
            com.z += n.y * (CAR_COLLIDE_DIST - dist);
            let rel = Vec2::new(v.x, v.z) - omotion.vel;
            let vn = rel.dot(n);
            if vn < 0.0 {
                car.impact(-vn);
                trip(&mut w, rot, Vec3::new(-n.x, 0.0, -n.y), -vn);
                v.x -= n.x * vn;
                v.z -= n.y * vn;
                // un choc latéral fait aussi un peu tourner la voiture
                w.y += (n.x * vn) * 0.05;
            }
        }
    }

    // Retombée brutale sur la caisse (toit, flanc) : ça abîme aussi
    if body_impact > 0.0 {
        car.impact(body_impact);
    }

    // ── Résultats de la physique ──
    car.rot = rot;
    car.vel = v;
    car.ang_vel = w;
    let pos = com - rot * com_local;
    let car_fwd = rot * Vec3::NEG_Z;
    if car_fwd.x.abs() + car_fwd.z.abs() > 0.05 {
        car.yaw = (-car_fwd.x).atan2(-car_fwd.z);
    }
    let forward = Vec3::new(-car.yaw.sin(), 0.0, -car.yaw.cos());
    car.speed = v.dot(forward);
    // Les roues tournent selon la vitesse PAR RAPPORT AU SOL sous elles : sur
    // le camion qui roule, une voiture garée a la vitesse du camion mais ses
    // roues, elles, ne doivent pas tourner.
    let (_, ground_vel, _) = ground_support_at(&ground, pos.x, pos.z);
    spin_speed.0 = (v - Vec3::new(ground_vel.x, 0.0, ground_vel.y)).dot(forward);

    // ── Pour les sons : glissade des pneus, frottement de la caisse, accélérateur ──
    {
        let rel = v - Vec3::new(ground_vel.x, 0.0, ground_vel.y);
        let side = Vec3::new(-forward.z, 0.0, forward.x);
        let on_wheels = wheel_contact.iter().any(|c| *c);
        let slide = ((rel.dot(side).abs() - 2.5) / 8.0).clamp(0.0, 1.0);
        let fwd_speed = rel.dot(forward);
        let braking = if handbrake && fwd_speed.abs() > 4.0 {
            (fwd_speed.abs() / 20.0).clamp(0.4, 1.0)
        } else if brake && fwd_speed > 10.0 {
            ((fwd_speed - 10.0) / 20.0).clamp(0.2, 0.8)
        } else {
            0.0
        };
        car.snd_skid = if on_wheels { slide.max(braking) } else { 0.0 };
        car.snd_scrape = if body_contact { (rel.length() / 15.0).clamp(0.0, 1.0) } else { 0.0 };
        car.snd_throttle = throttle || boosting;
        // Boue : les roues roulent sur la piste (pas sur le camion), plus fort
        // avec la vitesse et sur un sol déjà labouré
        let on_ground = wheel_contact.iter().zip(wheel_on_platform.iter()).any(|(c, p)| *c && !*p);
        car.snd_mud = if on_ground {
            let wear = ground.terrain.wear_at(pos.x, pos.z);
            (rel.length() / MAX_SPEED).clamp(0.0, 1.0) * (0.35 + 0.65 * wear)
        } else {
            0.0
        };
    }

    // Débattement de chaque roue, pour l'affichage (roue pendante en l'air)
    for k in 0..4 {
        car.wheel_offset[k] = if wheel_contact[k] {
            (wheel_x[k] - x_rest).clamp(WHEEL_TRAVEL_MIN, WHEEL_TRAVEL_MAX)
        } else {
            WHEEL_TRAVEL_MIN
        };
    }

    // En l'air / atterrissage / retourné
    let airborne = !wheel_contact.iter().any(|c| *c);
    let just_landed = !airborne && car.no_wheel_time > 0.25;
    if just_landed {
        car.snd_land = (-vy_before).max(car.snd_land);
    }
    if airborne {
        car.no_wheel_time += dt;
    } else {
        car.no_wheel_time = 0.0;
    }
    car.flipped = airborne && body_contact && car.no_wheel_time > FLIP_DELAY;

    // Les 4 roues sur le camion : on récupère 1 point de vie par seconde
    let on_platform = wheel_on_platform.iter().all(|p| *p);
    if on_platform && !car.dead && car.hp < MAX_HP {
        car.heal_acc += dt;
        while car.heal_acc >= 1.0 {
            car.heal_acc -= 1.0;
            car.hp = (car.hp + 1).min(MAX_HP);
        }
    } else {
        car.heal_acc = 0.0;
    }
    // Pas de traces de pneus sur le camion (une roue arrière dessus suffit)
    let rear_on_platform = wheel_on_platform[2] || wheel_on_platform[3];

    // ── Traces de pneus : à l'atterrissage d'un saut, et en continu pendant un dérapage ──
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    let mark_rot = Quat::from_rotation_y(car.yaw);
    if just_landed && !rear_on_platform {
        spawn_skid_pair(&mut commands, &skid, &ground, pos, right, mark_rot);
        car.skid_timer = SKID_INTERVAL;
    }
    // Frein à main, ou frein normal appuyé alors qu'on roule encore vite en
    // avant ; ou pneus qui glissent franchement de côté (dérapage)
    let lateral_slip = (v.dot(right)).abs();
    let braking_hard = !airborne
        && !rear_on_platform
        && ((handbrake && car.speed.abs() > SKID_HANDBRAKE_SPEED)
            || (brake && car.speed > SKID_BRAKE_SPEED)
            || lateral_slip > SKID_SLIP_SPEED);
    car.skid_timer -= dt;
    if braking_hard {
        // Traînée continue derrière les deux roues arrière : on relie le point
        // précédent au point actuel par une bande, dès qu'on a avancé d'au
        // moins 25 cm (inutile de poser une bande par frame à basse vitesse).
        let rear = pos - forward * 1.2; // essieu arrière (z local +1.2 = derrière)
        let cur = [rear - right * 0.95, rear + right * 0.95];
        let prev_opt = car.skid_prev;
        match prev_opt {
            Some(prev) => {
                let moved = Vec2::new(cur[0].x - prev[0].x, cur[0].z - prev[0].z).length();
                if moved > 0.25 {
                    for k in 0..2 {
                        spawn_skid_strip(&mut commands, &skid, &ground, prev[k], cur[k]);
                    }
                    car.skid_prev = Some(cur);
                }
            }
            None => car.skid_prev = Some(cur),
        }
    } else {
        car.skid_prev = None;
    }

    // Comptage des tours : on cumule l'angle parcouru autour du centre
    let angle = pos.z.atan2(pos.x);
    let mut delta = angle - car.last_angle;
    if delta > PI {
        delta -= TAU;
    } else if delta < -PI {
        delta += TAU;
    }
    car.last_angle = angle;
    car.progress = (car.progress + delta).max(0.0);
    car.lap_time += dt;
    if car.progress >= TAU {
        car.progress -= TAU;
        car.laps += 1;
        let lap = car.lap_time;
        car.last = Some(lap);
        car.best = Some(car.best.map_or(lap, |b| b.min(lap)));
        car.lap_time = 0.0;
    }

    tf.translation = pos;
    tf.rotation = rot;
    car_status.0 = car.status();
    net.my_state = make_state(&tf, car_status.0, model);
}

/// Choc violent (vitesse d'impact `speed` dans la direction `toward`, à plat) :
/// le bas de la voiture est arrêté net mais le haut continue sur sa lancée,
/// ce qui la fait basculer — d'où les tonneaux dans les gros accidents.
fn trip(w: &mut Vec3, rot: Quat, toward: Vec3, speed: f32) {
    if speed <= TRIP_SPEED {
        return;
    }
    let up = rot * Vec3::Y;
    let axis = up.cross(toward).normalize_or_zero();
    *w += axis * (speed - TRIP_SPEED) * 0.35;
}

/// État réseau d'une voiture : position, rotation complète, état
fn make_state(tf: &Transform, status: f32, model: u8) -> State {
    let p = tf.translation;
    let q = tf.rotation;
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, status, model as f32]
}

fn camera_follow(
    time: Res<Time>,
    car: Query<&Transform, (With<LocalCar>, Without<Camera3d>)>,
    mut cam: Query<&mut Transform, With<Camera3d>>,
) {
    let (Ok(car), Ok(mut cam)) = (car.get_single(), cam.get_single_mut()) else {
        return;
    };
    // La caméra ne suit que le cap de la voiture (pas son tangage ni son
    // roulis) : elle reste droite même quand la voiture fait des tonneaux.
    let f = car.rotation * Vec3::NEG_Z;
    let yaw = if f.x.abs() + f.z.abs() > 0.05 { (-f.x).atan2(-f.z) } else { 0.0 };
    let target = car.translation + Quat::from_rotation_y(yaw) * Vec3::new(0.0, 4.5, 10.0);
    let k = 1.0 - (-10.0 * time.delta_secs()).exp();
    cam.translation = cam.translation.lerp(target, k);
    cam.look_at(car.translation + Vec3::Y * 1.2, Vec3::Y);
}

fn sync_remote_cars(
    mut commands: Commands,
    mut net: ResMut<Net>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    models: Res<CarModels>,
    ground: Res<Ground>,
    mut cars: Query<(
        Entity,
        &RemoteCar,
        &mut Transform,
        &mut CarSteer,
        &mut CarStatus,
        &mut RemoteMotion,
        &mut SpinSpeed,
    )>,
) {
    // Joueurs sans nouvelles depuis trop longtemps : on les oublie
    net.remote.retain(|_, (_, seen)| seen.elapsed() < TIMEOUT);

    let smooth = 1.0 - (-15.0 * time.delta_secs()).exp();
    let mut present: HashSet<u8> = HashSet::new();

    let dt = time.delta_secs().max(0.0001);
    for (entity, car, mut tf, mut car_steer, mut status, mut motion, mut spin_speed) in &mut cars {
        match net.remote.get(&car.index) {
            None => commands.entity(entity).despawn_recursive(),
            Some((s, _)) => {
                // Ce joueur a changé de voiture : on la recrée avec le bon modèle
                let model = (s[8].max(0.0) as u8).min(CAR_MODEL_COUNT - 1);
                if model != car.model {
                    commands.entity(entity).despawn_recursive();
                    continue;
                }
                present.insert(car.index);
                // Position et rotation complètes (sauts, tonneaux...) transmises par le réseau
                let target = Vec3::new(s[0], s[1], s[2]);
                let before = tf.translation;
                tf.translation = tf.translation.lerp(target, smooth);
                let v = Vec2::new(tf.translation.x - before.x, tf.translation.z - before.z) / dt;
                motion.vel = motion.vel.lerp(v, 0.3);
                // vitesse d'avancement (pour faire tourner les roues)
                let fwd = tf.rotation * Vec3::NEG_Z;
                let fwd = Vec2::new(fwd.x, fwd.z).normalize_or_zero();
                // (vitesse par rapport au sol sous la voiture : nulle si elle
                // est garée sur le camion qui roule)
                let (_, ground_vel, _) = ground_support_at(&ground, tf.translation.x, tf.translation.z);
                spin_speed.0 = (motion.vel - ground_vel).dot(fwd);
                status.0 = s[7];
                let q = Quat::from_xyzw(s[3], s[4], s[5], s[6]).normalize();
                tf.rotation = tf.rotation.slerp(q, smooth);

                // Braquage estimé à partir de la vitesse de rotation du cap
                // (cap affiché, déjà lissé : évite les à-coups des paquets réseau).
                let shown_yaw = tf.rotation.to_euler(EulerRot::YXZ).0;
                let mut dyaw = shown_yaw - car_steer.last_yaw;
                if dyaw > PI {
                    dyaw -= TAU;
                } else if dyaw < -PI {
                    dyaw += TAU;
                }
                car_steer.last_yaw = shown_yaw;
                let target = (dyaw / dt * 0.35).clamp(-STEER_VIS_MAX, STEER_VIS_MAX);
                car_steer.angle += (target - car_steer.angle) * (1.0 - (-8.0 * dt).exp());
            }
        }
    }

    // Nouveaux joueurs : on crée leur voiture
    for (&index, (s, _)) in net.remote.iter() {
        if present.contains(&index) {
            continue;
        }
        let transform = Transform::from_xyz(s[0], s[1], s[2])
            .with_rotation(Quat::from_xyzw(s[3], s[4], s[5], s[6]).normalize());
        let model = (s[8].max(0.0) as u8).min(CAR_MODEL_COUNT - 1);
        let (entity, _) = spawn_car(
            &mut commands,
            &mut meshes,
            &mut materials,
            &models,
            model,
            color_for(index),
            transform,
            false,
        );
        commands.entity(entity).insert((RemoteCar { index, model }, RemoteMotion { vel: Vec2::ZERO }));
    }
}

/// Affiche/retire les flaques d'huile et les roquettes selon la liste
/// synchronisée dans `Net` (simulée par l'hôte, répliquée aux clients).
/// Maillage d'une flaque d'huile qui épouse le sol : un disque découpé en
/// anneaux, chaque sommet posé à la hauteur du terrain sous lui (juste
/// au-dessus, pour ne pas clignoter avec la piste). Coordonnées relatives au
/// centre de la flaque, hauteurs absolues.
fn oil_mesh(terrain: &Terrain, center: Vec2) -> Mesh {
    const RINGS: usize = 6;
    const SEGS: usize = 28;
    let radius = 1.6;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let height = |dx: f32, dz: f32| terrain.height(center.x + dx, center.y + dz) + 0.035;
    let normal = |dx: f32, dz: f32| {
        let e = 0.2;
        let hx = height(dx + e, dz) - height(dx - e, dz);
        let hz = height(dx, dz + e) - height(dx, dz - e);
        Vec3::new(-hx, 2.0 * e, -hz).normalize()
    };
    positions.push([0.0, height(0.0, 0.0), 0.0]);
    normals.push(normal(0.0, 0.0).to_array());
    for ring in 1..=RINGS {
        let rr = radius * ring as f32 / RINGS as f32;
        for seg in 0..SEGS {
            let a = seg as f32 * TAU / SEGS as f32;
            let (dx, dz) = (rr * a.cos(), rr * a.sin());
            positions.push([dx, height(dx, dz), dz]);
            normals.push(normal(dx, dz).to_array());
        }
    }
    // index d'un sommet : 0 = centre, puis anneau par anneau
    let vid = |ring: usize, seg: usize| (1 + (ring - 1) * SEGS + seg % SEGS) as u32;
    let mut indices: Vec<u32> = Vec::new();
    for seg in 0..SEGS {
        // (a croissant = de +x vers +z : ordre choisi pour une face vers le haut)
        indices.extend_from_slice(&[0, vid(1, seg + 1), vid(1, seg)]);
    }
    for ring in 1..RINGS {
        for seg in 0..SEGS {
            let (a, b) = (vid(ring, seg), vid(ring, seg + 1));
            let (c, d) = (vid(ring + 1, seg), vid(ring + 1, seg + 1));
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

fn sync_item_visuals(
    mut commands: Commands,
    net: Res<Net>,
    ground: Res<Ground>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut oil_q: Query<(Entity, &OilVisual, &mut Transform), Without<RocketVisual>>,
    mut rocket_q: Query<(Entity, &RocketVisual, &mut Transform), Without<OilVisual>>,
) {
    let mut seen_oil: HashSet<u32> = HashSet::new();
    for (entity, ov, mut tf) in &mut oil_q {
        match net.oil.iter().find(|o| o.id == ov.id) {
            Some(o) => {
                seen_oil.insert(ov.id);
                tf.translation = Vec3::new(o.pos.x, 0.0, o.pos.y);
            }
            None => commands.entity(entity).despawn_recursive(),
        }
    }
    for o in net.oil.iter().filter(|o| !seen_oil.contains(&o.id)) {
        commands.spawn((
            Mesh3d(meshes.add(oil_mesh(&ground.terrain, o.pos))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.04, 0.04, 0.05),
                perceptual_roughness: 0.15, // brillant, comme de l'huile
                ..default()
            })),
            Transform::from_xyz(o.pos.x, 0.0, o.pos.y),
            OilVisual { id: o.id },
        ));
    }

    let mut seen_rocket: HashSet<u32> = HashSet::new();
    for (entity, rv, mut tf) in &mut rocket_q {
        match net.rockets.iter().find(|r| r.id == rv.id) {
            Some(r) => {
                seen_rocket.insert(rv.id);
                tf.translation = Vec3::new(r.pos.x, 0.6, r.pos.y);
            }
            None => commands.entity(entity).despawn_recursive(),
        }
    }
    for r in net.rockets.iter().filter(|r| !seen_rocket.contains(&r.id)) {
        commands.spawn((
            Mesh3d(meshes.add(Sphere::new(0.35))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.9, 0.2, 0.1),
                emissive: LinearRgba::rgb(1.6, 0.35, 0.1),
                ..default()
            })),
            Transform::from_xyz(r.pos.x, 0.6, r.pos.y),
            RocketVisual { id: r.id },
        ));
    }
}

fn fmt_time(t: Option<f32>) -> String {
    t.map_or("--".to_string(), |t| format!("{t:.2}s"))
}

const HP_GREEN: Color = Color::srgb(0.2, 0.85, 0.25);
const HP_RED: Color = Color::srgb(0.75, 0.1, 0.1);

/// Un carré de la barre de vie (son numéro, 0..MAX_HP)
#[derive(Component)]
struct HpPip(i32);

/// Texte des vies restantes (cœurs pleins / vides)
#[derive(Component)]
struct LivesText;

fn update_hp_bar(
    car: Query<&LocalCar>,
    mut pips: Query<(&HpPip, &mut BackgroundColor)>,
    mut lives: Query<&mut Text, With<LivesText>>,
) {
    let Ok(car) = car.get_single() else { return };
    if let Ok(mut t) = lives.get_single_mut() {
        let hearts: String = (0..START_LIVES)
            .map(|i| if i < car.lives { "♥" } else { "♡" })
            .collect::<Vec<_>>()
            .join(" ");
        let want = format!("Vies  {hearts}");
        if t.0 != want {
            t.0 = want;
        }
    }
    for (pip, mut bg) in &mut pips {
        let want = if pip.0 < car.hp { HP_GREEN } else { HP_RED };
        if bg.0 != want {
            bg.0 = want;
        }
    }
}

fn update_hud(
    net: Res<Net>,
    car: Query<&LocalCar>,
    mut hud: Query<&mut Text, (With<Hud>, Without<InvCounter>)>,
    mut counters: Query<(&InvCounter, &mut Text, &mut TextFont), Without<Hud>>,
    mut hud_vis: Query<&mut Visibility, With<Hud>>,
    settings: Res<Settings>,
    fonts: Res<HudFonts>,
) {
    // Paramètre "masquer le HUD" : seul le texte blanc en haut à gauche est
    // concerné (la barre de vie et les objets restent affichés)
    if let Ok(mut vis) = hud_vis.get_single_mut() {
        let want = if settings.hide_hud { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
    }
    let (Ok(car), Ok(mut text)) = (car.get_single(), hud.get_single_mut()) else {
        return;
    };
    let players = net.remote.len() + 1;
    let status = match (net.role, net.my_index) {
        (Role::Host, _) => format!("HOTE (UDP {PORT}) - {players} joueur(s)"),
        (Role::Client(_), None) => "Connexion a l'hote...".to_string(),
        (Role::Client(_), Some(_)) => format!("Connecte - {players} joueur(s)"),
    };
    let zone_label = match car.zone {
        Zone::Pickup => "ZONE VERTE : Booster, Huile et Roquette recharges",
        Zone::Neutral => "Zone neutre",
        Zone::Use if car.use_armed => "ZONE ROUGE : molette (ou 1/2/3) pour choisir, clic gauche pour utiliser",
        Zone::Use => "ZONE ROUGE : objets bloques (il faut y entrer depuis la zone grise)",
    };
    let health = if car.flipped && !car.dead {
        "VOITURE RETOURNEE - appuie sur ESPACE pour la remettre sur la piste".to_string()
    } else if car.dead {
        format!(
            "VOITURE HORS SERVICE - reapparition dans {:.0}s (ESPACE pour reapparaitre tout de suite)",
            (RESPAWN_DELAY - car.dead_wait).max(0.0).ceil()
        )
    } else if car.immune > 0.0 {
        format!("{} PV - invulnerable {:.1}s", car.hp, car.immune)
    } else {
        format!("{} PV", car.hp)
    };
    text.0 = format!(
        "{status}\n{health}\nTour {}   Chrono {:.1}s\nDernier {}   Meilleur {}\n{} km/h\n{zone_label}\n\nFleches ou WASD/ZQSD pour conduire - Espace = frein a main",
        car.laps + 1,
        car.lap_time,
        fmt_time(car.last),
        fmt_time(car.best),
        (car.speed.abs() * 3.6) as i32,
    );

    for (counter, mut ctext, mut cfont) in &mut counters {
        let label = match counter.0 {
            ItemKind::Booster => format!("Booster x{}", car.inv_booster),
            ItemKind::Oil => format!("Huile x{}", car.inv_oil),
            ItemKind::Rocket => format!("Roquette x{}", car.inv_rocket),
        };
        // L'objet sélectionné : curseur devant, police grasse, plus grand.
        if counter.0 == car.selected {
            ctext.0 = format!("▶ {label}");
            cfont.font = fonts.bold.clone();
            cfont.font_size = 30.0;
        } else {
            ctext.0 = label;
            cfont.font = fonts.regular.clone();
            cfont.font_size = 20.0;
        }
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Ring Racers".into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.53, 0.75, 0.95)))
        .insert_resource(Net::new())
        .init_resource::<CarChoice>()
        .init_resource::<Settings>()
        .insert_resource(Screen::MainMenu)
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                net_receive,
                update_truck,
                update_truck_ramps,
                update_truck_wheels,
                host_simulate_items,
                apply_booms,
                drive,
                update_wheel_suspension,
                update_wheel_rotation,
                camera_follow,
                net_send,
                sync_remote_cars,
                sync_item_visuals,
                carve_ruts,
                update_terrain_meshes,
                update_hud,
            )
                .chain(),
        )
        .add_systems(Update, (despawn_old_skids, animate_fx, car_fx, update_hp_bar, car_menu_buttons))
        .add_systems(Update, (menu_actions, rebuild_screen_ui).chain())
        .add_systems(Update, (car_audio.after(drive), ambience_audio))
        .run();
}
