//! Phares des voitures : deux blancs à l'avant, qui éclairent la route, deux
//! rouges à l'arrière. Une touche les allume et les éteint (Paramètres >
//! Contrôles) ; tant que le joueur n'y a pas touché, ils suivent le ciel
//! (allumés au coucher du soleil et la nuit). Purement visuel.
//!
//! La couleur se décide dans cet ordre : `HeadlightColors` posé sur la
//! voiture (pour un futur choix par joueur), puis `lights.front_color` /
//! `rear_color` du fichier de la voiture, puis les réglages
//! HEADLIGHT_COLOR / TAILLIGHT_COLOR.

use crate::*;

/// Phares d'une voiture : choix du joueur (None : selon le ciel)
#[derive(Component, Default, PartialEq)]
pub(crate) struct CarLights {
    pub(crate) wanted: Option<bool>,
}

impl CarLights {
    pub(crate) fn on(&self) -> bool {
        self.wanted.unwrap_or_else(|| current_sky().is_some_and(|s| s.lights))
    }
}

/// Couleurs propres à cette voiture (None : celles de son fichier, sinon les
/// réglages). Rien ne les change encore : prévu pour les régler par joueur.
#[derive(Component, Default)]
pub(crate) struct HeadlightColors {
    pub(crate) front: Option<Color>,
    pub(crate) rear: Option<Color>,
}

/// Verre d'un phare
#[derive(Component)]
pub(crate) struct CarLens {
    front: bool,
    /// Ce qui est affiché : (allumé, couleur, éclat)
    shown: Option<(bool, LinearRgba, f32)>,
}

/// Lumière d'un phare avant (faisceau) ou des feux arrière (lueur)
#[derive(Component)]
pub(crate) struct CarBeam {
    front: bool,
}

/// Bac à sable sur téléphone : la tache au sol qui remplace cette lumière
/// (une vraie lampe se calcule pour chaque point de l'image : 24 images/s au
/// lieu de 44). `Some` : la couleur affichée
#[derive(Component)]
pub(crate) struct FlatBeam {
    front: bool,
    shown: Option<LinearRgba>,
}

/// Ces taches remplacent-elles les lampes ? (pas au Garage)
fn flat_beams(screen: &AppState) -> bool {
    touch_on() && in_sandbox() && !in_studio(screen)
}

