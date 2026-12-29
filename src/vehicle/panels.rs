//! Capot, portes et coffre montés sur charnières : leur liberté de mouvement est
//! proportionnelle aux dégâts de la voiture. Neuve (100 PV), ils restent
//! fermés ; plus elle est abîmée, plus ils se décollent, restent entrouverts,
//! se tordent et battent au gré des accélérations, des bosses et de la
//! vitesse — sans jamais quitter leur charnière (c'est un choc dans leur
//! direction, sous `CAR_PANELS_HP`, qui les arrache : voir
//! `local_damage_rules`). Leur tôle se froisse aussi au fil des dégâts
//! (`crumple_panels`). Tout redevient neuf à la réapparition.

use crate::*;

/// Une pièce sur charnière (repère de la voiture)
#[derive(Component)]
pub(crate) struct PanelHinge {
    /// Point de la charnière
    pivot: Vec3,
    /// Axe de la charnière (angle positif = la pièce s'ouvre)
    axis: Vec3,
    /// Centre de la pièce fermée
    center: Vec3,
    /// Sens dans lequel le centre de la pièce part quand elle s'ouvre
    open_dir: Vec3,
    /// Axe de torsion (pièce tordue), et son sens
    twist_axis: Vec3,
    twist_sign: f32,
    /// Ouverture maximale (butée de la charnière) et entrebâillement maximal
    /// d'une pièce très abîmée au repos (radians)
    max_open: f32,
    rest_max: f32,
    /// Le vent soulève un capot entrouvert, referme une portière
    wind_sign: f32,
    /// Dégâts dus aux coups reçus directement par la pièce (0..1)
    pub(crate) knock: f32,
    angle: f32,
    vel: f32,
    last_car_vel: Option<Vec3>,
    phase: f32,
    /// Tôle froissée : face extérieure (repère de la voiture), demi-tailles,
    /// nombre de plis déjà faits, et graine du hasard
    out: Vec3,
    half: Vec3,
    pub(crate) crumples: u32,
    seed: u32,
}

impl PanelHinge {
    /// Charnière du capot (bord arrière, axe transversal), du coffre (bord
    /// avant) ou d'une porte (bord avant, axe vertical), d'après le centre et les demi-tailles de la pièce
    pub(crate) fn for_part(kind: PartKind, center: Vec3, half: Vec3) -> Option<Self> {
        let base = |pivot: Vec3, axis: Vec3, open_dir: Vec3, twist_sign: f32, max_open: f32, rest_max: f32, wind_sign: f32, phase: f32| PanelHinge {
            out: open_dir,
            half,
            crumples: 0,
            seed: 0x9E37_79B9 ^ (phase * 1000.0) as u32,
            pivot,
            axis,
            center,
            open_dir,
            twist_axis: Vec3::Z,
            twist_sign,
            max_open,
            rest_max,
            wind_sign,
            knock: 0.0,
            angle: 0.0,
            vel: 0.0,
            last_car_vel: None,
            phase,
        };
        match kind {
            PartKind::Capot => Some(base(
                Vec3::new(center.x, center.y + half.y, center.z + half.z),
                Vec3::X,
                Vec3::Y,
                1.0,
                1.0,
                PANEL_REST_OPEN.get() * 0.75,
                1.0,
                0.0,
            )),
            PartKind::Coffre => Some(base(
                Vec3::new(center.x, center.y + half.y, center.z - half.z),
                Vec3::NEG_X,
                // (un portillon debout, comme celui de la Deuche, part en arrière)
                if half.y > half.z { Vec3::Z } else { Vec3::Y },
                -1.0,
                1.0,
                PANEL_REST_OPEN.get() * 0.9,
                -0.5,
                5.6,
            )),
            PartKind::PorteGauche => Some(base(
                Vec3::new(center.x - half.x, center.y, center.z - half.z),
                Vec3::NEG_Y,
                Vec3::NEG_X,
                -1.0,
                1.2,
                PANEL_REST_OPEN.get(),
                -1.0,
                1.7,
            )),
            PartKind::PorteDroite => Some(base(
                Vec3::new(center.x + half.x, center.y, center.z - half.z),
                Vec3::Y,
                Vec3::X,
                1.0,
                1.2,
                PANEL_REST_OPEN.get(),
                -1.0,
                3.1,
            )),
            // le pot : accroché devant, il pend un peu quand elle est abîmée
            PartKind::Echappement => Some(base(
                Vec3::new(center.x, center.y, center.z - half.z),
                Vec3::X,
                Vec3::NEG_Y,
                -1.0,
                0.22,
                PANEL_REST_OPEN.get() * 0.4,
                -1.0,
                4.3,
            )),
            _ => None,
        }
    }
}

