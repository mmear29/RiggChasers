//! Le ciel du champ de bataille : la ville peinte qui brûle, l'explosion
//! géante au loin (`assets/shaders/ciel_guerre.wgsl`) et les combats d'avions.
//! Rien n'est envoyé en réseau : chacun voit les siens.

use super::lagoon::{from_track, middle, model};
use super::lava::sky_chart;
use super::war::{lane_length, lane_point, Arsenal, Blast, DESERT, OLIVE, PALE, SAFE, SOOT, STEEL};
use super::*;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::render::mesh::MeshVertexBufferLayoutRef;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderRef, ShaderType, SpecializedMeshPipelineError};

/// Immeubles en feu du panorama : azimut (°), distance et hauteur (cases).
/// Liste écrite par `ciels3d apo feux` avec la carte apocalypse_feux.png.
const FIRES: [(f32, f32, f32); 15] = [
    (-172.0, 120.0, 36.0),
    (-149.0, 74.0, 23.0),
    (-129.0, 90.0, 12.0),
    (-94.0, 87.0, 27.0),
    (-78.0, 92.0, 39.0),
    (-60.0, 74.0, 25.0),
    (-41.0, 126.0, 32.0),
    (16.0, 108.0, 44.0),
    (41.0, 81.0, 20.0),
    (53.0, 104.0, 40.0),
    (84.0, 165.0, 24.0),
    (101.0, 137.0, 40.0),
    (129.0, 111.0, 39.0),
    (148.0, 150.0, 44.0),
    (167.0, 114.0, 24.0),
];

