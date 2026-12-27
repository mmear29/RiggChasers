//! Le Colisée : une arène de sable qui épouse le circuit, quel qu'il soit.
//! Le podium suit l'enveloppe de la piste, puis trois étages de gradins, une
//! colonnade et le velarium. La foule est animée par la carte graphique
//! (`assets/shaders/foule.wgsl`) : elle se lève au passage des voitures, crie
//! aux explosions et fait la ola.

use super::*;
use bevy::audio::Volume;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, NotShadowCaster};
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};

const STONE: Vec3 = Vec3::new(0.56, 0.42, 0.27);
const MARBLE: Vec3 = Vec3::new(0.72, 0.63, 0.50);
const SHADE: Vec3 = Vec3::new(0.055, 0.036, 0.026);
const RED: Vec3 = Vec3::new(0.44, 0.022, 0.020);
const CREAM: Vec3 = Vec3::new(0.80, 0.68, 0.48);
const GOLD: Vec3 = Vec3::new(0.86, 0.47, 0.07);
const PURPLE: Vec3 = Vec3::new(0.20, 0.022, 0.21);
const BRONZE: Vec3 = Vec3::new(0.30, 0.15, 0.05);
const WOOD: Vec3 = Vec3::new(0.20, 0.095, 0.040);
const IRON: Vec3 = Vec3::new(0.10, 0.10, 0.11);
/// Couleurs du feu : très saturées, sinon elles pâlissent à l'écran
const FIRE: Vec3 = Vec3::new(1.8, 0.50, 0.015);
const SKINS: [Vec3; 4] = [Vec3::new(0.62, 0.34, 0.20), Vec3::new(0.50, 0.25, 0.13), Vec3::new(0.33, 0.15, 0.075), Vec3::new(0.14, 0.065, 0.035)];
/// Les quatre écuries des courses de chars : rouges, bleus, verts, blancs
const TEAMS: [Vec3; 4] = [Vec3::new(0.52, 0.03, 0.03), Vec3::new(0.03, 0.12, 0.48), Vec3::new(0.05, 0.30, 0.07), Vec3::new(0.80, 0.76, 0.68)];

/// Hauteur du podium (m), et largeur visée d'une travée
const PODIUM: f32 = 3.6;
const BAY: f32 = 12.0;
/// Points de la courbe par travée
const STEPS: usize = 12;
/// Groupes de spectateurs autour de l'arène (ceux qu'on ne voit pas ne sont
/// pas dessinés)
const WEDGES: usize = 28;
const HOTS: usize = 12;

/// Un étage : début (m depuis le podium), hauteur du sol, rangs, profondeur et
/// hauteur d'un rang
struct Tier {
    off: f32,
    y: f32,
    rows: usize,
    deep: f32,
    rise: f32,
}
const TIERS: [Tier; 3] = [
    Tier { off: 1.7, y: PODIUM, rows: 9, deep: 0.90, rise: 0.50 },
    Tier { off: 11.3, y: 10.3, rows: 9, deep: 0.90, rise: 0.60 },
    Tier { off: 20.9, y: 18.5, rows: 7, deep: 0.85, rise: 0.70 },
];
/// La colonnade du sommet : début et hauteur du sol
const TOP_OFF: f32 = 28.2;
const TOP_Y: f32 = 23.6;

// ───────────────────────────── La foule ─────────────────────────────

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub(crate) struct CrowdState {
    main: Vec4,
    wave: Vec4,
    hot: [Vec4; HOTS],
    /// x = 1 : éclairage simplifié
    light: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct CrowdExt {
    #[uniform(100)]
    state: CrowdState,
}

impl MaterialExtension for CrowdExt {
    fn vertex_shader() -> ShaderRef {
        "shaders/foule.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/foule.wgsl".into()
    }
}

pub(crate) type CrowdMaterial = ExtendedMaterial<StandardMaterial, CrowdExt>;

/// Milieu de l'arène (pour la ola)
#[derive(Component)]
pub(crate) struct Arena(Vec2);

/// Ce que ressent la foule
#[derive(Default)]
pub(crate) struct Mood {
    /// Ambiance générale, 0 à 1
    level: f32,
    /// Ce qui vient de se passer : place, force
    spots: Vec<(Vec2, f32)>,
    /// Attente avant le prochain cri (s)
    wait: f32,
    epoch: Option<u32>,
    /// Éliminations déjà fêtées, et olas encore à faire
    kills: u32,
    waiting: u32,
    /// L'ola d'une élimination en cours : d'où elle part (tours), son âge (s)
    ola: Option<(f32, f32)>,
    /// Où la dernière voiture a été détruite
    wreck: Option<Vec2>,
}

impl Mood {
    /// Une ola de plus, qui part de cet endroit
    fn start_ola(&mut self, center: Vec2) {
        let away = self.wreck.unwrap_or(center + Vec2::Y) - center;
        self.ola = Some((away.x.atan2(away.y) / TAU, 0.0));
        self.waiting -= 1;
    }
}

/// Force des cris pendant l'ola d'une élimination, de 0 à 1 : à 1, la foule
/// couvre la musique (`ambience_audio` la baisse d'autant)
#[derive(Resource, Default)]
pub(crate) struct Roar(pub(crate) f32);

/// Force visée des cris quand l'ola a fait cette part du tour
fn roar_at(done: f32) -> f32 {
    let k = (done / 0.65).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// La foule en boucle : son grondement, ou (vrai) les cris de l'ola
#[derive(Component)]
pub(crate) struct CrowdNoise(pub(crate) bool);

/// La foule réagit à la course : voitures qui passent, chocs, explosions,
/// voitures détruites. Une voiture en élimine une autre : une ola part de là,
/// fait un tour complet, et les cris montent jusqu'à couvrir la musique. Rien en réseau : chacun a sa foule.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn update_crowd(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    asset_server: Res<AssetServer>,
    (settings, screen, setup, board): (Res<Settings>, Res<State<AppState>>, Res<MatchSetup>, Res<Scoreboard>),
    arena: Query<&Arena>,
    cars: Query<&Transform, Or<(With<DrivenCar>, With<RemoteCar>)>>,
    (mut booms, mut impacts, mut wrecks): (EventReader<BoomSound>, EventReader<VehicleImpact>, EventReader<VehicleDestroyed>),
    noise: Query<(Entity, &CrowdNoise, Option<&AudioSink>)>,
    mut crowds: ResMut<Assets<CrowdMaterial>>,
    (mut mood, mut roar): (Local<Mood>, ResMut<Roar>),
    // volumes lissés : grondement, cris de l'ola
    mut loud: Local<[f32; 2]>,
) {
    let volume = COLISEE_CROWD_VOLUME.get() * settings.sfx_gain();
    let here = theme() == Theme::Colosseum;
    // les deux boucles : présentes seulement dans ce décor
    let on = here && *screen.get() == AppState::Playing;
    let targets = if on { [0.07 + 0.16 * mood.level.min(1.0), 1.15 * roar.0] } else { [0.0; 2] };
    for (l, target) in loud.iter_mut().zip(targets) {
        *l += (target - *l) * (1.0 - (-3.0 * real.delta_secs().min(0.05)).exp());
    }
    if noise.is_empty() && here {
        for (file, ola) in [("sounds/foule_boucle.ogg", false), ("sounds/foule_ola.ogg", true)] {
            commands.spawn((AudioPlayer::new(asset_server.load(file)), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)), CrowdNoise(ola)));
        }
    }
    for (e, kind, sink) in &noise {
        let l = loud[kind.0 as usize];
        if !here && l < 0.01 {
            commands.entity(e).despawn_recursive();
        } else if let Some(s) = sink {
            s.set_volume(l * volume);
        }
    }
    if !here {
        (booms.clear(), impacts.clear(), wrecks.clear());
        *mood = Mood { kills: board.car_kills, ..default() };
        roar.0 = 0.0;
        return;
    }

    let dt = time.delta_secs().min(0.05);
    let react = COLISEE_MOOD.get();
    let mut shout: Option<(&'static str, f32)> = None;
    let m = &mut *mood;
    m.wait = (m.wait - dt).max(0.0);
    for b in booms.read() {
        m.spots.push((b.0.xz(), 1.0));
        m.level += 0.20 * react;
        shout = Some(("sounds/foule_clameur.ogg", 0.22));
    }
    for i in impacts.read().filter(|i| i.speed > 7.0) {
        let k = ((i.speed - 7.0) / 12.0).clamp(0.2, 1.0);
        m.spots.push((i.position.xz(), k));
        m.level += 0.10 * k * react;
        if k > 0.6 && shout.is_none() {
            shout = Some(("sounds/foule_oh.ogg", 0.18 * k));
        }
    }
    for w in wrecks.read() {
        m.spots.push((w.position.xz(), 1.4));
        m.level += 0.55 * react;
        m.wait = 0.0;
        m.wreck = Some(w.position.xz());
        shout = Some(("sounds/foule_oh.ogg", 0.50));
    }
    // une partie commence : trompes romaines, et l'arène debout
    if setup.in_match && m.epoch != Some(setup.epoch) && !cars.is_empty() {
        m.epoch = Some(setup.epoch);
        (m.ola, m.waiting, m.kills) = (None, 0, board.car_kills);
        m.level = 0.9 * react.min(1.0);
        m.wait = 0.0;
        shout = Some(("sounds/foule_clameur.ogg", 0.40));
        if volume > 0.0 {
            commands.spawn((AudioPlayer::new(asset_server.load("sounds/cornu.ogg")), PlaybackSettings::DESPAWN.with_volume(Volume::new(0.6 * volume))));
        }
    }
    if let Some((file, v)) = shout.filter(|_| m.wait <= 0.0 && volume > 0.0) {
        m.wait = 2.2;
        commands.spawn((AudioPlayer::new(asset_server.load(file)), PlaybackSettings::DESPAWN.with_volume(Volume::new(v * volume))));
    }
    let calm = 0.10;
    m.level = (calm + (m.level - calm) * (-dt / 4.5).exp()).clamp(0.0, 1.0);
    for s in &mut m.spots {
        s.1 -= dt / 3.5;
    }
    m.spots.retain(|s| s.1 > 0.0);
    if m.spots.len() > 6 {
        let extra = m.spots.len() - 6;
        m.spots.drain(..extra);
    }

    // une voiture vient d'en éliminer une autre : l'arène entière fait l'ola
    let center = arena.get_single().map_or(Vec2::ZERO, |a| a.0);
    let lap = COLISEE_OLA_TIME.get().max(2.0);
    if board.car_kills > m.kills {
        // (éliminations à la suite : trois olas au plus)
        m.waiting = (m.waiting + board.car_kills - m.kills).min(2);
        if m.ola.is_none() {
            m.start_ola(center);
        }
    }
    m.kills = board.car_kills;
    if let Some((from, age)) = m.ola {
        m.ola = Some((from, age + dt));
        if age + dt >= lap {
            m.ola = None;
            if m.waiting > 0 {
                m.start_ola(center);
            }
        }
    }
    // les cris montent pendant le tour, puis retombent en quelques secondes
    let shouting = m.ola.map_or(0.0, |(_, age)| roar_at(age / lap));
    roar.0 = (roar.0 - dt / 3.0).max(shouting);

    let Ok(arena) = arena.get_single() else { return };
    let mut hot = [Vec4::ZERO; HOTS];
    let events = m.spots.iter().map(|(p, k)| Vec4::new(p.x, p.y, k * react, 46.0));
    let passing = cars.iter().map(|tf| Vec4::new(tf.translation.x, tf.translation.z, 0.75 * react, 27.0));
    for (slot, h) in hot.iter_mut().zip(events.chain(passing)) {
        *slot = h;
    }
    let t = time.elapsed_secs_wrapped();
    // l'ola : celle d'une élimination, sinon une petite de temps en temps
    let (from, turn) = match m.ola {
        Some((from, age)) => (from, age / lap),
        None => {
            let every = COLISEE_OLA.get();
            (0.0, if every > 0.0 { (t % every.max(lap)) / lap } else { 2.0 })
        }
    };
    // (elle naît et meurt sur place)
    let force = if turn < 1.0 { (turn * 14.0).min((1.0 - turn) * 14.0).clamp(0.0, 1.0) } else { 0.0 };
    let state = CrowdState { main: Vec4::new(t, m.level, arena.0.x, arena.0.y), wave: Vec4::new(from + turn, if m.ola.is_some() { 0.13 } else { 0.06 }, force, 1.0), hot, light: Vec4::X * light_scenery() as u8 as f32 };
    for (_, mat) in crowds.iter_mut() {
        mat.extension.state = state;
    }
}

