//! Ce que partagent la vallée (`meadow.rs`), le Far West (`western.rs`) et la
//! cité volante (`skycity.rs`) : collines en gros cubes, bêtes qui marchent,
//! touffes que le vent balance, mares, lanternes au bord de la piste, et le
//! bruit de fond de chaque décor.

use super::*;
use super::colosseum::own_objects;

/// Le rectangle du circuit, stations et objets posés autour compris
pub(super) fn frame(lay: &TrackLayout) -> (Vec2, Vec2) {
    let (lo, hi) = lay.bounds;
    own_objects(lay).iter().fold((lo, hi), |(a, b), (p, r)| {
        let p = p.clamp(lo - 40.0, hi + 40.0);
        (a.min(p - *r), b.max(p + *r))
    })
}

/// Distance à un rectangle (0 dedans)
pub(super) fn beyond(frame: (Vec2, Vec2), p: Vec2) -> f32 {
    (frame.0 - p).max(p - frame.1).max(Vec2::ZERO).length()
}

pub(super) fn soft_step(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Combien d'objets poser au bord de la piste : le réglage vaut pour un
/// circuit de 500 m ; plus sur un grand, deux fois moins sur téléphone
pub(super) fn crowd(lay: &TrackLayout, wanted: usize) -> usize {
    let part = (lay.length / 500.0).clamp(0.6, 2.4) * if light_scenery() { 0.5 } else { 1.0 };
    (wanted as f32 * part).round() as usize
}

/// Un endroit autour du circuit : le milieu d'un des quatre côtés du cadre,
/// `out` mètres dehors, décalé de `along` (part de la demi-longueur du côté)
pub(super) fn site(frame: (Vec2, Vec2), side: usize, along: f32, out: f32) -> Vec2 {
    let (c, half) = ((frame.0 + frame.1) * 0.5, (frame.1 - frame.0) * 0.5);
    let to = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X][side % 4];
    let edge = (to * half).dot(to);
    let across = to.perp();
    c + to * (edge + out) + across * ((across * half).dot(across) * along)
}

/// Les côtés du cadre, du plus long au plus court (un long, l'autre long...)
pub(super) fn sides(frame: (Vec2, Vec2)) -> [usize; 4] {
    let size = frame.1 - frame.0;
    if size.x >= size.y { [2, 0, 1, 3] } else { [3, 1, 0, 2] }
}

/// L'endroit le plus dégagé à l'intérieur du circuit, et sa distance au bord
/// ou au premier objet de `objects`
pub(super) fn widest(lay: &TrackLayout, objects: &[(Vec2, f32)]) -> (Vec2, f32) {
    let (lo, hi) = lay.bounds;
    let center = (lo + hi) * 0.5;
    let step = ((hi - lo).max_element() / 60.0).max(3.0);
    let n = ((hi - lo) / step).as_ivec2();
    let mut best = (center, 0.0_f32);
    for j in 0..=n.y {
        for i in 0..=n.x {
            let p = lo + IVec2::new(i, j).as_vec2() * step;
            // (dans le rectangle, et pas seulement dehors dans un coin)
            let rim = (p - lo).min(hi - p).min_element();
            let e = objects.iter().map(|(q, r)| q.distance(p) - r).fold(lay.edge_distance(p), f32::min);
            if rim > 8.0 && e - p.distance(center) * 0.02 > best.1 {
                best = (p, e);
            }
        }
    }
    best
}

