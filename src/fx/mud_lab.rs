//! La boue des PC puissants, dessinée de trois façons au choix (option
//! graphique « Boue ») ; la quatrième, plus simple, est dans `mud.rs`. Rien ne
//! passe par le réseau : chacun calcule chez lui la boue de tout le monde, avec
//! son propre style. Essai (menu Éditeur) : un grand terrain de boue où l'on
//! passe de l'une à l'autre avec les touches 0 à 3.
//!
//! Le mouvement est le même pour les trois : chaque roue arrière lâche des
//! rangées de gouttes, reliées à la rangée d'avant (`Row`). Elles volent
//! ensemble, puis la nappe se déchire et retombe. Seul le dessin change :
//! 1. voxels : les cases que la boue remplit ;
//! 2. lisse : une surface tendue autour des gouttes (« surface nets ») ;
//! 3. nappes : des facettes tendues entre les rangées.
//!
//! Ce qui colle à la voiture (`Muddy`) pousse là où ses roues la projettent :
//! derrière elles, en bas de caisse et à l'arrière.
//!
//! Zone rouge : toute la boue. Zone verte : de la poussière (`fx/smoke.rs`) et
//! quelques gouttes. Explosions, camion qui accélère ou qui retombe : aussi.

use crate::items::tar::{coat, hubs_of, Shape, Shapes, TarCoat, TarMaterial};
use crate::*;
use bevy::math::Affine3A;
use bevy::ecs::system::SystemParam;
use bevy::render::view::NoFrustumCulling;
use bevy::tasks::{block_on, futures_lite::future::poll_once, AsyncComputeTaskPool, Task};
use serde::{Deserialize, Serialize};

/// Gouttes d'une rangée, et épaisseur du jet (deux nappes)
const WIDE: usize = 7;
const LEAVES: usize = 2;
/// Rangées et éclaboussures au plus
const MAX_ROWS: usize = 900;
const MAX_SPLATS: usize = 1800;
/// Au-delà (m), personne ne verrait la boue
const SEEN: f32 = 140.0;
/// Croûtes de voitures refaites par image, au plus (les plus proches d'abord),
/// et surfaces relevées : sinon une foule de PNJ qui se cognent fige le jeu
const COATS_PER_FRAME: usize = 1;
const SURVEYS_PER_FRAME: usize = 3;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum MudStyle {
    #[default]
    Old,
    Voxels,
    Smooth,
    Sheets,
}

impl MudStyle {
    pub(crate) const ALL: [MudStyle; 4] = [MudStyle::Old, MudStyle::Voxels, MudStyle::Smooth, MudStyle::Sheets];
    fn label(self) -> &'static str {
        ["Boue simple", "A : voxels", "B : lisse", "C : nappes"][self as usize]
    }
    /// (bouton de la page Graphismes)
    pub(crate) fn short(self) -> &'static str {
        ["simple", "voxels", "lisse", "nappes"][self as usize]
    }
    pub(crate) fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % 4]
    }
}

#[derive(Clone, Copy, Default)]
struct Bead {
    pos: Vec3,
    vel: Vec3,
    /// Rayon (m) ; 0 : retombée ou disparue
    size: f32,
    /// Encore reliée à ses voisines
    joined: bool,
}

struct Row {
    /// De quel jet, et son rang dans ce jet
    jet: u32,
    seq: u32,
    age: f32,
    /// Âge auquel elle se déchire
    hold: f32,
    beads: [[Bead; WIDE]; LEAVES],
}

/// Tombée au sol : s'étale, puis s'enfonce
struct Splat {
    pos: Vec3,
    size: f32,
    age: f32,
    seed: u32,
}

#[derive(Resource, Default)]
pub(crate) struct MudLab {
    pub(crate) style: MudStyle,
    rows: Vec<Row>,
    splats: Vec<Splat>,
    /// Chaque roue : place au dernier passage, reste de rangée, rang
    wheels: HashMap<(Entity, usize), (Vec3, f32, u32)>,
    seed: u32,
    /// Voitures et camion : leur surface, et ce qui s'y est écrasé
    hides: HashMap<Entity, Hide>,
    /// Temps passé (ms) : mouvement et dessin (lissés), pire relevé ou dessin de ce qui est sali
    pub(crate) cost: (f32, f32, f32),
}

/// Le mode choisi avant l'essai, à remettre en sortant
static MODE_BEFORE: std::sync::Mutex<Option<std::sync::Arc<ModeDef>>> = std::sync::Mutex::new(None);

/// Pendant l'essai, on roule seulement : ni balle, ni équipes, ni manches
pub(crate) fn plain_mode() {
    if let Ok(mut before) = MODE_BEFORE.lock() {
        before.get_or_insert_with(active_mode);
    }
    set_active_mode(crate::content::mode::builtin_modes().remove(0));
}

impl MudLab {
    /// Planète : tout est reporté dans un autre repère
    pub(crate) fn carry(&mut self, point: impl Fn(Vec3) -> (Vec3, f32)) {
        for b in self.rows.iter_mut().flat_map(|r| r.beads.iter_mut().flatten()) {
            let (p, yaw) = point(b.pos);
            (b.pos, b.vel) = (p, Quat::from_rotation_y(yaw) * b.vel);
        }
        for p in self.splats.iter_mut().map(|s| &mut s.pos).chain(self.wheels.values_mut().map(|w| &mut w.0)) {
            *p = point(*p).0;
        }
    }

    /// Plus aucune boue nulle part (nouvelle partie, autre style)
    pub(crate) fn wipe(&mut self, commands: &mut Commands, cars: &mut Query<(Entity, &mut Muddy)>) {
        self.rows.clear();
        self.splats.clear();
        self.wheels.clear();
        for (_, h) in self.hides.drain() {
            h.drop_mesh(commands);
        }
        for (e, mut m) in cars {
            for c in std::mem::take(&mut m.coats).into_iter().map(|c| c.0).chain(std::mem::take(&mut m.hubs)) {
                if let Some(c) = commands.get_entity(c) {
                    c.despawn_recursive();
                }
            }
            commands.entity(e).remove::<Muddy>();
        }
    }

    /// (pour le banc) Cases de surface et cases sales de chaque chose
    #[cfg(feature = "banc")]
    pub(crate) fn dirt(&self) -> Vec<(usize, usize)> {
        self.hides.values().map(|h| (h.cells.len(), h.mud.len())).collect()
    }
}

pub(crate) fn in_lab() -> bool {
    layout().data.lab
}

/// Hors de l'essai, la boue est celle choisie dans les options graphiques
pub(super) fn choose(graphics: Res<Graphics>, mut lab: ResMut<MudLab>) {
    if !in_lab() && lab.style != graphics.mud {
        lab.style = graphics.mud;
    }
}

// ───────────────────────── Touches et mode d'emploi ─────────────────────────

/// 0 à 3 : la boue ; 4 : voiture suivante
#[allow(clippy::type_complexity)]
pub(super) fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    (menu, chat): (Res<crate::ui::debug_menu::DebugMenu>, Res<Chat>),
    mut lab: ResMut<MudLab>,
    (mut commands, mut meshes, mut materials, models): (Commands, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, Res<CarModels>),
    mut choice: ResMut<CarChoice>,
    mut me: Query<(Entity, (&mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile), &CarLook), With<LocalCar>>,
) {
    if menu.typing || chat.typing {
        return;
    }
    let pressed = |k: [KeyCode; 2]| keys.any_just_pressed(k);
    let styles = [[KeyCode::Digit0, KeyCode::Numpad0], [KeyCode::Digit1, KeyCode::Numpad1], [KeyCode::Digit2, KeyCode::Numpad2], [KeyCode::Digit3, KeyCode::Numpad3]];
    if let Some(n) = styles.into_iter().position(pressed) {
        lab.style = MudStyle::ALL[n];
    }
    if pressed([KeyCode::Digit4, KeyCode::Numpad4]) {
        if let Ok((e, (mut car, mut model, mut damage, mut profile), look)) = me.get_single_mut() {
            let next = (model.0 + 1) % car_count();
            choice.0 = Some(next);
            commands.entity(e).remove::<Muddy>();
            if let Some(h) = lab.hides.remove(&e) {
                h.drop_mesh(&mut commands);
            }
            prepare_local_car(&mut commands, e, (&mut car, &mut model, &mut damage, &mut profile), &models, &mut meshes, &mut materials, next, *look, 0);
        }
    }
}

pub(super) fn help(mut contexts: bevy_egui::EguiContexts, lab: Res<MudLab>, screen: Res<State<AppState>>, loading: Res<crate::ui::loading::Loading>) {
    use bevy_egui::egui;
    if *screen.get() != AppState::Playing || loading.on() {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    egui::Area::new("essai_boue".into()).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -14.0]).interactable(false).show(ctx, |ui| {
        egui::Frame::NONE.fill(egui::Color32::from_rgba_premultiplied(8, 16, 32, 200)).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (k, s) in MudStyle::ALL.into_iter().enumerate() {
                    let on = s == lab.style;
                    let color = if on { egui::Color32::from_rgb(0xFF, 0xD2, 0x3F) } else { egui::Color32::from_gray(190) };
                    let text = egui::RichText::new(format!("[{k}] {}", s.label())).size(18.0).color(color);
                    ui.label(if on { text.strong() } else { text });
                    ui.add_space(8.0);
                }
                ui.label(egui::RichText::new("[4] Voiture suivante").size(18.0).color(egui::Color32::from_gray(190)));
            });
        });
    });
}

// ───────────────────────── Le jet ─────────────────────────

