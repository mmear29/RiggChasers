//! La DCA du champ de bataille : des canons antiaériens qui tirent en rafales
//! sur les avions (`war_sky.rs`). Un poste près du circuit, un à mi-distance,
//! les autres sur des tours dans la ville. Un spectacle : rien ne touche les
//! voitures, et rien n'est envoyé en réseau.

use super::lagoon::model;
use super::war::{away, floor_at, heading, spots, turn_to, Arsenal, CONCRETE, OLIVE, PALE, SACK, SOOT, STEEL};
use super::war_sky::{Jet, Tracer};
use super::*;

/// Vitesse des obus (m/s), et balles d'une rafale (réglée sur dca.ogg)
const SPEED: f32 = 170.0;
const ROUNDS: i32 = 28;
const PACE: f32 = 0.07;
/// Hauteur des axes du canon, et longueur des tubes (m, avant agrandissement)
const AXLE: f32 = 1.75;
const TUBE: f32 = 3.9;
/// Hausse la plus basse : les tirs passent toujours haut au-dessus de la piste
const LOWEST: f32 = 0.42;
const TOWER: f32 = 24.0;

/// Un poste de tir
pub(super) struct Post {
    at: Vec2,
    size: f32,
    tower: bool,
}

/// Le premier poste près du circuit, le deuxième à mi-distance, les autres au
/// loin dans la ville, écartés les uns des autres
pub(super) fn places(lay: &TrackLayout, count: usize, taken: &mut Vec<(Vec2, f32)>) -> Vec<Post> {
    let mut out: Vec<Post> = Vec::new();
    if count > 0 {
        let mut found = spots(lay, 1, 4.6, (5.0, 16.0), 380, taken);
        if found.is_empty() {
            found = spots(lay, 1, 4.6, (0.0, 20.0), 381, taken);
        }
        out.extend(found.into_iter().map(|at| Post { at, size: 1.25, tower: false }));
    }
    if count > 1 {
        // (pas du même côté que le premier)
        let free = spots(lay, 14, 7.0, (54.0, 72.0), 382, &mut taken.clone());
        let near = out.first().map_or(Vec2::ZERO, |o| o.at);
        if let Some(at) = free.into_iter().max_by(|a, b| a.distance(near).total_cmp(&b.distance(near))) {
            taken.push((at, 7.0));
            out.push(Post { at, size: 1.7, tower: false });
        }
    }
    // (parmi trente endroits libres, chaque fois le plus loin des autres postes)
    let free = spots(lay, 30, 11.0, (115.0, 175.0), 383, &mut taken.clone());
    for _ in 2..count {
        let gap = |p: &Vec2| out.iter().map(|o| o.at.distance(*p)).fold(f32::INFINITY, f32::min);
        let Some(at) = free.iter().copied().max_by(|a, b| gap(a).total_cmp(&gap(b))).filter(|p| gap(p) > 20.0) else { break };
        taken.push((at, 11.0));
        out.push(Post { at, size: 2.4, tower: true });
    }
    out
}

#[derive(Component)]
pub(crate) struct Flak {
    turret: Entity,
    cradle: Entity,
    flash: Entity,
    size: f32,
    yaw: f32,
    lift: f32,
    /// Balles qui restent dans la rafale, puis attente
    rounds: i32,
    next: f32,
    /// Sans avion en vue, il balaie le ciel vers là
    sweep: Vec3,
    tracer: Handle<Mesh>,
    noise: Handle<AudioSource>,
}

#[derive(Component)]
pub(crate) struct FlakPart;