/// Des collines en gros cubes, de `near` à `far` mètres du cadre : seules les
/// faces qu'on voit existent. `height` : au-dessus du sol (rien sous 0,2) ;
/// `color` reçoit la place, la hauteur et la marche vers le voisin le plus bas
pub(super) fn hills(kit: &mut Kit, frame: (Vec2, Vec2), far: f32, cell: f32, height: &dyn Fn(Vec2) -> f32, color: &dyn Fn(Vec2, f32, f32) -> Vec3) {
    const FOOT: f32 = -0.1;
    let (lo, hi) = (frame.0 - far, frame.1 + far);
    let n = ((hi - lo) / cell).ceil().as_ivec2();
    let at = |i: i32, j: i32| lo + (IVec2::new(i, j).as_vec2() + 0.5) * cell;
    let row = (n.x + 2) as usize;
    let mut tall = Vec::with_capacity(row * (n.y + 2) as usize);
    for j in -1..=n.y {
        for i in -1..=n.x {
            let inside = i >= 0 && j >= 0 && i < n.x && j < n.y;
            let h = if inside { height(at(i, j)) } else { 0.0 };
            tall.push(if h < 0.2 { 0.0 } else { h });
        }
    }
    let h_at = |i: i32, j: i32| tall[(j + 1) as usize * row + (i + 1) as usize];
    let half = cell * 0.5;
    for j in 0..n.y {
        for i in 0..n.x {
            let h = h_at(i, j);
            if h <= 0.0 {
                continue;
            }
            let p = at(i, j);
            let next = [(IVec2::X, h_at(i + 1, j)), (IVec2::NEG_X, h_at(i - 1, j)), (IVec2::Y, h_at(i, j + 1)), (IVec2::NEG_Y, h_at(i, j - 1))];
            let drop = next.iter().map(|(_, q)| h - q).fold(0.0, f32::max);
            let c = color(p, h, drop);
            let shape = kit.at(Vec3::new(p.x, 0.0, p.y));
            let y = FOOT + h;
            let q = [(-half, -half), (-half, half), (half, half), (half, -half)].map(|(x, z)| Vec3::new(p.x + x, y, p.y + z));
            shape.face(q, Vec3::Y, [c.extend(1.0); 4], [[0.0; 2]; 4]);
            for (d, low) in next {
                if low >= h - 0.01 {
                    continue;
                }
                let d = d.as_vec2();
                let (m, t) = (p + d * half, d.perp() * half);
                let y0 = FOOT + low;
                let q = [Vec3::new(m.x - t.x, y0, m.y - t.y), Vec3::new(m.x + t.x, y0, m.y + t.y), Vec3::new(m.x + t.x, y, m.y + t.y), Vec3::new(m.x - t.x, y, m.y - t.y)];
                // (le pied de chaque marche un peu dans l'ombre)
                let (dark, side) = ((c * 0.80).extend(0.55), (c * 0.90).extend(1.0));
                shape.face(q, Vec3::new(d.x, 0.0, d.y), [dark, dark, side, side], [[0.0; 2]; 4]);
            }
        }
    }
}

// ───────────────────────────── Ce qui bouge ─────────────────────────────

/// Un modèle fait par le code : ses maillages éclairés, lumineux et de lueur,
/// partagés par tous ses exemplaires
#[derive(Clone, Default)]
pub(super) struct Model(Vec<(Handle<Mesh>, Handle<StandardMaterial>)>);

impl Model {
    pub(super) fn new(w: &mut Maker, build: impl FnOnce(&mut Kit)) -> Self {
        let mut kit = Kit::new(Vec2::new(0.0, 1000.0));
        build(&mut kit);
        let (lit, bright, glow) = kit.into_parts();
        let mats = w.mats.clone();
        let mut out = Vec::new();
        for (shape, mat) in lit.into_iter().map(|s| (s, &mats.lit)).chain([(bright, &mats.bright), (glow, &mats.glow)]) {
            if !shape.index.is_empty() {
                out.push((w.meshes.add(shape.mesh()), mat.clone()));
            }
        }
        Model(out)
    }
    /// Le même, sans éclairage : ses couleurs restent telles quelles
    pub(super) fn plain(w: &mut Maker, build: impl FnOnce(&mut Kit)) -> Self {
        let flat = w.mats.flat.clone();
        let mut m = Self::new(w, build);
        m.0.iter_mut().for_each(|(_, mat)| *mat = flat.clone());
        m
    }
    /// Un exemplaire. `shadow` : son ombre se voit (près de la piste)
    pub(super) fn put(&self, w: &mut Maker, tf: Transform, mover: Option<Mover>, shadow: bool) -> Entity {
        let root = w.commands.spawn((tf, Visibility::default(), SceneryEntity, CircuitEntity)).id();
        if let Some(m) = mover {
            w.commands.entity(root).insert(m);
        }
        self.hang(w, root, Transform::default(), None, shadow);
        root
    }
    /// Une pièce accrochée à un exemplaire
    pub(super) fn hang(&self, w: &mut Maker, to: Entity, tf: Transform, mover: Option<Mover>, shadow: bool) {
        for (mesh, mat) in &self.0 {
            let e = w.part(mesh, mat, tf, mover.clone());
            if shadow && *mat == w.mats.lit {
                w.commands.entity(e).remove::<bevy::pbr::NotShadowCaster>();
            }
            w.commands.entity(to).add_child(e);
        }
    }
}

