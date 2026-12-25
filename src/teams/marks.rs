//! Ce qu'on voit des équipes dans la course : une flèche de la couleur de
//! l'équipe au-dessus de chaque voiture, la balle sur la piste (avec un rayon
//! de lumière pour la trouver), et la balle au-dessus de celui qui la porte.

use super::ball::BallPhase;
use super::TeamGame;
use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::*;

/// Flèche d'équipe d'une voiture
#[derive(Component)]
pub(crate) struct TeamMark(Entity);

/// La balle (ou son icône), et son rayon de lumière
#[derive(Component)]
pub(crate) struct BallVisual;
#[derive(Component)]
pub(crate) struct BallBeam;

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static Transform, Option<&'static DrivenCar>, Option<&'static RemoteCar>), (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<TeamMark>, Without<BallVisual>, Without<BallBeam>)>;

/// Une pointe en voxels, tournée vers le bas
fn arrow_mesh(size: f32) -> Mesh {
    let mut cells = VoxelShape::new();
    for y in 0..4 {
        for x in -y..=y {
            for z in -y..=y {
                cells.insert(IVec3::new(x, y, z), [1.0; 3]);
            }
        }
    }
    voxels_mesh(&cells, size / 7.0)
}

/// La balle en voxels : blanche, avec les taches noires d'un ballon
fn ball_mesh(size: f32) -> Mesh {
    const R: i32 = 6;
    let gold = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let spots: Vec<Vec3> = [-1.0_f32, 1.0]
        .iter()
        .flat_map(|a| [-gold, gold].map(|b| [Vec3::new(0.0, *a, b), Vec3::new(*a, b, 0.0), Vec3::new(b, 0.0, *a)]))
        .flatten()
        .map(|v| v.normalize())
        .collect();
    let mut cells = VoxelShape::new();
    for x in -R..=R {
        for y in -R..=R {
            for z in -R..=R {
                let p = Vec3::new(x as f32, y as f32, z as f32);
                let d = p.length();
                if d <= R as f32 + 0.3 && d > R as f32 - 1.8 {
                    let dark = spots.iter().any(|s| s.dot(p / d) > 0.9);
                    cells.insert(IVec3::new(x, y, z), if dark { [0.012, 0.014, 0.022] } else { [0.9, 0.9, 0.88] });
                }
            }
        }
    }
    voxels_mesh(&cells, size / (2 * R + 1) as f32)
}

fn paint(r: u8, g: u8, b: u8) -> [f32; 3] {
    Color::srgb_u8(r, g, b).to_linear().to_f32_array_no_alpha()
}

/// Le baril d'essence en voxels : rouge, deux cercles de fer, un bandeau
/// jaune et noir, un bouchon. `size` : sa hauteur.
fn barrel_mesh(size: f32) -> Mesh {
    let (red, shade, iron, cap) = (paint(214, 32, 30), paint(150, 16, 20), paint(150, 158, 172), paint(36, 40, 50));
    let (yellow, black) = (paint(255, 196, 0), paint(22, 24, 30));
    let mut cells = VoxelShape::new();
    for y in -8..=8_i32 {
        let hoop = matches!(y, -8 | -4 | 4 | 8);
        let r = if hoop { 5.6 } else { 5.0 };
        for x in -6..=6_i32 {
            for z in -6..=6_i32 {
                let d = Vec2::new(x as f32, z as f32).length();
                if d > r || (y.abs() < 8 && d < r - 1.6) {
                    continue;
                }
                let color = match y {
                    _ if hoop => iron,
                    -1..=1 => if (x + z + y).rem_euclid(4) < 2 { yellow } else { black },
                    _ if x > 3 => shade,
                    _ => red,
                };
                cells.insert(IVec3::new(x, y, z), color);
            }
        }
    }
    for x in 1..=3 {
        for z in -1..=1 {
            cells.insert(IVec3::new(x, 9, z), cap);
        }
    }
    voxels_mesh(&cells, size / 17.0)
}