// ───────────────────────── La ville en feu ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
struct SkyWar {
    params: Vec4,
    turn: Vec4,
    blast: Vec4,
    fires: [Vec4; 16],
    dust: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct SkyWarMaterial {
    #[uniform(0)]
    war: SkyWar,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    chart: Handle<Image>,
}

impl Material for SkyWarMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/ciel_guerre.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/ciel_guerre.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    // (avant tous les autres effets transparents)
    fn depth_bias(&self) -> f32 {
        -200_000.0
    }
    fn specialize(_: &MaterialPipeline<Self>, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
pub(crate) struct SkyWarCube;

/// L'explosion géante, une à la fois
#[derive(Resource)]
pub(crate) struct SkyBlast {
    azimuth: f32,
    /// Secondes depuis l'éclair (négatif : aucune)
    age: f32,
    wait: f32,
    seed: u32,
    heard: bool,
}

impl Default for SkyBlast {
    fn default() -> Self {
        SkyBlast { azimuth: 0.0, age: -1.0, wait: 10.0, seed: 77, heard: false }
    }
}

impl SkyBlast {
    /// Force de l'éclair (0 à 1) : toute la poussière s'illumine
    pub(crate) fn flash(&self) -> f32 {
        if self.age < 0.0 { 0.0 } else { (self.age * 9.0).min(1.0) * (0.75 * (-self.age * 2.0).exp() + 0.25 * (-self.age * 0.45).exp()) }
    }
}

/// Azimut, dans le panorama, d'une direction du monde
fn sky_azimuth(w: Vec3) -> f32 {
    let (sin, cos) = SUN_AZIMUTH.get().to_radians().sin_cos();
    let d = Vec2::new(cos * w.x - sin * w.z, sin * w.x + cos * w.z);
    (-d.x).atan2(d.y)
}

/// Déclenche l'explosion géante de temps en temps, plutôt devant les joueurs
pub(crate) fn big_blast(
    mut commands: Commands,
    time: Res<Time>,
    mut blast: ResMut<SkyBlast>,
    (arsenal, sounds, settings, screen): (Option<Res<Arsenal>>, Option<Res<ItemSounds>>, Res<Settings>, Res<State<AppState>>),
    eyes: Query<&GlobalTransform, (With<Camera3d>, With<PlayerView>)>,
) {
    let every = WAR_BIG_BLAST.get();
    if theme() != Theme::War || every <= 0.0 {
        if blast.age >= 0.0 || blast.heard {
            *blast = SkyBlast::default();
        }
        return;
    }
    if *screen.get() != AppState::Playing {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    if blast.age >= 0.0 {
        blast.age += dt;
        // le grondement arrive après la lumière
        if blast.age > 1.4 && !blast.heard {
            blast.heard = true;
            let gain = settings.sfx_gain() * WAR_VOLUME.get();
            if let (Some(arms), Some(sounds)) = (arsenal, sounds) {
                play_at(&mut commands, &arms.cannon, 1.9 * gain, 0.36);
                play_at(&mut commands, &sounds.rocket_bang, 1.1 * gain, 0.30);
            }
        }
        if blast.age > 27.0 {
            blast.age = -1.0;
        }
        return;
    }
    blast.wait -= dt;
    if blast.wait > 0.0 {
        return;
    }
    let mut seed = blast.seed;
    let views: Vec<Vec3> = eyes.iter().map(|e| *e.forward()).collect();
    let pick = ((rand01(&mut seed) * views.len() as f32) as usize).min(views.len().saturating_sub(1));
    blast.azimuth = match views.get(pick) {
        Some(f) if rand01(&mut seed) < 0.75 => sky_azimuth(*f) + (rand01(&mut seed) - 0.5) * 0.9,
        _ => rand01(&mut seed) * TAU,
    };
    // (`every` compte d'une explosion à la suivante)
    blast.wait = (every * (0.7 + 0.6 * rand01(&mut seed)) - 27.0).max(1.0);
    (blast.age, blast.heard, blast.seed) = (0.0, false, seed);
}

fn sky_state(blast: &SkyBlast) -> SkyWar {
    let mut list = FIRES;
    // (du plus loin au plus près : chacun se dessine par-dessus le précédent)
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    // (place vide : trop loin pour être dessinée)
    let mut fires = [Vec4::new(0.0, 1.0e6, 0.0, 0.0); 16];
    for (k, (az, r, high)) in list.into_iter().enumerate() {
        fires[k] = Vec4::new(az.to_radians(), r, high, dice(k as i32, 1, 370));
    }
    let turn = SUN_AZIMUTH.get().to_radians();
    SkyWar {
        params: Vec4::new(SKY_BRIGHTNESS.get(), WAR_SKY_FIRE.get(), WAR_SMOKE.get(), WAR_WIND.get()),
        turn: Vec4::new(turn.cos(), turn.sin(), 0.0, 0.0),
        blast: Vec4::new(blast.azimuth, blast.age, WAR_BIG_BLAST_SIZE.get(), (blast.seed % 97) as f32),
        fires,
        // (sans brume dans le décor, pas de brume dans le ciel)
        dust: WAR_HAZE_COLOR.col().mix(&Color::srgb(1.0, 0.72, 0.40), blast.flash() * 0.55).to_linear().to_vec3().extend(if WAR_HAZE.get() > 0.0 { 1.0 } else { 0.0 }),
    }
}

/// Pose les incendies du ciel quand le panorama est celui de la ville en guerre
pub(crate) fn update_war_sky(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    (mut images, mut meshes, mut mats): (ResMut<Assets<Image>>, ResMut<Assets<Mesh>>, ResMut<Assets<SkyWarMaterial>>),
    (screen, ret, blast): (Res<State<AppState>>, Res<SettingsReturn>, Res<SkyBlast>),
    cube: Query<(Entity, &MeshMaterial3d<SkyWarMaterial>), With<SkyWarCube>>,
    mut chart: Local<Option<Handle<Image>>>,
) {
    if theme() != Theme::War || !in_match(screen.get(), &ret) {
        for (e, _) in &cube {
            commands.entity(e).despawn();
        }
        *chart = None;
        return;
    }
    let war = sky_state(&blast);
    if let Ok((_, m)) = cube.get_single() {
        if mats.get(&m.0).is_some_and(|m| m.war != war) {
            if let Some(m) = mats.get_mut(&m.0) {
                m.war = war;
            }
        }
        return;
    }
    let Some(chart) = sky_chart(&asset_server, &mut images, &mut chart, "skies/apocalypse_feux.png") else { return };
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_length(2.0))),
        MeshMaterial3d(mats.add(SkyWarMaterial { war, chart })),
        Transform::default(),
        bevy::pbr::NotShadowCaster,
        bevy::pbr::NotShadowReceiver,
        bevy::render::view::NoFrustumCulling,
        SkyWarCube,
    ));
}