/// Le sol à cet endroit : boue de la zone rouge (0 à 1), terre de la zone
/// verte (0 à 1), et part de gouttes qu'elle lâche
pub(crate) fn soils(p: Vec2) -> (f32, f32, f32) {
    if layout().data.boosters.iter().any(|b| b.contains(p, 0.0)) {
        return (0.0, 0.0, 0.0);
    }
    let w = soil_mix_at(p);
    let zones = MUD_ZONE_AMOUNT.get_arr();
    let green = w[0] * SOIL_GREEN.get();
    ((w[1] * SOIL_GREY.get() * zones[1] + w[2] * SOIL_RED.get() * zones[2]).clamp(0.0, 1.0), green.min(1.0), green * zones[0])
}

/// Un véhicule dont les roues arrière touchent la terre
pub(crate) struct Roller {
    pub(crate) car: Entity,
    pub(crate) vel: Vec3,
    pub(crate) fwd: Vec3,
    /// Patinage : 1 à fond, négatif en marche arrière
    pub(crate) spin: f32,
    /// Le point bas de ses roues arrière, et si chacune est posée par terre
    pub(crate) wheels: [(Vec3, bool); 2],
    pub(crate) wheel_r: f32,
    /// Demi-largeur du jet (m)
    pub(crate) wide: f32,
    /// Ce qu'il arrache au sol, de 0 à 1,3
    pub(crate) power: f32,
    /// Distance (m) à la caméra la plus proche ; infinie quand la voiture est
    /// perdue dans la foule (`CROWD_FX`) : elle ne projette rien
    pub(crate) far: f32,
}

/// Jusqu'à quelle distance se trouvent les `keep` voitures les plus proches
/// (sans limite s'il n'y en a pas plus)
pub(crate) fn crowd_reach(mut far: Vec<f32>, keep: usize) -> f32 {
    if far.len() <= keep {
        return f32::INFINITY;
    }
    *far.select_nth_unstable_by(keep.max(1) - 1, |a, b| a.total_cmp(b)).1
}

impl Roller {
    pub(crate) fn right(&self) -> Vec3 {
        Vec3::new(-self.fwd.z, 0.0, self.fwd.x)
    }
}

/// Un véhicule qui vient de retomber
pub(crate) struct Fall {
    pub(crate) who: Entity,
    pub(crate) at: Vec3,
    pub(crate) speed: f32,
}

/// Toutes les voitures (joueur, PNJ, joueurs en réseau) et le camion, vus par
/// ce qui sort de leurs roues
#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(crate) struct Rollers<'w, 's> {
    cars: Query<
        'w,
        's,
        (Entity, &'static Transform, &'static CarModel, Option<(&'static VehicleBody, &'static RearWheelSpin, &'static DrivenCar)>, Option<&'static RemoteMotion>),
        Or<(With<DrivenCar>, With<RemoteCar>)>,
    >,
    trucks: Query<'w, 's, (Entity, &'static Transform, &'static Truck)>,
    eyes: Query<'w, 's, &'static GlobalTransform, (With<Camera3d>, With<PlayerView>)>,
    /// Joueurs en réseau : hauteur et vitesse verticale à l'image précédente
    heights: Local<'s, HashMap<Entity, (f32, f32)>>,
    /// Camion : vitesse, effort lissé, chute de chaque bout
    truck: Local<'s, (f32, f32, [f32; 2])>,
}

impl Rollers<'_, '_> {
    pub(crate) fn far(&self, p: Vec3) -> f32 {
        self.eyes.iter().map(|e| e.translation().distance(p)).reduce(f32::min).unwrap_or(0.0)
    }

    pub(crate) fn list(&mut self, ground: &Ground, dt: f32) -> (Vec<Roller>, Vec<Fall>) {
        let (mut out, mut falls) = (Vec::new(), Vec::new());
        let low = |p: Vec3| p.y - ground.terrain.height(p.x, p.z) < 0.15;
        self.heights.retain(|e, _| self.cars.contains(*e));
        for (car, tf, model, own, remote) in &self.cars {
            let dims = car_dims(model.0);
            let (vel, fwd, spin) = match (own, remote) {
                (Some((body, spin, me)), _) => {
                    if me.out || me.placed_as.is_none() || body.flipped || body.no_wheel_time > 0.0 {
                        continue;
                    }
                    (body.vel, body.forward(), spin.0 / DONUT_WHEEL_SPIN.get().max(1.0))
                }
                (_, Some(m)) => {
                    // sa retombée se devine d'après sa hauteur
                    let y = tf.translation.y;
                    let (before, fall) = self.heights.get(&car).copied().unwrap_or((y, 0.0));
                    let now = if (y - before).abs() > 3.0 { 0.0 } else { (y - before) / dt };
                    if fall < -4.0 && now > fall * 0.4 {
                        falls.push(Fall { who: car, at: tf.translation, speed: -fall });
                    }
                    self.heights.insert(car, (y, if now > fall * 0.4 { now } else { fall + (now - fall) * 0.6 }));
                    (Vec3::new(m.vel.x, 0.0, m.vel.y), tf.forward().as_vec3().with_y(0.0).normalize_or(Vec3::NEG_Z), if m.spinning { 0.9 } else { 0.0 })
                }
                _ => continue,
            };
            if (tf.rotation * Vec3::Y).y < 0.5 {
                continue;
            }
            let lateral = vel.dot(Vec3::new(-fwd.z, 0.0, fwd.x)).abs();
            // patinage, glissade de côté, et un peu rien qu'en roulant vite
            let power = (spin.abs().min(1.0) + ((lateral - 3.0) / 8.0).clamp(0.0, 0.8) + 0.3 * (vel.length() / 25.0).min(1.0)).min(1.3);
            let wheels = [2, 3].map(|k| tf.transform_point(Vec3::new(dims.wheels[k].0, 0.0, dims.wheels[k].1))).map(|p| (p, low(p)));
            out.push(Roller { car, vel, fwd, spin, wheels, wheel_r: dims.wheel_r, wide: 0.13, power, far: self.far(tf.translation) });
        }
        let reach = crowd_reach(out.iter().map(|r: &Roller| r.far).collect(), CROWD_FX.get() as usize);
        out.iter_mut().filter(|r| r.far > reach).for_each(|r| r.far = f32::INFINITY);
        // le camion : quand il accélère, ou qu'il force dans une montée
        if let Ok((e, tf, truck)) = self.trucks.get_single() {
            let (speed, effort, drop) = &mut *self.truck;
            let gain = ((truck.speed - *speed) / dt / 3.0).clamp(0.0, 1.0);
            let climb = ((truck.slope / TRUCK_SOOT_SLOPE.get().max(0.01) - 0.8) * 0.5).clamp(0.0, 0.6) * (truck.speed / 5.0).clamp(0.0, 1.0);
            *speed = truck.speed;
            *effort += (gain.max(climb) - *effort) * (4.0 * dt).min(1.0);
            let axle = |k: f32, side: f32| tf.transform_point(Vec3::new(side * TRUCK_HALF_WIDTH * 0.85, 0.0, -(TRUCK_RAMP_LEN + k)));
            let ends = [TRUCK_BED_LEN * 0.2, TRUCK_BED_LEN + TRUCK_CAB_LEN * 0.5];
            let now = truck.jump.map_or([0.0; 2], |j| j.v);
            for k in 0..2 {
                if drop[k] < -1.2 && now[k] > drop[k] * 0.4 {
                    falls.extend([-1.0, 1.0].map(|side| Fall { who: e, at: axle(ends[k], side), speed: 9.0 - 1.5 * drop[k] }));
                }
            }
            *drop = now;
            let fwd = tf.forward().as_vec3().with_y(0.0).normalize_or(Vec3::NEG_Z);
            let wheels = [-1.0, 1.0].map(|side| axle(ends[0], side)).map(|p| (p, p.y - ground.terrain.height(p.x, p.z) < 0.5));
            out.push(Roller { car: e, vel: fwd * truck.speed, fwd, spin: 0.0, wheels, wheel_r: 0.55, wide: 0.28, power: *effort, far: self.far(tf.translation) });
        }
        (out, falls)
    }
}

/// Une couronne de boue qui jaillit d'un choc : `k` sa force, `wide` son rayon (m)
fn crown(rows: &mut Vec<Row>, seed: &mut u32, foot: Vec3, k: f32, (wide, tall, thick): (f32, f32, f32), soft: f32) {
    const TURN: u32 = 40;
    *seed = seed.wrapping_add(1);
    let jet = 0x8000_0000 | (*seed & 0xffff);
    let twist = rand01(seed) * TAU;
    for n in 0..=TURN {
        let a = n as f32 / TURN as f32 * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        // (de grosses langues de boue, pas un anneau trop régulier)
        let tooth = 1.0 + 0.25 * (a * 7.0 + twist).sin() + 0.12 * (a * 3.0 - twist).sin();
        let mut row = Row { jet, seq: n, age: 0.0, hold: 0.18 + 0.12 * rand01(seed), beads: default() };
        for (leaf, beads) in row.beads.iter_mut().enumerate() {
            for (i, b) in beads.iter_mut().enumerate() {
                let h = i as f32 / (WIDE - 1) as f32;
                let vel = (out * (3.4 - 1.2 * h + 0.4 * leaf as f32) + Vec3::Y * (1.0 + 3.6 * h * tooth) * tall) * k;
                *b = Bead { pos: foot + out * (wide + 0.15 * h), vel, size: (0.06 + 0.04 * rand01(seed)) * soft.max(0.5) * thick, joined: true };
            }
        }
        if rows.len() < MAX_ROWS {
            rows.push(row);
        }
    }
}

/// Quelques gouttes seules
fn drops(rows: &mut Vec<Row>, seed: &mut u32, (jet, seq): (u32, u32), at: Vec3, vel: Vec3, spread: f32, count: usize, size: f32) {
    let mut row = Row { jet, seq, age: 0.0, hold: 0.0, beads: default() };
    for b in row.beads.iter_mut().flatten().take(count) {
        let w = Vec3::new(rand01(seed) - 0.5, rand01(seed) - 0.3, rand01(seed) - 0.5) * 2.0 * spread;
        *b = Bead { pos: at + w * 0.03, vel: vel + w, size: size * (0.6 + 0.8 * rand01(seed)), joined: false };
    }
    if rows.len() < MAX_ROWS {
        rows.push(row);
    }
}

