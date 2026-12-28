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

/// Verres et lumières d'une voiture (enfants de son entité)
pub(crate) fn spawn_car_lights(p: &mut ChildBuilder, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, def: &CarDef) {
    let l = def.lights();
    for (lamp, front) in [(l.front, true), (l.rear, false)] {
        let out = if front { -1.0 } else { 1.0 };
        let depth = VOXEL_SIZE + 0.02;
        let mesh = meshes.add(Cuboid::new(lamp.width + 0.02, lamp.height + 0.02, depth));
        for side in [-1.0_f32, 1.0] {
            // (dépasse d'un cheveu : il recouvre le phare peint sur le modèle)
            let at = Vec3::new(side * lamp.x, lamp.y, lamp.z);
            p.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(materials.add(StandardMaterial { perceptual_roughness: 0.25, ..default() })),
                Transform::from_translation(at + Vec3::Z * out * (0.02 - depth * 0.5)),
                CarLens { front, shown: None },
            ));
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
    if *screen.get() != AppState::Playing || chat.typing {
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
    graphics: Res<Graphics>,
    cars: Query<(&CarLights, &HeadlightColors, &CarModel, Has<Seat>)>,
    mut lenses: Query<(&mut CarLens, &Parent, &MeshMaterial3d<StandardMaterial>)>,
    mut spots: Query<(&CarBeam, &mut SpotLight, &Parent, &mut Transform, &mut Visibility)>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Some(mut materials) = materials else { return };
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
        let beams = local || !graphics.low();
        let l = (lights.on(), front, rear, beams);
        looks.insert(car, l);
        Some(l)
    };
    let set = |v: &mut Mut<Visibility>, on: bool| {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    };
    for (mut lens, parent, mat) in &mut lenses {
        let Some((on, front, rear, _)) = look(parent.get()) else { continue };
        let off = cars.get(parent.get()).ok().and_then(|c| car_def(c.2.0).lights().front_off);
        let c = if lens.front { front } else { rear };
        let now = Some((on, c.to_linear(), LIGHT_LENS_GLOW.get()));
        if lens.shown == now {
            continue;
        }
        lens.shown = now;
        let Some(m) = materials.get_mut(&mat.0) else { continue };
        let s = c.to_srgba();
        // éteint : verre gris clair à l'avant, plastique rouge sombre à l'arrière
        let k = if on { 1.0 } else if lens.front { 0.55 } else { 0.45 };
        m.base_color = match off.filter(|_| lens.front && !on) {
            Some(o) => Color::srgb(o[0], o[1], o[2]),
            None => Color::srgb(s.red * k, s.green * k, s.blue * k),
        };
        // (arrière moins fort : trop brillant, un rouge vire au blanc)
        let glow = LIGHT_LENS_GLOW.get() * if lens.front { 1.0 } else { 0.22 };
        m.emissive = if on { c.to_linear() * glow } else { LinearRgba::BLACK };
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