// ───────────────────────────── La courbe ─────────────────────────────

/// Le pied du podium : une courbe fermée autour du circuit, en points
/// réguliers, et la direction (à plat) qui s'éloigne de l'arène
struct Ring {
    pts: Vec<Vec2>,
    out: Vec<Vec2>,
    bays: usize,
    center: Vec2,
}

fn hull(mut p: Vec<Vec2>) -> Vec<Vec2> {
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup();
    let half = |it: &mut dyn Iterator<Item = Vec2>| {
        let mut h: Vec<Vec2> = Vec::new();
        for q in it {
            while h.len() >= 2 && (h[h.len() - 1] - h[h.len() - 2]).perp_dot(q - h[h.len() - 2]) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

impl Ring {
    fn around(points: Vec<Vec2>, gap: f32) -> Ring {
        // l'enveloppe, écartée de `gap` : des droites et des arcs
        let h = hull(points);
        let n = h.len();
        let mut line: Vec<Vec2> = Vec::new();
        for i in 0..n {
            let (a, b, c) = (h[(i + n - 1) % n], h[i], h[(i + 1) % n]);
            // (sens trigonométrique : l'extérieur est à droite)
            let right = |d: Vec2| Vec2::new(d.y, -d.x).normalize_or(Vec2::X);
            let (n0, n1) = (right(b - a), right(c - b));
            let turn = n0.angle_to(n1);
            let parts = (turn.abs() / 0.08).ceil().max(1.0) as usize;
            for k in 0..=parts {
                line.push(b + Vec2::from_angle(turn * k as f32 / parts as f32).rotate(n0) * gap);
            }
        }
        // points réguliers, un nombre entier de travées
        let even = |line: &[Vec2], count: usize| -> Vec<Vec2> {
            let n = line.len();
            let total: f32 = (0..n).map(|i| line[i].distance(line[(i + 1) % n])).sum();
            let (mut k, mut done) = (0, 0.0);
            (0..count)
                .map(|i| {
                    let d = i as f32 / count as f32 * total;
                    loop {
                        let l = line[k % n].distance(line[(k + 1) % n]);
                        if done + l >= d || k + 1 >= n {
                            return line[k % n].lerp(line[(k + 1) % n], ((d - done) / l.max(1e-6)).clamp(0.0, 1.0));
                        }
                        done += l;
                        k += 1;
                    }
                })
                .collect()
        };
        let total: f32 = (0..line.len()).map(|i| line[i].distance(line[(i + 1) % line.len()])).sum();
        let bays = ((total / BAY).round() as usize).max(8);
        let count = bays * STEPS;
        let mut pts = even(&line, count);
        // coins adoucis (jamais plus près de la piste que prévu : une moyenne
        // de voisins rentre à peine dans une courbe convexe)
        for _ in 0..3 {
            pts = (0..count).map(|i| (0..9).map(|k| pts[(i + count + k - 4) % count]).sum::<Vec2>() / 9.0).collect();
        }
        let out = (0..count).map(|i| pts[(i + 1) % count] - pts[(i + count - 1) % count]).map(|d| Vec2::new(d.y, -d.x).normalize_or(Vec2::X)).collect();
        let center = pts.iter().sum::<Vec2>() / count as f32;
        Ring { pts, out, bays, center }
    }

    fn count(&self) -> usize {
        self.pts.len()
    }
    /// Le point `i` de la courbe (avec ses fractions), `off` mètres plus loin
    fn at(&self, i: f32, off: f32, y: f32) -> Vec3 {
        let n = self.count();
        let (k, f) = (i.floor(), i - i.floor());
        let k = k.rem_euclid(n as f32) as usize % n;
        let p = self.pts[k].lerp(self.pts[(k + 1) % n], f) + self.outward(i) * off;
        Vec3::new(p.x, y, p.y)
    }
    fn outward(&self, i: f32) -> Vec2 {
        let n = self.count();
        let (k, f) = (i.floor(), i - i.floor());
        let k = k.rem_euclid(n as f32) as usize % n;
        self.out[k].lerp(self.out[(k + 1) % n], f).normalize_or(Vec2::X)
    }
    /// Repère posé à cet endroit : x à droite quand on regarde l'arène... vu de
    /// la piste, y en haut, +z vers l'arène
    fn spot(&self, i: f32, off: f32, y: f32) -> Spot {
        let o = self.outward(i);
        Spot::new(self.at(i, off, y), (-o.x).atan2(-o.y))
    }
    /// La travée la plus loin dans cette direction
    fn bay_toward(&self, dir: Vec2) -> usize {
        let mid = |b: usize| self.pts[b * STEPS + STEPS / 2];
        (0..self.bays).max_by(|a, b| (mid(*a) - self.center).dot(dir).total_cmp(&(mid(*b) - self.center).dot(dir))).unwrap_or(0)
    }
}

// ───────────────────────────── Tissus et gens ─────────────────────────────

/// Tissu dans le plan (u, v), en carrés ; `color` par carré (None : trou) ;
/// `amp(j)` : de combien il ondule à cette rangée de sommets
fn cloth(m: &mut Shape, corner: Vec3, u: Vec3, v: Vec3, (nx, ny): (i32, i32), phase: f32, amp: impl Fn(i32, i32) -> f32, color: impl Fn(i32, i32) -> Option<Vec3>) {
    let normal = u.cross(v).normalize_or(Vec3::Y);
    let normal = if normal.y < -0.3 { -normal } else { normal };
    let p = |i: i32, j: i32| corner + u * (i as f32 / nx as f32) + v * (j as f32 / ny as f32);
    let w = |i: i32, j: i32| [phase + (i as f32 / nx as f32) * u.length() * 0.9 + (j as f32 / ny as f32) * v.length() * 0.7, amp(i, j)];
    for j in 0..ny {
        for i in 0..nx {
            let Some(c) = color(i, j) else { continue };
            m.face(
                [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)],
                normal,
                [c.extend(0.0); 4],
                [w(i, j), w(i + 1, j), w(i + 1, j + 1), w(i, j + 1)],
            );
        }
    }
}

/// Une personne assise ou debout, tournée vers `f`. `full` : avec ses côtés
fn person(m: &mut Shape, at: Vec3, f: Vec3, scale: f32, (tunic, skin, hair): (Vec3, Vec3, Vec3), seed: f32, full: bool) {
    let r = f.cross(Vec3::Y);
    let p = |x: f32, y: f32, z: f32| at + (r * x + Vec3::Y * y + f * z) * scale;
    let mut quad = |q: [Vec3; 4], n: Vec3, c: Vec3, w: [f32; 4]| m.face(q, n, [c.extend(1.0); 4], w.map(|w| [seed, w]));
    // (les bras utilisent la normale pour bouger de côté : elle reste `f`)
    let mut block = |lo: [f32; 3], hi: [f32; 3], c: Vec3, top: Vec3| {
        let ([a, b, d], [x, y, z]) = (lo, hi);
        quad([p(a, b, z), p(x, b, z), p(x, y, z), p(a, y, z)], f, c, [0.0; 4]);
        quad([p(a, y, z), p(x, y, z), p(x, y, d), p(a, y, d)], Vec3::Y, top, [0.0; 4]);
        if full {
            quad([p(x, b, z), p(x, b, d), p(x, y, d), p(x, y, z)], r, c * 0.92, [0.0; 4]);
            quad([p(a, b, z), p(a, b, d), p(a, y, d), p(a, y, z)], -r, c * 0.92, [0.0; 4]);
        }
    };
    block([-0.23, 0.0, -0.15], [0.23, 0.74, 0.15], tunic, tunic);
    block([-0.13, 0.76, -0.13], [0.13, 1.00, 0.13], skin, hair);
    block([-0.14, 0.96, -0.14], [0.14, 1.05, 0.14], hair, hair);
    for s in [-1.0_f32, 1.0] {
        let (a, b) = (s * 0.24, s * 0.35);
        let (low, high) = (0.60, 1.16);
        quad([p(a, low, 0.1), p(b, low, 0.1), p(b, high, 0.1), p(a, high, 0.1)], f, skin, [0.0, 0.0, 1.0, 1.0]);
    }
}

/// Lettre de 5 cases sur 7 (celles de SPQR)
fn letter(c: char) -> [u8; 7] {
    match c {
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        _ => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
    }
}

/// Couronne de laurier, 13 cases sur 11
const WREATH: [&str; 11] = [
    "...o.....o...",
    "..oo.....oo..",
    ".oo.......oo.",
    "oo..o...o..oo",
    "oo.oo...oo.oo",
    "oo..........o",
    "oo.oo...oo.oo",
    ".oo.o...o.oo.",
    "..oo.....oo..",
    "...ooo.ooo...",
    ".....ooo.....",
];

/// Une tenture : bordure dorée et couronne
fn drape(m: &mut Shape, s: Spot, width: f32, high: f32, color: Vec3, phase: f32) {
    let (nx, ny) = (17, 17);
    let corner = s.p(-width * 0.5, 0.0, 0.0);
    cloth(
        m,
        corner,
        s.rot * Vec3::X * width,
        Vec3::NEG_Y * high,
        (nx, ny),
        phase,
        |_, j| 0.10 * (j as f32 / ny as f32),
        |i, j| {
            // (bas en pointes)
            if j == ny - 1 && i % 4 == 0 {
                return None;
            }
            let edge = i == 0 || i == nx - 1 || j == ny - 2;
            let wreath = (3..14).contains(&j) && (2..15).contains(&i) && WREATH[j as usize - 3].as_bytes()[i as usize - 2] == b'o';
            Some(if edge || wreath { GOLD } else { color })
        },
    );
}

// ───────────────────────────── Statues et objets ─────────────────────────────

fn column(kit: &mut Kit, s: Spot, r: f32, h: f32, color: Vec3) {
    kit.cube(s, [-r * 1.5, 0.0, -r * 1.5], [r * 1.5, r * 0.8, r * 1.5], color);
    let (a, b) = (r * 0.8, h - r * 1.1);
    kit.cube(s, [-r, a, -r * 0.62], [r, b, r * 0.62], color * 0.95);
    kit.cube(s, [-r * 0.62, a, -r], [r * 0.62, b, r], color);
    kit.cube(s, [-r * 1.3, b, -r * 1.3], [r * 1.3, b + r * 0.5, r * 1.3], color * 0.9);
    kit.cube(s, [-r * 1.6, b + r * 0.5, -r * 1.6], [r * 1.6, h, r * 1.6], color * 1.05);
}

/// Colosse de gladiateur : glaive levé, bouclier rond, casque à crête.
/// 1 unité = `k` mètres, 10 unités de haut
fn gladiator(kit: &mut Kit, s: Spot, k: f32, body: Vec3, trim: Vec3) {
    let mut b = |lo: [f32; 3], hi: [f32; 3], c: Vec3| kit.cube(s, lo.map(|v| v * k), hi.map(|v| v * k), c);
    for x in [-1.0_f32, 1.0] {
        b([x * 0.75 - 0.5, 0.0, -0.5 + x * 0.35], [x * 0.75 + 0.5, 3.4, 0.5 + x * 0.35], body);
        b([x * 0.75 - 0.6, 0.6, -0.6 + x * 0.35], [x * 0.75 + 0.6, 2.2, 0.6 + x * 0.35], trim);
    }
    b([-1.45, 3.2, -0.8], [1.45, 4.5, 0.8], trim * 0.7);
    b([-1.35, 4.5, -0.7], [1.35, 6.9, 0.7], body);
    b([-1.40, 5.6, -0.78], [1.40, 6.6, 0.82], body * 1.1);
    b([-0.62, 7.1, -0.6], [0.62, 8.3, 0.65], body);
    // casque, crête
    b([-0.75, 7.7, -0.75], [0.75, 8.6, 0.75], trim);
    b([-0.95, 7.65, -0.95], [0.95, 7.85, 0.95], trim);
    b([-0.16, 8.5, -0.95], [0.16, 9.4, 0.75], RED);
    // bras droit levé, glaive
    b([1.35, 6.2, -0.45], [2.25, 6.9, 0.45], body);
    b([1.65, 6.7, -0.4], [2.35, 9.0, 0.4], body);
    b([1.45, 9.0, -0.3], [2.55, 9.3, 0.3], trim);
    b([1.80, 9.3, -0.12], [2.20, 12.6, 0.12], Vec3::splat(0.62));
    // bras gauche, bouclier
    b([-2.2, 4.8, -0.4], [-1.35, 6.9, 0.4], body);
    b([-2.1, 4.8, 0.2], [-1.5, 5.4, 1.4], body);
    for (w, h) in [(1.6_f32, 0.9_f32), (1.3, 1.35), (0.9, 1.6)] {
        b([-1.9 - w, 5.1 - h, 1.35], [-1.9 + w, 5.1 + h, 1.6], trim);
    }
    b([-2.4, 4.6, 1.6], [-1.4, 5.6, 1.85], RED);
}

fn eagle(kit: &mut Kit, s: Spot, k: f32) {
    let mut b = |lo: [f32; 3], hi: [f32; 3]| kit.cube(s, lo.map(|v| v * k), hi.map(|v| v * k), GOLD);
    b([-0.5, 0.0, -0.4], [0.5, 1.7, 0.4]);
    b([-0.3, 1.7, -0.2], [0.3, 2.3, 0.4]);
    b([-0.12, 1.85, 0.4], [0.12, 2.05, 0.75]);
    for x in [-1.0_f32, 1.0] {
        for (n, (y0, y1)) in [(0.7_f32, 2.1_f32), (1.0, 2.6), (1.4, 3.0), (1.9, 3.2)].into_iter().enumerate() {
            let a = 0.5 + n as f32 * 0.55;
            b([(x * a).min(x * (a + 0.55)), y0, -0.2], [(x * a).max(x * (a + 0.55)), y1, 0.2]);
        }
    }
}

/// Vasque de feu ; les flammes sont ajoutées à `fires`
fn brazier(kit: &mut Kit, s: Spot, k: f32, fires: &mut Vec<(Vec3, f32)>) {
    let mut b = |lo: [f32; 3], hi: [f32; 3], c: Vec3| kit.cube(s, lo.map(|v| v * k), hi.map(|v| v * k), c);
    b([-0.12, 0.0, -0.12], [0.12, 1.1, 0.12], BRONZE);
    b([-0.45, 1.05, -0.45], [0.45, 1.25, 0.45], BRONZE);
    b([-0.62, 1.25, -0.62], [0.62, 1.55, 0.62], BRONZE * 1.4);
    kit.light(s, [-0.5 * k, 1.5 * k, -0.5 * k], [0.5 * k, 1.62 * k, 0.5 * k], FIRE);
    fires.push((s.p(0.0, 1.6 * k, 0.0), k));
}

fn palm(kit: &mut Kit, s: Spot, h: f32, seed: i32) {
    let lean = Vec2::new(dice(seed, 1, 60) - 0.5, dice(seed, 2, 60) - 0.5) * 0.35;
    let n = (h / 0.7) as i32;
    for k in 0..n {
        let y = k as f32 * 0.7;
        let (x, z) = (lean.x * y * y / h, lean.y * y * y / h);
        let r = 0.34 - 0.12 * k as f32 / n as f32;
        kit.cube(s, [x - r, y, z - r], [x + r, y + 0.72, z + r], WOOD * if k % 2 == 0 { 1.5 } else { 1.15 });
    }
    let top = s.moved(lean.x * h, h, lean.y * h);
    for k in 0..9 {
        let leaf = Spot { rot: Quat::from_rotation_y(k as f32 / 9.0 * TAU + seed as f32), ..top };
        for j in 0..5 {
            let (a, y) = (j as f32 * 0.8, 0.35 - (j as f32 - 1.0).powi(2) * 0.16);
            let w = 0.42 - 0.05 * j as f32;
            kit.cube(leaf, [-w, y, a], [w, y + 0.12, a + 0.85], Vec3::new(0.09, 0.20, 0.045) * (0.8 + 0.12 * j as f32));
        }
    }
}

fn amphoras(kit: &mut Kit, s: Spot, seed: i32) {
    for k in 0..5 {
        let a = s.moved(1.5 * dice(seed, k, 61) - 0.7, 0.0, 1.5 * dice(seed, k, 62) - 0.7);
        let c = Vec3::new(0.42, 0.15, 0.055) * (0.8 + 0.4 * dice(seed, k, 63));
        for (r, y0, y1) in [(0.16_f32, 0.0_f32, 0.2_f32), (0.30, 0.2, 0.75), (0.24, 0.75, 0.95), (0.12, 0.95, 1.25), (0.18, 1.25, 1.35)] {
            kit.cube(a, [-r, y0, -r], [r, y1, r], c);
        }
    }
}

/// Cage et son lion
fn cage(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-2.2, 0.0, -1.5], [2.2, 0.35, 1.5], WOOD);
    kit.cube(s, [-2.2, 2.7, -1.5], [2.2, 3.0, 1.5], WOOD);
    for k in 0..9 {
        let x = -2.1 + k as f32 * 0.525;
        for z in [-1.42_f32, 1.42] {
            kit.cube(s, [x - 0.05, 0.35, z - 0.05], [x + 0.05, 2.7, z + 0.05], IRON);
        }
    }
    for z in [-0.7_f32, 0.0, 0.7] {
        for x in [-2.1_f32, 2.1] {
            kit.cube(s, [x - 0.05, 0.35, z - 0.05], [x + 0.05, 2.7, z + 0.05], IRON);
        }
    }
    let fur = Vec3::new(0.56, 0.29, 0.08);
    kit.cube(s, [-1.2, 0.95, -0.38], [0.7, 1.6, 0.38], fur);
    for (x, z) in [(-1.0_f32, -0.25_f32), (-1.0, 0.25), (0.5, -0.25), (0.5, 0.25)] {
        kit.cube(s, [x - 0.13, 0.35, z - 0.13], [x + 0.13, 0.95, z + 0.13], fur * 0.9);
    }
    kit.cube(s, [0.45, 1.05, -0.60], [1.0, 2.15, 0.60], Vec3::new(0.24, 0.09, 0.025));
    kit.cube(s, [0.95, 1.3, -0.32], [1.45, 1.9, 0.32], fur * 1.1);
    kit.cube(s, [1.4, 1.35, -0.18], [1.65, 1.6, 0.18], fur * 0.7);
    kit.cube(s, [-1.9, 1.35, -0.06], [-1.2, 1.5, 0.06], fur);
}