/// Lâche les rangées, fait voler la boue, et salit les voitures
#[allow(clippy::type_complexity)]
pub(super) fn throw(
    mut commands: Commands,
    (time, ground): (Res<Time>, Res<Ground>),
    mut lab: ResMut<MudLab>,
    (mut impacts, mut booms): (EventReader<VehicleImpact>, EventReader<BoomSound>),
    mut rollers: Rollers,
    mut muddies: Query<(Entity, &mut Muddy)>,
    vehicles: Query<(Entity, &Transform), Dirtied>,
) {
    let began = Instant::now();
    let dt = time.delta_secs().min(0.05);
    let lab = &mut *lab;
    if dt <= 0.0 {
        return;
    }
    if lab.style == MudStyle::Old {
        impacts.clear();
        booms.clear();
        if !lab.rows.is_empty() || !lab.hides.is_empty() || !muddies.is_empty() {
            lab.wipe(&mut commands, &mut muddies);
        }
        return;
    }
    let (rolling, mut falls) = rollers.list(&ground, dt);
    let force = MUD2_FORCE.get();
    let truck = rollers.trucks.get_single().ok().map(|t| t.0);
    let seed = &mut lab.seed;
    let sheets = lab.style == MudStyle::Sheets;
    for r in &rolling {
        let (right, speed) = (r.right(), r.vel.length());
        let mut thrown = 0.0_f32;
        for (n, (at, low)) in r.wheels.into_iter().enumerate() {
            let jet = r.car.index() * 2 + n as u32;
            let (last, mut rest, mut seq) = lab.wheels.get(&(r.car, n)).copied().unwrap_or((at, 0.0, 0));
            let (soft, _, bits) = soils(at.xz());
            let way = -r.fwd * if r.spin < 0.0 { -1.0 } else { 1.0 };
            let side_of = if n == 0 { -1.0 } else { 1.0 };
            if low && soft < 0.3 && bits > 0.0 && r.far < SEEN && r.power > 0.12 && rand01(seed) < dt * 0.5 * MUD_PER_SEC.get() * MUD2_AMOUNT.get() * bits * r.power {
                // l'herbe : une goutte par-ci par-là
                let vel = r.vel * 0.35 + way * 4.0 * r.power * force + Vec3::Y * 2.5 * force;
                let count = 1 + (rand01(seed) * 2.0) as usize;
                drops(&mut lab.rows, seed, (jet, seq), at + way * r.wheel_r * 0.7 + Vec3::Y * 0.1, vel, 0.8, count, 0.032);
                seq += 2;
            }
            if low && r.power >= 0.12 {
                thrown = thrown.max(r.power * soft);
            }
            if !low || soft < 0.02 || r.power < 0.12 || r.far > SEEN || last.distance(at) > 4.0 {
                // (le jet est coupé : la prochaine rangée ne s'y reliera pas)
                lab.wheels.insert((r.car, n), (at, 0.0, seq + 2));
                continue;
            }
            let moved = (at - last) / dt;
            let throw = (1.6 + 4.4 * r.power.min(1.0)) * force;
            // une rangée tous les 8 cm de jet (moins serrées au loin)
            let gap = 0.08 / MUD2_AMOUNT.get().max(0.1) * (1.0 + (r.far - 12.0).max(0.0) / 25.0);
            let every = (gap / (throw + 0.6 * moved.length())).max(1.0 / 170.0);
            rest += dt;
            let count = (rest / every).floor().min(4.0);
            rest = (rest - count * every).min(every);
            for k in 0..count as usize {
                let u = (k as f32 + 1.0) / count;
                let spot = last.lerp(at, u);
                let late = (1.0 - u) * dt;
                seq += 1;
                let t = seq as f32;
                let pulse = 1.0 + 0.16 * (t * 0.37 + n as f32).sin() + 0.12 * (t * 0.83).sin();
                let mut row = Row { jet, seq, age: 0.0, hold: (0.22 + 0.3 * rand01(seed) * r.power) * if sheets { 1.7 } else { 1.0 }, beads: default() };
                for (leaf, beads) in row.beads.iter_mut().enumerate() {
                    let deep = leaf as f32 - 0.5;
                    for (i, b) in beads.iter_mut().enumerate() {
                        let side = 2.0 * i as f32 / (WIDE - 1) as f32 - 1.0;
                        // (des doigts : certaines parties du jet partent plus vite, et plus épaisses)
                        let finger = 0.5 + 0.5 * (side * 5.0 + t * 0.21 + leaf as f32 * 2.0 + n as f32).sin() * (side * 3.1 - t * 0.13).cos();
                        let pulse = pulse * (0.75 + 0.5 * finger);
                        let up = (4.3 + 2.4 * deep - 0.9 * side.abs()) * (0.25 + 0.75 * r.power.min(1.0)) * force;
                        let vel = moved * 0.35
                            + way * throw * (1.0 + 0.2 * deep) * pulse
                            + right * (side * 2.1 * r.power.min(1.0) + side_of * 0.4) * force
                            + Vec3::Y * up * pulse
                            + Vec3::new(rand01(seed) - 0.5, rand01(seed) - 0.5, rand01(seed) - 0.5) * 0.5;
                        let pos = spot + way * (r.wheel_r * 0.7) + right * side * r.wide + Vec3::Y * (r.wheel_r * (0.35 + 0.3 * deep));
                        let size = (0.03 + 0.03 * rand01(seed) + 0.045 * finger) * (0.6 + 0.4 * soft) * (0.5 + 0.5 * r.power.min(1.0));
                        *b = Bead { pos: pos + vel * late, vel, size, joined: true };
                    }
                }
                if lab.rows.len() < MAX_ROWS {
                    lab.rows.push(row);
                }
            }
            lab.wheels.insert((r.car, n), (at, rest, seq));
        }
        if Some(r.car) == truck {
            continue;
        }
        match muddies.get_mut(r.car) {
            Ok((_, mut m)) => m.grow(thrown, soils(r.wheels[0].0.xz()).0, speed, dt),
            Err(_) => {
                if let Some(mut car) = commands.get_entity(r.car) {
                    car.try_insert(Muddy::default());
                }
            }
        }
    }
    // retombée ou choc : une couronne de boue
    for hit in impacts.read() {
        let landing = matches!(hit.kind, ImpactKind::Ground | ImpactKind::Landing);
        if hit.speed >= if landing { 5.0 } else { 8.0 } {
            falls.push(Fall { who: hit.entity, at: hit.position, speed: hit.speed });
        }
    }
    for f in falls {
        let (soft, _, bits) = soils(f.at.xz());
        let floor = ground.terrain.height(f.at.x, f.at.z);
        if f.at.y > floor + 1.5 || rollers.far(f.at) > SEEN {
            continue; // (sur le plateau du camion, un tremplin...)
        }
        let foot = Vec3::new(f.at.x, floor + 0.1, f.at.z);
        let k = (f.speed / 14.0).min(1.3) * force;
        if soft < 0.02 {
            if bits > 0.0 {
                drops(&mut lab.rows, seed, (f.who.index() * 2, 0), foot, Vec3::Y * 3.0 * k, 3.0, 5, 0.035);
            }
            continue;
        }
        if let Ok((_, mut m)) = muddies.get_mut(f.who) {
            m.amount = (m.amount + 0.2 * k * soft).min(1.0);
        }
        crown(&mut lab.rows, seed, foot, k, (if Some(f.who) == truck { 1.3 } else { 0.9 }, 1.0, 1.0), soft);
    }
    // explosion : la terre s'ouvre, une gerbe large et une haute, et des paquets
    for BoomSound(at, power) in booms.read() {
        let (soft, _, bits) = soils(at.xz());
        let floor = ground.terrain.height(at.x, at.z);
        let k = (0.6 + 0.6 * power) * MUD_BOOM.get() * force;
        if at.y > floor + 1.5 || rollers.far(*at) > SEEN || k <= 0.0 {
            continue;
        }
        let foot = Vec3::new(at.x, floor + 0.1, at.z);
        let mut seq = 0;
        if soft >= 0.02 {
            crown(&mut lab.rows, seed, foot, 2.5 * k, (1.7 * power, 0.75, 1.5), soft);
            crown(&mut lab.rows, seed, foot, 1.9 * k, (1.2 * power, 1.5, 1.7), soft);
        }
        let packs = if soft >= 0.02 { 22.0 * soft } else { 100.0 * bits };
        for _ in 0..(packs * k).min(40.0) as usize {
            let a = rand01(seed) * TAU;
            let vel = (Vec3::new(a.cos(), 0.0, a.sin()) * (4.0 + 8.0 * rand01(seed)) + Vec3::Y * (4.0 + 7.0 * rand01(seed))) * k;
            seq += 2;
            drops(&mut lab.rows, seed, (0x4000_0000, seq), foot + vel * 0.12, vel, 0.6, 4, if soft >= 0.02 { 0.13 } else { 0.045 });
        }
    }
    fly(lab, &ground, &vehicles, dt);
    lab.cost.0 += (began.elapsed().as_secs_f32() * 1000.0 - lab.cost.0) * 0.05;
}