// ───────────────────────── Les combats d'avions ─────────────────────────

/// Avion de chasse (avant : -Z)
fn jet(kit: &mut Kit, c: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let dark = c * 0.6;
    kit.cube(s, [-0.55, -0.45, -3.4], [0.55, 0.45, 4.2], c);
    kit.cube(s, [-0.38, -0.32, -4.9], [0.38, 0.30, -3.4], c * 1.08);
    kit.cube(s, [-0.17, -0.15, -6.0], [0.17, 0.13, -4.9], dark);
    kit.cube(s, [-0.32, 0.42, -3.2], [0.32, 0.85, -1.4], Vec3::new(0.05, 0.10, 0.12));
    kit.cube(s, [-0.24, 0.42, -1.4], [0.24, 0.72, 1.2], c * 0.9);
    // entrées d'air et tuyères
    for x in [-1.05, 0.55] {
        kit.cube(s, [x, -0.42, -1.6], [x + 0.5, 0.28, 4.4], c * 0.85);
        kit.cube(s, [x + 0.05, -0.34, -1.68], [x + 0.45, 0.20, -1.6], SOOT);
        kit.cube(s, [x + 0.04, -0.34, 4.4], [x + 0.46, 0.20, 5.0], STEEL);
    }
    // ailes en flèche, par marches
    for k in 0..6 {
        let (a, b) = (1.0 + 0.72 * k as f32, 1.0 + 0.72 * (k + 1) as f32);
        let front = -0.9 + 0.62 * k as f32;
        for (lo, hi) in [(a, b), (-b, -a)] {
            kit.cube(s, [lo, -0.10, front], [hi, 0.06, 3.1 - 0.06 * k as f32], if k == 4 { PALE * 1.5 } else { c });
        }
    }
    for (lo, hi) in [(1.0, 2.7), (-2.7, -1.0)] {
        kit.cube(s, [lo, -0.08, 3.9], [hi, 0.05, 5.1], dark);
    }
    for x in [-1.0_f32, 0.86] {
        kit.cube(s, [x, 0.2, 2.9], [x + 0.14, 1.9, 4.6], c * 0.95);
        kit.cube(s, [x, 1.6, 3.7], [x + 0.14, 2.3, 4.9], dark);
    }
    for x in [-3.3, 3.1] {
        kit.cube(s, [x, -0.42, 0.7], [x + 0.2, -0.22, 2.6], PALE);
    }
}

/// Un duel : le premier fuit, l'autre le mitraille
#[derive(Component)]
pub(crate) struct Dogfight {
    center: Vec2,
    /// Vers l'extérieur du circuit
    out: Vec2,
    high: f32,
    clock: f32,
    planes: [Entity; 2],
    /// Lequel des deux fuit
    prey: usize,
    /// Il arrive de loin (m)
    far: f32,
    /// Temps avant d'être abattu, puis chute, puis attente du suivant
    life: f32,
    fall: Option<Vec3>,
    gone: f32,
    burst: i32,
    next: f32,
    trail: f32,
}

#[derive(Component)]
pub(crate) struct Jet;

