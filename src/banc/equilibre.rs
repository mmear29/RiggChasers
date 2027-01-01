//! Survie 2 en chiffres : une ligne par voiture en fin de partie, pour
//! comparer les modificateurs, l'or et les prix sur des centaines de parties.
//!
//! - BANC_EQUILIBRE=libre : partie normale entre PNJ (notre voiture n'y est
//!   pas) ; écrit aussi chaque palier et chaque achat (lignes `EQ-PRIS`), et l'or
//!   de chacun toutes les 30 s (`EQ-OR`)
//! - BANC_EQUILIBRE=tirage : chaque PNJ reçoit au départ des modificateurs au
//!   hasard (BANC_CHANCE, 0,2 : chances d'avoir chacun) et n'achète rien ;
//!   avec SIM_VIES=200, tous restent en course jusqu'au bout. Comparer ceux qui
//!   ont un modificateur à ceux qui ne l'ont pas : `outils/equilibre.py`
//! - BANC_FORCE="0,1,5" : ces modificateurs-là, pour un PNJ sur deux
//!
//! BANC_PARTOUT=1, dans n'importe quel mode et circuit : une ligne `SOUCI` pour
//! chaque voiture coincée (8 s sans bouger de 3 m), sous le sol, hors des murs
//! ou à une place impossible, et une ligne `PARTOUT` à la fin.

use super::simulation::env_or;
use crate::*;
use std::sync::Mutex;

/// Causes des dégâts, dans l'ordre des colonnes
const CAUSES: [&str; 5] = ["roquette", "mine", "fleau", "belier", "choc"];
/// Cause du prochain coup, et coups donnés : (auteur, cause, PV)
static CAUSE: Mutex<usize> = Mutex::new(4);
static HITS: Mutex<Vec<(u8, usize, i32)>> = Mutex::new(Vec::new());

/// Le jeu dit d'où vient le coup qu'il va compter
pub(crate) fn cause(name: &str) {
    *CAUSE.lock().unwrap() = CAUSES.iter().position(|c| *c == name).unwrap_or(4);
}

/// Un coup a retiré ces PV ; `by` : son auteur, s'il vient d'être noté
pub(crate) fn hurt(by: Option<(u8, f32)>, lost: i32) {
    let what = std::mem::replace(&mut *CAUSE.lock().unwrap(), 4);
    if let Some((who, _)) = by.filter(|b| b.1 == 0.0 && lost > 0) {
        HITS.lock().unwrap().push((who, what, lost));
    }
}

#[derive(Default, Clone)]
struct Tally {
    dealt: [i32; CAUSES.len()],
    lost: i32,
    hp: i32,
    truck: u32,
    visits: u32,
    parked: bool,
    parked_time: u32,
    sold: f32,
    earned: f32,
    taken: u64,
    model: u8,
    out_at: f32,
    lives: u8,
}

fn mode() -> String {
    env_or("BANC_EQUILIBRE", String::new())
}

pub(super) fn plug(app: &mut App) {
    if env_or("BANC_PARTOUT", 0u8) == 1 {
        app.add_systems(Last, everywhere);
    }
    if !mode().is_empty() {
        app.add_systems(Update, absent.before(GameSet::Input)).add_systems(Last, measure);
    }
}

/// Notre voiture ne joue pas : les PNJ sont entre eux
fn absent(mut me: Query<&mut DrivenCar, (With<LocalCar>, Without<crate::ai::Bot>)>) {
    for mut car in &mut me {
        car.out = true;
    }
}