fn fly(lab: &mut MudLab, ground: &Ground, vehicles: &Query<(Entity, &Transform), Dirtied>, dt: f32) {
    let seed = &mut lab.seed;
    // (place, et jusqu'où elle s'étend, de chaque chose qui peut être salie)
    let places: Vec<(Entity, Vec3, f32, Affine3A)> = vehicles
        .iter()
        .filter_map(|(e, t)| lab.hides.get(&e).filter(|h| !h.cells.is_empty()).map(|h| (e, t.translation, h.lo.abs().max(h.hi.abs()).length(), t.compute_affine().inverse())))
        .collect();
    let drag = (-0.5 * dt).exp();
    for row in &mut lab.rows {
        row.age += dt;
        let Some(some) = row.beads.iter().flatten().find(|b| b.size > 0.0).map(|b| b.pos) else { continue };
        let near: Vec<&(Entity, Vec3, f32, Affine3A)> = places.iter().filter(|p| p.1.distance_squared(some) < (p.2 + 3.0).powi(2)).collect();
        for beads in &mut row.beads {
            // (liquide : une goutte suit un peu ses voisines)
            let before = *beads;
            for (i, b) in beads.iter_mut().enumerate() {
                if b.size <= 0.0 {
                    continue;
                }
                if b.joined {
                    let near = [i.wrapping_sub(1), i + 1].into_iter().filter_map(|k| before.get(k)).filter(|o| o.joined && o.size > 0.0);
                    let (sum, n) = near.fold((Vec3::ZERO, 0.0), |(s, n), o| (s + o.vel, n + 1.0));
                    if n > 0.0 {
                        b.vel = b.vel.lerp(sum / n, (3.0 * dt).min(0.5));
                    }
                    if row.age > row.hold * (0.75 + 0.5 * rand01(seed)) {
                        // la nappe se déchire : des trous, et des gouttes
                        b.joined = false;
                        if rand01(seed) < 0.5 {
                            b.size = 0.0;
                            continue;
                        }
                        b.vel += Vec3::new(rand01(seed) - 0.5, rand01(seed) - 0.35, rand01(seed) - 0.5) * 1.8;
                        b.size *= 0.55 + 0.5 * rand01(seed);
                    }
                }
                b.vel.y -= 9.8 * dt;
                b.vel *= drag;
                let from = b.pos;
                b.pos += b.vel * dt;
                // contre une voiture ou le camion : elle s'y écrase
                // (son propre jet ne touche pas la voiture en partant)
                let struck = near.iter().any(|(e, _, _, to)| {
                    (row.age > 0.3 || row.jet >> 1 != e.index())
                        && lab.hides.get_mut(e).is_some_and(|h| h.strike(to.transform_point3(from), to.transform_point3(b.pos), b.size, rand01(seed)))
                });
                if struck {
                    b.size = 0.0;
                    continue;
                }
                let floor = ground.terrain.height(b.pos.x, b.pos.z);
                if b.vel.y < 0.0 && b.pos.y < floor + 0.02 {
                    // (un booster au sol reste propre)
                    let clean = ground.terrain.layout.data.boosters.iter().any(|p| p.contains(b.pos.xz(), 0.2));
                    if !clean && lab.splats.len() < MAX_SPLATS && rand01(seed) < 0.35 {
                        lab.splats.push(Splat { pos: b.pos.with_y(floor), size: b.size * (0.6 + 0.9 * rand01(seed)), age: 0.0, seed: *seed });
                    }
                    b.size = 0.0;
                }
            }
        }
    }
    lab.rows.retain(|r| r.age < 3.0 && r.beads.iter().flatten().any(|b| b.size > 0.0));
    let life = MUD2_SPLAT_TIME.get();
    for s in &mut lab.splats {
        s.age += dt;
    }
    lab.splats.retain(|s| s.age < life);
}

// ───────────────────────── Écrasée sur un véhicule ─────────────────────────

/// Ce que la boue salit : voitures, camion, tremplins, stations. Pas les
/// boosters au sol, qui restent propres (demande de l'auteur)
type Dirtied = Or<(With<DrivenCar>, With<RemoteCar>, With<Truck>, With<TremplinEntity>, With<StationEntity>)>;

/// Côté (m) d'une case de la surface d'un véhicule
const SKIN: f32 = VOXEL_SIZE * 0.5;
const SIDES: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];
/// Épaisseur (m) au plus
const THICK: f32 = 0.09;

/// La surface d'un véhicule, dans son repère, et la boue qu'elle a reçue
#[derive(Default)]
struct Hide {
    /// Par case, où se trouve la face tournée vers chacun des six côtés (NaN : aucune)
    cells: HashMap<IVec3, [f32; 6]>,
    lo: Vec3,
    hi: Vec3,
    /// Épaisseur de boue par case et par côté
    mud: HashMap<(IVec3, u8), f32>,
    mesh: Option<Entity>,
    style: MudStyle,
    /// Prochain relevé de la surface (s) ; celui en cours, à côté du jeu
    survey: f32,
    task: Option<Task<Skin>>,
    /// Prochain dessin, temps depuis le dernier (s) ; vient de recevoir de la boue
    wait: f32,
    since: f32,
    fresh: bool,
}

/// Un relevé : les cases, et la boîte qui les contient
type Skin = (HashMap<IVec3, [f32; 6]>, Vec3, Vec3);

/// Ce qu'il faut d'un maillage pour le relever
struct Tin {
    pos: Vec<[f32; 3]>,
    idx: Vec<usize>,
    at: Affine3A,
}

impl Tin {
    fn new(mesh: &Mesh, at: Affine3A) -> Option<Self> {
        let (Some(bevy::render::mesh::VertexAttributeValues::Float32x3(pos)), Some(idx)) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.indices()) else { return None };
        Some(Tin { pos: pos.clone(), idx: idx.iter().collect(), at })
    }
}

impl Hide {
    fn drop_mesh(&self, commands: &mut Commands) {
        let Some(e) = self.mesh else { return };
        // (parfois déjà parti avec le véhicule)
        commands.queue(move |w: &mut World| {
            if let Ok(e) = w.get_entity_mut(e) {
                e.despawn_recursive();
            }
        });
    }

    fn face(&self, cell: IVec3, side: u8) -> Option<f32> {
        self.cells.get(&cell).map(|f| f[side as usize]).filter(|f| f.is_finite())
    }

    /// Ajoute les faces d'un maillage
    fn add(&mut self, tin: &Tin) {
        let Tin { pos, idx, at } = tin;
        for t in idx.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| at.transform_point3(Vec3::from(pos[t[k]])));
            let n = (b - a).cross(c - a).normalize_or_zero();
            if n == Vec3::ZERO {
                continue;
            }
            let steps = ((b - a).length().max((c - a).length()).max((c - b).length()) / (SKIN * 0.7)).ceil().clamp(1.0, 400.0) as i32;
            for i in 0..steps {
                for j in 0..steps - i {
                    let (u, v) = ((i as f32 + 0.33) / steps as f32, (j as f32 + 0.33) / steps as f32);
                    let p = a + (b - a) * u + (c - a) * v;
                    let faces = self.cells.entry(((p - n * 0.02) / SKIN).floor().as_ivec3()).or_insert([f32::NAN; 6]);
                    for axis in 0..3 {
                        if n[axis].abs() > 0.5 {
                            faces[axis * 2 + (n[axis] < 0.0) as usize] = p[axis];
                        }
                    }
                    (self.lo, self.hi) = (self.lo.min(p), self.hi.max(p));
                }
            }
        }
    }

    /// Une goutte va de `a` à `b` : touche-t-elle ? Elle s'étale alors sur la face touchée
    fn strike(&mut self, a: Vec3, b: Vec3, size: f32, dice: f32) -> bool {
        if a.max(b).cmplt(self.lo).any() || a.min(b).cmpgt(self.hi).any() {
            return false;
        }
        let way = b - a;
        let steps = (way.length() / (SKIN * 0.5)).ceil().clamp(1.0, 24.0);
        for k in 1..=steps as i32 {
            let p = a + way * (k as f32 / steps);
            let cell = (p / SKIN).floor().as_ivec3();
            let Some(faces) = self.cells.get(&cell) else { continue };
            // la face la plus en travers de sa route
            let Some(side) = (0..6).filter(|s| faces[*s].is_finite()).max_by(|x, y| (-way.dot(SIDES[*x].as_vec3())).total_cmp(&-way.dot(SIDES[*y].as_vec3()))) else { continue };
            if way.dot(SIDES[side].as_vec3()) > 0.0 {
                continue;
            }
            let axis = side / 2;
            let (u, v) = (IVec3::AXES[(axis + 1) % 3], IVec3::AXES[(axis + 2) % 3]);
            // une tache d'une à une douzaine de cases selon sa grosseur
            self.fresh = true;
            let reach = size * (1.0 + 0.8 * dice) / SKIN;
            let r = reach.ceil() as i32;
            for i in -r..=r {
                for j in -r..=r {
                    let far = Vec2::new(i as f32, j as f32).length() / reach.max(0.5);
                    if far > 1.0 {
                        continue;
                    }
                    let c = cell + u * i + v * j;
                    if self.face(c, side as u8).is_some() {
                        let thick = self.mud.entry((c, side as u8)).or_insert(0.0);
                        *thick = (*thick + size * 0.35 * (1.0 - 0.7 * far)).min(THICK);
                    }
                }
            }
            return true;
        }
        false
    }

    /// Sur les flancs la boue trop épaisse coule ; partout elle sèche et tombe
    fn drip(&mut self, dt: f32) {
        let dry = dt * THICK / MUD2_STUCK_TIME.get().max(1.0);
        let flow = (MUD2_DRIP.get() * dt / SKIN).min(0.5);
        let mut moves = Vec::new();
        for ((c, side), thick) in &mut self.mud {
            *thick -= dry;
            // (chaque colonne a son seuil : des coulures, pas un rideau)
            let hold = 0.02 + 0.06 * roll((c.x * 31 + c.z * 17) as u32, *side as u32);
            if !matches!(side, 2 | 3) && *thick > hold {
                let part = (*thick - hold) * flow;
                *thick -= part;
                moves.push(((*c - IVec3::Y, *side), part));
            }
        }
        for (key, part) in moves {
            // (au bas de la tôle, elle goutte par terre)
            if self.face(key.0, key.1).is_some() {
                let thick = self.mud.entry(key).or_insert(0.0);
                *thick = (*thick + part).min(THICK);
            }
        }
        self.mud.retain(|_, t| *t > 0.002);
    }

    fn shape(&self) -> Shape {
        let mut s = Shape::default();
        let mut field = Field::default();
        const G: f32 = 0.05;
        for ((c, side), thick) in &self.mud {
            let (side, Some(plane)) = (*side as usize, self.face(*c, *side)) else { continue };
            let (axis, out) = (side / 2, if side % 2 == 0 { 1.0 } else { -1.0 });
            let (iu, iv) = (IVec3::AXES[(axis + 1) % 3], IVec3::AXES[(axis + 2) % 3]);
            let mut foot = c.as_vec3() * SKIN;
            foot[axis] = plane;
            let d = SIDES[side].as_vec3();
            let shade = roll((c.x * 73 + c.y * 19) as u32, (c.z * 7 + side as i32) as u32);
            match self.style {
                MudStyle::Voxels => {
                    // (par marches de 1,5 cm, pour garder des cubes nets)
                    let step = |t: f32| (t / 0.015).ceil() * 0.015;
                    let high = step(*thick);
                    let mut top = foot + (iu + iv).as_vec3() * SKIN;
                    top[axis] = plane + out * high;
                    foot[axis] = plane - out * 0.005;
                    let mut sides = SIDES.map(|n| self.mud.get(&(*c + n, side as u8)).is_none_or(|t| step(*t) < high));
                    (sides[side], sides[side ^ 1]) = (true, false);
                    s.block(foot.min(top), foot.max(top), sides, mud_color(shade), false, 0.0);
                }
                MudStyle::Smooth => {
                    let mid = foot + (iu + iv).as_vec3() * SKIN * 0.5 - d * (0.045 - 0.6 * thick);
                    field.add(mid / G, (0.085 + 0.45 * thick) / G, 1.0);
                }
                _ => {
                    // (coins communs aux cases voisines ; au bord, collés à la tôle)
                    let corner = |k: IVec3| {
                        let edge = [IVec3::ZERO, iu, iv, iu + iv].iter().any(|o| !self.mud.contains_key(&(*c + k - *o, side as u8)));
                        let w = *c + k;
                        let lift = if edge { 0.004 } else { 0.012 + 0.75 * thick.min(0.07) * roll((w.x * 131 + w.y * 17) as u32, (w.z * 57 + side as i32) as u32) };
                        foot + k.as_vec3() * SKIN + d * lift
                    };
                    let q = [IVec3::ZERO, iu, iu + iv, iv].map(corner);
                    let q = if side % 2 == 0 { q } else { [q[0], q[3], q[2], q[1]] };
                    s.triangle([q[0], q[1], q[2]], mud_color(shade));
                    s.triangle([q[0], q[2], q[3]], mud_color((shade + 0.4).fract()));
                }
            }
        }
        if self.style == MudStyle::Smooth {
            surface(&field, G, &mut s, mud_color(0.5));
        }
        s
    }
}

