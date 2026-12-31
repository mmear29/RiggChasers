//! Création des voitures (visuel, couleur, place sur la grille).

use crate::*;

pub(crate) fn color_for(index: u8) -> Color {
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

/// Demi-longueur et demi-largeur gardées libres autour d'une voiture au départ
/// (la plus longue fait 4,65 m)
const GRID_ROOM: Vec2 = Vec2::new(2.65, 1.1);
/// Écart entre deux rangées de la grille (m)
const GRID_ROW: f32 = 6.0;

/// Position de départ sur la grille (4 couloirs, plusieurs rangées), juste
/// avant la ligne de départ, voiture tournée dans le sens de la course
pub(crate) fn start_slot(index: u8) -> (Vec3, f32) {
    let lay = layout();
    if lay.data.sandbox {
        let (p, yaw) = crate::sandbox::waiting_place(&lay, index);
        return (Vec3::new(p.x, 0.0, p.y), yaw);
    }
    // (calculées une fois par circuit, un peu d'avance à chaque fois)
    type Grid = (std::sync::Arc<TrackLayout>, Vec<(Vec2, f32)>);
    static GRID: std::sync::Mutex<Option<Grid>> = std::sync::Mutex::new(None);
    let mut known = GRID.lock().unwrap_or_else(|e| e.into_inner());
    let n = index as usize;
    if !known.as_ref().is_some_and(|(l, g)| std::sync::Arc::ptr_eq(l, &lay) && g.len() > n) {
        let grid = start_grid(&lay, (n + 1).next_power_of_two().max(16));
        *known = Some(((*lay).clone(), grid));
    }
    let (p, a) = known.as_ref().map_or((Vec2::ZERO, 0.0), |(_, g)| g[n]);
    (Vec3::new(p.x, 0.0, p.y), track_yaw(a))
}

/// Les `count` premières places de la grille : (endroit, angle du circuit).
/// Chacune recule jusqu'à être libre : ni sur une autre voiture (dans un virage
/// serré, l'intérieur se resserre), ni sur le camion, une station, un tremplin
/// ou un mur. Une place ne dépend que de celles d'avant : la même chez tous.
fn start_grid(lay: &TrackLayout, count: usize) -> Vec<(Vec2, f32)> {
    // (centre, sens, demi-longueur et demi-largeur)
    type Block = (Vec2, Vec2, Vec2);
    let corners = |(c, d, h): Block| [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(x, y)| c + d * (h.x * x) + d.perp() * (h.y * y));
    let apart = |a: Block, b: Block| {
        let (p, q) = (corners(a), corners(b));
        [a.1, a.1.perp(), b.1, b.1.perp()].iter().any(|n| {
            let span = |s: [Vec2; 4]| s.iter().map(|v| v.dot(*n)).fold((f32::MAX, f32::MIN), |m, x| (m.0.min(x), m.1.max(x)));
            let (a, b) = (span(p), span(q));
            a.1 <= b.0 || b.1 <= a.0
        })
    };
    let (anchor, ahead, ..) = lay.truck_frame(lay.truck_u);
    let truck = (TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN) * 0.5;
    let mut taken: Vec<Block> = vec![(anchor + ahead * truck, ahead, Vec2::new(truck + 1.0, TRUCK_HALF_WIDTH + 0.5))];
    for t in &lay.data.tremplins {
        let (long, wide, _) = t.size();
        taken.push((t.center(), t.axes().0, Vec2::new(long, wide) * 0.5 + 0.3));
    }
    for t in &lay.data.stations {
        let ((a0, a1), (b0, b1)) = (crate::world::station::STATION_A, crate::world::station::STATION_B);
        taken.push((t.world((a0 + a1) * 0.5, (b0 + b1) * 0.5), t.axes().0, Vec2::new(a1 - a0, b1 - b0) * 0.5 + 0.3));
    }
    taken.extend(lay.solids.iter().filter(|s| s.blocks()).map(|s| (s.center, s.axes().0, s.half + 0.3)));
    let wall = |p: Vec2| lay.edge_distance(p) > -0.2;
    let spacing = (4.5_f32).min((lay.half_w * 2.0 - 3.0) / 4.0);
    // (grille normale pleine, avec des dizaines de PNJ : on serre les voitures
    // sur toute la largeur, en reculant depuis la ligne jusqu'à un tour)
    let wide = ((lay.half_w * 2.0 - 1.0) / 2.6).floor().clamp(1.0, 20.0) as usize;
    let mut tight = 0;
    let at = |a: f32, r: f32| {
        let e = 0.5 / lay.mid_r;
        (a, (lay.point(a, r), (lay.point(a + e, r) - lay.point(a - e, r)).normalize_or(Vec2::X), GRID_ROOM))
    };
    (0..count)
        .map(|k| {
            let (lane, row) = ((k % 4) as f32, (k / 4) as f32);
            let place = |back: f32, lane: f32| {
                let r = lay.mid_r + (lane - 1.5) * spacing + 0.75 * spacing / 4.5;
                // (essai de boue : le PNJ de l'autre côté du joueur que le camion)
                let r = if lay.data.lab && k > 0 { lay.mid_r - 14.0 } else { r };
                at(lay.start_u - (1.2 + GRID_ROW * row + 0.9 * (lane % 2.0) + back) / lay.mid_r, r)
            };
            let free = |b: &(f32, Block)| taken.iter().all(|t| apart(*t, b.1)) && !corners(b.1).into_iter().any(wall);
            let (a, block) = (0..120)
                .find_map(|i| {
                    // (son couloir est pris sur plus de 3 m : un autre fait l'affaire)
                    let back = i as f32 * 0.5;
                    let others = (0..4).filter(|_| back >= 3.0).map(|l| (back - 3.0, l as f32));
                    std::iter::once((back, lane)).chain(others).map(|(b, l)| place(b, l)).find(free)
                })
                .or_else(|| {
                    while tight < ((lay.length - 6.0) * 2.0) as usize * wide {
                        let (back, side) = ((tight / wide) as f32 * 0.5, (tight % wide) as f32);
                        tight += 1;
                        let a = lay.start_u - (1.2 + back) / lay.mid_r;
                        let b = at(a, lay.mid_r + (side - (wide - 1) as f32 * 0.5) * 2.6);
                        if free(&b) {
                            return Some(b);
                        }
                    }
                    None
                })
                .unwrap_or_else(|| place(0.0, lane));
            taken.push(block);
            (block.0, a)
        })
        .collect()
}

/// Construit les parties visibles d'une voiture (enfants de son entité).
/// `look` : son allure (Garage) ; `slot` : sa place, qui colore la voiture
/// d'origine non peinte. Renvoie le matériau de la caisse.
pub(crate) fn car_visuals(
    p: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    (look, slot): (CarLook, u8),
) -> Handle<StandardMaterial> {
    let body_mat = materials.add(StandardMaterial {
        base_color: look.paint(model, slot),
        perceptual_roughness: 0.4,
        ..default()
    });
    let def = car_def(model);
    if !def.is_voxel() {
        let dark = materials.add(Color::srgb(0.08, 0.08, 0.10));
        // La caisse (0.6 de haut) est posée à CAR_CLEARANCE au-dessus de la route ;
        // la cabine est placée par rapport à elle.
        let body_y = CAR_CLEARANCE.get() + 0.3;
        // Carrosserie découpée en petits carreaux : elle peut se cabosser
        let body_mesh = plain_body();
        let original = match body_mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) => p.clone(),
            _ => Vec::new(),
        };
        p.spawn((
            CarPart { kind: PartKind::Carrosserie, half: Vec3::new(0.9, 0.3, 1.8) },
            Transform::from_xyz(0.0, body_y, 0.0),
            Visibility::default(),
        ))
        .with_children(|b| {
            b.spawn((Mesh3d(meshes.add(body_mesh)), MeshMaterial3d(body_mat.clone()), Transform::default(), DentOriginal(original)));
            // (ils se cabossent avec elle)
            b.spawn((Mesh3d(meshes.add(plain_lines())), MeshMaterial3d(dark.clone()), Transform::default()));
        });
        // Pare-brise, vitres latérales et pare-chocs : pièces qui peuvent casser ou tomber
        for kind in [PartKind::PareBrise, PartKind::Vitres, PartKind::PareChocAvant, PartKind::PareChocArriere] {
            spawn_car_part(p, meshes, materials, models, model, &look, kind);
        }
        p.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.4, 0.5, 1.6))),
            MeshMaterial3d(dark.clone()),
            Transform::from_xyz(0.0, body_y + 0.5, 0.2),
        ));
        for (sx, sz) in [(-1.0, -1.2), (1.0, -1.2), (-1.0, 1.2), (1.0, 1.2)] {
            // (pneu et jante : `fit_plain_wheels`)
            let mut w = p.spawn((super::tyres::PlainTyre, Visibility::default(), Transform::from_xyz(sx * 0.95, WHEEL_RADIUS, sz)));
            w.insert(WheelRot::new(Quat::IDENTITY, sz < 0.0, WHEEL_RADIUS));
            w.insert(Wheel { local_xz: Vec2::new(sx * 0.95, sz), offset: 0.0, vel: 0.0, base_y: WHEEL_RADIUS });
        }
    } else {
        let k = model as usize;
        let w = def.wheels;
        // La caisse en pièces détachables : chaque pièce est posée à son
        // centre (son modèle décalé d'autant), pour pouvoir tomber et tourner
        // sur elle-même une fois arrachée
        for kind in PartKind::ALL.into_iter().filter(|k| def.has_part(*k)) {
            spawn_car_part(p, meshes, materials, models, model, &look, kind);
        }
        let wheel_scene = models.wheels.get(k).cloned().flatten().unwrap_or_default();
        for (sx, z) in [(-1.0, w.front_z), (1.0, w.front_z), (-1.0, w.rear_z), (1.0, w.rear_z)] {
            let x = sx * w.x;
            let front = z < 0.0;
            let mut e = p.spawn((SceneRoot(wheel_scene.clone()), Transform::from_xyz(x, w.radius, z)));
            e.insert(WheelRot::new(Quat::IDENTITY, front, w.radius));
            e.insert(Wheel { local_xz: Vec2::new(x, z), offset: 0.0, vel: 0.0, base_y: w.radius });
        }
    }
    spawn_car_part(p, meshes, materials, models, model, &look, PartKind::Echappement);
    spawn_car_lights(p, meshes, materials, &def);
    spawn_hat(p, meshes, materials, &def, look.hat);
    spawn_ladder(p, meshes, materials, &def);
    body_mat
}