/// Balle traçante, leurre lumineux ou obus de la DCA
#[derive(Component)]
pub(crate) struct Tracer {
    pub(super) vel: Vec3,
    pub(super) left: f32,
    pub(super) flare: bool,
    /// Taille du nuage noir où il éclate (0 : il s'éteint)
    pub(super) burst: f32,
}

/// Grand huit au-dessus de la ville, dont la forme change sans cesse
fn dance(center: Vec2, out: Vec2, high: f32, t: f32) -> Vec3 {
    let along = out.perp();
    let p = center + along * (95.0 + 22.0 * (t * 0.071).sin()) * (0.46 * t).sin() + out * 36.0 * (0.92 * t + 0.6 + 0.9 * (t * 0.053).sin()).sin();
    Vec3::new(p.x, high + 13.0 * (0.71 * t + 1.0).sin() + 5.0 * (1.37 * t).sin(), p.y)
}

#[allow(clippy::type_complexity)]
pub(crate) fn dogfights(
    mut commands: Commands,
    time: Res<Time>,
    (arsenal, fx, sounds, listener, settings): (Option<Res<Arsenal>>, Option<Res<FxAssets>>, Option<Res<ItemSounds>>, Option<Res<Listener>>, Res<Settings>),
    mut fights: Query<&mut Dogfight>,
    mut planes: Query<(&mut Transform, &mut Visibility), With<Jet>>,
    mut tracers: Query<(Entity, &mut Tracer, &mut Transform), Without<Jet>>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    let (Some(arms), Some(fx), Some(sounds), Some(listener)) = (arsenal, fx, sounds, listener) else { return };
    if dt <= 0.0 {
        return;
    }
    let seed = &mut *seed;
    let blast = Blast { fx: &fx, sounds: &sounds, listener: &listener, gain: settings.sfx_gain() * WAR_VOLUME.get() };
    for (e, mut b, mut tf) in &mut tracers {
        b.left -= dt;
        tf.translation += b.vel * dt;
        if b.flare {
            b.vel.y -= 9.0 * dt;
            b.vel *= 1.0 - 0.8 * dt;
        }
        if b.left <= 0.0 || tf.translation.y < 0.0 {
            if b.burst > 0.0 {
                let p = tf.translation;
                rand01(seed);
                commands.spawn(Volute::explosion((*seed >> 9) as u8, p - Vec3::Y * 2.0, 0.55 * b.burst, *seed >> 8));
                let mut puff = Volute::puff(p, Vec3::new(1.2, 0.3, 0.6), *seed);
                (puff.life, puff.size, puff.tint) = (3.4, (3.0 * b.burst, 7.5 * b.burst), Vec3::splat(0.018));
                commands.spawn(puff);
            }
            commands.entity(e).despawn();
        }
    }
    for mut f in &mut fights {
        f.clock += dt;
        f.far = (f.far - f.far.max(20.0) * 0.45 * dt).max(0.0);
        let shift = f.out * f.far;
        let at = |t: f32| dance(f.center, f.out, f.high, t) + Vec3::new(shift.x, f.far * 0.15, shift.y);
        let pose = |t: f32| {
            let (a, p, b) = (at(t - 0.12), at(t), at(t + 0.12));
            let pull = (a + b - 2.0 * p) / (0.12 * 0.12);
            // (penché dans le virage)
            Transform::from_translation(p).looking_to((b - a).normalize_or(Vec3::X), (Vec3::Y * 9.8 + pull).normalize_or(Vec3::Y))
        };
        let (lead, chase) = (pose(f.clock), pose(f.clock - 0.85));
        let speed = (at(f.clock + 0.05) - at(f.clock - 0.05)) / 0.1;
        let (prey, hunter) = (f.planes[f.prey], f.planes[1 - f.prey]);
        f.trail -= dt;
        let puffs = f.trail <= 0.0;
        if puffs {
            f.trail = 0.09;
        }
        let trail = |commands: &mut Commands, tf: &Transform, seed: &mut u32| {
            let mut puff = Volute::puff(tf.translation - *tf.forward() * 11.0, Vec3::ZERO, *seed);
            rand01(seed);
            (puff.life, puff.size, puff.tint, puff.opacity) = (1.5, (1.0, 3.0), Vec3::splat(0.42), 0.38);
            commands.spawn(puff);
        };
        if let Ok((mut tf, _)) = planes.get_mut(hunter) {
            (tf.translation, tf.rotation) = (chase.translation, chase.rotation);
            if puffs {
                trail(&mut commands, &chase, seed);
            }
        }
        let Ok((mut tf, mut show)) = planes.get_mut(prey) else { continue };
        if f.gone > 0.0 {
            f.gone -= dt;
            if f.gone <= 0.0 {
                // un nouvel ennemi arrive de loin : c'est au tour de l'autre de fuir
                (f.life, f.far, f.fall) = (13.0 + 14.0 * rand01(seed), 260.0, None);
                f.prey = 1 - f.prey;
                *show = Visibility::Inherited;
            }
            continue;
        }
        if let Some(mut v) = f.fall {
            v.y -= 13.0 * dt;
            v.x *= 1.0 - 0.7 * dt;
            v.z *= 1.0 - 0.7 * dt;
            f.fall = Some(v);
            tf.translation += v * dt;
            let nose = Transform::default().looking_to(v.normalize_or(Vec3::NEG_Y), Vec3::Y).rotation;
            tf.rotation = tf.rotation.slerp(nose, (1.2 * dt).min(1.0)) * Quat::from_rotation_z(5.0 * dt);
            f.next -= dt;
            if f.next <= 0.0 {
                f.next = 0.05;
                let mut puff = Volute::puff(tf.translation, Vec3::Y * 1.5, *seed);
                rand01(seed);
                (puff.life, puff.size, puff.tint) = (2.4, (3.0, 9.0), Vec3::splat(0.02));
                commands.spawn(puff);
                spark_burst(&mut commands, &fx, tf.translation, Vec3::Y * 3.0, 1, seed);
            }
            // (il éclate en l'air plutôt que de tomber près de la piste)
            let close = from_track(&layout(), tf.translation.xz()) < SAFE + 25.0;
            if tf.translation.y < 1.0 || close {
                let p = Vec3::new(tf.translation.x, tf.translation.y.max(-0.1), tf.translation.z);
                blast.at(&mut commands, p, if close { 2.6 } else { 4.6 }, seed);
                f.gone = 7.0 + 8.0 * rand01(seed);
                *show = Visibility::Hidden;
            }
            continue;
        }
        (tf.translation, tf.rotation) = (lead.translation, lead.rotation);
        if puffs {
            trail(&mut commands, &lead, seed);
        }
        if f.far > 0.0 {
            continue;
        }
        f.life -= dt;
        if f.life <= 0.0 {
            blast.at(&mut commands, lead.translation - Vec3::Y * 4.0, 2.4, seed);
            (f.fall, f.next, f.burst) = (Some(speed * 0.8), 0.0, 0);
            continue;
        }
        f.next -= dt;
        if f.next > 0.0 {
            continue;
        }
        let mut fire = |from: Vec3, vel: Vec3, left: f32, flare: bool| {
            let tf = Transform::from_translation(from).looking_to(vel.normalize_or(Vec3::X), Vec3::Y).with_scale(if flare { Vec3::new(9.0, 9.0, 0.35) } else { Vec3::new(2.2, 2.2, 2.6) });
            commands.spawn((Mesh3d(arms.bullet.clone()), MeshMaterial3d(arms.bright.clone()), tf, Tracer { vel, left, flare, burst: 0.0 }, bevy::pbr::NotShadowCaster, SceneryEntity, CircuitEntity));
        };
        if f.burst <= 0 {
            // la rafale commence : le fuyard lâche des leurres
            f.burst = 14;
            f.next = (0.9 + 1.6 * rand01(seed)) / WAR_INTENSITY.get().max(0.05);
            for k in 0..6 {
                let side = *lead.right() * if k % 2 == 0 { 7.0 } else { -7.0 } * (1.0 + k as f32 * 0.4);
                fire(lead.translation - Vec3::Y * 2.0, speed * 0.45 + side - Vec3::Y * 3.0, 1.6 + 0.2 * k as f32, true);
            }
        } else {
            f.burst -= 1;
            f.next = 0.065;
            let from = chase.translation + *chase.forward() * 12.0;
            let goal = lead.translation + speed * 0.12 + (Vec3::new(rand01(seed), rand01(seed), rand01(seed)) - 0.5) * 11.0;
            fire(from, (goal - from).normalize_or(Vec3::X) * 230.0, 0.55, false);
        }
    }
}