/// Relève la surface des véhicules, et redessine la boue qu'ils portent
/// (dix fois par seconde)
#[allow(clippy::type_complexity)]
pub(super) fn cover(
    mut commands: Commands,
    (mut lab, time): (ResMut<MudLab>, Res<Time>),
    vehicles: Query<(Entity, &GlobalTransform, Has<LocalCar>), Dirtied>,
    children: Query<&Children>,
    tremplins: Query<&Transform, With<TremplinEntity>>,
    parts: Query<(Option<&Mesh3d>, &GlobalTransform, Has<WheelRot>, Has<bevy::pbr::NotShadowCaster>)>,
    (meshes, materials): (Option<ResMut<Assets<Mesh>>>, Option<ResMut<Assets<StandardMaterial>>>),
    (mut hits, eyes): (EventReader<VehicleImpact>, Query<&GlobalTransform, (With<Camera3d>, With<PlayerView>)>),
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let hurt: HashSet<Entity> = hits.read().map(|h| h.entity).collect();
    let mut surveys = 0;
    if lab.style == MudStyle::Old {
        return;
    }
    let began = Instant::now();
    let (style, dt) = (lab.style, time.delta_secs());
    lab.hides.retain(|e, _| vehicles.contains(*e));
    for (car, at, me) in &vehicles {
        let h = lab.hides.entry(car).or_default();
        let far = eyes.iter().map(|e| e.translation().distance(at.translation())).reduce(f32::min).unwrap_or(0.0);
        // la surface : au début (modèles et rampes en place), puis après un choc
        h.survey -= dt;
        if hurt.contains(&car) {
            // (pas à chaque petit choc)
            h.survey = h.survey.min(1.0 + far / 40.0);
        }
        if h.survey <= 0.0 && h.task.is_none() && surveys < SURVEYS_PER_FRAME {
            surveys += 1;
            let back = at.affine().inverse();
            let mut todo = vec![car];
            let mut tins = Vec::new();
            // (la carte graphique seule garde le maillage des tremplins : on le refait)
            if let Ok(t) = tremplins.get(car) {
                let lay = layout();
                if let Some(d) = lay.data.tremplins.iter().min_by(|a, b| a.center().distance(t.translation.xz()).total_cmp(&b.center().distance(t.translation.xz()))) {
                    let (l, w, high) = d.size();
                    tins.extend(Tin::new(&crate::world::tremplin::tremplin_mesh(l, w, high), Affine3A::IDENTITY));
                }
                todo.clear();
            }
            while let Some(e) = todo.pop() {
                if let Ok((mesh, place, wheel, unlit)) = parts.get(e) {
                    // (nos roues tournent : la boue y est l'affaire des pneus)
                    if wheel && me {
                        continue;
                    }
                    // (ni faisceaux, ni croûtes : ils ne font pas d'ombre)
                    if let Some(mesh) = mesh.filter(|_| !unlit).and_then(|m| meshes.get(&m.0)) {
                        tins.extend(Tin::new(mesh, back * place.affine()));
                    }
                }
                todo.extend(children.get(e).into_iter().flatten());
            }
            // (long : fait à côté du jeu, pour qu'aucune image n'attende)
            h.task = Some(AsyncComputeTaskPool::get().spawn(async move {
                let mut h = Hide { lo: Vec3::INFINITY, hi: Vec3::NEG_INFINITY, ..default() };
                for t in &tins {
                    h.add(t);
                }
                (h.cells, h.lo, h.hi)
            }));
        }
        if let Some((cells, lo, hi)) = h.task.as_mut().and_then(|t| block_on(poll_once(t))) {
            (h.cells, h.lo, h.hi, h.task) = (cells, lo, hi, None);
            // (modèle pas encore arrivé : on recommence)
            h.survey = if h.cells.len() < 500 { 0.5 } else { f32::MAX };
            // (partie arrachée : sa boue part avec elle)
            let Hide { cells, mud, .. } = h;
            mud.retain(|(c, side), _| cells.get(c).is_some_and(|f| f[*side as usize].is_finite()));
            h.fresh = true;
        }
        h.wait -= dt;
        h.since += dt;
        // (dix fois par seconde sous les projections, sinon deux fois)
        // (et moins souvent de loin)
        if h.wait > 0.0 || (!h.fresh && h.since < 0.5) || far > SEEN && h.style == style || (h.mud.is_empty() && h.mesh.is_none()) {
            continue;
        }
        h.drip(h.since.min(0.6));
        (h.wait, h.since, h.fresh) = ((0.09 + 0.02 * roll(car.index(), began.elapsed().subsec_micros())) * (1.0 + (far - 15.0).max(0.0) / 15.0), 0.0, false);
        if h.style != style {
            h.drop_mesh(&mut commands);
            (h.mesh, h.style) = (None, style);
        }
        let mesh = h.shape().mesh();
        // (la croûte part avec la voiture quand elle est refaite ou retirée)
        match h.mesh.filter(|e| commands.get_entity(*e).is_some()) {
            Some(e) => {
                commands.entity(e).try_insert(Mesh3d(meshes.add(mesh)));
            }
            None if commands.get_entity(car).is_none() => h.mesh = None,
            None => {
                let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(materials.add(look(style))), Transform::default(), NoFrustumCulling, bevy::pbr::NotShadowCaster, TarCoat)).id();
                commands.queue(move |w: &mut World| {
                    if let Ok(mut car) = w.get_entity_mut(car) {
                        car.add_child(e);
                    } else if let Ok(e) = w.get_entity_mut(e) {
                        e.despawn_recursive();
                    }
                });
                h.mesh = Some(e);
            }
        }
    }
    lab.cost.2 = (lab.cost.2 * 0.995).max(began.elapsed().as_secs_f32() * 1000.0);
}

/// La matière de la boue
fn look(style: MudStyle) -> StandardMaterial {
    let (rough, shine) = match style {
        MudStyle::Smooth => (0.38, 0.4),
        _ => (0.65, 0.2),
    };
    let sheet = style == MudStyle::Sheets;
    StandardMaterial {
        perceptual_roughness: rough,
        reflectance: shine,
        // (reflet du ciel teinté en brun : sinon la boue a l'air chromée)
        attenuation_color: sky_tint(),
        double_sided: sheet,
        cull_mode: if sheet { None } else { Some(bevy::render::render_resource::Face::Back) },
        ..default()
    }
}

// ───────────────────────── Dessin ─────────────────────────

/// Le maillage de toute la boue en vol et au sol
#[derive(Component)]
pub(super) struct MudCloud(MudStyle);

/// Teintes (linéaires) de la boue, d'après le sol de la zone rouge
fn mud_color(roll: f32) -> Vec3 {
    let base = ground_palette()[3] * MUD2_SHADE.get();
    // (un peu plus terreuse que le sol)
    let brown = Vec3::new(base.x * 0.85, base.x * 0.27 + base.y * 0.35, base.x * 0.07 + base.z * 0.3);
    brown * (0.72 + 0.56 * roll)
}