/// Affût (0), tourelle (1) et berceau des quatre tubes (2) ; avant : -Z
fn gun_part(kit: &mut Kit, part: i32) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let c = OLIVE;
    match part {
        0 => {
            kit.cube(s, [-1.0, 0.0, -1.0], [1.0, 0.35, 1.0], STEEL);
            for q in [0.0, FRAC_PI_2] {
                kit.cube(Spot::new(Vec3::ZERO, q + 0.78), [-2.4, 0.0, -0.17], [2.4, 0.2, 0.17], c * 0.7);
            }
            kit.cube(s, [-0.5, 0.35, -0.5], [0.5, 0.7, 0.5], STEEL * 0.8);
        }
        1 => {
            kit.cube(s, [-1.0, 0.7, -0.8], [1.0, 0.9, 1.5], c);
            for x in [-0.95, 0.75] {
                kit.cube(s, [x, 0.9, -0.35], [x + 0.2, 2.0, 0.35], c * 0.9);
            }
            // boucliers, siège du tireur et caisses de munitions
            for x in [-1.7, 0.95] {
                kit.cube(s, [x, 0.75, -1.0], [x + 0.75, 2.3, -0.88], c * 1.15);
                kit.cube(s, [x + 0.1, 0.75, -0.6], [x + 0.65, 1.35, 0.5], SOOT * 2.2);
            }
            kit.cube(s, [-0.35, 0.9, 0.95], [0.35, 1.15, 1.45], SOOT * 1.6);
            kit.cube(s, [-0.35, 1.15, 1.35], [0.35, 1.8, 1.47], SOOT * 1.6);
            kit.cube(s, [-1.02, 0.72, 1.1], [1.02, 0.84, 1.52], PALE * 1.4);
        }
        _ => {
            kit.cube(s, [-0.72, -0.35, -0.5], [0.72, 0.35, 0.9], STEEL);
            for (x, y) in [(-0.55, -0.22), (0.37, -0.22), (-0.55, 0.12), (0.37, 0.12)] {
                kit.cube(s, [x, y, -TUBE + 0.3], [x + 0.18, y + 0.18, -0.5], SOOT * 2.0);
                kit.cube(s, [x - 0.05, y - 0.05, -TUBE], [x + 0.23, y + 0.23, -TUBE + 0.45], SOOT * 1.3);
                kit.cube(s, [x - 0.03, y - 0.03, -1.4], [x + 0.21, y + 0.21, -0.5], c * 0.8);
            }
        }
    }
}

/// Anneau de sacs de sable, ouvert à l'arrière
fn nest(kit: &mut Kit, s: Spot, r: f32) {
    let n = (r * TAU / 0.72) as i32;
    for row in 0..4 {
        for k in 0..n {
            let a = (k as f32 + 0.5 * (row % 2) as f32) / n as f32 * TAU;
            if (a - PI).abs() < 0.32 {
                continue;
            }
            let t = Spot { at: s.p(a.sin() * r, row as f32 * 0.27 - 0.12, -a.cos() * r), rot: s.rot * Quat::from_rotation_y(-a) };
            kit.cube(t, [-0.35, 0.0, -0.24], [0.35, 0.28, 0.24], SACK * (0.72 + 0.42 * dice(k, row, 384)));
        }
    }
    // caisses d'obus
    for k in 0..3 {
        let t = s.moved(-r * 0.55 + 0.9 * k as f32, 0.0, r * 0.62);
        kit.cube(t, [-0.38, -0.1, -0.25], [0.38, 0.42, 0.25], OLIVE * (0.7 + 0.2 * k as f32));
    }
}

/// Tour de DCA en béton, avec son balcon
fn tower(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-6.0, -0.5, -6.0], [6.0, TOWER - 1.0, 6.0], CONCRETE * 0.62);
    kit.cube(s, [-7.6, TOWER - 4.5, -7.6], [7.6, TOWER - 3.4, 7.6], CONCRETE * 0.72);
    kit.cube(s, [-7.0, TOWER - 1.0, -7.0], [7.0, TOWER, 7.0], CONCRETE * 0.68);
    for side in 0..4 {
        let t = Spot { at: s.at, rot: s.rot * Quat::from_rotation_y(side as f32 * FRAC_PI_2) };
        // parapet crénelé, meurtrières, suie
        for k in 0..5 {
            let x = -7.0 + 2.95 * k as f32;
            kit.cube(t, [x, TOWER, -7.0], [x + 2.2, TOWER + 1.1, -6.5], CONCRETE * (0.58 + 0.25 * dice(k, side, 385)));
        }
        for k in 0..6 {
            let (x, y) = (-4.4 + 3.4 * (k % 3) as f32, 5.0 + 7.5 * (k / 3) as f32);
            kit.cube(t, [x, y, -6.06], [x + 1.7, y + 0.8, -5.9], SOOT);
            if dice(k, side, 386) > 0.5 {
                kit.cube(t, [x - 0.2, y + 0.8, -6.04], [x + 1.9, y + 3.2, -5.9], CONCRETE * 0.28);
            }
        }
    }
}