fn chariot(kit: &mut Kit, s: Spot, color: Vec3) {
    kit.cube(s, [-0.9, 0.7, -0.9], [0.9, 0.85, 0.9], WOOD);
    kit.cube(s, [-0.95, 0.85, 0.75], [0.95, 2.0, 0.95], color);
    for x in [-1.0_f32, 1.0] {
        kit.cube(s, [x * 0.9 - 0.08, 0.85, -0.5], [x * 0.9 + 0.08, 1.6, 0.9], color * 0.9);
        kit.cube(s, [x * 0.9 - 0.12, 1.6, -0.5], [x * 0.9 + 0.12, 1.72, 0.95], GOLD);
        kit.voxels(s.moved(x * 1.15, 0.75, 0.0).tilted(Quat::from_rotation_y(FRAC_PI_2)), 0.15, IVec3::new(-5, -5, 0), IVec3::new(5, 5, 0), |p| {
            let d = (p.x as f32).hypot(p.y as f32);
            (d < 5.3 && (d > 3.9 || p.x == 0 || p.y == 0)).then_some(if d > 3.9 { GOLD * 0.7 } else { WOOD })
        });
    }
    kit.cube(s, [-0.95, 2.0, 0.72], [0.95, 2.12, 0.98], GOLD);
    kit.cube(s, [-0.08, 0.72, 0.9], [0.08, 0.86, 3.8], WOOD);
}