pub(crate) fn spawn_car(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    (look, slot): (CarLook, u8),
    transform: Transform,
) -> (Entity, Handle<StandardMaterial>) {
    let mut body_mat = Handle::default();
    let entity = commands
        .spawn((
            transform,
            Visibility::default(),
            CarSteer { angle: 0.0, last_yaw: transform.rotation.to_euler(EulerRot::YXZ).0 },
            RutTracker::new(transform.translation),
            CarStatus(STATUS_OK),
            CarModel(model),
            SpinSpeed(0.0),
            CarDamage::default(),
            PlayerProfile::default(),
            CarLights::default(),
            HeadlightColors::default(),
            look,
            Tar::default(),
        ))
        .with_children(|p| {
            body_mat = car_visuals(p, meshes, materials, models, model, (look, slot));
        })
        .id();
    (entity, body_mat)
}

/// Caisse de la voiture d'origine
const PLAIN_BODY: Vec3 = Vec3::new(1.8, 0.6, 3.6);
/// Son passage de roue : rayon et épaisseur de l'aile (m)
const PLAIN_ARCH: f32 = WHEEL_RADIUS + 0.045;
const PLAIN_LIP: f32 = 0.045;
/// Demi-largeur de la caisse entre les roues : plus étroite devant, où elles braquent
const PLAIN_NARROW: f32 = 0.52;
const PLAIN_WIDE: f32 = 0.73;