pub(super) fn spawn(w: &mut Maker, kit: &mut Kit, posts: &[Post], asset_server: &AssetServer) {
    let lay = w.lay.clone();
    let mats = w.mats.clone();
    let parts = [0, 1, 2].map(|p| model(w, |k| gun_part(k, p)));
    let small = |lo: Vec3, hi: Vec3, c: Vec3, w: &mut Maker| {
        let mut m = Shape::default();
        m.cube(lo, hi, c);
        w.meshes.add(m.mesh())
    };
    let tracer = small(Vec3::new(-0.07, -0.07, -1.5), Vec3::new(0.07, 0.07, 1.5), Vec3::new(1.0, 0.13, 0.008), w);
    let fire = small(Vec3::new(-0.42, -0.24, -TUBE - 0.9), Vec3::new(0.42, 0.24, -TUBE - 0.05), Vec3::new(1.0, 0.50, 0.06), w);
    let halo = {
        let mut m = Shape::default();
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::X, Vec3::Z), (Vec3::Y, Vec3::Z)] {
            m.halo(Vec3::NEG_Z * (TUBE + 0.6), u * 2.6, v * 2.6, Vec3::new(1.0, 0.42, 0.08), 0.85);
        }
        w.meshes.add(m.mesh())
    };
    let noise = asset_server.load("sounds/dca.ogg");
    for (k, p) in posts.iter().enumerate() {
        let k = k as i32;
        let base = Vec3::new(p.at.x, floor_at(&lay, p.at), p.at.y);
        let s = Spot::new(base, dice(k, 1, 387) * TAU);
        let mut top = base;
        if p.tower {
            tower(kit, s);
            top.y += TOWER;
        } else {
            nest(kit, s, 2.75 * p.size);
        }
        let hull = w.commands.spawn((Transform::from_translation(top).with_scale(Vec3::splat(p.size)), Visibility::default(), SceneryEntity, CircuitEntity)).id();
        let turret = w.commands.spawn((Transform::default(), Visibility::default(), FlakPart)).id();
        let cradle = w.commands.spawn((Transform::from_xyz(0.0, AXLE, 0.0), Visibility::default(), FlakPart)).id();
        let flash = w.commands.spawn((Mesh3d(fire.clone()), MeshMaterial3d(mats.bright.clone()), Transform::default(), Visibility::Hidden, bevy::pbr::NotShadowCaster, FlakPart)).id();
        w.commands.entity(hull).add_child(turret);
        w.commands.entity(turret).add_child(cradle);
        w.commands.entity(cradle).add_child(flash);
        let glow = w.commands.spawn((Mesh3d(halo.clone()), MeshMaterial3d(mats.glow.clone()), Transform::default(), bevy::pbr::NotShadowCaster)).id();
        w.commands.entity(flash).add_child(glow);
        for (meshes, owner) in parts.iter().zip([hull, turret, cradle]) {
            for m in meshes {
                let e = w.commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(mats.lit.clone()), Transform::default())).id();
                w.commands.entity(owner).add_child(e);
            }
        }
        let gun = Flak { turret, cradle, flash, size: p.size, yaw: dice(k, 2, 387) * TAU, lift: 0.7, rounds: ROUNDS, next: 1.0 + 1.3 * k as f32, sweep: Vec3::new(0.4, 0.8, 0.3), tracer: tracer.clone(), noise: noise.clone() };
        w.commands.entity(hull).insert(gun);
    }
    let far = posts.iter().map(|p| (p.at.as_ivec2(), away(&lay, p.at) as i32)).collect::<Vec<_>>();
    info!("DCA (place, puis mètres du circuit) : {far:?}");
}