/// Tache de lumière à plat : elle part de `from` (m), s'ouvre et s'éteint en
/// `long` m vers -Z (ou +Z). Sa force est dans la couleur des sommets
fn flat_beam_mesh(from: f32, long: f32, (near, far): (f32, f32), out: f32) -> Mesh {
    const ROWS: usize = 10;
    const COLS: usize = 8;
    let (mut at, mut colors, mut list) = (vec![], vec![], vec![]);
    for r in 0..=ROWS {
        let t = r as f32 / ROWS as f32;
        for c in 0..=COLS {
            let s = c as f32 / COLS as f32 * 2.0 - 1.0;
            at.push([s * near.lerp(far, t), 0.0, (from + long * t) * out]);
            let light = (1.0 - s * s).powi(2) * (1.0 - t).powf(1.6) * (t * 9.0).min(1.0);
            colors.push([light, light, light, 1.0]);
            if r < ROWS && c < COLS {
                let n = (r * (COLS + 1) + c) as u32;
                let up = n + COLS as u32 + 1;
                list.extend([n, n + 1, up, up, n + 1, up + 1]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; at.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(list))
}

/// Un feu de gyrophare, ou sa lueur : son rang, sa couleur, et s'il brille
#[derive(Component)]
pub(crate) struct Beacon {
    odd: bool,
    color: Color,
    lit: Option<bool>,
}

/// Verres et lumières d'une voiture (enfants de son entité)
pub(crate) fn spawn_car_lights(p: &mut ChildBuilder, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, def: &CarDef) {
    for (n, b) in def.beacons.iter().enumerate() {
        let (at, color) = (Vec3::from(b.center), Color::srgb(b.color[0], b.color[1], b.color[2]));
        let beacon = || Beacon { odd: n % 2 == 1, color, lit: None };
        // (un cheveu plus gros que le feu peint sur le modèle)
        let size = Vec3::from(b.half) * 2.0 + 0.012;
        p.spawn((
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(materials.add(StandardMaterial { base_color: color, perceptual_roughness: 0.2, ..default() })),
            Transform::from_translation(at),
            beacon(),
        ));
        p.spawn((
            PointLight { intensity: 0.0, shadows_enabled: false, range: 11.0, color, ..default() },
            Transform::from_translation(at + Vec3::Y * 0.45 + Vec3::X * at.x.signum() * 0.35),
            Visibility::Hidden,
            beacon(),
        ));
    }
    let l = def.lights();
    if touch_on() {
        for (lamp, front) in [(l.front, true), (l.rear, false)] {
            let mesh = if front { flat_beam_mesh(lamp.z.abs() + 0.1, 15.0, (1.0, 5.0), -1.0) } else { flat_beam_mesh(lamp.z.abs() + 0.05, 2.6, (1.1, 1.7), 1.0) };
            p.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, base_color: Color::BLACK, ..default() })),
                // (au-dessus des sillons)
                Transform::from_xyz(0.0, 0.3, 0.0),
                Visibility::Hidden,
                bevy::pbr::NotShadowCaster,
                FlatBeam { front, shown: None },
            ));
        }
    }
    for (lamp, front) in [(l.front, true), (l.rear, false)] {
        let out = if front { -1.0 } else { 1.0 };
        let depth = VOXEL_SIZE + 0.02;
        // (doubles phares : deux verres carrés au lieu d'un)
        let pair = front && l.front_pair;
        let mesh = meshes.add(Cuboid::new(if pair { lamp.height } else { lamp.width } + 0.02, lamp.height + 0.02, depth));
        let apart = (lamp.width - lamp.height) * 0.5;
        for side in [-1.0_f32, 1.0] {
            // (dépasse d'un cheveu : il recouvre le phare peint sur le modèle)
            let at = Vec3::new(side * lamp.x, lamp.y, lamp.z);
            for x in if pair { &[-1.0_f32, 1.0][..] } else { &[0.0][..] } {
                p.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(materials.add(StandardMaterial { perceptual_roughness: 0.25, ..default() })),
                    Transform::from_translation(at + Vec3::new(x * apart, 0.0, out * (0.02 - depth * 0.5))),
                    CarLens { front, shown: None },
                ));
            }
            if front {
                p.spawn((
                    SpotLight { intensity: 0.0, shadows_enabled: false, ..default() },
                    Transform::from_translation(at + Vec3::Z * out * 0.05),
                    Visibility::Hidden,
                    CarBeam { front },
                ));
            }
        }
        if !front {
            p.spawn((
                // vers l'arrière et le sol (tournée ainsi, elle ne repeint pas la caisse)
                SpotLight { intensity: 0.0, shadows_enabled: false, range: 8.0, outer_angle: 1.2, inner_angle: 0.2, ..default() },
                Transform::from_xyz(0.0, lamp.y, lamp.z + 0.25).with_rotation(Quat::from_rotation_y(PI) * Quat::from_rotation_x(-0.6)),
                Visibility::Hidden,
                CarBeam { front },
            ));
        }
    }
}

/// Touche « Phares » : allume ou éteint ceux du joueur local
pub(crate) fn toggle_lights((usual, play): (Res<Actions>, Res<LocalPlay>), screen: Res<State<AppState>>, chat: Res<Chat>, mut q: Query<(&Seat, &mut CarLights)>) {
    if !at_wheel(screen.get()) || chat.typing {
        return;
    }
    for (seat, mut l) in &mut q {
        if play.actions(&usual, seat.0).just(Action::Lights) {
            l.wanted = Some(!l.on());
        }
    }
}

