//! Le décor posé sur le sol des trois zones : touffes d'herbe de la zone
//! verte, « $ » peints sur le béton de la zone grise ; et les marques que
//! laissent les véhicules dans la terre (sillons des rampes du camion,
//! creux des voitures qui retombent violemment).

use crate::*;

/// Une touffe d'herbe : elle se couche quand une voiture roule dessus, puis
/// se redresse en oscillant un peu
#[derive(Component)]
pub(crate) struct GrassTuft {
    base_rot: Quat,
    size: f32,
    bend: Vec2,
    vel: Vec2,
}

/// Petit générateur pseudo-aléatoire (0..1), à graine fixe : le décor est
/// le même à chaque partie et sur toutes les machines
fn rnd(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) as f32 / (1u32 << 24) as f32
}

/// Une touffe : quelques brins fins qui partent du centre en s'écartant
/// (couleur plus sombre à la base)
fn tuft_mesh() -> Mesh {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nrm: Vec<[f32; 3]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    let blades = 7;
    for b in 0..blades {
        let ang = b as f32 / blades as f32 * TAU + (b as f32 * 1.7).sin() * 0.4;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let h = 0.22 + 0.12 * ((b as f32 * 2.3).sin() * 0.5 + 0.5);
        let lean = 0.08 + 0.06 * ((b as f32 * 3.1).cos() * 0.5 + 0.5);
        let base = dir * 0.03;
        let tip = dir * lean + Vec3::Y * h;
        for p in [base - side * 0.025, base + side * 0.025, tip] {
            pos.push(p.to_array());
            nrm.push(dir.lerp(Vec3::Y, 0.6).normalize().to_array());
        }
        col.push([0.05, 0.22, 0.04, 1.0]);
        col.push([0.05, 0.22, 0.04, 1.0]);
        col.push([0.35, 0.75, 0.18, 1.0]);
    }
    let n = pos.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32((0..n).collect()))
}

/// Un « $ » à plat : un S (deux demi-cercles) barré d'un trait vertical.
/// Repère : x vers la droite de la lettre, -z vers le haut de la lettre.
fn dollar_mesh(height: f32, stroke: f32) -> Mesh {
    let r = height / 4.0;
    let mut strokes: Vec<Vec<Vec2>> = Vec::new();
    // le S : boucle du haut (centre (0, r)), de la pointe en haut à droite
    // jusqu'au milieu en passant par la gauche...
    let mut s = Vec::new();
    for k in 0..=24 {
        let t = (25.0_f32 + k as f32 / 24.0 * 245.0).to_radians();
        s.push(Vec2::new(t.cos(), t.sin()) * r + Vec2::new(0.0, r));
    }
    // ... puis boucle du bas (centre (0, -r)), du milieu par la droite
    // jusqu'à la pointe en bas à gauche
    for k in 1..=24 {
        let t = (90.0_f32 - k as f32 / 24.0 * 245.0).to_radians();
        s.push(Vec2::new(t.cos(), t.sin()) * r + Vec2::new(0.0, -r));
    }
    strokes.push(s);
    // le trait vertical, qui dépasse en haut et en bas
    strokes.push(vec![Vec2::new(0.0, -height * 0.5 - r * 0.45), Vec2::new(0.0, height * 0.5 + r * 0.45)]);

    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let half = stroke * 0.5;
    for line in &strokes {
        for i in 0..line.len() {
            let prev = line[i.saturating_sub(1)];
            let next = line[(i + 1).min(line.len() - 1)];
            let d = (next - prev).normalize_or_zero();
            let n = Vec2::new(-d.y, d.x) * half;
            let p = line[i];
            let base = pos.len() as u32;
            for q in [p - n, p + n] {
                pos.push([q.x, 0.0, -q.y]);
            }
            if i > 0 {
                idx.extend_from_slice(&[base - 2, base, base - 1, base - 1, base, base + 1]);
            }
        }
    }
    let nrm = vec![[0.0, 1.0, 0.0]; pos.len()];
    // (les deux sens d'enroulement : visible quoi qu'il arrive)
    let back: Vec<u32> = idx.chunks(3).flat_map(|t| [t[0], t[2], t[1]]).collect();
    idx.extend(back);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_indices(Indices::U32(idx))
}