/// Les canons suivent l'avion le plus proche et tirent par rafales
#[allow(clippy::type_complexity)]
pub(crate) fn flak(
    mut commands: Commands,
    time: Res<Time>,
    (arsenal, listener, settings): (Option<Res<Arsenal>>, Option<Res<Listener>>, Res<Settings>),
    mut guns: Query<(&mut Flak, &Transform), (Without<FlakPart>, Without<Jet>)>,
    mut parts: Query<(&mut Transform, &mut Visibility), (With<FlakPart>, Without<Jet>)>,
    jets: Query<(Entity, &Transform, &Visibility), With<Jet>>,
    mut last: Local<Vec<(Entity, Vec3, Vec3)>>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    let (Some(arms), Some(listener)) = (arsenal, listener) else { return };
    if dt <= 0.0 {
        return;
    }
    let seed = &mut *seed;
    // place et vitesse de chaque avion en vol
    let now: Vec<(Entity, Vec3, Vec3)> = jets
        .iter()
        .filter(|(_, t, v)| **v != Visibility::Hidden && t.translation.y > 12.0)
        .map(|(e, t, _)| {
            let v = last.iter().find(|l| l.0 == e).map_or(Vec3::ZERO, |l| (t.translation - l.1) / dt);
            (e, t.translation, if v.length() < 150.0 { v } else { Vec3::ZERO })
        })
        .collect();
    let rate = WAR_FLAK.get();
    for (mut g, tf) in &mut guns {
        let axle = tf.translation + Vec3::Y * AXLE * g.size;
        let foe = now.iter().min_by(|a, b| a.1.distance_squared(axle).total_cmp(&b.1.distance_squared(axle))).filter(|j| j.1.distance(axle) < 330.0);
        // (il vise là où l'avion sera)
        let to = foe.map_or(g.sweep * 210.0, |(_, p, v)| *p + *v * (p.distance(axle) / SPEED) - axle);
        let want = heading(to.xz());
        g.yaw = turn_to(g.yaw, want, 2.4 * dt);
        let lift = to.y.atan2(to.xz().length()).clamp(LOWEST, 1.35);
        g.lift += (lift - g.lift) * (3.5 * dt).min(1.0);
        if let Ok((mut t, _)) = parts.get_mut(g.turret) {
            t.rotation = Quat::from_rotation_y(g.yaw);
        }
        if let Ok((mut t, _)) = parts.get_mut(g.cradle) {
            t.rotation = Quat::from_rotation_x(g.lift);
            // recul, le temps de la rafale
            let kick = if g.rounds % 2 == 1 && g.next > 0.0 { 0.16 } else { 0.0 };
            t.translation = Vec3::new(0.0, AXLE, 0.0) + t.rotation * Vec3::Z * kick;
        }
        g.next -= dt;
        let firing = g.rounds > 0 && g.rounds < ROUNDS;
        if let Ok((_, mut v)) = parts.get_mut(g.flash) {
            v.set_if_neq(if firing && g.next > PACE * 0.45 { Visibility::Inherited } else { Visibility::Hidden });
        }
        // (une rafale commencée va jusqu'au bout)
        let ready = firing || (turn_to(g.yaw, want, 9.0) - g.yaw).abs() < 0.3;
        if g.next > 0.0 || rate <= 0.0 || !ready {
            continue;
        }
        if g.rounds == ROUNDS {
            let volume = 0.55 * settings.sfx_gain() * WAR_VOLUME.get() * listener.gain_at(tf.translation).sqrt();
            play_at(&mut commands, &g.noise, volume, 1.0);
        }
        g.rounds -= 1;
        g.next = PACE;
        let turn = Quat::from_rotation_y(g.yaw) * Quat::from_rotation_x(g.lift);
        let side = if g.rounds % 2 == 0 { 0.46 } else { -0.46 };
        let from = axle + turn * Vec3::new(side, 0.0, -TUBE) * g.size;
        let spread = (Vec3::new(rand01(seed), rand01(seed), rand01(seed)) - 0.5) * 0.085;
        let dir = (turn * Vec3::NEG_Z + spread).normalize_or(Vec3::Y);
        let left = (to.length() / SPEED * (0.88 + 0.28 * rand01(seed))).clamp(0.45, 1.8);
        let shot = Transform::from_translation(from).looking_to(dir, Vec3::Y).with_scale(Vec3::splat(g.size.max(1.5)));
        // (un obus sur quatre éclate en nuage noir)
        let burst = if g.rounds % 4 == 0 { 0.8 + 0.5 * rand01(seed) } else { 0.0 };
        commands.spawn((Mesh3d(g.tracer.clone()), MeshMaterial3d(arms.bright.clone()), shot, Tracer { vel: dir * SPEED, left, flare: false, burst }, bevy::pbr::NotShadowCaster, SceneryEntity, CircuitEntity));
        if g.rounds <= 0 {
            g.rounds = ROUNDS;
            g.next = (1.6 + 3.0 * rand01(seed)) / rate;
            let a = rand01(seed) * TAU;
            g.sweep = Vec3::new(a.cos() * 0.75, 0.66, a.sin() * 0.75);
        }
    }
    *last = now;
}

#[cfg(test)]
mod tests {
    use super::super::lagoon::from_track;
    use super::*;

    /// Un poste près du circuit, un à mi-distance, deux au loin
    #[test]
    fn la_dca_est_repartie() {
        let lay = TrackLayout::build(&CircuitData::base());
        let posts = places(&lay, 4, &mut Vec::new());
        let far: Vec<f32> = posts.iter().map(|p| away(&lay, p.at)).collect();
        assert_eq!(far.len(), 4, "{far:?}");
        assert!(far[0] < 20.0 && (50.0..75.0).contains(&far[1]) && far[2] > 110.0 && far[3] > 110.0, "{far:?}");
        assert!(posts[2].at.distance(posts[3].at) > 120.0);
        // (le nid de sacs de sable ne touche pas le muret)
        assert!(from_track(&lay, posts[0].at) > 5.5);
    }
}