/// La patate en voxels, un peu bosselée, avec ses yeux et sa mèche allumée
fn potato_mesh(size: f32) -> Mesh {
    let (skin, light, eye) = (paint(196, 140, 74), paint(224, 172, 100), paint(116, 72, 34));
    let mut cells = VoxelShape::new();
    for x in -8..=8_i32 {
        for y in -6..=6_i32 {
            for z in -6..=6_i32 {
                let p = Vec3::new(x as f32, y as f32, z as f32);
                let bump = (p.x * 0.7).sin() * 0.35 + (p.z * 0.9 + p.x * 0.3).cos() * 0.3;
                let q = Vec3::new(p.x / 7.6, (p.y - p.x * 0.08) / 5.0, p.z / 4.9);
                if q.length() * 5.0 > 5.0 + bump {
                    continue;
                }
                let color = match (x * 7 + y * 13 + z * 5).rem_euclid(29) {
                    0 | 1 => eye,
                    2..=6 => light,
                    _ => skin,
                };
                cells.insert(IVec3::new(x, y, z), color);
            }
        }
    }
    for (k, color) in [paint(60, 62, 70), paint(60, 62, 70), paint(255, 120, 20), paint(255, 220, 70)].into_iter().enumerate() {
        cells.insert(IVec3::new(0, 6 + k as i32, 0), color);
    }
    voxels_mesh(&cells, size / 16.0)
}

#[derive(Default)]
pub(crate) struct MarkLook {
    size: f32,
    mesh: Handle<Mesh>,
    colors: [Handle<StandardMaterial>; 2],
}