/// Pose le décor du circuit : touffes d'herbe (sol en terre + herbe) et
/// « $ » (béton des zones neutres)
pub(crate) fn spawn_decor(
    commands: &mut Commands,
    terrain: &Terrain,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    g: &Graphics,
) {
    let lay = terrain.layout.clone();
    // ── Touffes d'herbe éparses sur l'herbe (pas sur le chemin du camion) ──
    let tuft = meshes.add(g.static_mesh(tuft_mesh()));
    let grass_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let mut seed = 0x5eed_u32;
    // (autant de touffes au m² que sur la zone verte du circuit de base)
    let base_green_area = 0.25 * TAU * 40.0 * 20.0;
    let mut grass_area = 0.0;
    for k in 0..200 {
        let a = k as f32 / 200.0 * TAU;
        grass_area += lay.soil_mix(a, lay.mid_r)[0] / 200.0 * lay.length * lay.half_w * 2.0;
    }
    let wanted = ((GRASS_TUFTS.get() as f32) * grass_area / base_green_area).round() as usize;
    let wanted = if theme().no_green() { 0 } else { wanted.min(GRASS_TUFTS.get() * 6) };
    let mut placed = 0;
    let mut tries = 0;
    while placed < wanted && tries < wanted * 20 + 100 {
        tries += 1;
        let a = rnd(&mut seed) * TAU;
        let r = lay.inner_r() + 0.8 + rnd(&mut seed) * (lay.half_w * 2.0 - 1.6);
        let near_start = (wrap_pi_f(a - lay.start_u) * lay.mid_r).abs() < 1.0;
        if lay.soil_mix_xy(lay.point(a, r), a, r)[0] < 0.95 || lay.truck_off(lay.point(a, r)) < DIRT_PATH_HALF.get() + 0.6 || near_start {
            continue;
        }
        let p = lay.point(a, r);
        // (jamais à travers le sol d'une station, un tremplin ou un booster)
        if on_station(&lay, p) || on_tremplin(&lay, p) || on_boost_pad(&lay, p, 0.3) {
            continue;
        }
        let (x, z) = (p.x, p.y);
        let size = 0.7 + rnd(&mut seed) * 0.8;
        let base_rot = Quat::from_rotation_y(rnd(&mut seed) * TAU);
        commands.spawn((
            Mesh3d(tuft.clone()),
            MeshMaterial3d(grass_mat.clone()),
            Transform::from_xyz(x, terrain.height(x, z), z).with_rotation(base_rot).with_scale(Vec3::splat(size)),
            GrassTuft { base_rot, size, bend: Vec2::ZERO, vel: Vec2::ZERO },
            bevy::pbr::NotShadowCaster,
            FarCull(&VIEW_DIST_GRASS),
            CircuitEntity,
        ));
        placed += 1;
    }

    // ── « $ » verts peints sur l'asphalte des zones neutres, au milieu de
    // chaque voie (une fois à gauche, une fois à droite de la ligne du
    // milieu), tous les `DOLLAR_SPACING` mètres (lisibles en arrivant) ──
    let dollar = meshes.add(g.static_mesh(dollar_mesh(2.4, 0.3)));
    let paint = materials.add(StandardMaterial {
        base_color: DOLLAR_COLOR.col(),
        emissive: LinearRgba::rgb(0.02, 0.15, 0.04),
        perceptual_roughness: 0.6,
        ..default()
    });
    let r = lay.mid_r;
    let step = DOLLAR_SPACING.get() / r;
    let count = (TAU / step) as usize;
    let lane = (lay.half_w - ROAD_SIDE_INSET.get()).max(1.0) * 0.5;
    for k in 0..count {
        let a = (k as f32 + 0.5) * step;
        let r = r + if k % 2 == 0 { -lane } else { lane };
        // (pas sur les bosses ni les creux, ni là où la piste est gommée)
        if lay.zone_xy(lay.point(a, r), a) != Zone::Neutral || lay.soil_mix_xy(lay.point(a, r), a, r)[1] < 0.97 || lay.base_height(a, r).abs() > 0.05 || !lay.drivable(lay.point(a, r)) || on_station(&lay, lay.point(a, r)) || on_tremplin(&lay, lay.point(a, r)) || on_boost_pad(&lay, lay.point(a, r), 0.3) {
            continue;
        }
        let p = lay.point(a, r);
        let (x, z) = (p.x, p.y);
        let d = lay.frame(a).1;
        let travel = Vec3::new(d.x, 0.0, d.y); // sens de la course
        commands.spawn((
            Mesh3d(dollar.clone()),
            MeshMaterial3d(paint.clone()),
            Transform::from_xyz(x, terrain.height(x, z) + 0.025, z).looking_to(travel, Vec3::Y),
            bevy::pbr::NotShadowCaster,
            CircuitEntity,
        ));
    }
}