/// Une bête : corps, pattes qui marchent, tête (ou cou) qui se baisse.
/// L'avant est -Z ; chaque patte et la tête sont dessinées depuis leur
/// articulation
pub(super) struct Beast {
    pub(super) body: Model,
    pub(super) leg: Model,
    pub(super) hips: Vec<Vec3>,
    pub(super) head: Model,
    pub(super) neck: Vec3,
    /// Tête haute et tête basse (radians autour de l'axe des oreilles)
    pub(super) nod: [f32; 2],
    /// Longueur d'un pas complet (m), pour que les pattes ne glissent pas
    pub(super) step: f32,
}

impl Beast {
    /// `speed` : vitesse (m/s) de `path`, 0 à l'arrêt (elle broute)
    pub(super) fn put(&self, w: &mut Maker, tf: Transform, path: Option<Mover>, speed: f32, seed: f32) -> Entity {
        let e = self.body.put(w, tf, path, true);
        let pace = speed.abs() / (self.step * tf.scale.x);
        for (k, hip) in self.hips.iter().enumerate() {
            // (en diagonale : avant gauche avec arrière droite)
            let phase = seed * TAU + if k % 4 == 0 || k % 4 == 3 { 0.0 } else { PI } + if k >= 2 { 0.5 } else { 0.0 };
            let mover = (speed != 0.0).then_some(Mover::Stride { angle: 0.42 + 0.03 * speed.min(8.0), speed: pace, phase });
            self.leg.hang(w, e, Transform::from_translation(*hip), mover, false);
        }
        let mover = if speed != 0.0 {
            Mover::Nod { low: -0.06, high: 0.08, every: 1.0 / pace.max(0.1), seed }
        } else {
            Mover::Nod { low: self.nod[0], high: self.nod[1], every: 7.0 + 6.0 * seed, seed }
        };
        self.head.hang(w, e, Transform::from_translation(self.neck), Some(mover), false);
        e
    }
}

/// Un oiseau vu de loin ; ses ailes battent avec `Mover::Glide`
pub(super) fn bird(kit: &mut Kit, body: Vec3, tip: Vec3, beak: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.10, -0.08, -0.42], [0.10, 0.10, 0.42], body);
    kit.cube(s, [-0.04, -0.02, -0.60], [0.04, 0.04, -0.42], beak);
    let m = kit.at(Vec3::ZERO);
    for side in [-1.0_f32, 1.0] {
        for (x0, x1, y0, y1, c) in [(0.08, 0.65, 0.0, 0.30, body), (0.65, 1.25, 0.30, 0.36, tip)] {
            let (a, b) = (Vec3::new(x0 * side, y0, 0.0), Vec3::new(x1 * side, y1, 0.08));
            m.beam((a + b) * 0.5, (b - a) * 0.5, Vec3::Y * 0.02, Vec3::Z * (0.26 - x0 * 0.10), c);
        }
    }
}