/// Teinte du reflet du ciel sur la boue
pub(crate) fn sky_tint() -> Color {
    Color::linear_rgb(0.42, 0.23, 0.12)
}

fn roll(a: u32, b: u32) -> f32 {
    let n = a.wrapping_mul(374_761_393) ^ b.wrapping_mul(668_265_263);
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

#[allow(clippy::type_complexity)]
pub(super) fn draw(
    mut commands: Commands,
    mut lab: ResMut<MudLab>,
    mut shown: Query<(Entity, &MudCloud, &Mesh3d, &mut Visibility)>,
    (meshes, materials): (Option<ResMut<Assets<Mesh>>>, Option<ResMut<Assets<StandardMaterial>>>),
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let began = Instant::now();
    let style = lab.style;
    if let Ok((e, cloud, ..)) = shown.get_single() {
        if cloud.0 != style {
            commands.entity(e).despawn();
            return;
        }
    }
    if style == MudStyle::Old {
        return;
    }
    let empty = lab.rows.is_empty() && lab.splats.is_empty();
    let mut s = Shape::default();
    if !empty {
        match style {
            MudStyle::Voxels => voxels(&lab, &mut s),
            MudStyle::Smooth => smooth(&lab, &mut s),
            _ => sheets(&lab, &mut s),
        }
    }
    if crate::sphere::on() {
        for p in &mut s.pos {
            p[1] -= crate::sphere::drop_at(Vec2::new(p[0], p[2]));
        }
    }
    let drawn = !s.is_empty();
    match shown.get_single_mut() {
        Ok((_, _, mesh, mut vis)) => {
            vis.set_if_neq(if drawn { Visibility::Inherited } else { Visibility::Hidden });
            if drawn {
                meshes.insert(mesh.id(), s.mesh());
            }
        }
        Err(_) if drawn => {
            commands.spawn((
                MudCloud(style),
                Mesh3d(meshes.add(s.mesh())),
                MeshMaterial3d(materials.add(look(style))),
                Transform::default(),
                NoFrustumCulling,
            ));
        }
        Err(_) => {}
    }
    lab.cost.1 += (began.elapsed().as_secs_f32() * 1000.0 - lab.cost.1) * 0.05;
}

/// Une éclaboussure : (largeur, épaisseur) selon son âge
fn flat(s: &Splat) -> (f32, f32) {
    let left = 1.0 - s.age / MUD2_SPLAT_TIME.get().max(0.1);
    let wide = s.size * (1.0 + (s.age * 14.0).min(1.0)) * (0.4 + 0.6 * left.sqrt());
    (wide, 0.045 * left + 0.004)
}

/// 1. Les cases que la boue remplit
fn voxels(lab: &MudLab, s: &mut Shape) {
    let g = MUD2_VOXEL.get().max(0.03);
    let mut full: HashMap<IVec3, f32> = HashMap::new();
    for row in &lab.rows {
        for (k, b) in row.beads.iter().flatten().enumerate().filter(|b| b.1.size > 0.0) {
            let shade = roll(row.jet ^ row.seq.wrapping_mul(31), k as u32);
            let c = (b.pos / g).floor().as_ivec3();
            full.insert(c, shade);
            let r = b.size * 1.15;
            // (gros paquet : toute une boule de cases)
            if r > g * 1.3 {
                let n = (r / g).ceil() as i32;
                for d in (-n..=n).flat_map(|x| (-n..=n).flat_map(move |y| (-n..=n).map(move |z| IVec3::new(x, y, z)))) {
                    if (((c + d).as_vec3() + 0.5) * g).distance(b.pos) < r {
                        full.entry(c + d).or_insert(shade);
                    }
                }
                continue;
            }
            for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
                if (((c + d).as_vec3() + 0.5) * g).distance(b.pos) < r {
                    full.entry(c + d).or_insert(shade);
                }
            }
        }
    }
    for (c, shade) in &full {
        let lo = c.as_vec3() * g;
        let sides = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z].map(|d| !full.contains_key(&(*c + d)));
        s.block(lo, lo + g, sides, mud_color(*shade), false, 0.0);
    }
    for p in &lab.splats {
        // (des miettes sur la même grille, qui s'enfoncent)
        let (wide, high) = flat(p);
        if wide < g * 0.35 {
            continue;
        }
        let at = ((p.pos / g).floor() + 0.5) * g;
        let mid = Vec3::new(at.x, p.pos.y, at.z);
        let half = Vec3::new(g, 0.0, g) * 0.5;
        s.block(mid - half - Vec3::Y * 0.05, mid + half + Vec3::Y * high, [true, true, true, false, true, true], mud_color(roll(p.seed, 5)), false, 0.0);
    }
}

/// 3. Des facettes tendues entre une rangée et la suivante
fn sheets(lab: &MudLab, s: &mut Shape) {
    let find: HashMap<(u32, u32), usize> = lab.rows.iter().enumerate().map(|(i, r)| ((r.jet, r.seq), i)).collect();
    let ok = |b: &Bead| b.joined && b.size > 0.0;
    for row in &lab.rows {
        let prev = row.seq.checked_sub(1).and_then(|q| find.get(&(row.jet, q))).map(|i| &lab.rows[*i]);
        for leaf in 0..LEAVES {
            for k in 0..WIDE {
                let b = &row.beads[leaf][k];
                let shade = roll(row.jet ^ row.seq.wrapping_mul(31), (leaf * WIDE + k) as u32);
                if let (Some(p), true) = (prev, k + 1 < WIDE) {
                    let q = [&p.beads[leaf][k], &row.beads[leaf][k], &row.beads[leaf][k + 1], &p.beads[leaf][k + 1]];
                    if q.iter().all(|b| ok(b)) && q[0].pos.distance(q[2].pos) < 1.2 {
                        // (un pli au milieu : deux triangles de teintes voisines)
                        s.triangle([q[0].pos, q[1].pos, q[2].pos], mud_color(shade));
                        s.triangle([q[0].pos, q[2].pos, q[3].pos], mud_color((shade + 0.35).fract()));
                    }
                }
                if !b.joined && b.size > 0.0 {
                    // un lambeau, qui tourne en volant
                    let spin = Quat::from_euler(EulerRot::XYZ, row.age * (4.0 + 9.0 * shade) + shade * 6.0, row.age * 7.0 * shade, shade * 9.0);
                    let r = b.size * 2.0;
                    let at = |x: f32, y: f32, z: f32| b.pos + spin * (Vec3::new(x, y, z) * r);
                    let q = [at(-0.9, 0.0, -0.4), at(0.8, 0.1, -0.7), at(0.2, -0.1, 0.9), at(0.0, 0.5, 0.0)];
                    for f in [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]] {
                        s.triangle(f.map(|i| q[i]), mud_color((shade + f[1] as f32 * 0.17).fract()));
                    }
                }
            }
        }
    }
    for p in &lab.splats {
        let (wide, high) = flat(p);
        let top = p.pos + Vec3::Y * (high + 0.01);
        let corner = |k: u32| {
            let a = k as f32 / 5.0 * TAU + roll(p.seed, 9) * 6.0;
            p.pos + Vec3::new(a.cos(), 0.0, a.sin()) * wide * (0.8 + 0.7 * roll(p.seed, k % 5)) + Vec3::Y * 0.004
        };
        for k in 0..5 {
            s.triangle([top, corner(k + 1), corner(k)], mud_color(roll(p.seed, k + 20)));
        }
    }
}

const SIDE: i32 = 8;

/// Densité de la boue, par paquets de 8 x 8 x 8 points
#[derive(Default)]
struct Field {
    find: HashMap<IVec3, usize>,
    packs: Vec<(IVec3, [f32; 512])>,
}

fn slot(p: IVec3) -> usize {
    let l = p & (SIDE - 1);
    (l.x + SIDE * (l.y + SIDE * l.z)) as usize
}

impl Field {
    fn pack(&mut self, key: IVec3) -> usize {
        *self.find.entry(key).or_insert_with(|| {
            self.packs.push((key, [0.0; 512]));
            self.packs.len() - 1
        })
    }
    /// Une boule qui se fond avec ses voisines (`p`, `r` en cases ; `squash` : aplatie)
    fn add(&mut self, p: Vec3, r: f32, squash: f32) {
        let reach = Vec3::new(r, r * squash, r);
        // (une case de marge : les paquets voisins existent là où passe la surface)
        let (lo, hi) = ((p - reach).floor().as_ivec3() - 1, (p + reach).ceil().as_ivec3());
        let mut last = (IVec3::MAX, 0);
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let c = IVec3::new(x, y, z);
                    let key = c >> 3;
                    if key != last.0 {
                        last = (key, self.pack(key));
                    }
                    let d = ((c.as_vec3() - p) / reach).length_squared();
                    if d < 1.0 {
                        self.packs[last.1].1[slot(c)] += (1.0 - d) * (1.0 - d);
                    }
                }
            }
        }
    }
}