/// Un combattant en armure, à taille humaine (il bouge : pièce à part)
fn fighter(color: Vec3) -> Mesh {
    let mut kit = Kit::new(Vec2::ZERO);
    gladiator(&mut kit, Spot::new(Vec3::ZERO, 0.0), 0.21, SKINS[1], color);
    // (posé à l'origine : tout est dans le même quartier)
    kit.into_lit().next().unwrap_or_default().mesh()
}

// ───────────────────────────── L'arène ─────────────────────────────

/// Ce que chaque travée porte à hauteur du podium
#[derive(Clone, Copy, PartialEq)]
enum Role {
    Seats,
    Gate,
    Emperor,
}

fn stands(kit: &mut Kit, ring: &Ring, roles: &[Role]) {
    let n = ring.count();
    let step = 2;
    let tint = |a: i32, b: i32| 0.88 + 0.22 * dice(a, b, 70);
    // bande entre deux courbes, d'un bout à l'autre d'un pas
    let mut strip = |i: usize, (o0, y0): (f32, f32), (o1, y1): (f32, f32), c: Vec3| {
        let (a, b) = (i as f32, (i + step) as f32);
        let q = [ring.at(a, o0, y0), ring.at(b, o0, y0), ring.at(b, o1, y1), ring.at(a, o1, y1)];
        let o = ring.outward(a + 1.0);
        // (à plat : vers le haut ; debout : vers l'arène)
        let normal = if y0 == y1 { Vec3::Y } else { Vec3::new(-o.x, 0.0, -o.y) };
        kit.at(q[0]).face(q, normal, [c.extend(1.0); 4], [[0.0; 2]; 4]);
    };
    for i in (0..n).step_by(step) {
        let bay = i / STEPS;
        let role = roles[bay];
        let (b, k) = (bay as i32, i as i32);
        if role == Role::Seats {
            // podium : socle, mur, corniche, parapet
            strip(i, (-0.25, -0.6), (-0.25, 0.7), STONE * 0.75 * tint(k, 1));
            strip(i, (-0.25, 0.7), (0.0, 0.7), MARBLE);
            strip(i, (0.0, 0.7), (0.0, PODIUM), MARBLE * 0.86 * tint(b, 2));
            strip(i, (-0.18, PODIUM - 0.05), (-0.18, PODIUM + 0.25), RED);
            strip(i, (-0.18, PODIUM + 0.25), (-0.18, PODIUM + 0.95), MARBLE * tint(k, 3));
            strip(i, (-0.18, PODIUM + 0.95), (0.25, PODIUM + 0.95), GOLD * 0.8);
            strip(i, (0.25, PODIUM), (TIERS[0].off, PODIUM), STONE * 0.8);
        }
        for (t, tier) in TIERS.iter().enumerate() {
            if t == 0 && role != Role::Seats {
                continue;
            }
            for r in 0..tier.rows {
                let (o, y) = (tier.off + r as f32 * tier.deep, tier.y + r as f32 * tier.rise);
                let c = STONE * tint(b * 3 + (i % STEPS / 4) as i32, r as i32 + 20 * t as i32);
                strip(i, (o, y), (o, y + tier.rise), c * 0.72);
                strip(i, (o, y + tier.rise), (o + tier.deep, y + tier.rise), c);
            }
            // mur vers l'étage suivant, et son promenoir
            let (o, y) = (tier.off + tier.rows as f32 * tier.deep, tier.y + tier.rows as f32 * tier.rise);
            let (next_o, next_y) = TIERS.get(t + 1).map_or((TOP_OFF, TOP_Y), |n| (n.off, n.y));
            strip(i, (o, y), (o, next_y - 0.35), MARBLE * 0.62 * tint(b, 30 + t as i32));
            strip(i, (o - 0.12, next_y - 0.35), (o - 0.12, next_y + 0.55), if t == 0 { RED * 0.9 } else { MARBLE * 0.9 });
            strip(i, (o - 0.12, next_y + 0.55), (o + 0.15, next_y + 0.55), MARBLE);
            strip(i, (o + 0.15, next_y), (next_o, next_y), STONE * 0.75);
        }
        // fond de la colonnade, entablement, toit
        let back = TOP_OFF + 4.2;
        strip(i, (TOP_OFF, TOP_Y), (back, TOP_Y), STONE * 0.7);
        strip(i, (back, TOP_Y), (back, TOP_Y + 6.4), Vec3::new(0.30, 0.10, 0.055) * tint(b, 40));
        strip(i, (TOP_OFF - 0.3, TOP_Y + 6.4), (TOP_OFF - 0.3, TOP_Y + 8.2), MARBLE * tint(k, 41));
        strip(i, (TOP_OFF - 0.5, TOP_Y + 8.2), (TOP_OFF - 0.5, TOP_Y + 8.7), GOLD * 0.75);
        strip(i, (TOP_OFF - 0.5, TOP_Y + 8.7), (back + 1.2, TOP_Y + 8.7), STONE * 0.9);
        // le mur du dehors (pour les ombres, et vu de haut)
        strip(i, (back + 1.2, -0.6), (back + 1.2, TOP_Y + 8.7), STONE * 0.8);
    }
    // travée par travée : escaliers, portes, colonnes
    for b in 0..ring.bays {
        let edge = (b * STEPS) as f32;
        let mid = edge + STEPS as f32 * 0.5;
        for (t, tier) in TIERS.iter().enumerate() {
            let before = roles[(b + ring.bays - 1) % ring.bays];
            if t > 0 || (roles[b] == Role::Seats && before == Role::Seats) {
                for r in 0..tier.rows * 2 {
                    let s = ring.spot(edge, tier.off + (r as f32 * 0.5 + 0.25) * tier.deep, tier.y);
                    let h = (r as f32 * 0.5 + 0.5) * tier.rise;
                    kit.cube(s, [-0.65, h - 0.3, -tier.deep * 0.26], [0.65, h + 0.06, tier.deep * 0.26], MARBLE * 0.95);
                }
            }
            // porte voûtée dans le mur du haut de l'étage
            let (o, y) = (tier.off + tier.rows as f32 * tier.deep, tier.y + tier.rows as f32 * tier.rise);
            let high = TIERS.get(t + 1).map_or(TOP_Y, |n| n.y) - 0.35 - y;
            if high > 1.6 && (t > 0 || roles[b] == Role::Seats) {
                let s = ring.spot(mid, o, y);
                kit.cube(s, [-1.0, 0.0, -0.1], [1.0, high * 0.68, 0.06], SHADE);
                kit.cube(s, [-0.65, high * 0.68, -0.1], [0.65, high * 0.84, 0.06], SHADE);
                for x in [-1.0_f32, 1.0] {
                    kit.cube(s, [x * 1.18 - 0.18, 0.0, -0.1], [x * 1.18 + 0.18, high * 0.74, 0.14], MARBLE);
                }
            }
        }
        // colonnade du sommet : quatre colonnes par travée, une statue dorée
        for k in 0..4 {
            let i = edge + (k as f32 + 0.5) * STEPS as f32 / 4.0;
            column(kit, ring.spot(i, TOP_OFF + 0.3, TOP_Y), 0.42, 6.4, MARBLE);
        }
        let top = ring.spot(mid, TOP_OFF + 0.6, TOP_Y + 8.7);
        if b % 3 == 0 {
            eagle(kit, top, 1.1);
        } else {
            gladiator(kit, top, 0.36, MARBLE, if b % 3 == 1 { MARBLE * 0.9 } else { GOLD });
        }
        // mât du velarium
        let mast = ring.spot(edge, TOP_OFF - 0.7, TOP_Y - 1.0);
        kit.cube(mast, [-0.16, 0.0, -0.16], [0.16, 15.5, 0.16], WOOD);
        kit.cube(mast, [-0.28, 15.5, -0.28], [0.28, 16.0, 0.28], GOLD);
    }
}