/// Une volée d'oiseaux qui tourne au-dessus du circuit
pub(super) fn flocks(w: &mut Maker, model: &Model, count: i32, size: f32, low: f32, salt: i32) {
    let (lo, hi) = w.lay.bounds;
    for k in 0..count {
        let flock = k / 6;
        let at = lo - 25.0 + (hi - lo + 50.0) * Vec2::new(dice(flock, 1, salt), dice(flock, 2, salt));
        // (en V, derrière la première)
        let n = k % 6;
        let (back, side) = (((n + 1) / 2) as f32, if n % 2 == 0 { 1.0 } else { -1.0 });
        let radius = 24.0 + 26.0 * dice(flock, 3, salt) + side * back * 1.8 * size;
        let speed = (6.5 + 2.0 * dice(flock, 5, salt)) * if flock % 2 == 0 { 1.0 } else { -1.0 };
        let mover = Mover::Glide { center: at, radius, y: low + 14.0 * dice(flock, 4, salt), start: dice(flock, 6, salt) - speed.signum() * back * 1.9 * size / (TAU * radius), speed, flap: 1.0 };
        let e = model.put(w, Transform::from_scale(Vec3::splat(size)), Some(mover), false);
        w.commands.entity(e).insert(OverTrack);
    }
}

/// Touffe d'herbes hautes (rayon `r`, hauteur `h`) ; se balance avec `Sway`
pub(super) fn clump(kit: &mut Kit, r: f32, h: f32, count: i32, seed: i32, colors: &[Vec3], tip: Option<Vec3>) {
    let m = kit.at(Vec3::ZERO);
    for k in 0..count {
        let p = Vec2::from_angle(dice(k, 1, seed) * TAU) * r * dice(k, 2, seed).sqrt();
        let tall = h * (0.65 + 0.35 * dice(k, 3, seed));
        let lean = Vec3::new(p.x, 0.0, p.y) * 0.14 + Vec3::new(dice(k, 4, seed) - 0.5, 0.0, dice(k, 5, seed) - 0.5) * 0.4 * h.min(1.5);
        let up = Vec3::Y * tall + lean;
        let turn = Quat::from_rotation_y(dice(k, 6, seed) * PI);
        let c = colors[k as usize % colors.len()] * (0.80 + 0.35 * dice(k, 7, seed));
        let foot = Vec3::new(p.x, -0.30, p.y);
        m.beam(foot + up * 0.5, turn * Vec3::X * 0.045, up * 0.5, turn * Vec3::Z * 0.025, c);
        if let Some(t) = tip {
            m.beam(foot + up, turn * Vec3::X * 0.07, up.normalize() * 0.16, turn * Vec3::Z * 0.07, t * (0.85 + 0.3 * dice(k, 8, seed)));
        }
    }
}

/// Une mare : l'eau, lisse, reflète le ciel ; berge de pierres et de terre
pub(super) fn pond(w: &mut Maker, kit: &mut Kit, c: Vec2, r: f32, water: Vec3, bank: Vec3, seed: i32) {
    const N: usize = 40;
    let reach = |k: usize| r * (0.80 + 0.20 * noise(Vec2::from_angle(k as f32 / N as f32 * TAU) * 1.7 + seed as f32 * 9.0, 1.0, 71));
    let at = |k: usize, f: f32, y: f32| {
        let d = Vec2::from_angle(k as f32 / N as f32 * TAU) * reach(k % N) * f;
        Vec3::new(c.x + d.x, y, c.y + d.y)
    };
    let mut m = Shape::default();
    let ground = kit.at(Vec3::new(c.x, 0.0, c.y));
    for k in 0..N {
        let (deep, edge) = ((water * 0.55).extend(1.0), water.extend(1.0));
        m.face([at(k, 0.0, -0.03), at(k + 1, 0.55, -0.03), at(k, 0.55, -0.03), at(k, 0.0, -0.03)], Vec3::Y, [deep; 4], [[0.0; 2]; 4]);
        m.face([at(k, 0.55, -0.03), at(k + 1, 0.55, -0.03), at(k + 1, 1.0, -0.03), at(k, 1.0, -0.03)], Vec3::Y, [deep, deep, edge, edge], [[0.0; 2]; 4]);
        // la berge : un bourrelet autour
        let (a, b) = (bank.extend(1.0), (bank * 1.15).extend(1.0));
        ground.face([at(k, 0.97, -0.05), at(k + 1, 0.97, -0.05), at(k + 1, 1.07, 0.10), at(k, 1.07, 0.10)], Vec3::Y, [(bank * 0.6).extend(1.0), (bank * 0.6).extend(1.0), a, a], [[0.0; 2]; 4]);
        ground.face([at(k, 1.07, 0.10), at(k + 1, 1.07, 0.10), at(k + 1, 1.22, -0.14), at(k, 1.22, -0.14)], Vec3::Y, [a, a, b, b], [[0.0; 2]; 4]);
    }
    let mesh = w.meshes.add(m.mesh());
    let mat = w.mats.water.clone();
    w.part(&mesh, &mat, Transform::default(), None);
    for k in 0..(r * 1.6) as i32 {
        let a = dice(k, 1, seed + 72) * TAU;
        let p = at((a / TAU * N as f32) as usize % N, 1.04, 0.0);
        let q = 0.15 + 0.32 * dice(k, 2, seed + 72);
        kit.cube(Spot::new(p, a), [-q, -0.2, -q * 0.8], [q, q * 0.9, q * 0.8], Vec3::new(0.30, 0.27, 0.25) * (0.7 + 0.5 * dice(k, 3, seed + 72)));
    }
}