/// Caisse de la voiture d'origine : une boîte creusée autour des roues, avec
/// une aile arrondie sur chacune. En petits carreaux, pour bien se cabosser.
fn plain_body() -> Mesh {
    const WHEEL_Z: f32 = 1.2;
    /// Fond du passage de roue
    const DARK: f32 = 0.05;
    let (h, r) = (PLAIN_BODY / 2.0, PLAIN_ARCH);
    // (hauteur de l'essieu, dans le repère de la caisse)
    let axle = WHEEL_RADIUS - CAR_CLEARANCE.get() - h.y;
    // chaque face : ses quatre coins dans l'ordre, sa normale, sa clarté
    let mut quads: Vec<([Vec3; 4], Vec3, [f32; 4])> = Vec::new();
    let mut face = |q: [Vec3; 4], n: Vec3, light: &dyn Fn(Vec3) -> f32| {
        let cut = |a: Vec3, b: Vec3| (a.distance(b) / 0.16).ceil().max(1.0) as u32;
        let (nu, nv) = (cut(q[0], q[1]).max(cut(q[3], q[2])), cut(q[1], q[2]).max(cut(q[0], q[3])));
        let p = |i: u32, j: u32| {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v)
        };
        for (i, j) in (0..nu).flat_map(|i| (0..nv).map(move |j| (i, j))) {
            let c = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            quads.push((c, n, c.map(light)));
        }
    };
    let (paint, dark) = (|_: Vec3| 1.0, |_: Vec3| DARK);
    // ── Le milieu, d'un bout à l'autre ──
    for (end, w) in [(-1.0_f32, PLAIN_NARROW), (1.0, PLAIN_WIDE)] {
        let z = end * h.z;
        for s in [-1.0_f32, 1.0] {
            // (sombre là où une roue passe devant)
            let well = |p: Vec3| if Vec2::new(p.z.abs() - WHEEL_Z, p.y - axle).length() < r + 0.16 { DARK } else { 1.0 };
            face([Vec3::new(s * w, -h.y, 0.0), Vec3::new(s * w, -h.y, z), Vec3::new(s * w, h.y, z), Vec3::new(s * w, h.y, 0.0)], Vec3::X * s, &well);
            face([Vec3::new(-w, s * h.y, 0.0), Vec3::new(w, s * h.y, 0.0), Vec3::new(w, s * h.y, z), Vec3::new(-w, s * h.y, z)], Vec3::Y * s, &paint);
        }
        face([Vec3::new(-w, -h.y, z), Vec3::new(w, -h.y, z), Vec3::new(w, h.y, z), Vec3::new(-w, h.y, z)], Vec3::Z * end, &paint);
    }
    // ── Les flancs : au-dessus d'une roue, ils s'arrêtent à l'arrondi ──
    let up = |a: f32| Vec2::new(a.cos(), a.sin()) * r;
    // (angle où l'arrondi atteint le dessus de la caisse : plus rien au-dessus)
    let top = ((h.y - axle) / r).clamp(-1.0, 1.0).asin();
    for (s, end) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let w = if end < 0.0 { PLAIN_NARROW } else { PLAIN_WIDE };
        let at = |x: f32, y: f32, z: f32| Vec3::new(s * x, y, end * z);
        // un morceau de flanc entre deux distances du milieu, avec ses deux hauteurs de départ
        let mut slab = |(za, ya): (f32, f32), (zb, yb): (f32, f32), under: Option<Vec3>| {
            face([at(h.x, ya, za), at(h.x, yb, zb), at(h.x, h.y, zb), at(h.x, h.y, za)], Vec3::X * s, &paint);
            face([at(w, h.y, za), at(h.x, h.y, za), at(h.x, h.y, zb), at(w, h.y, zb)], Vec3::Y, &paint);
            let q = [at(w, ya, za), at(h.x, ya, za), at(h.x, yb, zb), at(w, yb, zb)];
            match under {
                Some(n) => face(q, n, &dark),
                None => face(q, Vec3::NEG_Y, &paint),
            }
        };
        slab((0.0, -h.y), (WHEEL_Z - r, -h.y), None);
        slab((WHEEL_Z + r, -h.y), (h.z, -h.y), None);
        for k in 0..6 {
            let (a, b) = (up(top * k as f32 / 6.0), up(top * (k + 1) as f32 / 6.0));
            for side in [-1.0_f32, 1.0] {
                let n = -Vec3::new(0.0, a.y + b.y, end * side * (a.x + b.x)).normalize();
                slab((WHEEL_Z + side * a.x, axle + a.y), (WHEEL_Z + side * b.x, axle + b.y), Some(n));
            }
        }
        for side in [-1.0_f32, 1.0] {
            let z = WHEEL_Z + side * r;
            face([at(w, -h.y, z), at(h.x, -h.y, z), at(h.x, axle, z), at(w, axle, z)], Vec3::Z * -side * end, &dark);
        }
        face([at(w, -h.y, h.z), at(h.x, -h.y, h.z), at(h.x, h.y, h.z), at(w, h.y, h.z)], Vec3::Z * end, &paint);
        // ── L'aile, un arceau au-dessus de la roue ──
        let (near, far) = (w, h.x + 0.02);
        let (from, to, parts) = (25.0_f32.to_radians(), 155.0_f32.to_radians(), 14);
        let on = |x: f32, a: f32, r: f32| at(x, axle + a.sin() * r, WHEEL_Z + a.cos() * r);
        let out = r + PLAIN_LIP;
        for k in 0..parts {
            let (a, b) = (from + (to - from) * k as f32 / parts as f32, from + (to - from) * (k + 1) as f32 / parts as f32);
            let m = (a + b) * 0.5;
            let n = Vec3::new(0.0, m.sin(), end * m.cos());
            face([on(near, a, out), on(far, a, out), on(far, b, out), on(near, b, out)], n, &paint);
            face([on(near, a, r), on(far, a, r), on(far, b, r), on(near, b, r)], -n, &dark);
            face([on(far, a, r), on(far, a, out), on(far, b, out), on(far, b, r)], Vec3::X * s, &paint);
            // (côté capot : fermée de la caisse jusqu'à l'arceau)
            let (pa, pb) = (on(near, a, out), on(near, b, out));
            if pa.y.max(pb.y) > h.y {
                face([pa.with_y(h.y), pb.with_y(h.y), pb.with_y(pb.y.max(h.y)), pa.with_y(pa.y.max(h.y))], Vec3::X * -s, &paint);
            }
        }
        for (a, sign) in [(from, 1.0), (to, -1.0)] {
            face([on(near, a, r), on(far, a, r), on(far, a, out), on(near, a, out)], Vec3::new(0.0, -a.cos() * sign, end * a.sin() * sign), &paint);
        }
    }
    let (mut positions, mut normals, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (q, n, light) in quads {
        let base = positions.len() as u32;
        let front = (q[1] - q[0]).cross(q[2] - q[0]).dot(n) >= 0.0;
        indices.extend(if front { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] }.map(|i| base + i));
        for (p, l) in q.iter().zip(light) {
            positions.push(p.to_array());
            normals.push(n.to_array());
            colors.push([l, l, l, 1.0]);
        }
    }
    let uvs = vec![[0.0_f32, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(bevy::render::mesh::Indices::U32(indices))
}

/// Voiture d'origine : tracés des portes, du capot et du coffre, sur la caisse
/// (repère de la carrosserie). Coupés en petits bouts : ils suivent ses bosses.
fn plain_lines() -> Mesh {
    // un trait : d'un point à l'autre, large de `w`, face à `n`
    let mut lines: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
    let mut frame = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3| lines.extend([(a, b, n), (b, c, n), (c, d, n), (d, a, n)]);
    let (x, y, z) = (PLAIN_BODY.x / 2.0 + 0.004, PLAIN_BODY.y / 2.0 + 0.004, PLAIN_BODY.z / 2.0);
    for s in [-1.0_f32, 1.0] {
        let p = |h: f32, l: f32| Vec3::new(s * x, h, l);
        frame(p(-0.2, -0.54), p(0.27, -0.54), p(0.27, 0.54), p(-0.2, 0.54), Vec3::X * s);
        // poignée
        frame(p(0.17, 0.27), p(0.2, 0.27), p(0.2, 0.44), p(0.17, 0.44), Vec3::X * s);
    }
    // capot devant, coffre derrière : entre les passages de roue
    for (from, to, w) in [(-z + 0.06, -0.72, PLAIN_NARROW - 0.05), (1.12, z - 0.06, PLAIN_WIDE - 0.05)] {
        let p = |a: f32, l: f32| Vec3::new(a, y, l);
        frame(p(-w, from), p(w, from), p(w, to), p(-w, to), Vec3::Y);
    }
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for (a, b, n) in lines {
        let along = (b - a).normalize_or_zero();
        let side = n.cross(along) * 0.011;
        let count = ((b - a).length() / 0.12).ceil().max(1.0) as u32;
        for k in 0..count {
            let (from, to) = (a.lerp(b, k as f32 / count as f32) - along * 0.011, a.lerp(b, (k + 1) as f32 / count as f32) + along * 0.011);
            let base = positions.len() as u32;
            for q in [from - side, to - side, to + side, from + side] {
                positions.push(q.to_array());
                normals.push(n.to_array());
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
    let uvs = vec![[0.0_f32, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(bevy::render::mesh::Indices::U32(indices))
}

/// Crée une pièce détachable de voiture (enfant de la voiture), posée à son
/// centre. Sert à la construction de la voiture et à sa réparation sur le
/// camion. (La carrosserie de la voiture d'origine est faite à part.)
pub(crate) fn spawn_car_part(
    p: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    look: &CarLook,
    kind: PartKind,
) -> Entity {
    let def = car_def(model);
    if kind == PartKind::Echappement {
        return super::exhaust::spawn_exhaust_part(p, meshes, materials, &def, garage_color(look.part(kind)).map(|c| c.1));
    }
    if !def.is_voxel() {
        let body_y = CAR_CLEARANCE.get() + 0.3;
        let own = garage_color(look.part(kind)).map(|c| c.1);
        let glass = || match own {
            Some(c) if look.solid_glass => StandardMaterial { base_color: c, perceptual_roughness: 0.4, ..default() },
            _ => StandardMaterial {
                base_color: own.map_or(Color::srgba(0.55, 0.75, 0.9, 0.55), |c| c.with_alpha(0.6)),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 0.1,
                ..default()
            },
        };
        let bumper = || StandardMaterial::from(own.unwrap_or(Color::srgb(0.15, 0.15, 0.17)));
        let (center, size, mat) = match kind {
            PartKind::PareBrise => (Vec3::new(0.0, body_y + 0.5, -0.62), Vec3::new(1.3, 0.42, 0.04), glass()),
            PartKind::PareChocAvant => (Vec3::new(0.0, body_y - 0.15, -1.88), Vec3::new(1.7, 0.22, 0.18), bumper()),
            PartKind::PareChocArriere => (Vec3::new(0.0, body_y - 0.15, 1.88), Vec3::new(1.7, 0.22, 0.18), bumper()),
            PartKind::Vitres => {
                let mat = materials.add(glass());
                return p
                    .spawn((CarPart { kind, half: Vec3::new(0.72, 0.18, 0.65) }, Transform::from_xyz(0.0, body_y + 0.5, 0.2), Visibility::default()))
                    .with_children(|b| {
                        for sx in [-1.0_f32, 1.0] {
                            b.spawn((
                                Mesh3d(meshes.add(Cuboid::new(0.03, 0.34, 1.3))),
                                MeshMaterial3d(mat.clone()),
                                Transform::from_xyz(sx * 0.71, 0.0, 0.0),
                            ));
                        }
                    })
                    .id();
            }
            // (pas de capot, de portes ni de coffre à part sur la voiture d'origine)
            _ => {
                return p.spawn((Transform::default(), Visibility::default())).id()
            }
        };
        let mat = materials.add(mat);
        return p
            .spawn((CarPart { kind, half: size / 2.0 }, Transform::from_translation(center), Visibility::default()))
            .with_children(|b| {
                b.spawn((Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(mat), Transform::default()));
            })
            .id();
    }
    let i = PartKind::ALL.iter().position(|x| *x == kind).unwrap_or(0);
    let (center, half) = def.part(kind);
    let scene = models.parts.get(model as usize).and_then(|p| p.as_ref()).and_then(|p| p[i].clone()).unwrap_or_default();
    let mut e = p.spawn((CarPart { kind, half }, Transform::from_translation(center), Visibility::default()));
    e.with_children(|b| {
        b.spawn((SceneRoot(scene), Transform::from_translation(-center)));
    });
    if let Some(paint) = PartPaint::new(model, kind, look) {
        e.insert(paint);
    }
    // capot, portes et coffre : montés sur charnières
    if let Some(hinge) = PanelHinge::for_part(kind, center, half) {
        e.insert(hinge);
    }
    e.id()
}

/// Centre d'une pièce dans le repère de la voiture (là où `spawn_car_part` la pose)
pub(crate) fn part_center(model: u8, kind: PartKind) -> Vec3 {
    let def = car_def(model);
    if kind == PartKind::Echappement {
        return super::exhaust::exhaust_box(&def.exhaust()).0;
    }
    if !def.is_voxel() {
        let body_y = CAR_CLEARANCE.get() + 0.3;
        return match kind {
            PartKind::PareBrise => Vec3::new(0.0, body_y + 0.5, -0.62),
            PartKind::Vitres => Vec3::new(0.0, body_y + 0.5, 0.2),
            PartKind::PareChocAvant => Vec3::new(0.0, body_y - 0.15, -1.88),
            PartKind::PareChocArriere => Vec3::new(0.0, body_y - 0.15, 1.88),
            _ => Vec3::new(0.0, body_y, 0.0),
        };
    }
    def.part(kind).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    /// Règle 4 : la caisse de la voiture d'origine laisse la place des roues
    #[test]
    fn plain_body_leaves_room_for_the_wheels() {
        let mesh = plain_body();
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let axle = WHEEL_RADIUS - CAR_CLEARANCE.get() - PLAIN_BODY.y / 2.0;
        for p in pos {
            let [x, y, z] = p.map(f32::abs);
            assert!(x <= 0.93 && z <= PLAIN_BODY.z / 2.0 + 1e-4, "{p:?}");
            // (entre les roues, le milieu est à côté d'elles)
            let away = Vec2::new(z - 1.2, p[1] - axle).length();
            assert!(x <= PLAIN_WIDE + 1e-4 || away > WHEEL_RADIUS + 0.04, "{p:?} : à {away} m de l'essieu, hauteur {y}");
        }
    }


    /// Dix voitures (huit joueurs et deux PNJ) : aucune ne touche une autre au
    /// départ, et toutes sont sur la piste, sur tous les circuits
    #[test]
    fn nobody_starts_on_top_of_another() {
        let mut circuits: Vec<_> = list_circuits().into_iter().filter_map(|c| load_circuit(&c.0).ok()).filter(|c| !c.sandbox).collect();
        circuits.push(CircuitData::base());
        circuits.push(CircuitData::planet());
        for data in circuits {
            let lay = TrackLayout::build(&data);
            let grid = start_grid(&lay, 10);
            // (de quoi voir un tremplin dont le coin entre sous une voiture)
            for (i, (p, a)) in grid.iter().enumerate() {
                let d = (lay.point(a + 0.001, lay.mid_r) - lay.point(a - 0.001, lay.mid_r)).normalize_or_zero();
                for k in 0..45 {
                    let q = *p + d * ((k / 5) as f32 * 0.5 - 2.0) + d.perp() * ((k % 5) as f32 * 0.4 - 0.8);
                    assert!(!lay.data.tremplins.iter().any(|t| t.contains(q, 0.0)), "{} : place {i} dans un tremplin", data.name);
                }
            }
            for (i, (p, a)) in grid.iter().enumerate() {
                assert!(lay.open || lay.edge_distance(*p) < -1.0, "{} : place {i} hors de la piste", data.name);
                let back = (lay.start_u - a) * lay.mid_r;
                assert!(back < 45.0, "{} : place {i} à {back:.0} m de la ligne", data.name);
                for (j, (q, _)) in grid.iter().enumerate().take(i) {
                    // (deux voitures côte à côte : 2,2 m au moins)
                    assert!(p.distance(*q) >= 2.19, "{} : places {j} et {i} à {:.1} m", data.name, p.distance(*q));
                }
            }
            // Essai avec beaucoup de PNJ : pareil, tant qu'il reste de la place
            // (un tout petit circuit est plein avant 200 voitures)
            let crowd = start_grid(&lay, 201);
            let near = |i: usize| (0..i).any(|j| crowd[i].0.distance(crowd[j].0) < 2.19);
            let first = (0..crowd.len()).find(|i| near(*i)).unwrap_or(crowd.len());
            println!("{} : {first} places, {:.0} m", data.name, lay.length);
            assert!(first as f32 >= (lay.length * 0.4).min(201.0), "{} : seulement {first} places", data.name);
        }
    }
}