pub(crate) fn animate_panels(
    time: Res<Time>,
    mut impacts: EventReader<VehicleImpact>,
    mut rockets: EventReader<RocketHit>,
    cars: Query<(&Transform, &VehicleBody, &Health), Without<PanelHinge>>,
    mut panels: Query<(&mut PanelHinge, &mut Transform, &Parent, &GlobalTransform), Without<RegenPart>>,
) {
    let dt = time.delta_secs().min(0.05);
    // Coups directs : la pièce touchée s'abîme davantage et sursaute
    for hit in impacts.read() {
        if hit.kind == ImpactKind::Ground || hit.speed < SMALL_IMPACT_SPEED.get() * 0.8 {
            continue;
        }
        for (mut h, _, parent, gt) in &mut panels {
            if parent.get() != hit.entity || gt.translation().distance(hit.position) > PANEL_HIT_RADIUS.get() {
                continue;
            }
            let strength = (hit.speed / BIG_IMPACT_SPEED.get()).min(1.5);
            h.knock = (h.knock + strength * PANEL_KNOCK_PER_HIT.get()).min(1.0);
            h.vel += strength * 6.0;
        }
    }
    // roquette : les pièces du côté de l'explosion prennent cher
    for r in rockets.read() {
        for (mut h, _, parent, gt) in &mut panels {
            if parent.get() == r.entity && gt.translation().distance(r.blast) < BLAST_RADIUS.get() + 1.0 {
                h.knock = (h.knock + PANEL_KNOCK_PER_HIT.get() * 1.5).min(1.0);
                h.vel += 9.0;
            }
        }
    }
    if dt <= 0.0 {
        return; // partie en pause
    }
    let t = time.elapsed_secs();
    for (mut h, mut tf, parent, _) in &mut panels {
        // (voitures des autres joueurs : on ne connaît pas leurs PV, pièces fermées)
        let Ok((car_tf, body, health)) = cars.get(parent.get()) else { continue };
        if health.hp >= MAX_HP.get() {
            h.knock = 0.0; // voiture remise à neuf
        } else if health.healing {
            h.knock = (h.knock - dt * 0.2).max(0.0);
        }
        // Liberté de mouvement proportionnelle aux dégâts de la voiture :
        // 0 à 100 PV (la pièce ne bouge pas), 1 quand il n'en reste plus
        let f = ((MAX_HP.get() - health.hp) as f32 / MAX_HP.get() as f32).clamp(0.0, 1.0);
        let limit = h.max_open * f;

        // Ce que la pièce ressent : l'inverse de l'accélération de la voiture
        // (une voiture qui freine, tourne, rebondit secoue ses pièces)
        let accel = match h.last_car_vel {
            Some(v) => ((body.vel - v) / dt).clamp_length_max(80.0),
            None => Vec3::ZERO,
        };
        h.last_car_vel = Some(body.vel);
        let felt = car_tf.rotation.inverse() * -accel;
        let speed = body.speed.abs();
        let mut force = felt.dot(h.open_dir) * 0.9;
        // ça vibre et ça bat avec la vitesse
        force += (t * 13.0 + h.phase).sin() * speed * 0.12 + (t * 7.3 + h.phase * 2.0).sin() * speed * 0.08;
        // le vent dans une pièce entrouverte
        force += h.wind_sign * speed * speed * 0.004 * (h.angle + 0.05);

        // Ressort de la charnière : ferme et amorti sur une voiture en bon
        // état, mou et peu amorti sur une épave
        let rest = f.powf(1.5) * h.rest_max;
        let k = 260.0 + (14.0 - 260.0) * f;
        let c = 30.0 + (3.0 - 30.0) * f;
        let acc = k * (rest - h.angle) - c * h.vel + force * f;
        h.vel += acc * dt;
        h.angle += h.vel * dt;
        // butées : la caisse (fermée) et le jeu de la charnière, qui grandit
        // avec les dégâts
        if h.angle < 0.0 {
            h.angle = 0.0;
            if h.vel < 0.0 {
                h.vel = -h.vel * 0.35;
            }
        } else if h.angle > limit {
            h.angle = limit;
            if h.vel > 0.0 {
                h.vel = -h.vel * 0.3;
            }
        }
        // tordue selon les dégâts de la voiture et les coups qu'elle a pris
        let twist = PANEL_TWIST.get() * (f + h.knock * 0.3).min(1.0);
        // position : rotation autour de la charnière, et un peu de torsion
        let r = Quat::from_axis_angle(h.axis, h.angle) * Quat::from_axis_angle(h.twist_axis, h.twist_sign * twist);
        tf.translation = h.pivot + r * (h.center - h.pivot);
        tf.rotation = r;
    }
}

