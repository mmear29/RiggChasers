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
    mut ball: Query<(Entity, &mut Transform, &mut Visibility), (With<BallVisual>, Without<BallBeam>)>,
    mut beam: Query<(Entity, &mut Transform, &mut Visibility), (With<BallBeam>, Without<BallVisual>)>,
    mut size: Local<f32>,
) {
    let on = active_mode().rules.win == WinRule::Goals;
    let changed = *size != BALL_SIZE.get();
    if !on || changed {
        for e in ball.iter().map(|b| b.0).chain(beam.iter().map(|b| b.0)) {
            commands.entity(e).despawn_recursive();
        }
        *size = if on { BALL_SIZE.get() } else { 0.0 };
        if on {
            let skin = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.55, ..default() });
            commands.spawn((Mesh3d(meshes.add(ball_mesh(*size))), MeshMaterial3d(skin), Transform::default(), Visibility::Hidden, BallVisual));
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
    let (Ok((_, mut tf, mut vis)), Ok((_, mut beam_tf, mut beam_vis))) = (ball.get_single_mut(), beam.get_single_mut()) else { return };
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
            let spin = Vec3::new(v.z, 0.0, -v.x) / (BALL_SIZE.get() * 0.5) * dt;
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
