//! Bouclier (bulle d'hexagones bleue, qui éclate à la fin) et onde de choc
//! (anneau de fumée blanche des coups de booster carrosserie contre
//! carrosserie).

use crate::*;

// ───────────── Maillages ─────────────

/// Sphère d'hexagones (et 12 pentagones) de rayon 1, façon ballon de foot :
/// l'inverse d'une icosphère. Chaque case a un centre presque transparent et
/// un bord bien marqué (alpha dans la couleur des sommets).
fn hex_sphere_mesh() -> Mesh {
    // icosaèdre
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut verts: Vec<Vec3> = [
        (-1.0, t, 0.0), (1.0, t, 0.0), (-1.0, -t, 0.0), (1.0, -t, 0.0),
        (0.0, -1.0, t), (0.0, 1.0, t), (0.0, -1.0, -t), (0.0, 1.0, -t),
        (t, 0.0, -1.0), (t, 0.0, 1.0), (-t, 0.0, -1.0), (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut faces: Vec<[usize; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    // deux subdivisions : 162 sommets, donc 162 cases (150 hexagones)
    for _ in 0..2 {
        let mut cache: HashMap<(usize, usize), usize> = HashMap::new();
        let mut mid = |a: usize, b: usize, verts: &mut Vec<Vec3>| -> usize {
            let key = (a.min(b), a.max(b));
            *cache.entry(key).or_insert_with(|| {
                verts.push(((verts[a] + verts[b]) * 0.5).normalize());
                verts.len() - 1
            })
        };
        let mut next = Vec::new();
        for [a, b, c] in faces {
            let ab = mid(a, b, &mut verts);
            let bc = mid(b, c, &mut verts);
            let ca = mid(c, a, &mut verts);
            next.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        faces = next;
    }
    let centroid = |f: &[usize; 3]| ((verts[f[0]] + verts[f[1]] + verts[f[2]]) / 3.0).normalize();
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); verts.len()];
    for (i, f) in faces.iter().enumerate() {
        for &v in f {
            around[v].push(i);
        }
    }
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for (v, fs) in around.iter().enumerate() {
        let c = verts[v];
        // coins de la case : centres des triangles autour du sommet, dans l'ordre
        let (u, w) = c.any_orthonormal_pair();
        let mut corners: Vec<Vec3> = fs.iter().map(|f| centroid(&faces[*f])).collect();
        corners.sort_by(|a, b| {
            let aa = (*a - c).dot(w).atan2((*a - c).dot(u));
            let bb = (*b - c).dot(w).atan2((*b - c).dot(u));
            aa.total_cmp(&bb)
        });
        let n = corners.len();
        let base = positions.len() as u32;
        // centre, coins intérieurs (fond pâle), coins extérieurs (bord marqué)
        positions.push(c.to_array());
        normals.push(c.to_array());
        colors.push([1.0, 1.0, 1.0, 0.12]);
        for k in &corners {
            let inner = c.lerp(*k, 0.8).normalize();
            positions.push(inner.to_array());
            normals.push(inner.to_array());
            colors.push([1.0, 1.0, 1.0, 0.3]);
        }
        for k in &corners {
            positions.push(k.to_array());
            normals.push(k.to_array());
            colors.push([1.0, 1.0, 1.0, 1.0]);
        }
        for i in 0..n as u32 {
            let j = (i + 1) % n as u32;
            let (ii, ij) = (base + 1 + i, base + 1 + j);
            let (oi, oj) = (base + 1 + n as u32 + i, base + 1 + n as u32 + j);
            indices.extend_from_slice(&[base, ii, ij]);
            indices.extend_from_slice(&[ii, oi, oj, ii, oj, ij]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Anneau de fumée (tore de grand rayon 1, axe y), irrégulier : l'opacité
/// varie le long de l'anneau et sur ses bords pour faire « fumée »
fn smoke_ring_mesh() -> Mesh {
    const SEG: usize = 48;
    const SIDES: usize = 12;
    let minor = 0.3;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for i in 0..=SEG {
        let a = i as f32 / SEG as f32 * TAU;
        let (sa, ca) = a.sin_cos();
        // épaisseur et densité qui ondulent le long de l'anneau
        let wob = 1.0 + 0.25 * (a * 5.0).sin() + 0.15 * (a * 11.0 + 1.3).sin();
        let dens = 0.75 + 0.25 * (a * 7.0 + 0.7).sin();
        for j in 0..=SIDES {
            let b = j as f32 / SIDES as f32 * TAU;
            let (sb, cb) = b.sin_cos();
            let r = 1.0 + minor * wob * cb;
            let p = Vec3::new(ca * r, minor * wob * sb, sa * r);
            let n = Vec3::new(ca * cb, sb, sa * cb);
            positions.push(p.to_array());
            normals.push(n.to_array());
            // bords plus transparents (vu de profil, le boudin s'estompe)
            let edge = 0.45 + 0.55 * cb.abs().max(sb.abs() * 0.6);
            colors.push([1.0, 1.0, 1.0, (dens * edge).min(1.0)]);
        }
    }
    let row = (SIDES + 1) as u32;
    for i in 0..SEG as u32 {
        for j in 0..SIDES as u32 {
            let a = i * row + j;
            let b = a + row;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

#[derive(Resource)]
pub(crate) struct ShieldAssets {
    sphere: Handle<Mesh>,
    ring: Handle<Mesh>,
    droplet: Handle<Mesh>,
}

pub(crate) fn setup_shield_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(ShieldAssets {
        sphere: meshes.add(hex_sphere_mesh()),
        ring: meshes.add(smoke_ring_mesh()),
        droplet: meshes.add(Sphere::new(0.07).mesh().ico(1).unwrap()),
    });
}

fn glow_material(materials: &mut Assets<StandardMaterial>, color: Color, alpha: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color.with_alpha(alpha),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    })
}

// ───────────── Bouclier ─────────────

/// La bulle d'une voiture (suit la voiture sans tourner avec elle)
#[derive(Component)]
pub(crate) struct ShieldBubble {
    car: Entity,
    radius: f32,
    center_y: f32,
    spin: f32,
    age: f32,
}

/// La bulle qui éclate
#[derive(Component)]
pub(crate) struct ShieldPop {
    radius: f32,
    age: f32,
}

/// Gouttelettes projetées quand la bulle éclate
#[derive(Component)]
pub(crate) struct ShieldDroplet {
    vel: Vec3,
    age: f32,
    life: f32,
}

/// Rayon et hauteur du centre d'une bulle qui englobe toute la voiture
fn bubble_size(model: u8) -> (f32, f32) {
    let d = car_dims(model);
    let (half_w, _, _, front, rear) = d.body;
    let top = d.roof.1.max(d.body.2);
    let hx = half_w.max(d.wheels.iter().map(|w| w.0.abs()).fold(0.0, f32::max) + 0.2);
    let hy = top / 2.0;
    let hz = (rear - front) / 2.0;
    (((hx * hx + hy * hy + hz * hz).sqrt() + SHIELD_MARGIN.get()) * SHIELD_SIZE.get(), hy)
}

/// Une bulle pour chaque voiture sous bouclier (la nôtre, les PNJ, et les
/// autres joueurs d'après le réseau) ; elle éclate quand le bouclier s'arrête
#[allow(clippy::too_many_arguments)]
pub(crate) fn shield_bubbles(
    mut commands: Commands,
    assets: Res<ShieldAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    time: Res<Time>,
    cars: Query<(Entity, &Transform, Option<&Health>, Option<&CarModel>, Option<&RemoteMotion>, Option<&RemoteCar>), Or<(With<DrivenCar>, With<RemoteCar>)>>,
    mut bubbles: Query<(Entity, &mut ShieldBubble, &mut Transform, &MeshMaterial3d<StandardMaterial>), (Without<DrivenCar>, Without<RemoteCar>)>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs();
    let color = SHIELD_COLOR.col();
    let opacity = SHIELD_OPACITY.get();
    // (voiture -> temps de bouclier restant ; un autre joueur : inconnu)
    let mut active: HashMap<Entity, (Vec3, f32, f32, f32)> = HashMap::new();
    for (e, tf, health, model, motion, remote) in &cars {
        let (on, left) = match (health, motion) {
            (Some(h), _) => (h.shield > 0.0 && !h.dead, h.shield),
            (None, Some(m)) => (m.shielded, f32::INFINITY),
            _ => (false, 0.0),
        };
        if on {
            let m = model.map(|m| m.0).or(remote.map(|r| r.model)).unwrap_or(0);
            let (radius, cy) = bubble_size(m);
            active.insert(e, (tf.translation, left, radius, cy));
        }
    }
    let mut has: HashSet<Entity> = HashSet::new();
    for (be, mut b, mut btf, mat) in &mut bubbles {
        match active.get(&b.car) {
            Some(&(pos, left, radius, cy)) => {
                has.insert(b.car);
                b.age += dt;
                b.spin += SHIELD_SPIN.get() * dt;
                b.radius = radius;
                b.center_y = cy;
                btf.translation = pos + Vec3::Y * cy;
                btf.rotation = Quat::from_rotation_y(b.spin);
                // apparition rapide, léger battement, puis clignotement de fin
                let grow = (b.age / 0.15).min(1.0);
                btf.scale = Vec3::splat(radius * (0.6 + 0.4 * grow) * (1.0 + 0.012 * (b.age * 9.0).sin()));
                let mut a = opacity * (0.9 + 0.1 * (b.age * 4.0).sin());
                if left < SHIELD_WARN_TIME.get() && ((left * 8.0).fract() < 0.35) {
                    a *= 0.25;
                }
                if let Some(m) = materials.get_mut(&mat.0) {
                    m.base_color = color.with_alpha(a);
                }
            }
            None => {
                // le bouclier s'arrête : la bulle éclate
                let pos = btf.translation;
                commands.entity(be).despawn_recursive();
                commands.spawn((
                    Mesh3d(assets.sphere.clone()),
                    MeshMaterial3d(glow_material(&mut materials, color, opacity)),
                    Transform::from_translation(pos).with_rotation(btf.rotation).with_scale(Vec3::splat(b.radius)),
                    ShieldPop { radius: b.radius, age: 0.0 },
                ));
                let drop_mat = glow_material(&mut materials, color.lighter(0.25), 0.9);
                for _ in 0..28 {
                    let dir = Vec3::new(rand01(&mut seed) - 0.5, rand01(&mut seed) - 0.3, rand01(&mut seed) - 0.5).normalize_or_zero();
                    commands.spawn((
                        Mesh3d(assets.droplet.clone()),
                        MeshMaterial3d(drop_mat.clone()),
                        Transform::from_translation(pos + dir * b.radius),
                        ShieldDroplet { vel: dir * (3.0 + rand01(&mut seed) * 3.0), age: 0.0, life: 0.35 + rand01(&mut seed) * 0.25 },
                    ));
                }
            }
        }
    }
    for (car, (pos, _, radius, cy)) in active {
        if has.contains(&car) {
            continue;
        }
        commands.spawn((
            Mesh3d(assets.sphere.clone()),
            MeshMaterial3d(glow_material(&mut materials, color, opacity)),
            Transform::from_translation(pos + Vec3::Y * cy).with_scale(Vec3::splat(radius * 0.6)),
            ShieldBubble { car, radius, center_y: cy, spin: 0.0, age: 0.0 },
            bevy::pbr::NotShadowCaster,
        ));
    }
}

/// La bulle qui éclate gonfle d'un coup et s'efface ; les gouttelettes volent
pub(crate) fn animate_shield_pops(
    mut commands: Commands,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pops: Query<(Entity, &mut ShieldPop, &mut Transform, &MeshMaterial3d<StandardMaterial>), Without<ShieldDroplet>>,
    mut drops: Query<(Entity, &mut ShieldDroplet, &mut Transform, &MeshMaterial3d<StandardMaterial>), Without<ShieldPop>>,
) {
    let dt = time.delta_secs();
    let life = SHIELD_POP_TIME.get().max(0.01);
    for (e, mut p, mut tf, mat) in &mut pops {
        p.age += dt;
        let k = p.age / life;
        if k >= 1.0 {
            commands.entity(e).despawn_recursive();
            continue;
        }
        // gonfle vite (ease-out) puis disparaît
        tf.scale = Vec3::splat(p.radius * (1.0 + 0.35 * (1.0 - (1.0 - k).powi(3))));
        if let Some(m) = materials.get_mut(&mat.0) {
            m.base_color.set_alpha(SHIELD_OPACITY.get() * (1.0 - k).powi(2));
        }
    }
    for (e, mut d, mut tf, mat) in &mut drops {
        d.age += dt;
        if d.age >= d.life {
            commands.entity(e).despawn_recursive();
            continue;
        }
        d.vel.y -= 9.0 * dt;
        tf.translation += d.vel * dt;
        tf.scale = Vec3::splat(1.0 - d.age / d.life * 0.6);
        if let Some(m) = materials.get_mut(&mat.0) {
            m.base_color.set_alpha(0.9 * (1.0 - d.age / d.life));
        }
    }
}

// ───────────── Onde de choc ─────────────

/// Demande d'onde de choc (coup de booster), créée par la conduite
#[derive(Component)]
pub(crate) struct ShockwaveRequest {
    pub(crate) pos: Vec3,
    /// Direction du coup (l'anneau s'ouvre face à elle)
    pub(crate) axis: Vec3,
}

#[derive(Component)]
pub(crate) struct Shockwave {
    age: f32,
    life: f32,
}

pub(crate) fn spawn_shockwaves(
    mut commands: Commands,
    assets: Res<ShieldAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    requests: Query<(Entity, &ShockwaveRequest)>,
    graphics: Res<Graphics>,
) {
    if graphics.smoke == SmokeSystem::Volumes {
        return; // (de la vraie fumée : `ram_clouds`)
    }
    for (e, r) in &requests {
        commands.entity(e).despawn();
        let axis = r.axis.normalize_or(Vec3::X);
        commands.spawn((
            Mesh3d(assets.ring.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::WHITE.with_alpha(SHOCKWAVE_OPACITY.get()),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                double_sided: true,
                cull_mode: None,
                // (un peu de lumière propre : la fumée reste blanche à l'ombre)
                emissive: LinearRgba::rgb(0.35, 0.35, 0.35),
                ..default()
            })),
            // tore d'axe y tourné sur la direction du coup
            Transform::from_translation(r.pos).with_rotation(Quat::from_rotation_arc(Vec3::Y, axis)).with_scale(Vec3::splat(0.05)),
            Shockwave { age: 0.0, life: SHOCKWAVE_DURATION.get().clamp(0.5, 1.0) },
            bevy::pbr::NotShadowCaster,
        ));
    }
}

/// L'anneau part tout petit, grandit très vite puis ralentit (ease-out), et
/// s'efface ; le boudin s'épaissit un peu en s'étalant
pub(crate) fn animate_shockwaves(
    mut commands: Commands,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &mut Shockwave, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
) {
    let dt = time.delta_secs();
    for (e, mut s, mut tf, mat) in &mut q {
        s.age += dt;
        let k = s.age / s.life;
        if k >= 1.0 {
            commands.entity(e).despawn_recursive();
            if let Some(h) = Some(mat.0.clone()) {
                materials.remove(&h);
            }
            continue;
        }
        let ease = 1.0 - (1.0 - k).powi(4);
        let r = (SHOCKWAVE_RADIUS.get() * ease).max(0.05);
        // (le tore fait 0,3 d'épaisseur pour un rayon 1 : on règle l'épaisseur à part)
        let thick = SHOCKWAVE_THICKNESS.get() * (0.4 + 0.6 * ease) / 0.3;
        tf.scale = Vec3::new(r, thick.min(r * 3.0), r);
        if let Some(m) = materials.get_mut(&mat.0) {
            m.base_color.set_alpha(SHOCKWAVE_OPACITY.get() * (1.0 - k).powf(1.5));
        }
    }
}