/// Pilastres, tentures, boucliers et torches du podium
fn podium(kit: &mut Kit, soft: &mut Shape, ring: &Ring, roles: &[Role], fires: &mut Vec<(Vec3, f32)>) {
    for b in 0..ring.bays {
        let edge = (b * STEPS) as f32;
        let s = ring.spot(edge, 0.0, -0.1);
        kit.cube(s, [-0.7, 0.0, 0.0], [0.7, PODIUM + 0.3, 0.55], MARBLE);
        kit.cube(s, [-0.9, 0.0, 0.0], [0.9, 0.9, 0.75], MARBLE * 0.9);
        kit.cube(s, [-0.9, PODIUM + 0.2, -0.2], [0.9, PODIUM + 1.2, 0.75], MARBLE * 1.05);
        brazier(kit, s.moved(0.0, PODIUM + 1.2, 0.25), 1.0, fires);
        if roles[b] != Role::Seats {
            continue;
        }
        for (k, i) in [edge + 2.6, edge + 6.0, edge + 9.4].into_iter().enumerate() {
            let s = ring.spot(i, 0.0, 0.0);
            if (k == 1) == (b % 2 == 0) {
                let color = if k == 1 { RED } else { [RED, PURPLE][b / 2 % 2] };
                drape(soft, s.moved(0.0, PODIUM + 0.1, 0.22), 2.7, 2.7, color, i);
            } else {
                // bouclier rond sur deux glaives croisés
                let s = s.moved(0.0, 2.15, 0.10);
                for a in [-0.8_f32, 0.8] {
                    let g = s.tilted(Quat::from_rotation_z(a));
                    kit.cube(g, [-0.09, -1.3, 0.0], [0.09, 1.2, 0.08], Vec3::splat(0.55));
                    kit.cube(g, [-0.32, -0.95, 0.0], [0.32, -0.8, 0.12], GOLD);
                }
                for (w, h) in [(0.85_f32, 0.45_f32), (0.7, 0.7), (0.45, 0.85)] {
                    kit.cube(s, [-w, -h, 0.05], [w, h, 0.2], BRONZE * 1.6);
                }
                kit.cube(s, [-0.5, -0.5, 0.2], [0.5, 0.5, 0.26], TEAMS[b % 4]);
                kit.cube(s, [-0.2, -0.2, 0.26], [0.2, 0.2, 0.4], GOLD);
            }
        }
    }
}

/// Grande porte à herse, aigle et statues
fn gate(kit: &mut Kit, soft: &mut Shape, s: Spot, fires: &mut Vec<(Vec3, f32)>) {
    let (w, h, deep) = (6.6, 11.2, -10.2);
    for x in [-1.0_f32, 1.0] {
        let (a, b) = if x < 0.0 { (-w, -2.8) } else { (2.8, w) };
        kit.cube(s, [a, -0.5, deep], [b, h, 0.6], MARBLE * 0.88);
        kit.cube(s, [a - 0.1, -0.1, 0.0], [b + 0.1, 1.2, 0.95], STONE * 0.9);
        column(kit, s.moved(x * 3.3, 0.0, 1.0), 0.42, 7.6, MARBLE * 1.05);
        column(kit, s.moved(x * 6.0, 0.0, 1.0), 0.42, 7.6, MARBLE * 1.05);
        gladiator(kit, s.moved(x * 4.65, 1.2, 1.1), 0.46, GOLD, BRONZE * 1.5);
        brazier(kit, s.moved(x * 5.6, h + 0.9, -0.2), 1.4, fires);
        drape(soft, s.moved(x * 4.65, 11.1, 0.80), 2.4, 2.8, RED, x * 3.0);
    }
    // voûte en marches
    for (k, half) in [2.8_f32, 2.35, 1.6].into_iter().enumerate() {
        let y = 5.6 + k as f32 * 0.6;
        for x in [-1.0_f32, 1.0] {
            let (a, b) = if x < 0.0 { (-2.8, -half) } else { (half, 2.8) };
            if b > a {
                kit.cube(s, [a, y, deep], [b, y + 0.6, 0.6], MARBLE * 0.88);
            }
        }
    }
    kit.cube(s, [-2.8, 7.4, deep], [2.8, h, 0.6], MARBLE * 0.88);
    kit.cube(s, [-7.0, 7.6, 0.4], [7.0, 8.2, 1.7], MARBLE);
    kit.cube(s, [-7.0, 8.2, 0.4], [7.0, 8.4, 1.8], GOLD * 0.8);
    kit.cube(s, [-w, h, deep], [w, h + 0.5, 1.0], MARBLE);
    kit.cube(s, [-2.8, -0.5, -3.2], [2.8, 7.6, -3.0], SHADE);
    // herse
    for k in 0..7 {
        let x = -2.55 + k as f32 * 0.85;
        kit.cube(s, [x - 0.1, 0.4, -0.5], [x + 0.1, 7.3, -0.3], IRON);
        kit.cube(s, [x - 0.05, 0.05, -0.45], [x + 0.05, 0.4, -0.35], IRON * 1.5);
    }
    for k in 0..6 {
        let y = 1.0 + k as f32 * 1.1;
        kit.cube(s, [-2.8, y, -0.48], [2.8, y + 0.18, -0.32], IRON);
    }
    // fronton et aigle
    for k in 0..5 {
        let (a, y) = (5.4 - k as f32 * 1.15, h + 0.5 + k as f32 * 0.45);
        kit.cube(s, [-a, y, -1.2], [a, y + 0.45, 0.8], MARBLE * (1.0 - 0.03 * k as f32));
    }
    eagle(kit, s.moved(0.0, h + 2.7, 0.0), 1.3);
}