/// Les touffes se couchent sous les voitures (écartées du centre de la
/// voiture), puis se redressent ; elles suivent le sol (ornières) et
/// s'aplatissent là où il est labouré
pub(crate) fn animate_grass(
    time: Res<Time>,
    ground: Res<Ground>,
    cars: Query<&Transform, (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<GrassTuft>)>,
    mut tufts: Query<(&mut GrassTuft, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    // seules les voitures au-dessus de la zone verte comptent
    let near: Vec<Vec3> = cars
        .iter()
        .map(|t| t.translation)
        .filter(|p| {
            let (a, r) = track_uv(p.xz());
            zone_mix(a, r)[0] > 0.02
        })
        .collect();
    for (mut g, mut tf) in &mut tufts {
        let p = tf.translation;
        let mut target = Vec2::ZERO;
        for c in &near {
            let d = Vec2::new(p.x - c.x, p.z - c.z);
            let dist = d.length();
            if dist < GRASS_PUSH_RADIUS.get() && c.y - p.y < 1.6 {
                let k = 1.0 - dist / GRASS_PUSH_RADIUS.get();
                target += d.normalize_or(Vec2::X) * k * 1.3;
            }
        }
        let target = target.clamp_length_max(1.3);
        if target == Vec2::ZERO && g.bend.length_squared() < 1e-5 && g.vel.length_squared() < 1e-5 {
            continue; // immobile
        }
        // ressort amorti (un peu souple : elle oscille en se redressant)
        let acc = (target - g.bend) * 70.0 - g.vel * 7.0;
        g.vel += acc * dt;
        let v = g.vel;
        g.bend += v * dt;
        let angle = g.bend.length().min(1.35);
        let tilt = if angle > 1e-4 {
            let d = g.bend / g.bend.length();
            Quat::from_axis_angle(Vec3::new(d.y, 0.0, -d.x), angle)
        } else {
            Quat::IDENTITY
        };
        tf.rotation = tilt * g.base_rot;
        tf.translation.y = ground.terrain.height(p.x, p.z);
        let crushed = 1.0 - 0.75 * ground.terrain.wear_at(p.x, p.z);
        tf.scale = Vec3::splat(g.size * crushed);
    }
}

/// Voiture projetée violemment au sol (retombée de saut, tonneau) : elle
/// marque le terrain d'un creux d'autant plus gros que le choc est fort
/// (rien sur le béton, beaucoup dans la boue)
pub(crate) fn slam_marks(mut impacts: EventReader<VehicleImpact>, mut ground: ResMut<Ground>) {
    for hit in impacts.read() {
        if !matches!(hit.kind, ImpactKind::Ground | ImpactKind::Landing) || hit.speed < SLAM_MARK_SPEED.get() {
            continue;
        }
        let p = hit.position;
        // seulement contre le sol de la piste (pas sur le camion)
        if ground_height_at(&ground, p.x, p.z) > ground.terrain.height(p.x, p.z) + 0.05 {
            continue;
        }
        let v = hit.speed - SLAM_MARK_SPEED.get();
        let radius = (0.8 + v * 0.06).min(1.7);
        let depth = (0.04 + v * 0.012).min(0.25);
        ground.terrain.dig(p.x, p.z, radius, depth, 0.3, 0.9, 0.05);
    }
}

/// Les bouts des rampes du camion traînent par terre : ils creusent deux
/// sillons (bien visibles dans la boue de la zone rouge, rien sur le béton)
pub(crate) fn ramp_grooves(mut ground: ResMut<Ground>, mut last: Local<[Option<Vec2>; 2]>) {
    let Some(obs) = ground.obstacles.first() else { return };
    // les deux premiers morceaux du camion sont ses rampes (voir `build_truck_obstacle`)
    let tips: Vec<(Vec2, f32)> = obs
        .segments
        .iter()
        .take(2)
        .map(|s| {
            let u = s.u_start;
            let v = (s.v_min + s.v_max) * 0.5;
            let p = obs.anchor + obs.forward() * u + obs.right() * v;
            (p, obs.base_y + obs.slope * u + s.h_start)
        })
        .collect();
    for (k, (p, y)) in tips.into_iter().enumerate() {
        let touching = y - ground.terrain.height(p.x, p.y) < 0.2;
        let prev = last[k].replace(p);
        if !touching {
            continue;
        }
        let Some(q) = prev else { continue };
        let dist = p.distance(q);
        if dist < 1e-3 || dist > 3.0 {
            continue;
        }
        ground.terrain.dig(p.x, p.y, ramp_strip_w() * 0.45, dist * RAMP_GROOVE_PER_METER.get(), 0.14, dist * 1.2, 0.0);
    }
}