#[allow(clippy::type_complexity)]
fn measure(
    time: Res<Time>,
    (state, board, setup, net): (Res<State<AppState>>, Res<Scoreboard>, Res<MatchSetup>, Res<Net>),
    mut cars: Query<(&DrivenCar, &mut Perks, &Health, &Lives, &CarModel, &Inventory), With<crate::ai::Bot>>,
    mut all: Local<std::collections::BTreeMap<u8, Tally>>,
    (mut clock, mut done): (Local<f32>, Local<bool>),
    loose: Query<Has<Trailing>, With<LooseVoxel>>,
    mut exit: EventWriter<AppExit>,
) {
    if *done || !shop_on() && all.is_empty() {
        return;
    }
    let draw = mode() == "tirage";
    let before = *clock;
    *clock += time.delta_secs();
    let mut seed = setup.seed.unwrap_or(1).wrapping_mul(0x9E37_79B9) | 1;
    for (car, mut perks, health, lives, model, _) in &mut cars {
        let first = !all.contains_key(&car.slot);
        let t = all.entry(car.slot).or_default();
        if first {
            (t.hp, t.model) = (health.hp, model.0);
        }
        if draw && before < 1.0 && *clock >= 1.0 {
            // (une suite de tirages par voiture, la même pour une même graine)
            seed = seed.wrapping_add(car.slot as u32 * 7919);
            (0..20).for_each(|_| _ = rand01(&mut seed));
            let forced: Vec<u32> = env_or("BANC_FORCE", String::new()).split(',').filter_map(|k| k.parse().ok()).collect();
            let half = (car.slot as u32 + setup.seed.unwrap_or(0)) % 2 == 0;
            for k in 0..50_u32 {
                let on = if forced.is_empty() { rand01(&mut seed) < env_or("BANC_CHANCE", 0.2_f32) } else { half && forced.contains(&k) };
                perks.taken |= (on as u64) << k;
            }
        }
        if draw {
            // (rien à prendre à la station)
            (perks.gold, perks.claimed) = (0.0, perks.tier());
        } else if perks.taken != t.taken {
            for k in (0..50).filter(|k| (perks.taken & !t.taken) >> k & 1 == 1) {
                println!("EQ-PRIS;{:.1};{};{};{};{:.0};{:.0}", *clock, car.slot, k, perks.tier(), perks.gold, perks.earned);
            }
        }
        t.taken = perks.taken;
        t.lost += (t.hp - health.hp).max(0);
        t.hp = health.hp;
        t.truck += health.healing as u32;
        t.visits += (perks.parked && !t.parked) as u32;
        t.parked = perks.parked;
        t.parked_time += perks.parked as u32;
        let gain = perks.earned - t.earned;
        // (une prime arrive d'un bloc ; un voxel vendu, au plus une cinquantaine ;
        // vente d'un coup : tout ce qui est gagné sur le plateau)
        if gain > 0.0 && (gain < 55.0 || SHOP_SELL_HOLD.get() > 0.0 && health.healing) {
            t.sold += gain;
        }
        (t.earned, t.lives, t.out_at) = (perks.earned, lives.0, *clock);
    }
    for (who, what, lost) in HITS.lock().unwrap().drain(..) {
        if let Some(t) = all.get_mut(&who) {
            t.dealt[what] += lost;
        }
    }
    if !draw && (before / 30.0).floor() != (*clock / 30.0).floor() {
        let gold: Vec<String> = all.iter().map(|(s, t)| format!("{s}:{:.0}", t.earned)).collect();
        println!("EQ-OR;{:.0};{};au sol {} en sac {} mines {} huiles {}", *clock, gold.join(","), loose.iter().filter(|b| !b).count(), loose.iter().filter(|b| *b).count(), net.mines.len(), net.oil.len());
    }
    let over = *state.get() == AppState::GameOver;
    if over || *clock >= env_or("BANC_TEMPS_MAX", 120.0_f32) {
        *done = true;
        for (slot, t) in all.iter() {
            let (kills, deaths) = board.rows.get(slot).map_or((0, 0), |r| (r.kills, r.deaths));
            let dealt: Vec<String> = t.dealt.iter().map(|d| d.to_string()).collect();
            println!("EQ;{};{};{};{:x};{:.0};{:.0};{};{};{};{};{:.0};{:.0};{};{:.1};{:.1};{}", setup.seed.unwrap_or(0), slot, t.model, t.taken, *clock, t.out_at, kills, deaths, dealt.join(";"), t.lost, t.earned, t.sold, t.visits, t.truck as f32 / 60.0, t.parked_time as f32 / 60.0, t.lives);
        }
        println!("EQ-FIN;{:.0};{}", *clock, if over { "terminée" } else { "coupée" });
        exit.send(AppExit::Success);
    }
}

/// Suivi d'une voiture : (place et instant où elle a vraiment bougé pour la
/// dernière fois, déjà signalée, distance parcourue, dernière place)
#[derive(Default)]
struct Track {
    at: Vec2,
    since: f32,
    told: bool,
    far: f32,
    last: Vec3,
    under: f32,
    away: f32,
    stops: u32,
}

/// De combien le sol est creusé ici (m)
fn deep_here(ground: &Ground, at: Vec2) -> f32 {
    ground.terrain.ribbon_height(&ground.terrain.original, at.x, at.y) - ground.terrain.height(at.x, at.y)
}