pub(crate) fn team_marks(
    time: Res<Time>,
    mut commands: Commands,
    game: Res<TeamGame>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cars: Cars,
    mut marks: Query<(Entity, &TeamMark, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
    mut look: Local<Option<MarkLook>>,
    mut seen: Local<u64>,
) {
    let on = active_mode().rules.teams();
    if !on && marks.is_empty() {
        return;
    }
    let knobs = knobs_generation();
    if look.is_none() || *seen != knobs {
        *seen = knobs;
        let old = look.take().unwrap_or_default();
        let size = TEAM_MARK_SIZE.get();
        let mesh = if old.size == size { old.mesh } else { meshes.add(arrow_mesh(size)) };
        let colors = [0, 1].map(|t| {
            let c = team_color(t);
            materials.add(StandardMaterial { base_color: c, emissive: c.to_linear() * 1.5, unlit: true, ..default() })
        });
        *look = Some(MarkLook { size, mesh, colors });
        for (e, ..) in &marks {
            commands.entity(e).despawn_recursive();
        }
        return;
    }
    let look = look.as_ref().unwrap();
    let team_of = |car: Entity| {
        let (_, tf, driven, remote) = cars.get(car).ok()?;
        if driven.is_some_and(|d| d.out || d.placed_as.is_none()) {
            return None;
        }
        let team = game.team(driven.map(|d| d.slot).or(remote.map(|r| r.index))?)?;
        Some((tf.translation, team))
    };
    let bob = (time.elapsed_secs() * 3.0).sin() * 0.06;
    let mut known: Vec<Entity> = Vec::new();
    for (e, mark, mut tf, mut mat) in &mut marks {
        match team_of(mark.0).filter(|_| on) {
            Some((pos, team)) => {
                known.push(mark.0);
                tf.translation = pos + Vec3::Y * (TEAM_MARK_HEIGHT.get() + bob);
                if mat.0 != look.colors[team as usize] {
                    mat.0 = look.colors[team as usize].clone();
                }
            }
            None => commands.entity(e).despawn_recursive(),
        }
    }
    if !on {
        return;
    }
    for (car, ..) in cars.iter().filter(|c| !known.contains(&c.0)) {
        if let Some((pos, team)) = team_of(car) {
            commands.spawn((
                Mesh3d(look.mesh.clone()),
                MeshMaterial3d(look.colors[team as usize].clone()),
                Transform::from_translation(pos + Vec3::Y * TEAM_MARK_HEIGHT.get()),
                bevy::pbr::NotShadowCaster,
                TeamMark(car),
            ));
        }
    }
}

/// La balle sur la piste, ou au-dessus de la voiture qui la porte
#[allow(clippy::type_complexity)]
pub(crate) fn show_ball(
    time: Res<Time>,
    mut commands: Commands,
    game: Res<TeamGame>,
    ground: Res<Ground>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cars: Cars,
    mut ball: Query<(Entity, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), (With<BallVisual>, Without<BallBeam>)>,
    mut beam: Query<(Entity, &mut Transform, &mut Visibility), (With<BallBeam>, Without<BallVisual>)>,
    mut shown: Local<(Option<WinRule>, f32)>,
) {
    let win = active_mode().rules.win;
    let on = matches!(win, WinRule::Goals | WinRule::Barrel | WinRule::Potato);
    let size = if win == WinRule::Potato { POTATO_SIZE.get() } else { super::ball::size() };
    let changed = *shown != (Some(win), size);
    if !on || changed {
        for e in ball.iter().map(|b| b.0).chain(beam.iter().map(|b| b.0)) {
            commands.entity(e).despawn_recursive();
        }
        *shown = if on { (Some(win), size) } else { (None, 0.0) };
        if on {
            let mesh = match win {
                WinRule::Barrel => barrel_mesh(size),
                WinRule::Potato => potato_mesh(size),
                _ => ball_mesh(size),
            };
            let skin = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.55, ..default() });
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(skin), Transform::default(), Visibility::Hidden, BallVisual));
            let light = materials.add(StandardMaterial {
                base_color: Color::srgba(1.0, 0.82, 0.25, 0.28),
                alpha_mode: AlphaMode::Add,
                unlit: true,
                ..default()
            });
            commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.35, 1.0))), MeshMaterial3d(light), Transform::default(), Visibility::Hidden, bevy::pbr::NotShadowCaster, BallBeam));
        }
        return;
    }
    let (Ok((_, mut tf, mut vis, skin)), Ok((_, mut beam_tf, mut beam_vis))) = (ball.get_single_mut(), beam.get_single_mut()) else { return };
    let dt = time.delta_secs();
    let show = |on: bool| if on { Visibility::Visible } else { Visibility::Hidden };
    vis.set_if_neq(show(game.ball.out()));
    beam_vis.set_if_neq(show(game.ball.phase == BallPhase::Free));
    match game.ball.phase {
        BallPhase::Waiting => {}
        BallPhase::Free => {
            // (lissée : en réseau, sa place arrive 30 fois par seconde)
            let goal = game.ball.pos;
            let far = tf.translation.distance(goal) > 5.0;
            tf.translation = if far { goal } else { tf.translation.lerp(goal, 1.0 - (-25.0 * dt).exp()) };
            tf.scale = Vec3::ONE;
            let v = game.ball.vel;
            let spin = Vec3::new(v.z, 0.0, -v.x) / (size * 0.5) * dt;
            tf.rotation = (Quat::from_scaled_axis(spin) * tf.rotation).normalize();
            let h = BALL_BEAM.get();
            let floor = ground.terrain.height(goal.x, goal.z);
            *beam_tf = Transform::from_xyz(tf.translation.x, floor + h * 0.5, tf.translation.z).with_scale(Vec3::new(1.0, h.max(0.01), 1.0));
        }
        BallPhase::Carried => {
            let holder = game.ball.holder;
            let at = cars.iter().find(|c| c.2.map(|d| d.slot).or(c.3.map(|r| r.index)) == Some(holder)).map_or(game.ball.pos, |c| c.1.translation);
            tf.translation = at + Vec3::Y * (TEAM_MARK_HEIGHT.get() + 0.85);
            tf.scale = Vec3::splat(0.75);
            if win == WinRule::Potato {
                // (elle palpite de plus en plus vite, et rougit)
                let heat = super::show::potato_heat(&game);
                let beat = (time.elapsed_secs_wrapped() * (4.0 + 22.0 * heat * heat)).sin() * 0.5 + 0.5;
                tf.scale = Vec3::splat(1.0 + 0.3 * heat * beat);
                if let Some(m) = materials.get_mut(&skin.0) {
                    m.emissive = LinearRgba::rgb(5.0, 0.7, 0.05) * (heat * heat * beat);
                }
            }
            tf.rotation = Quat::from_rotation_y(time.elapsed_secs() * 2.5);
        }
    }
}

/// Retour aux menus : plus rien de tout ça
pub(crate) fn hide_marks(mut commands: Commands, marks: Query<Entity, With<TeamMark>>, mut ball: Query<&mut Visibility, Or<(With<BallVisual>, With<BallBeam>)>>) {
    for e in &marks {
        commands.entity(e).despawn_recursive();
    }
    for mut v in &mut ball {
        v.set_if_neq(Visibility::Hidden);
    }
}