pub(crate) fn spawn_dogfights(w: &mut Maker) {
    let lay = w.lay.clone();
    let (center, _) = middle(&lay);
    let count = WAR_DOGFIGHTS.get();
    if count == 0 {
        return;
    }
    let mats = w.mats.clone();
    let bodies = [Vec3::new(0.15, 0.16, 0.17), DESERT * 0.9, OLIVE].map(|c| model(w, |k| jet(k, c)));
    let burner = {
        let mut m = Shape::default();
        for x in [-0.8, 0.8] {
            m.beam(Vec3::new(x, -0.07, 6.0), Vec3::X * 0.13, Vec3::Y * 0.13, Vec3::Z * 1.1, Vec3::new(1.0, 0.55, 0.16));
        }
        w.meshes.add(m.mesh())
    };
    const LANE: f32 = 128.0;
    for k in 0..count {
        let i = k as i32;
        let (p, d) = lane_point(&lay, LANE, (k as f32 + 0.22) / count as f32 * lane_length(&lay, LANE));
        let side = Vec2::new(-d.y, d.x);
        let out = if side.dot(p - center) > 0.0 { side } else { -side };
        let planes = [0, 1 + k % 2].map(|n: usize| {
            let e = w.commands.spawn((Transform::from_xyz(p.x, -200.0, p.y).with_scale(Vec3::splat(2.0)), Visibility::default(), Jet, SceneryEntity, CircuitEntity)).id();
            for m in &bodies[n] {
                let part = w.commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(mats.lit.clone()), Transform::default(), bevy::pbr::NotShadowCaster)).id();
                w.commands.entity(e).add_child(part);
            }
            let part = w.commands.spawn((Mesh3d(burner.clone()), MeshMaterial3d(mats.bright.clone()), Transform::default(), bevy::pbr::NotShadowCaster)).id();
            w.commands.entity(e).add_child(part);
            e
        });
        let fight = Dogfight { center: p, out, high: 50.0 + 8.0 * dice(i, 1, 371), clock: 40.0 * dice(i, 2, 371), planes, prey: k % 2, far: 0.0, life: 9.0 + 12.0 * dice(i, 3, 371), fall: None, gone: 0.0, burst: 14, next: 1.0, trail: 0.0 };
        w.commands.spawn((fight, SceneryEntity, CircuitEntity));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les avions tournent au-dessus de la ville, jamais au-dessus de la piste
    #[test]
    fn les_avions_restent_loin_du_circuit() {
        let lay = TrackLayout::build(&CircuitData::base());
        let (center, _) = middle(&lay);
        for k in 0..12 {
            let (p, d) = lane_point(&lay, 128.0, k as f32 / 12.0 * lane_length(&lay, 128.0));
            let side = Vec2::new(-d.y, d.x);
            let out = if side.dot(p - center) > 0.0 { side } else { -side };
            for n in 0..2000 {
                let at = dance(p, out, 50.0, n as f32 * 0.1);
                assert!(from_track(&lay, at.xz()) > 40.0 && at.y > 25.0, "avion en {at}");
            }
        }
    }
}