/// Tôle froissée : à mesure que la voiture s'abîme (et que la pièce prend des
/// coups directs), le capot, les portes et le coffre se couvrent de plis et de bosses,
/// creusés ou bombés, de plus en plus profonds. Les soins les résorbent
/// (`relax_dents_while_healing`) ; une voiture neuve repart à zéro.
pub(crate) fn crumple_panels(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cars: Query<&Health, With<DrivenCar>>,
    mut panels: Query<(Entity, &mut PanelHinge, &Parent), Without<RegenPart>>,
    children: Query<&Children>,
    mut mesh_q: Query<(&mut Mesh3d, Option<&DentOriginal>, Option<&MeshMaterial3d<StandardMaterial>>)>,
) {
    for (part, mut h, parent) in &mut panels {
        // (le pot, un tuyau épais, ne se froisse pas)
        if h.out == Vec3::NEG_Y {
            continue;
        }
        let Ok(health) = cars.get(parent.get()) else { continue };
        let f = ((MAX_HP.get() - health.hp) as f32 / MAX_HP.get() as f32).clamp(0.0, 1.0);
        let level = (f + h.knock * 0.35).min(1.0);
        let target = (level / PANEL_CRUMPLE_STEP.get()).floor() as u32;
        if target < h.crumples {
            // la tôle se redresse pendant les soins : on pourra la refroisser
            if health.healing || health.hp >= MAX_HP.get() {
                h.crumples = target;
            }
            continue;
        }
        if target == h.crumples || health.immune > 0.0 {
            continue;
        }
        // les maillages de la pièce (le modèle est chargé de façon asynchrone)
        let mut done = false;
        let mesh_entities: Vec<Entity> = children.iter_descendants(part).collect();
        // Les plis à faire, tirés au hasard sur la face extérieure (repère de
        // la voiture = repère du maillage, la scène est décalée de -centre)
        let mut folds = Vec::new();
        for n in h.crumples..target {
            let r = |s: &mut u32| {
                *s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (*s >> 8) as f32 / (1u32 << 24) as f32
            };
            let mut seed = h.seed.wrapping_add(n.wrapping_mul(7919));
            let out = h.out;
            // deux axes dans le plan de la pièce
            let (ua, va) = if out.y.abs() > 0.5 { (Vec3::X, Vec3::Z) } else if out.z.abs() > 0.5 { (Vec3::X, Vec3::Y) } else { (Vec3::Z, Vec3::Y) };
            let (hu, hv) = (h.half.dot(ua).abs(), h.half.dot(va).abs());
            let face = h.center + out * h.half.dot(out).abs();
            let a = face + ua * (r(&mut seed) * 2.0 - 1.0) * hu * 0.85 + va * (r(&mut seed) * 2.0 - 1.0) * hv * 0.85;
            // creusé le plus souvent, parfois bombé
            let inward = r(&mut seed) < 0.7;
            let dir = if inward { -out } else { out * 0.6 };
            let depth = PANEL_CRUMPLE_DEPTH.get() * (0.7 + 0.6 * r(&mut seed)) * (0.7 + 0.8 * level);
            let (b, radius) = if r(&mut seed) < 0.45 {
                // un pli : un sillon de travers sur la pièce
                let ang = r(&mut seed) * std::f32::consts::TAU;
                let len = 0.35 + 0.5 * r(&mut seed);
                (a + (ua * ang.cos() + va * ang.sin()) * len, 0.13 + 0.08 * r(&mut seed))
            } else {
                // une bosse ronde
                (a, 0.2 + 0.18 * r(&mut seed))
            };
            folds.push((a, b, dir, depth, radius));
        }
        for e in mesh_entities {
            let Ok((mut mesh3d, original, mat)) = mesh_q.get_mut(e) else { continue };
            let Some((handle, orig)) = own_mesh_copy(&mut commands, &mut meshes, &mut materials, e, &mut mesh3d, original, mat) else {
                continue;
            };
            let Some(mesh) = meshes.get_mut(&handle) else { continue };
            for &(a, b, dir, depth, radius) in &folds {
                crease_mesh(mesh, &orig, a, b, dir, depth, radius, 0.18, true);
            }
            done = true;
        }
        if done {
            h.crumples = target;
        }
    }
}