/// La loge de l'empereur, au premier rang
fn loge(kit: &mut Kit, soft: &mut Shape, s: Spot, fires: &mut Vec<(Vec3, f32)>) {
    let floor = 5.2;
    kit.cube(s, [-6.6, -0.5, -10.2], [6.6, floor, 0.9], MARBLE);
    kit.cube(s, [-6.8, floor - 0.35, -10.2], [6.8, floor, 1.15], GOLD * 0.85);
    kit.cube(s, [-6.6, floor, -10.2], [6.6, 11.0, -6.2], MARBLE * 0.8);
    for x in [-6.1_f32, -3.6, 3.6, 6.1] {
        column(kit, s.moved(x, floor, 0.1), 0.36, 5.4, MARBLE * 1.1);
        column(kit, s.moved(x, floor, -5.6), 0.36, 5.4, MARBLE * 1.05);
    }
    kit.cube(s, [-6.7, floor + 5.4, -6.4], [6.7, floor + 6.0, 0.7], MARBLE);
    kit.cube(s, [-6.9, floor + 6.0, -6.4], [6.9, floor + 6.3, 0.95], GOLD);
    for k in 0..4 {
        let (a, y) = (5.6 - k as f32 * 1.4, floor + 6.3 + k as f32 * 0.5);
        kit.cube(s, [-a, y, -2.0], [a, y + 0.5, 0.6], MARBLE);
    }
    eagle(kit, s.moved(0.0, floor + 8.3, -0.4), 1.5);
    // dais, tentures
    cloth(soft, s.p(-6.0, floor + 5.3, 0.45), s.rot * Vec3::X * 12.0, Vec3::NEG_Y * 1.1, (24, 4), 0.0, |_, j| 0.03 * j as f32, |i, j| {
        (j < 3 || i % 2 == 0).then_some(if j == 2 { GOLD } else { PURPLE })
    });
    for x in [-4.4_f32, 0.0, 4.4] {
        drape(soft, s.moved(x, floor - 0.4, 1.30), 3.9, 4.2, PURPLE, x);
    }
    // trône, empereur, gardes
    kit.cube(s, [-2.2, floor, -4.6], [2.2, floor + 0.4, -1.2], RED);
    kit.cube(s, [-0.9, floor + 0.4, -3.4], [0.9, floor + 1.3, -2.2], GOLD);
    kit.cube(s, [-0.9, floor + 1.3, -3.6], [0.9, floor + 3.6, -3.2], GOLD);
    let f = s.rot * Vec3::Z;
    person(soft, s.p(0.0, floor + 0.95, -2.2), f, 1.7, (PURPLE * 1.6, SKINS[0], GOLD), 0.55, true);
    for x in [-1.0_f32, 1.0] {
        gladiator(kit, s.moved(x * 2.9, floor, -1.6), 0.20, SKINS[1], GOLD * 0.8);
        person(soft, s.p(x * 1.7, floor + 0.4, -3.3), f, 1.35, (CREAM, SKINS[1], WOOD), 0.4, true);
        brazier(kit, s.moved(x * 6.0, floor + 6.3, 0.0), 1.2, fires);
        person(soft, s.p(x * 5.0, floor, -0.6), f, 1.35, (TEAMS[3], SKINS[2], WOOD), 0.3, true);
    }
}

/// Velarium, fanions et longues bannières SPQR
fn awnings(soft: &mut Shape, ring: &Ring) {
    for b in 0..ring.bays {
        let edge = (b * STEPS) as f32;
        let (hi_o, hi_y, lo_o, lo_y) = (TOP_OFF - 0.7, TOP_Y + 13.0, 13.0, 25.5);
        const ACROSS: usize = 6;
        const ALONG: usize = 6;
        let p = |i: usize, j: usize| {
            let t = j as f32 / ALONG as f32;
            let k = 0.35 + i as f32 / ACROSS as f32 * (STEPS as f32 - 0.7);
            let sag = 1.9 * (PI * t).sin() + 0.5 * (PI * i as f32 / ACROSS as f32).sin();
            ring.at(edge + k, hi_o + (lo_o - hi_o) * t, hi_y + (lo_y - hi_y) * t - sag)
        };
        for j in 0..ALONG {
            for i in 0..ACROSS {
                let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
                let c = if j == ALONG - 1 { GOLD * 0.8 } else if (i / 2 + b) % 2 == 0 { RED * 1.25 } else { CREAM };
                let w = |i: usize, j: usize| [b as f32 * 1.7 + i as f32 * 0.5 + j as f32 * 0.8, 0.22 * (PI * j as f32 / ALONG as f32).sin()];
                soft.face(q, Vec3::Y, [c.extend(0.0); 4], [w(i, j), w(i + 1, j), w(i + 1, j + 1), w(i, j + 1)]);
            }
        }
        // fanion en haut du mât
        let mast = ring.at(edge, TOP_OFF - 0.7, TOP_Y + 14.2);
        let o = ring.outward(edge);
        let along = Vec3::new(-o.y, 0.0, o.x);
        cloth(soft, mast, along * 3.4, Vec3::NEG_Y * 1.5, (8, 4), b as f32, |i, _| 0.05 * i as f32, |i, j| {
            (i < 6 || (j - 2) * 2 + 1 > 0 && i < 7 || j == 0).then_some(if j == 0 || i == 0 { GOLD } else { TEAMS[b % 4] })
        });
        // longue bannière entre deux colonnes du sommet, une travée sur deux
        if b % 2 == 0 {
            let s = ring.spot(edge + STEPS as f32 * 0.5, TOP_OFF - 0.45, TOP_Y + 7.9);
            let (nx, ny) = (9, 37);
            cloth(soft, s.p(-0.95, 0.0, 0.0), s.rot * Vec3::X * 1.9, Vec3::NEG_Y * 5.6, (nx, ny), edge, |_, j| 0.05 * j as f32 / ny as f32, |i, j| {
                let (n, row) = ((j - 3) / 8, (j - 3).rem_euclid(8));
                let ink = j >= 3 && n < 4 && row < 7 && (2..7).contains(&i) && letter(['S', 'P', 'Q', 'R'][n as usize])[row as usize] >> (6 - i) & 1 == 1;
                Some(if ink || i == 0 || i == nx - 1 || j == 0 || j == ny - 1 { GOLD } else { RED })
            });
        }
    }
}

/// Les spectateurs, rang par rang. Renvoie leur nombre
fn crowd(wedges: &mut [Shape], ring: &Ring, roles: &[Role]) -> usize {
    let density = COLISEE_CROWD.get().clamp(0.0, 1.0);
    let n = ring.count();
    let mut total = 0;
    for (t, tier) in TIERS.iter().enumerate() {
        for r in 0..tier.rows {
            let (o, y) = (tier.off + (r as f32 + 0.45) * tier.deep, tier.y + (r as f32 + 1.0) * tier.rise);
            for b in 0..ring.bays {
                if t == 0 && roles[b] != Role::Seats {
                    continue;
                }
                let edge = (b * STEPS) as f32;
                let wide = ring.at(edge, o, 0.0).distance(ring.at(edge + STEPS as f32, o, 0.0));
                let places = ((wide - 1.7) / 0.66) as i32;
                // chaque travée soutient une écurie, plus ou moins
                let team = TEAMS[(b * 7 / 3 + t) % 4];
                for k in 0..places {
                    let id = (b as i32 * 97 + k, (t * 20 + r) as i32);
                    let d = |s: i32| dice(id.0, id.1, 100 + s);
                    if d(0) > density {
                        continue;
                    }
                    let i = edge + (0.95 + (k as f32 + 0.5 + 0.3 * (d(1) - 0.5)) * 0.66) / wide * STEPS as f32;
                    let at = ring.at(i, o + 0.15 * (d(2) - 0.5), y - 0.02);
                    let f = -ring.outward(i);
                    let tunic = if d(3) < 0.42 {
                        team
                    } else {
                        [CREAM, MARBLE, Vec3::new(0.48, 0.30, 0.15), Vec3::new(0.55, 0.26, 0.04), Vec3::new(0.30, 0.10, 0.06), Vec3::new(0.16, 0.24, 0.30)][(d(4) * 5.99) as usize]
                    } * (0.75 + 0.4 * d(5));
                    let skin = SKINS[(d(6) * d(7) * 5.0).min(3.0) as usize];
                    let hair = [Vec3::new(0.025, 0.016, 0.012), Vec3::new(0.09, 0.040, 0.015), Vec3::new(0.30, 0.16, 0.05), Vec3::new(0.35, 0.33, 0.31)][(d(8) * 3.6) as usize];
                    let wedge = (i / n as f32 * wedges.len() as f32) as usize % wedges.len();
                    person(&mut wedges[wedge], at, Vec3::new(f.x, 0.0, f.y), 1.12 + 0.2 * d(9), (tunic, skin, hair), d(10), t == 0);
                    total += 1;
                }
            }
        }
    }
    total
}