/// Allume ou éteint verres et faisceaux, avec leurs couleurs et réglages
#[allow(clippy::type_complexity)]
pub(crate) fn update_car_lights(
    (graphics, screen): (Res<Graphics>, Res<State<AppState>>),
    mut flats: Query<(&mut FlatBeam, &Parent, &mut Visibility, &MeshMaterial3d<StandardMaterial>), (Without<CarBeam>, Without<CarLens>)>,
    cars: Query<(&CarLights, &HeadlightColors, &CarModel, Has<Seat>)>,
    mut lenses: Query<(&mut CarLens, &Parent, &mut MeshMaterial3d<StandardMaterial>)>,
    mut spots: Query<(&CarBeam, &mut SpotLight, &Parent, &mut Transform, &mut Visibility)>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    // (une matière par couleur de verre, la même pour toutes les voitures)
    mut glass: Local<HashMap<[u32; 6], Handle<StandardMaterial>>>,
) {
    let Some(mut materials) = materials else { return };
    let flat = flat_beams(screen.get());
    // couleurs de chaque voiture, une fois par image
    let mut looks: HashMap<Entity, (bool, Color, Color, bool)> = HashMap::new();
    let mut look = |car: Entity| -> Option<(bool, Color, Color, bool)> {
        if let Some(l) = looks.get(&car) {
            return Some(*l);
        }
        let (lights, own, model, local) = cars.get(car).ok()?;
        let def = car_def(model.0).lights();
        let file = |c: Option<[f32; 3]>| c.map(|c| Color::srgb(c[0], c[1], c[2]));
        let front = own.front.or(file(def.front_color)).unwrap_or(HEADLIGHT_COLOR.col());
        let rear = own.rear.or(file(def.rear_color)).unwrap_or(TAILLIGHT_COLOR.col());
        // qualité basse : seuls les phares du joueur éclairent vraiment
        let beams = (local || !graphics.low()) && !flat;
        let l = (lights.on(), front, rear, beams);
        looks.insert(car, l);
        Some(l)
    };
    let set = |v: &mut Mut<Visibility>, on: bool| {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    };
    for (mut lens, parent, mut mat) in &mut lenses {
        let Some((on, front, rear, _)) = look(parent.get()) else { continue };
        let off = cars.get(parent.get()).ok().and_then(|c| car_def(c.2.0).lights().front_off);
        let c = if lens.front { front } else { rear };
        let now = Some((on, c.to_linear(), LIGHT_LENS_GLOW.get()));
        if lens.shown == now {
            continue;
        }
        lens.shown = now;
        let s = c.to_srgba();
        // éteint : verre gris clair à l'avant, plastique rouge sombre à l'arrière
        let k = if on { 1.0 } else if lens.front { 0.55 } else { 0.45 };
        let base = match off.filter(|_| lens.front && !on) {
            Some(o) => Color::srgb(o[0], o[1], o[2]),
            None => Color::srgb(s.red * k, s.green * k, s.blue * k),
        };
        // (arrière moins fort : trop brillant, un rouge vire au blanc)
        let glow = LIGHT_LENS_GLOW.get() * if lens.front { 1.0 } else { 0.22 };
        let emissive = if on { c.to_linear() * glow } else { LinearRgba::BLACK };
        let b = base.to_srgba();
        let key = [b.red, b.green, b.blue, emissive.red, emissive.green, emissive.blue].map(f32::to_bits);
        // (un réglage qui défile dans le menu F1 ne doit pas en laisser des centaines)
        if glass.len() > 40 {
            glass.clear();
        }
        mat.0 = glass.entry(key).or_insert_with(|| materials.add(StandardMaterial { base_color: base, emissive, perceptual_roughness: 0.25, ..default() })).clone();
    }
    for (mut beam, parent, mut vis, mat) in &mut flats {
        let Some((on, front, rear, _)) = look(parent.get()) else { continue };
        let on = on && flat && SANDBOX_BEAM.get() > 0.0;
        set(&mut vis, on);
        if !on {
            continue;
        }
        // (la couleur de la terre éclairée, et non celle de la lampe : ajoutée
        // telle quelle, elle ferait un voile gris)
        let (light, soil) = (if beam.front { front } else { rear }.to_linear(), Vec3::new(1.0, 0.72, 0.48));
        let c = LinearRgba::from_vec3(light.to_vec3() * soil * SANDBOX_BEAM.get());
        if beam.shown != Some(c) {
            beam.shown = Some(c);
            if let Some(m) = materials.get_mut(&mat.0) {
                m.base_color = c.into();
            }
        }
    }
    for (beam, mut light, parent, mut tf, mut vis) in &mut spots {
        let Some((on, front, rear, beams)) = look(parent.get()) else { continue };
        let power = if beam.front { HEADLIGHT_POWER.get() } else { TAILLIGHT_POWER.get() };
        let on = on && beams && power > 0.0;
        set(&mut vis, on);
        if !on {
            continue;
        }
        // (réglage en millions de lumens)
        light.intensity = power * 1.0e6;
        if !beam.front {
            light.color = rear;
            continue;
        }
        light.color = front;
        light.range = HEADLIGHT_RANGE.get();
        light.outer_angle = HEADLIGHT_ANGLE.get().to_radians();
        light.inner_angle = light.outer_angle * 0.35;
        tf.rotation = Quat::from_rotation_x(-HEADLIGHT_TILT.get().to_radians());
    }
}