/// 2. Une seule surface tendue autour des gouttes
fn smooth(lab: &MudLab, s: &mut Shape) {
    let g = MUD2_SMOOTH.get().max(0.04);
    let mut f = Field::default();
    for row in &lab.rows {
        for beads in &row.beads {
            for (k, b) in beads.iter().enumerate().filter(|b| b.1.size > 0.0) {
                // (dans la nappe, assez grosse pour toucher sa voisine : une peau, pas des billes)
                let near = beads.get(k + 1).or(beads.get(k.wrapping_sub(1))).filter(|o| o.joined && o.size > 0.0);
                let r = match near {
                    Some(o) if b.joined => (b.size * 1.5).max((b.pos.distance(o.pos) * 0.85).min(0.17)),
                    _ => b.size * 1.6,
                };
                f.add(b.pos / g, (r / g).max(1.3), 1.0);
            }
        }
    }
    for p in &lab.splats {
        let (wide, high) = flat(p);
        // une goutte écrasée, bombée, qui s'enfonce avec l'âge
        let color = mud_color(0.5);
        let stretch = Vec2::from_angle(roll(p.seed, 9) * 6.3);
        let top = s.point(p.pos + Vec3::Y * (high * 1.3 + 0.004), Vec3::Y, color);
        const TURN: u32 = 10;
        for (ring, (far, low)) in [(0.62, 0.95), (1.0, -0.2)].into_iter().enumerate() {
            for k in 0..TURN {
                let a = k as f32 / TURN as f32 * TAU;
                let wave = 1.0 + 0.22 * (a * 2.0 + stretch.x * 3.0).sin() + 0.14 * (a * 3.0 + stretch.y * 5.0).cos();
                let out = Vec3::new(a.sin(), 0.0, a.cos());
                let i = s.point(p.pos + out * wide * far * wave * 1.2 + Vec3::Y * high * low, (out * far * 1.4 + Vec3::Y * 0.8).normalize(), color);
                let next = top + 1 + ring as u32 * TURN + (k + 1) % TURN;
                if ring == 0 {
                    s.idx.extend([top, i, next]);
                } else {
                    s.quad([i - TURN, i, next, next - TURN]);
                }
            }
        }
    }
    surface(&f, g, s, mud_color(0.5));
}

const LEVEL: f32 = 0.28;

/// Les cases d'un paquet que la surface traverse : leur numéro, quels coins
/// sont dans la boue (un bit chacun), le point et la lumière
type Cut = (u16, u8, Vec3, Vec3);

fn cut_pack(f: &Field, i: usize, g: f32) -> Vec<Cut> {
    const N: usize = SIDE as usize + 1;
    let corner = |k: usize| IVec3::new((k & 1) as i32, (k >> 1 & 1) as i32, (k >> 2 & 1) as i32);
    let (key, own) = &f.packs[i];
    // le paquet, avec le premier rang de ses voisins
    let mut v = [0.0_f32; N * N * N];
    let mut full = false;
    for k in 0..8 {
        let far = corner(k);
        let pack = if k == 0 { own } else if let Some(n) = f.find.get(&(*key + far)) { &f.packs[*n].1 } else { continue };
        let range = |side: i32| if side == 1 { 0..1 } else { 0..SIDE };
        for z in range(far.z) {
            for y in range(far.y) {
                for x in range(far.x) {
                    let value = pack[(x + SIDE * (y + SIDE * z)) as usize];
                    full |= value > LEVEL;
                    v[(x + far.x * SIDE) as usize + N * ((y + far.y * SIDE) as usize + N * (z + far.z * SIDE) as usize)] = value;
                }
            }
        }
    }
    let mut out = Vec::new();
    if !full {
        return out;
    }
    let base = *key * SIDE;
    let steps: [usize; 8] = std::array::from_fn(|k| (k & 1) + N * ((k >> 1 & 1) + N * (k >> 2 & 1)));
    for n in 0..512 {
        let (x, y, z) = (n % 8, n / 8 % 8, n / 64);
        let at = x + N * (y + N * z);
        let c: [f32; 8] = std::array::from_fn(|k| v[at + steps[k]]);
        let mask = c.iter().enumerate().fold(0u8, |m, (k, x)| m | ((*x > LEVEL) as u8) << k);
        if mask == 0 || mask == 255 {
            continue;
        }
        let (mut sum, mut cuts, mut slope) = (Vec3::ZERO, 0.0, Vec3::ZERO);
        for a in 0..8 {
            for axis in 0..3 {
                let b = a | 1 << axis;
                if b == a {
                    continue;
                }
                slope[axis] += c[b] - c[a];
                if (mask >> a ^ mask >> b) & 1 == 1 {
                    let mut p = corner(a).as_vec3();
                    p[axis] = (LEVEL - c[a]) / (c[b] - c[a]);
                    sum += p;
                    cuts += 1.0;
                }
            }
        }
        let place = ((base + IVec3::new(x as i32, y as i32, z as i32)).as_vec3() + sum / cuts) * g;
        out.push((n as u16, mask, place, -slope.normalize_or(Vec3::NEG_Y)));
    }
    out
}

/// La surface où la densité vaut `LEVEL` : un point par case traversée, reliés
/// (« surface nets »), ce qui donne des formes arrondies sans arête
fn surface(f: &Field, g: f32, s: &mut Shape, color: Vec3) {
    const NONE: u32 = u32::MAX;
    // (les paquets sont indépendants : partagés entre les cœurs du processeur)
    let share = f.packs.len().div_ceil(16).max(8);
    let all: Vec<Vec<Cut>> = bevy::tasks::ComputeTaskPool::get_or_init(Default::default)
        .scope(|scope| {
            for start in (0..f.packs.len()).step_by(share) {
                scope.spawn(async move { (start..(start + share).min(f.packs.len())).map(|i| cut_pack(f, i, g)).collect::<Vec<_>>() });
            }
        })
        .into_iter()
        .flatten()
        .collect();
    let mut points: Vec<[u32; 512]> = vec![[NONE; 512]; f.packs.len()];
    for (cuts, points) in all.iter().zip(&mut points) {
        for (n, _, at, normal) in cuts {
            points[*n as usize] = s.point(*at, *normal, color);
        }
    }
    for (i, cuts) in all.iter().enumerate() {
        let base = f.packs[i].0 * SIDE;
        for (n, mask, ..) in cuts {
            let n = *n as i32;
            let l = IVec3::new(n % 8, n / 8 % 8, n / 64);
            let point = |c: IVec3| {
                if c.min_element() >= 0 {
                    points[i][slot(c)]
                } else {
                    let c = base + c;
                    f.find.get(&(c >> 3)).map_or(NONE, |i| points[*i][slot(c)])
                }
            };
            let here = mask & 1 == 1;
            for axis in 0..3 {
                if here == (mask >> (1 << axis) & 1 == 1) {
                    continue;
                }
                let [u, v] = [1, 2].map(|k| IVec3::AXES[(axis + k) % 3]);
                let q = [point(l), point(l - u), point(l - u - v), point(l - v)];
                if q.contains(&NONE) {
                    continue;
                }
                s.quad(if here { q } else { [q[3], q[2], q[1], q[0]] });
            }
        }
    }
}

// ───────────────────────── Ce qui colle ─────────────────────────

/// La boue collée à une voiture : de 0 (propre) à 1 (couverte)
#[derive(Component, Default)]
pub(crate) struct Muddy {
    pub(crate) amount: f32,
    style: MudStyle,
    coats: Vec<(Entity, Entity, Affine3A)>,
    hubs: Vec<Entity>,
    material: Option<Handle<TarMaterial>>,
    stale: bool,
    wait: f32,
}

impl Muddy {
    /// `thrown` : ce que projettent ses roues ; `soft` : le sol sous elle
    fn grow(&mut self, thrown: f32, soft: f32, speed: f32, dt: f32) {
        let fill = MUD2_COAT_TIME.get().max(0.5);
        self.amount += dt / fill * (thrown + 0.15 * soft * (speed / 10.0).min(1.0)) * (1.0 - self.amount * 0.7);
        // (hors de la boue, elle sèche et s'en va)
        self.amount -= dt / MUD2_DRY_TIME.get().max(1.0) * (1.0 - soft);
        self.amount = self.amount.clamp(0.0, 1.0);
    }
}

/// À quel point un endroit de la voiture reçoit la boue (autour de 0 : rien ; 1 : le premier sali)
fn reached(p: Vec3, dims: &CarDims, seed: f32) -> f32 {
    let bump = |d: f32, w: f32| (-(d / w).powi(2)).exp();
    let behind = if p.x.abs() > 0.5 { [0, 2].map(|k| bump(p.z - dims.wheels[k].1 - 0.5, 0.5)).into_iter().fold(0.0, f32::max) } else { 0.0 };
    let tail = bump(p.z - dims.body.4, 0.45);
    let q = p / VOXEL_SIZE;
    let noise = 0.5 * (q.x * 1.3 + q.y * 0.4 + seed).sin() * (q.z * 1.1 - q.x * 0.4).cos() + 0.5 * (q.z * 0.9 + seed * 1.7).sin() * (q.y * 1.2 + q.z * 0.35).cos();
    // (coulures : des traînées de haut en bas)
    let run = 0.5 + 0.5 * ((q.x + q.z) * 2.6 + (q.z * 0.7).sin() * 2.0 + seed).sin();
    let h = p.y;
    (0.62 - 0.62 * h) + behind * (0.85 - 0.45 * h).max(0.0) + tail * (0.6 - 0.35 * h).max(0.0) + noise * 0.3 + run * 0.12 - 0.12
}

/// Quantité de boue à partir de laquelle cet endroit est couvert (au-delà de 1 : jamais)
fn threshold(p: Vec3, dims: &CarDims, seed: f32) -> f32 {
    1.12 - reached(p, dims, seed)
}

