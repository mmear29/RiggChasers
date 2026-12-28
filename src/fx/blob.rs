//! Ombre douce sous les voitures et le camion quand les vraies ombres sont
//! éteintes (qualité basse, téléphone) : sans elle, ils semblent flotter.
//! Une petite nappe sombre par véhicule, qui épouse le sol, le plateau du
//! camion compris, et s'efface quand la voiture décolle.

use crate::*;

/// Points de la nappe, en largeur et en longueur
const NX: usize = 7;
const NZ: usize = 11;
/// De combien la nappe dépasse du véhicule (m)
const SPILL: f32 = 0.85;

/// La nappe d'un véhicule
#[derive(Component)]
pub(crate) struct BlobShadow(Entity);

#[derive(Resource)]
pub(crate) struct BlobMaterial(Handle<StandardMaterial>);

pub(crate) fn setup_blobs(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(BlobMaterial(materials.add(StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        depth_bias: 10.0,
        ..default()
    })));
}

fn blank() -> Mesh {
    let mut index = Vec::new();
    for j in 0..NZ - 1 {
        for i in 0..NX - 1 {
            let a = (j * NX + i) as u32;
            let b = a + NX as u32;
            index.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; NX * NZ])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; NX * NZ])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0, 1.0, 1.0, 0.0]; NX * NZ])
        .with_inserted_indices(Indices::U32(index))
}

/// Force de l'ombre à `p` (m) du milieu d'un véhicule de demi-tailles `half`
fn darkness(p: Vec2, half: Vec2) -> f32 {
    let core = half - 0.15;
    let d = (p.abs() - core).max(Vec2::ZERO).length();
    let t = (d / (0.15 + SPILL)).min(1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Une nappe par véhicule visible, remise sous lui à chaque image
#[allow(clippy::type_complexity)]
pub(crate) fn update_blobs(
    mut commands: Commands,
    graphics: Res<Graphics>,
    ground: Res<Ground>,
    material: Res<BlobMaterial>,
    mut meshes: ResMut<Assets<Mesh>>,
    vehicles: Query<(Entity, &Transform, &Visibility, Option<&CarModel>), (Or<(With<CarModel>, With<Truck>)>, Without<BlobShadow>)>,
    views: Query<&GlobalTransform, With<PlayerView>>,
    mut blobs: Query<(Entity, &BlobShadow, &Mesh3d, &mut Transform, &mut Visibility)>,
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
) {
    let force = BLOB_SHADOW.get();
    let on = !graphics.shadows && force > 0.0 && world_running(screen, ret);
    let mut covered: Vec<Entity> = Vec::new();
    for (e, blob, mesh, mut at, mut vis) in &mut blobs {
        let Some((car, tf, seen, model)) = vehicles.get(blob.0).ok().filter(|_| on) else {
            commands.entity(e).despawn();
            continue;
        };
        covered.push(car);
        let p = tf.translation;
        let near = views.iter().any(|v| v.translation().distance_squared(p) < BLOB_DISTANCE.get().powi(2));
        let show = if near && *seen != Visibility::Hidden { Visibility::Inherited } else { Visibility::Hidden };
        vis.set_if_neq(show);
        if show == Visibility::Hidden {
            continue;
        }
        // demi-tailles, et milieu le long du véhicule (l'avant est vers -Z)
        let (half, mid) = match model {
            Some(m) => {
                let (hw, _, _, zf, zr) = car_dims(m.0).body;
                (Vec2::new(hw, (zr - zf) * 0.5), (zf + zr) * 0.5)
            }
            None => (Vec2::new(TRUCK_HALF_WIDTH, (TRUCK_BED_LEN + TRUCK_CAB_LEN) * 0.5), -TRUCK_RAMP_LEN - (TRUCK_BED_LEN + TRUCK_CAB_LEN) * 0.5),
        };
        // ce qui la porte : le sol, une rampe ou le plateau (le camion, lui, ne compte que le sol)
        let floor = |x: f32, z: f32| if model.is_some() { ground_support_at_y(&ground, x, z, p.y + 0.45).0 } else { ground.fixed_height(x, z) };
        // (toujours à plat, même si la voiture est couchée)
        let ahead = tf.forward().as_vec3().xz().normalize_or(Vec2::NEG_Y);
        let turn = Quat::from_rotation_y((-ahead.x).atan2(-ahead.y));
        let base = floor(p.x, p.z);
        // (le milieu du camion n'est pas son origine)
        let lift = if model.is_some() { (p.y - base).max(0.0) } else { 0.0 };
        let fade = force / (1.0 + lift * 1.6);
        let grow = 1.0 + (lift * 0.12).min(0.5);
        *at = Transform { translation: Vec3::new(p.x, base, p.z), rotation: turn, scale: Vec3::ONE };
        let Some(mesh) = meshes.get_mut(&mesh.0) else { continue };
        let (mut pos, mut col) = (Vec::with_capacity(NX * NZ), Vec::with_capacity(NX * NZ));
        let reach = half + SPILL;
        for j in 0..NZ {
            for i in 0..NX {
                let q = Vec2::new(i as f32 / (NX - 1) as f32 * 2.0 - 1.0, j as f32 / (NZ - 1) as f32 * 2.0 - 1.0) * reach;
                let local = Vec3::new(q.x * grow, 0.0, q.y * grow + mid);
                let w = turn * local;
                let h = floor(p.x + w.x, p.z + w.z) - base;
                // (au bord du plateau, l'ombre ne coule pas le long du camion)
                let falls = model.is_some() && h.abs() > 0.5 + half.y * 0.4;
                pos.push([local.x, if falls { 0.0 } else { h } + 0.045, local.z]);
                col.push([1.0, 1.0, 1.0, if falls { 0.0 } else { darkness(q, half) * fade }]);
            }
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    }
    if !on {
        return;
    }
    for (car, ..) in &vehicles {
        if !covered.contains(&car) {
            commands.spawn((
                BlobShadow(car),
                Mesh3d(meshes.add(blank())),
                MeshMaterial3d(material.0.clone()),
                Transform::default(),
                Visibility::Hidden,
                bevy::pbr::NotShadowCaster,
                bevy::render::view::NoFrustumCulling,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_in_the_middle_and_gone_at_the_edge() {
        let half = Vec2::new(0.9, 1.9);
        assert_eq!(darkness(Vec2::ZERO, half), 1.0);
        assert!(darkness(half, half) > 0.6 && darkness(half, half) < 1.0);
        assert_eq!(darkness(half + SPILL, half), 0.0);
    }
}