/// Le gyrophare tourne : un feu, puis l'autre. Éteint sur une voiture hors
/// service ; dans les menus, les deux restent allumés
#[allow(clippy::type_complexity)]
pub(crate) fn update_beacons(
    time: Res<Time>,
    graphics: Res<Graphics>,
    cars: Query<(&Transform, &CarStatus)>,
    eyes: Query<&GlobalTransform, (With<Camera3d>, With<PlayerView>)>,
    mut q: Query<(&mut Beacon, &Parent, Option<&mut MeshMaterial3d<StandardMaterial>>, Option<(&mut PointLight, &mut Visibility)>)>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut seen: Local<u64>,
) {
    let Some(mut materials) = materials else { return };
    let fresh = std::mem::replace(&mut *seen, knobs_generation()) != knobs_generation();
    let turn = (time.elapsed_secs() * BEACON_RATE.get()).fract();
    for (mut b, parent, glass, light) in &mut q {
        let car = cars.get(parent.get()).ok();
        // (chaque feu brille un peu moins de la moitié du tour)
        let lit = match car {
            Some((_, s)) if status_base(s.0) == STATUS_DEAD || status_base(s.0) == STATUS_OUT => false,
            Some(_) if BEACON_RATE.get() > 0.0 => (turn + if b.odd { 0.5 } else { 0.0 }).fract() < 0.42,
            _ => true,
        };
        if let Some((mut l, mut vis)) = light {
            // (lueur : pas en qualité basse, ni trop loin pour qu'on la voie)
            let near = car.is_some_and(|c| eyes.iter().any(|e| e.translation().distance(c.0.translation) < 70.0));
            let on = lit && near && !graphics.low() && BEACON_POWER.get() > 0.0;
            vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
            if on {
                l.intensity = BEACON_POWER.get() * 1.0e6;
            }
            continue;
        }
        if b.lit == Some(lit) && !fresh {
            continue;
        }
        b.lit = Some(lit);
        if let Some(m) = glass.and_then(|g| materials.get_mut(&g.0)) {
            let c = b.color.to_srgba();
            let k = if lit { 1.0 } else { 0.32 };
            m.base_color = Color::srgb(c.red * k, c.green * k, c.blue * k);
            m.emissive = if lit { b.color.to_linear() * BEACON_GLOW.get() } else { LinearRgba::BLACK };
        }
    }
}