/// La croûte d'une pièce ; chaque face est découpée assez fin pour que son
/// bord avance petit à petit
fn mud_crust(style: MudStyle, dims: &CarDims, seed: u32, mesh: &Mesh, original: Option<&DentOriginal>, at: Affine3A, blocked: &dyn Fn(Vec3) -> bool) -> Shape {
    use crate::items::tar::voxels_of;
    let mut s = Shape::default();
    let phase = roll(seed, 3) * 6.0;
    let cuts = if style == MudStyle::Voxels { 2 } else { 3 };
    let small = VOXEL_SIZE / cuts as f32;
    for (cell, shift) in voxels_of(mesh, original) {
        let lo = cell.as_vec3() * VOXEL_SIZE + shift;
        let mid = lo + VOXEL_SIZE * 0.5;
        for (n, d) in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z].into_iter().enumerate() {
            if blocked(at.transform_point3(mid - shift + d * VOXEL_SIZE)) {
                continue;
            }
            let axis = n / 2;
            let (u, v) = (Vec3::AXES[(axis + 1) % 3], Vec3::AXES[(axis + 2) % 3]);
            // (dans le sens où on la voit de dehors)
            let (u, v) = if n % 2 == 0 { (u, v) } else { (v, u) };
            let foot = lo + if n % 2 == 0 { d * VOXEL_SIZE } else { Vec3::ZERO };
            for a in 0..cuts {
                for b in 0..cuts {
                    let p = foot + u * small * a as f32 + v * small * b as f32;
                    let from_at = |x: f32, y: f32| threshold(at.transform_point3(p + (u * x + v * y) * small), dims, phase);
                    let dice = roll(seed ^ (cell.x * 73 + cell.y * 19 + cell.z * 7) as u32, (n * 16 + a * 4 + b) as u32);
                    let color = mud_color(dice);
                    let q = [Vec3::ZERO, u, u + v, v];
                    if style == MudStyle::Smooth {
                        let from = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| from_at(x, y));
                        if from.iter().all(|f| *f > 1.0) {
                            continue;
                        }
                        s.face_from(q.map(|k| p + k * small + d * 0.012), mud_color(0.5), from);
                        continue;
                    }
                    let from = (from_at(0.5, 0.5) + 0.12 * (dice - 0.5)).max(0.03);
                    if from > 1.0 {
                        continue;
                    }
                    if style == MudStyle::Sheets {
                        // deux facettes de travers
                        let lift = |k: Vec3| {
                            let w = p + k * small;
                            let r = roll((w.x * 200.0).round() as i32 as u32, ((w.y * 200.0).round() as i32 * 977 + (w.z * 200.0).round() as i32) as u32);
                            w + d * (0.008 + 0.03 * r)
                        };
                        let c = q.map(lift);
                        s.triangle_from([c[0], c[1], c[2]], color, from);
                        s.triangle_from([c[0], c[2], c[3]], mud_color((dice + 0.4).fract()), from + 0.04);
                        continue;
                    }
                    // une première couche, puis une deuxième plus épaisse
                    let layer = |s: &mut Shape, high: f32, from: f32| {
                        let (x, y) = (p + d * -0.002, p + (u + v) * small + d * high);
                        let mut sides = [true; 6];
                        sides[n ^ 1] = false;
                        s.block(x.min(y), x.max(y), sides, color, false, from);
                    };
                    layer(&mut s, 0.022, from);
                    if dice > 0.35 && from < 0.7 {
                        layer(&mut s, 0.03 + 0.045 * dice, from + 0.25);
                    }
                    // coulures
                    let down = at.matrix3.transpose() * Vec3::NEG_Y;
                    if d.dot(down).abs() < 0.3 && dice > 0.93 && from < 0.6 {
                        let long = 0.08 + 1.6 * (dice - 0.93);
                        let (x, y) = (p + d * -0.002 + (u + v) * small * 0.25, p + (u + v) * small * 0.75 + d * 0.03 + down * long);
                        s.block(x.min(y), x.max(y), [true; 6], color, false, from + 0.2);
                    }
                }
            }
        }
    }
    s
}

/// Les plaques sur une jante
fn mud_hub(style: MudStyle, radius: f32, half: f32, seed: u32) -> Mesh {
    let mut s = Shape::default();
    let size = VOXEL_SIZE * if style == MudStyle::Voxels { 0.5 } else { 0.34 };
    let n = (radius * 0.72 / size).ceil() as i32;
    for y in -n..n {
        for z in -n..n {
            let mid = Vec2::new(y as f32 + 0.5, z as f32 + 0.5) * size;
            let dice = roll(seed ^ (y * 31) as u32, z as u32);
            if mid.length() > radius * 0.72 {
                continue;
            }
            // (d'abord près du pneu, puis vers le milieu)
            let from = 0.75 - 0.55 * mid.length() / (radius * 0.72) + 0.3 * dice;
            for side in [-1.0_f32, 1.0] {
                let (a, b) = (side * (half - 0.01), side * (half + 0.012 + 0.02 * dice));
                s.block(
                    Vec3::new(a.min(b), mid.x - size * 0.5, mid.y - size * 0.5),
                    Vec3::new(a.max(b), mid.x + size * 0.5, mid.y + size * 0.5),
                    [side > 0.0, side < 0.0, true, true, true, true],
                    mud_color(dice),
                    false,
                    from,
                );
            }
        }
    }
    s.mesh()
}

#[allow(clippy::type_complexity)]
pub(super) fn stick(
    mut commands: Commands,
    (lab, time): (Res<MudLab>, Res<Time>),
    mut cars: Query<(Entity, &CarModel, &mut Muddy, &GlobalTransform)>,
    parts: Query<(&CarPart, &Parent)>,
    (children, eyes): (Query<&Children>, Query<&GlobalTransform, (With<Camera3d>, With<PlayerView>)>),
    (spots, shapes): (Query<&Transform, Without<TarCoat>>, Shapes),
    mut coats: Query<&mut Transform, With<TarCoat>>,
    wheels: Query<(Entity, &WheelRot, &Parent)>,
    (meshes, materials): (Option<ResMut<Assets<Mesh>>>, Option<ResMut<Assets<TarMaterial>>>),
    mut hits: EventReader<VehicleImpact>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let hurt: HashSet<Entity> = hits.read().map(|h| h.entity).collect();
    let far = |at: &GlobalTransform| eyes.iter().map(|e| e.translation().distance(at.translation())).reduce(f32::min).unwrap_or(0.0);
    // Au tour de qui : ceux qui attendent depuis longtemps et qu'on voit de près
    let mut turns: Vec<(f32, Entity)> = cars
        .iter()
        .filter(|(car, _, m, _)| m.wait <= 0.0 && m.amount > 0.02 && (m.stale || hurt.contains(car)))
        .map(|(car, _, m, at)| (far(at), (0.1 - m.wait), car))
        .filter(|(far, ..)| *far < SEEN)
        .map(|(far, late, car)| (late / (10.0 + far), car))
        .collect();
    turns.sort_by(|a, b| b.0.total_cmp(&a.0));
    turns.truncate(COATS_PER_FRAME);
    for (car, model, mut m, at) in &mut cars {
        m.wait -= time.delta_secs();
        m.stale |= hurt.contains(&car);
        let turn = turns.iter().any(|t| t.1 == car);
        let gone = m.hubs.iter().any(|h| coats.get(*h).is_err());
        if m.style != lab.style || gone || turn {
            for e in std::mem::take(&mut m.coats).into_iter().map(|c| c.0).chain(std::mem::take(&mut m.hubs)) {
                if let Some(c) = commands.get_entity(e) {
                    c.despawn_recursive();
                }
            }
            if m.style != lab.style {
                (m.style, m.material) = (lab.style, None);
            }
            (m.stale, m.wait) = (true, m.wait.min(0.0));
        }
        if m.amount <= 0.02 {
            continue;
        }
        let style = m.style;
        let shell = m.material.get_or_insert_with(|| materials.add(crate::items::tar::mud_material(style == MudStyle::Smooth))).clone();
        crate::items::tar::set_amount(&mut materials, &shell, m.amount);
        if turn {
            (m.stale, m.wait) = (false, 0.4 * (1.0 + (far(at) - 15.0).max(0.0) / 12.0));
            let dims = car_dims(model.0);
            let seed = car.index();
            m.coats = coat(&mut commands, car, &shell, &parts, &children, &spots, &shapes, &mut meshes, &|mesh, original, at, blocked| mud_crust(style, &dims, seed, mesh, original, at, blocked));
            m.hubs = hubs_of(&mut commands, car, &shell, &wheels, &children, &shapes, &mut meshes, &|radius, half| mud_hub(style, radius, half, seed));
        }
        m.coats.retain(|(e, part, under)| {
            let held = parts.get(*part).is_ok_and(|(_, p)| p.get() == car);
            if !held {
                if let Some(c) = commands.get_entity(*e) {
                    c.despawn_recursive();
                }
            } else if let (Ok(mut at), Ok(p)) = (coats.get_mut(*e), spots.get(*part)) {
                *at = Transform::from_matrix(Mat4::from(p.compute_affine() * *under));
            }
            held
        });
    }
}

/// L'essai est fini : la voiture repart propre, le mode choisi revient
pub(super) fn leave(mut commands: Commands, mut lab: ResMut<MudLab>, mut cars: Query<(Entity, &mut Muddy)>, clouds: Query<Entity, With<MudCloud>>) {
    if let Some(mode) = MODE_BEFORE.lock().ok().and_then(|mut m| m.take()) {
        set_active_mode((*mode).clone());
    }
    for e in &clouds {
        commands.entity(e).despawn();
    }
    lab.wipe(&mut commands, &mut cars);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La surface lisse d'une goutte est fermée et regarde vers le dehors
    #[test]
    fn a_drop_is_closed() {
        for at in [Vec3::splat(0.3), Vec3::new(-7.9, 8.0, 15.6)] {
            let mut f = Field::default();
            f.add(at, 4.0, 1.0);
            let mut s = Shape::default();
            surface(&f, 1.0, &mut s, Vec3::ONE);
            let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
            assert!(!s.idx.is_empty());
            for t in s.idx.chunks_exact(3) {
                let p = [0, 1, 2].map(|k| Vec3::from(s.pos[t[k] as usize]));
                let out = (p[0] + p[1] + p[2]) / 3.0 - at;
                assert!((p[1] - p[0]).cross(p[2] - p[0]).dot(out) > -1e-4, "face à l'envers");
                assert!(Vec3::from(s.nrm[t[0] as usize]).dot(p[0] - at) > 0.0, "lumière à l'envers");
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                }
            }
            assert!(edges.values().all(|n| *n == 0), "surface ouverte");
        }
    }
}