/// Des lanternes au bord de la piste, à tour de rôle à gauche et à droite.
/// `post` dessine chacune (repère tourné vers la piste, +Z) et renvoie sa
/// lampe
pub(super) fn track_lamps(kit: &mut Kit, lay: &TrackLayout, wanted: usize, power: f32, range: f32, mut post: impl FnMut(&mut Kit, Spot, usize) -> (Vec3, Vec3)) {
    let wanted = if light_scenery() { wanted / 2 } else { wanted };
    if wanted == 0 {
        return;
    }
    let step = (lay.length / wanted as f32).max(12.0);
    let count = (lay.length / step) as usize;
    let objects = own_objects(lay);
    for k in 0..count {
        let u = (k as f32 + 0.5) / count as f32 * TAU;
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let p = lay.point(u, lay.mid_r + side * (lay.half_w + 2.6));
        // (piste repliée, ajoutée ou effacée à cet endroit : rien)
        if (lay.edge_distance(p) - 2.6).abs() > 1.0 || objects.iter().any(|(q, r)| q.distance(p) < *r) {
            continue;
        }
        let to = lay.point(u, lay.mid_r) - p;
        let s = Spot::new(Vec3::new(p.x, outside_height(lay, p) - 0.3, p.y), to.x.atan2(to.y));
        let (at, color) = post(kit, s, k);
        kit.lamps.push(Lamp { at, color, power, range });
    }
}

// ───────────────────────────── On l'entend ─────────────────────────────

/// Le bruit de fond d'un décor
#[derive(Component)]
pub(crate) struct AirNoise(&'static str);

/// Oiseaux et cloches de la vallée, vent et coyotes du Far West, ronron de la cité :
/// une boucle, présente seulement dans son décor
pub(crate) fn air_noise(
    mut commands: Commands,
    real: Res<Time<Real>>,
    asset_server: Res<AssetServer>,
    (settings, screen): (Res<Settings>, Res<State<AppState>>),
    noise: Query<(Entity, &AirNoise, Option<&AudioSink>)>,
    mut loud: Local<f32>,
) {
    let wanted = match theme() {
        Theme::Meadow => Some(("sounds/campagne.ogg", MEADOW_VOLUME.get())),
        Theme::West => Some(("sounds/western.ogg", WEST_VOLUME.get())),
        Theme::Skycity => Some(("sounds/cite_volante.ogg", ALIEN_VOLUME.get())),
        _ => None,
    };
    let right = noise.iter().all(|(_, n, _)| wanted.is_some_and(|w| w.0 == n.0));
    let target = wanted.filter(|_| right && *screen.get() == AppState::Playing).map_or(0.0, |w| 0.55 * w.1);
    *loud += (target - *loud) * (1.0 - (-2.0 * real.delta_secs().min(0.05)).exp());
    if let Some((file, _)) = wanted.filter(|_| noise.is_empty()) {
        commands.spawn((AudioPlayer::new(asset_server.load(file)), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)), AirNoise(file)));
    }
    for (e, _, sink) in &noise {
        if !right && *loud < 0.01 {
            commands.entity(e).despawn_recursive();
        } else if let Some(s) = sink {
            s.set_volume(*loud * settings.sfx_gain());
        }
    }
}