#[allow(clippy::type_complexity)]
fn everywhere(
    time: Res<Time>,
    state: Res<State<AppState>>,
    ground: Res<Ground>,
    cars: Query<(&DrivenCar, &Transform, &VehicleBody, &Health, &CarModel, &RaceProgress, &Perks, Option<&crate::ai::Bot>, &VehicleControls)>,
    (trucks, loose): (Query<&Truck>, Query<(&Transform, &LooseVoxel)>),
    mut all: Local<HashMap<u8, Track>>,
    (mut clock, mut done): (Local<f32>, Local<bool>),
    mut exit: EventWriter<AppExit>,
) {
    if *done || time.delta_secs() <= 0.0 {
        return;
    }
    *clock += time.delta_secs();
    let now = *clock;
    let lay = layout();
    for (car, tf, body, health, model, _, perks, bot, c) in &cars {
        if car.out || car.placed_as.is_none() {
            continue;
        }
        let (p, at) = (tf.translation, tf.translation.xz());
        let t = all.entry(car.slot).or_insert(Track { at, since: now, last: p, ..default() });
        let who = format!("{};{};{}", car.slot, car_def(model.0).id, bot.map_or("joueur".into(), |b| format!("{:?} {}", b.brain.goal, b.brain.note)));
        if !p.is_finite() || !body.vel.is_finite() {
            if !t.told {
                println!("SOUCI;place impossible;{now:.1};{who}");
            }
            t.told = true;
            continue;
        }
        t.far += p.distance(t.last).min(5.0);
        t.last = p;
        let on_truck = ground.obstacles.first().is_some_and(|o| o.carrier && o.top_at(at.x, at.y).is_some());
        // (à l'arrêt exprès : sur le camion, garée, en panne, en réserve d'essence)
        let rests = health.dead || on_truck || perks.parked || bot.is_none_or(|b| b.brain.goal == crate::ai::brain::Goal::Save);
        if t.at.distance(at) > 3.0 || rests {
            if t.told {
                println!("SOUCI;repart après;{:.0};{who}", now - t.since);
            }
            (t.at, t.since, t.told) = (at, now, false);
        } else if now - t.since > 8.0 && !t.told {
            (t.told, t.stops) = (true, t.stops + 1);
            let near = cars.iter().filter(|c| c.0.slot != car.slot).map(|c| c.1.translation.distance(p)).fold(99.0, f32::min);
            println!("SOUCI;coincée;{now:.1};{who};{:.0},{:.0};retournée {}, mur à {:.1}, voisine à {near:.1}", at.x, at.y, body.flipped, -lay.edge_distance(at));
            // d'où ça vient : la pente, le trou, les commandes, les voxels proches
            let (fwd, up) = (body.forward().xz().normalize_or_zero(), tf.rotation * Vec3::Y);
            let ground_at = |k: f32| ground.terrain.height(at.x + fwd.x * k, at.y + fwd.y * k) - p.y;
            let mut near: Vec<(f32, String)> = loose.iter().map(|(v, l)| (v.translation.distance(p), format!("{:.1}m h{:.1} {:.0}° attente {:.1}", v.translation.distance(p), v.translation.y - p.y, fwd.angle_to(v.translation.xz() - at).to_degrees(), l.pickable_in))).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let near: Vec<String> = near.into_iter().take(3).map(|n| n.1).collect();
            println!(
                "SOUCI;détail;{};vitesse {:.1}, gaz {} frein {} volant {:.1} main {}, dessus {:.2}, sol devant {:.1} {:.1} {:.1} derrière {:.1} {:.1}, creusé {:.2}, PV {}, voxels perdus {}, obstacles {:?}, voxels {near:?}",
                car.slot, body.speed, c.throttle as u8, c.brake as u8, c.steer, c.handbrake as u8, up.y, ground_at(1.5), ground_at(2.5), ground_at(4.0), ground_at(-1.5), ground_at(-2.5),
                deep_here(&ground, at), health.hp, health.voxels_lost,
                ground.obstacles.iter().enumerate().filter(|(_, o)| o.pivot.distance(at) < 7.0).map(|(i, o)| (i, (o.pivot.distance(at) * 10.0).round() / 10.0)).take(4).collect::<Vec<_>>()
            );
        }
        // (sur la planète, le plat s'étire au loin : la hauteur n'y veut rien dire)
        let deep = ground.terrain.height(at.x, at.y) - p.y;
        let low = deep > 0.8 && !lay.open;
        if !low && t.under >= 0.5 {
            println!("SOUCI;ressort du sol après;{:.1};{who}", t.under);
        }
        t.under = if low { t.under + time.delta_secs() } else { 0.0 };
        if low && t.under - time.delta_secs() < 0.5 && t.under >= 0.5 {
            println!("SOUCI;sous le sol;{now:.1};{who};{:.0},{:.0};{deep:.2} m, vitesse {:?}, retournée {}, camion {:?}", at.x, at.y, body.vel, body.flipped, trucks.get_single().map(|k| truck_pose(k.angle).0.distance(at)).ok());
        }
        let out = lay.wall_clamp(at, -0.5).is_some();
        t.away = if out { t.away + time.delta_secs() } else { 0.0 };
        if out && t.away - time.delta_secs() < 0.3 && t.away >= 0.3 {
            println!("SOUCI;hors des murs;{now:.1};{who};{:.0},{:.0}", at.x, at.y);
        }
    }
    if *state.get() == AppState::GameOver || now >= env_or("BANC_TEMPS_MAX", 60.0_f32) {
        *done = true;
        let far: Vec<String> = cars.iter().filter_map(|(c, .., r, _, _, _)| all.get(&c.slot).map(|t| format!("{}:{:.0}m/{}t/{}", c.slot, t.far, r.laps, t.stops))).collect();
        println!("PARTOUT;{now:.0};{};{};camion {:.1}", if *state.get() == AppState::GameOver { "terminée" } else { "coupée" }, far.join(" "), trucks.get_single().map_or(-1.0, |t| t.speed));
        exit.send(AppExit::Success);
    }
}