/// Objets et stations posés dans l'éditeur : place, et rayon à laisser libre
pub(super) fn own_objects(lay: &TrackLayout) -> Vec<(Vec2, f32)> {
    let props = lay.data.props.objects.iter().filter(|o| o.model != PROP_TREE).map(|o| (Vec2::new(o.pos[0], o.pos[2]), 5.0 * o.scale.max(1.0)));
    props.chain(lay.data.stations.iter().map(|s| (Vec2::new(s.x, s.z), 13.0))).collect()
}

/// Au milieu de l'arène : la spina, ce mur autour duquel couraient les chars.
/// Renvoie la place qu'elle prend
fn spina(kit: &mut Kit, soft: &mut Shape, lay: &TrackLayout, ring: &Ring, fires: &mut Vec<(Vec3, f32)>, taken: &mut Vec<(Vec2, f32)>) {
    let (lo, hi) = lay.bounds;
    let inside = |p: Vec2| (0..ring.count()).step_by(4).all(|k| (p - ring.pts[k]).dot(ring.out[k]) < -9.0);
    // (rien dans les objets que l'auteur du circuit a posés)
    let objects = own_objects(lay);
    let room = |p: Vec2| objects.iter().map(|(q, r)| q.distance(p) - r).fold(lay.edge_distance(p), f32::min);
    // l'endroit le plus dégagé hors de la piste
    let mut best = (0.0_f32, ring.center);
    let grid = 3.0;
    let n = ((hi - lo) / grid).as_ivec2();
    for j in 0..=n.y {
        for i in 0..=n.x {
            let p = lo + IVec2::new(i, j).as_vec2() * grid;
            // (à place égale, le plus au milieu)
            let e = room(p) - p.distance(ring.center) * 0.10;
            if e > best.0 && inside(p) {
                best = (e, p);
            }
        }
    }
    let (free, c) = (room(best.1), best.1);
    if free < 6.0 {
        return;
    }
    let wide = (free * 0.28).clamp(1.8, 3.4);
    // la plus longue ligne droite qui passe par là
    let reach = |d: Vec2| (1..60).map(|k| k as f32).take_while(|s| room(c + d * *s) > wide + 3.0 && inside(c + d * *s)).last().unwrap_or(0.0).min(46.0);
    let (d, a, b) = (0..36)
        .map(|k| Vec2::from_angle(k as f32 / 36.0 * PI))
        .map(|d| (d, reach(-d), reach(d)))
        .max_by(|x, y| (x.1 + x.2).total_cmp(&(y.1 + y.2)))
        .unwrap_or((Vec2::X, 0.0, 0.0));
    let (mid, long) = (c + d * (b - a) * 0.5, (a + b) * 0.5);
    let s = Spot::new(Vec3::new(mid.x, -0.1, mid.y), (-d.y).atan2(d.x));
    let small = long < 9.0;
    if small {
        // peu de place : l'obélisque seul
        obelisk(kit, s, (free * 0.10).clamp(0.6, 1.2));
        taken.push((mid, 4.0));
        return;
    }
    for k in 0..(long / 2.0) as i32 {
        for x in [-1.0_f32, 1.0] {
            taken.push((mid + d * (k as f32 * 2.0 + 1.0) * x, wide + 1.0));
        }
    }
    let l = long - wide * 0.5;
    kit.cube(s, [-l, 0.0, -wide], [l, 0.5, wide], STONE);
    kit.cube(s, [-l + 0.5, 0.5, -wide + 0.5], [l - 0.5, 1.5, wide - 0.5], MARBLE);
    kit.cube(s, [-l + 0.4, 1.5, -wide + 0.4], [l - 0.4, 1.7, wide - 0.4], RED);
    // bassins
    let pools = ((l - 6.0) / 9.0) as i32;
    let y = 1.7;
    obelisk(kit, s.moved(0.0, y, 0.0), 1.15);
    for x in [-1.0_f32, 1.0] {
        // les bornes : trois cônes dorés au bout
        for z in [-0.55_f32, 0.0, 0.55] {
            for k in 0..8 {
                let r = 0.62 * (1.0 - k as f32 / 9.0);
                kit.cube(s.moved(x * (l - 1.4 + if z == 0.0 { 0.7 } else { 0.0 }), y, z * wide), [-r, k as f32 * 0.55, -r], [r, k as f32 * 0.55 + 0.55, r], GOLD * if k % 2 == 0 { 0.9 } else { 0.65 });
            }
        }
        brazier(kit, s.moved(x * 4.2, y, 0.0), 1.5, fires);
        if l > 14.0 {
            // colosses face à la piste, un de chaque côté
            let turned = Spot { rot: s.rot * Quat::from_rotation_y(if x > 0.0 { 0.0 } else { PI }), ..s.moved(x * (l * 0.5 + 1.0), y, 0.0) };
            kit.cube(turned, [-1.7, 0.0, -1.5], [1.7, 1.6, 1.5], MARBLE);
            gladiator(kit, turned.moved(0.0, 1.6, 0.0), 0.72, BRONZE * 1.5, GOLD);
        }
        if l > 20.0 {
            let c = s.moved(x * (l * 0.78), y, 0.0);
            column(kit, c, 0.7, 7.5, MARBLE);
            eagle(kit, c.moved(0.0, 7.5, 0.0), 1.2);
        }
    }
    for k in 0..pools {
        let x = (k / 2 + 1) as f32 * 7.4 * if k % 2 == 0 { 1.0 } else { -1.0 };
        if x.abs() > l - 4.0 || (x.abs() - (l * 0.5 + 1.0)).abs() < 3.0 {
            continue;
        }
        kit.cube(s.moved(x, y, 0.0), [-1.5, -0.1, -wide + 1.0], [1.5, 0.12, wide - 1.0], Vec3::new(0.05, 0.24, 0.30));
    }
    // fanions des écuries tout du long
    for k in 0..(l / 3.4) as i32 {
        for x in [-1.0_f32, 1.0] {
            let z = if k % 2 == 0 { wide - 0.8 } else { 0.8 - wide };
            let p = s.moved(x * (k as f32 * 3.4 + 2.4), y, z);
            kit.cube(p, [-0.06, 0.0, -0.06], [0.06, 3.6, 0.06], WOOD);
            cloth(soft, p.p(0.06, 3.5, 0.0), s.rot * Vec3::X * 1.3, Vec3::NEG_Y * 0.9, (5, 3), k as f32 * 2.0 + x, |i, _| 0.045 * i as f32, |i, _| Some(if i == 0 { GOLD } else { TEAMS[(k as usize + (x > 0.0) as usize) % 4] }));
        }
    }
}

fn obelisk(kit: &mut Kit, s: Spot, k: f32) {
    let pink = Vec3::new(0.50, 0.24, 0.16);
    kit.cube(s, [-1.5 * k, 0.0, -1.5 * k], [1.5 * k, 1.8 * k, 1.5 * k], MARBLE);
    for n in 0..16 {
        let r = (0.95 - 0.028 * n as f32) * k;
        let y = (1.8 + n as f32 * 0.75) * k;
        kit.cube(s, [-r, y, -r], [r, y + 0.75 * k, r], pink * (0.94 + 0.1 * dice(n, 1, 75)));
        // signes gravés
        for a in 0..4 {
            let t = Spot { rot: s.rot * Quat::from_rotation_y(a as f32 * FRAC_PI_2), ..s };
            let (x, w) = ((dice(n, a, 76) - 0.5) * 0.5 * k, (0.10 + 0.16 * dice(n, a, 77)) * k);
            kit.cube(t, [x - w, y + 0.2 * k, r], [x + w, y + 0.5 * k, r + 0.03], pink * 0.45);
        }
    }
    for n in 0..4 {
        let r = (0.52 - 0.13 * n as f32) * k;
        let y = (13.8 + n as f32 * 0.4) * k;
        kit.cube(s, [-r, y, -r], [r, y + 0.4 * k, r], GOLD);
    }
}

pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let mats = w.mats.clone();
    // tout ce qui doit tenir dans l'arène : la piste (routes ajoutées
    // comprises), les stations et les objets posés près d'elle
    let (lo, hi) = lay.bounds;
    let mut points = Vec::new();
    let grid = 1.0;
    let n = ((hi - lo) / grid).ceil().as_ivec2();
    for j in -2..=n.y + 2 {
        let at = |i: i32| lo + IVec2::new(i, j).as_vec2() * grid;
        let on = |i: &i32| lay.edge_distance(at(*i)) <= 0.0;
        points.extend((-2..=n.x + 2).find(on).map(at));
        points.extend((-2..=n.x + 2).rev().find(on).map(at));
    }
    for s in &lay.data.stations {
        points.extend((0..12).map(|k| Vec2::new(s.x, s.z) + Vec2::from_angle(k as f32 / 12.0 * TAU) * 13.0));
    }
    points.extend(lay.data.props.objects.iter().filter(|o| o.model != PROP_TREE).map(|o| Vec2::new(o.pos[0], o.pos[2])).filter(|p| lay.edge_distance(*p) < 18.0));
    if points.len() < 3 {
        return;
    }
    let ring = Ring::around(points, COLISEE_GAP.get());

    // les portes aux deux bouts, l'empereur sur un grand côté, au soleil
    let far = ring.pts.iter().map(|p| *p - ring.center).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(Vec2::X).normalize_or(Vec2::X);
    let sun = sun_transform().translation.xz();
    let across = far.perp() * if far.perp().dot(sun) > 0.0 { -1.0 } else { 1.0 };
    let mut roles = vec![Role::Seats; ring.bays];
    let gates = [ring.bay_toward(far), ring.bay_toward(-far)];
    let throne = ring.bay_toward(across);
    for g in gates {
        roles[g] = Role::Gate;
    }
    roles[throne] = Role::Emperor;

    let mut kit = Kit::new(ring.center);
    let mut soft = Shape::default();
    let mut fires = Vec::new();
    stands(&mut kit, &ring, &roles);
    podium(&mut kit, &mut soft, &ring, &roles, &mut fires);
    for b in 0..ring.bays {
        let s = ring.spot((b * STEPS + STEPS / 2) as f32, 0.0, 0.0);
        match roles[b] {
            Role::Gate => gate(&mut kit, &mut soft, s, &mut fires),
            Role::Emperor => loge(&mut kit, &mut soft, s, &mut fires),
            Role::Seats => {}
        }
    }
    awnings(&mut soft, &ring);
    let mut taken = own_objects(&lay);
    spina(&mut kit, &mut soft, &lay, &ring, &mut fires, &mut taken);

    // dans le sable, là où il reste de la place
    let inside = |p: &Vec2, r: f32| (0..ring.count()).step_by(3).all(|k| (*p - ring.pts[k]).dot(ring.out[k]) < -r);
    let on = |p: Vec2, turn: f32| Spot::new(Vec3::new(p.x, -0.1, p.y), turn);
    for (k, p) in w.free_spots(60, 2.4, 2.0, 80, &mut taken).into_iter().filter(|p| inside(p, 3.5)).take(34).enumerate() {
        let s = on(p, dice(k as i32, 1, 81) * TAU);
        match k % 6 {
            0 | 3 => palm(&mut kit, s, 5.0 + 3.5 * dice(k as i32, 2, 81), k as i32),
            1 => cage(&mut kit, s),
            2 => amphoras(&mut kit, s, k as i32),
            4 => chariot(&mut kit, s, TEAMS[k / 6 % 3]),
            _ => {
                // deux gladiateurs qui s'affrontent
                let meshes = [w.meshes.add(fighter(GOLD * 0.9)), w.meshes.add(fighter(Vec3::splat(0.38)))];
                let turn = dice(k as i32, 3, 81) * TAU;
                let f = Vec3::new(turn.sin(), 0.0, turn.cos());
                for (n, mesh) in meshes.iter().enumerate() {
                    let side = if n == 0 { -1.0 } else { 1.0 };
                    let mover = Mover::Duel { from: Vec3::new(p.x, 0.0, p.y) + f * side * 1.35, face: -f * side, seed: dice(k as i32, 4, 81) + 0.5 * n as f32 };
                    w.part(mesh, &mats.lit, Transform::from_xyz(p.x, 0.0, p.y), Some(mover));
                }
            }
        }
    }

    // le feu : flammes qui tournent et braises
    let mut m = Shape::default();
    for (k, (r, h, c)) in [(0.34_f32, 0.55_f32, Vec3::new(1.5, 0.16, 0.005)), (0.25, 0.85, FIRE), (0.13, 1.15, Vec3::new(2.0, 1.15, 0.06))].into_iter().enumerate() {
        let q = Quat::from_rotation_y(k as f32 * 0.6);
        m.beam(Vec3::Y * h * 0.5, q * Vec3::X * r, Vec3::Y * h * 0.5, q * Vec3::Z * r, c);
    }
    m.beam(Vec3::new(0.16, 0.85, 0.10), Vec3::X * 0.09, Vec3::Y * 0.28, Vec3::Z * 0.09, FIRE);
    let flame = w.meshes.add(m.mesh());
    let mut m = Shape::default();
    m.cube(Vec3::splat(-0.5), Vec3::splat(0.5), FIRE);
    let ember = w.meshes.add(m.mesh());
    for (k, (at, size)) in fires.iter().enumerate() {
        let spin = Mover::Spin { axis: Vec3::Y, base: Quat::from_rotation_y(k as f32), speed: 1.3 + dice(k as i32, 1, 82) };
        w.part(&flame, &mats.bright, Transform::from_translation(*at).with_scale(Vec3::splat(*size)), Some(spin));
        kit.aura(*at + Vec3::Y * 0.4 * *size, 1.7 * size, FIRE, 0.30);
        for e in 0..2 {
            let mover = Mover::Mote { from: *at, rise: 3.5 * size, sway: 0.5 * size, speed: 0.45, seed: dice(k as i32, e, 83), size: 0.09 * size };
            w.part(&ember, &mats.bright, Transform::from_scale(Vec3::ZERO), Some(mover));
        }
    }
    // pétales jetés des gradins
    let petals = [RED * 1.3, CREAM, GOLD].map(|c| {
        let mut m = Shape::default();
        m.cube(Vec3::new(-0.5, -0.12, -0.5), Vec3::new(0.5, 0.12, 0.5), c);
        w.meshes.add(m.mesh())
    });
    for k in 0..COLISEE_PETALS.get() as i32 {
        let p = lo - 6.0 + (hi - lo + 12.0) * Vec2::new(dice(k, 1, 84), dice(k, 2, 84));
        let from = Vec3::new(p.x, 21.0, p.y);
        let mover = Mover::Mote { from, rise: -21.0, sway: 4.0, speed: 0.05 + 0.04 * dice(k, 3, 84), seed: dice(k, 4, 84), size: 0.10 + 0.07 * dice(k, 5, 84) };
        w.part(&petals[k as usize % 3], &mats.lit, Transform::from_scale(Vec3::ZERO), Some(mover));
    }

    // la foule et les tissus : une seule matière, animée par la carte graphique
    let mut wedges: Vec<Shape> = (0..WEDGES).map(|_| Shape::default()).collect();
    let people = crowd(&mut wedges, &ring, &roles);
    let mat = w.crowds.add(CrowdMaterial {
        base: StandardMaterial { perceptual_roughness: 0.95, reflectance: 0.1, cull_mode: None, ..default() },
        extension: CrowdExt { state: CrowdState::default() },
    });
    for shape in wedges.into_iter().chain([soft]).filter(|s| !s.index.is_empty()) {
        w.commands.spawn((Mesh3d(w.meshes.add(shape.mesh())), MeshMaterial3d(mat.clone()), Transform::default(), NotShadowCaster, SceneryEntity, CircuitEntity));
    }
    // allégé : la pierre prend la matière de la foule, bien moins chère
    if light_scenery() {
        for shape in kit.take_still() {
            w.commands.spawn((Mesh3d(w.meshes.add(shape.mesh())), MeshMaterial3d(mat.clone()), Transform::default(), SceneryEntity, CircuitEntity));
        }
    }
    w.commands.spawn((Arena(ring.center), SceneryEntity, CircuitEntity));
    kit.spawn(w);
    info!("Colisée : {} travées, {people} spectateurs", ring.bays);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_cris_montent_puis_restent_au_plus_fort() {
        let steps: Vec<f32> = (0..=20).map(|k| roar_at(k as f32 / 20.0)).collect();
        assert_eq!((steps[0], steps[20]), (0.0, 1.0));
        assert!(steps.windows(2).all(|w| w[1] >= w[0]));
    }

    /// L'arène entoure toujours la piste, à la distance voulue
    #[test]
    fn le_podium_reste_loin_de_la_piste() {
        // un L, la forme la moins ronde
        let mut track = Vec::new();
        for k in 0..100 {
            track.push(Vec2::new(k as f32, 0.0));
            track.push(Vec2::new(0.0, k as f32 * 0.6));
            track.push(Vec2::new(k as f32, 14.0));
        }
        let ring = Ring::around(track.clone(), 7.0);
        assert!(ring.bays >= 8);
        for (p, o) in ring.pts.iter().zip(&ring.out) {
            assert!((o.length() - 1.0).abs() < 1e-3);
            let near = track.iter().map(|q| (*p - *q).dot(*o)).fold(f32::MAX, f32::min);
            assert!(near > 5.0, "podium à {near} m de la piste");
        }
    }
}
