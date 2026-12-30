//! Boue et étincelles des rampes du camion. Dans la boue de la zone rouge, des
//! mottes partent de chaque côté des planches et cachent l'endroit où elles
//! s'enfoncent dans le sol, surtout dans les sillons des tours d'avant. Sur le
//! sol dur de la zone neutre, ce sont des étincelles.
//!
//! C'est du décor : aucun effet sur la conduite, et rien en réseau (chacun le
//! calcule d'après le camion qu'il voit).

use crate::*;

#[derive(Resource)]
pub(crate) struct SplashAssets {
    cube: Handle<Mesh>,
    mats: [Handle<StandardMaterial>; 3],
    /// Étincelles sur le sol dur : jaune vif et orange, visibles en plein jour
    glow: [Handle<StandardMaterial>; 2],
}

/// Un bloc de boue en vol, puis posé au sol
#[derive(Component)]
pub(crate) struct MudBit {
    vel: Vec3,
    spin: Vec3,
    size: f32,
    age: f32,
    life: f32,
    landed: bool,
}

pub(crate) fn setup_splash(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let mats = [(); 3].map(|_| materials.add(StandardMaterial { perceptual_roughness: 0.75, reflectance: 0.25, ..default() }));
    let glow = [Color::linear_rgb(1.9, 0.85, 0.05), Color::linear_rgb(1.6, 0.32, 0.01)]
        .map(|base_color| materials.add(StandardMaterial { base_color, unlit: true, ..default() }));
    commands.insert_resource(SplashAssets { cube, mats, glow });
}

/// Sols de `soil_mix_at` : dur (béton de la zone neutre, routes ajoutées), boue
const HARD: usize = 1;
const MUD: usize = 2;

/// Une planche qui traîne sur un sol
struct Contact {
    /// Bout de la planche, au ras du sol
    tip: Vec3,
    /// Vers l'arrière du camion et vers sa droite, à plat
    back: Vec3,
    right: Vec3,
    /// Longueur de planche enfoncée (m), depuis le bout
    len: f32,
    /// Vitesse du bout (m/s), à plat
    vel: Vec3,
    /// Force : 0 à 1,5, selon la vitesse et la part de ce sol
    power: f32,
}

/// Mottes par seconde et par rampe, à pleine force
const BITS_PER_SEC: f32 = 230.0;

#[allow(clippy::too_many_arguments)]
pub(crate) fn ramp_splashes(
    time: Res<Time>,
    ground: Res<Ground>,
    assets: Res<SplashAssets>,
    trucks: Query<&Transform, With<Truck>>,
    ramps: Query<&TruckRamp>,
    bits: Query<(), With<MudBit>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<[Option<Vec3>; 2]>,
    (mut due, mut tint, mut seed): (Local<[f32; 2]>, Local<Option<Vec3>>, Local<u32>),
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return; // en pause : tout reste en place
    }
    // la couleur du sol de la zone rouge, dans chaque décor
    let color = ground_palette()[3];
    if *tint != Some(color) {
        *tint = Some(color);
        for (h, shade) in assets.mats.iter().zip([1.3, 1.05, 0.8]) {
            if let Some(m) = materials.get_mut(h) {
                let c = color * shade;
                m.base_color = Color::linear_rgb(c.x, c.y, c.z);
            }
        }
    }
    let mut contacts: [Option<Contact>; 2] = [None, None];
    match trucks.get_single() {
        Ok(tf) => {
            for ramp in &ramps {
                let k = ramp.index.min(1);
                contacts[k] = contact(tf, ramp, &ground, MUD, &mut last[k], dt);
            }
        }
        Err(_) => *last = [None, None],
    }

    let mut budget = RAMP_MUD_MAX.get().saturating_sub(bits.iter().count());
    let amount = RAMP_MUD_AMOUNT.get();
    let up = RAMP_MUD_HEIGHT.get().max(0.0).sqrt(); // (hauteur d'un jet : carré de sa vitesse)
    for (k, c) in contacts.iter().enumerate() {
        let Some(c) = c else {
            due[k] = 0.0;
            continue;
        };
        due[k] += dt * amount * c.power * BITS_PER_SEC;
        while due[k] >= 1.0 {
            due[k] -= 1.0;
            if budget == 0 {
                continue;
            }
            budget -= 1;
            let mut r = || rand01(&mut seed);
            // sur les bords de la planche, là où elle entre dans la boue
            let side = if r() < 0.5 { -1.0 } else { 1.0 };
            let along = r() * c.len;
            // (une partie sort de sous le bout)
            let at_tip = r() < 0.35;
            let x = if at_tip { (r() - 0.5) * ramp_strip_w() } else { side * ramp_strip_w() * 0.5 };
            let from = c.tip + c.right * x - c.back * if at_tip { 0.0 } else { along };
            // (au ras du sol, plus haut au bord du sillon que dans son creux)
            let from = from.with_y(ground.terrain.height(from.x, from.z) + 0.04);
            let out = c.right * (side * (0.5 + 1.5 * r())) + c.back * r();
            let vel = out + Vec3::Y * ((1.3 + 1.6 * r()) * up) + c.vel * 0.78;
            let size = (0.6 + 0.8 * r()) * RAMP_MUD_SIZE.get();
            let spin = Vec3::new(r() - 0.5, r() - 0.5, r() - 0.5) * 14.0;
            let mat = (r() * 3.0) as usize % 3;
            commands.spawn((
                Mesh3d(assets.cube.clone()),
                MeshMaterial3d(assets.mats[mat].clone()),
                Transform::from_translation(from).with_scale(Vec3::splat(size)),
                MudBit { vel, spin, size, age: 0.0, life: 2.2, landed: false },
                bevy::pbr::NotShadowCaster,
            ));
        }
    }
}

fn contact(truck: &Transform, ramp: &TruckRamp, ground: &Ground, soil: usize, last: &mut Option<Vec3>, dt: f32) -> Option<Contact> {
    let on_plank = |s: f32| {
        truck.transform_point(Vec3::new(ramp.side * RAMP_STRIP_X, TRUCK_BED_HEIGHT - s * ramp.angle.sin(), -TRUCK_RAMP_LEN + s * ramp.angle.cos()))
    };
    let tip = on_plank(RAMP_STRIP_LEN);
    let moved = last.replace(tip).map_or(Vec3::ZERO, |l| tip - l);
    // (le camion a sauté à sa place en réseau, ou une nouvelle partie commence)
    if moved.length() > 3.0 {
        return None;
    }
    let vel = moved.with_y(0.0) / dt;
    let soft = soil_mix_at(tip.xz())[soil];
    if soft < 0.05 || vel.length() < 0.5 {
        return None;
    }
    // la partie de la planche qui touche le sol, depuis le bout (mesurée sur
    // le bord où le sol est le plus haut)
    let right = (truck.rotation * Vec3::X).with_y(0.0).normalize_or(Vec3::X);
    let back = (truck.rotation * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
    let buried = |s: f32| {
        [-0.5, 0.5].iter().any(|k| {
            let p = on_plank(s) + right * (k * ramp_strip_w());
            p.y - 0.25 < ground.terrain.height(p.x, p.z)
        })
    };
    if !buried(RAMP_STRIP_LEN) {
        return None;
    }
    let mut len = 0.0;
    while len < 2.0 && buried(RAMP_STRIP_LEN - len - 0.1) {
        len += 0.1;
    }
    let tip = tip.with_y(ground.terrain.height(tip.x, tip.z) + 0.03);
    let power = (vel.length() / 12.0).clamp(0.25, 1.5) * soft;
    Some(Contact { tip, back, right, len: len.max(0.25), vel, power })
}

/// Sur le sol dur de la zone neutre, les rampes raclent de temps en temps, au
/// hasard, chacune de son côté : une courte gerbe d'étincelles. C'est ce qui
/// trahit le camion invisible à cet endroit.
#[allow(clippy::type_complexity)]
pub(crate) fn ramp_scrapes(
    time: Res<Time>,
    mut commands: Commands,
    ground: Res<Ground>,
    (fx, assets): (Res<FxAssets>, Res<SplashAssets>),
    trucks: Query<&Transform, With<Truck>>,
    ramps: Query<&TruckRamp>,
    // (par rampe : place d'avant, attente avant la gerbe, temps de gerbe
    // restant, étincelles en attente)
    mut state: Local<[(Option<Vec3>, f32, f32, f32); 2]>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok(tf) = trucks.get_single() else { return };
    if dt <= 0.0 {
        return;
    }
    for ramp in &ramps {
        let (last, wait, left, due) = &mut state[ramp.index.min(1)];
        let Some(c) = contact(tf, ramp, &ground, HARD, last, dt) else {
            *left = 0.0;
            continue;
        };
        if *left <= 0.0 {
            *wait -= dt;
            if *wait > 0.0 {
                continue;
            }
            let (a, b) = RAMP_SCRAPE_EVERY.get();
            *wait = a + rand01(&mut seed) * (b - a).max(0.0);
            *left = RAMP_SCRAPE_TIME.get() * (0.5 + rand01(&mut seed));
        }
        *left -= dt;
        *due += RAMP_SCRAPE_SPARKS.get() * c.power * dt;
        let n = due.floor();
        *due -= n;
        // projetées vers l'arrière, comme sur un tremplin
        let dir = c.vel * 0.35 + c.back * 2.0 + Vec3::Y * 2.2;
        for _ in 0..n as usize {
            let across = c.right * ((rand01(&mut seed) - 0.5) * ramp_strip_w());
            let w = Vec3::new(rand01(&mut seed) - 0.5, rand01(&mut seed) * 0.8 - 0.1, rand01(&mut seed) - 0.5) * (2.0 + dir.length() * 0.7);
            let hot = (rand01(&mut seed) * 2.0) as usize % 2;
            commands.spawn((
                Mesh3d(fx.spark_mesh.clone()),
                MeshMaterial3d(assets.glow[hot].clone()),
                Transform::from_translation(c.tip + across),
                Spark { age: 0.0, life: 0.25 + rand01(&mut seed) * 0.4, vel: dir * (0.5 + rand01(&mut seed) * 0.8) + w },
                bevy::pbr::NotShadowCaster,
            ));
        }
    }
}

/// Vol, chute et fin des blocs de boue
pub(crate) fn update_mud_bits(time: Res<Time>, mut commands: Commands, ground: Res<Ground>, mut q: Query<(Entity, &mut MudBit, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    for (e, mut b, mut tf) in &mut q {
        b.age += dt;
        if b.age >= b.life {
            commands.entity(e).despawn();
            continue;
        }
        if !b.landed {
            b.vel.y -= 11.0 * dt;
            tf.translation += b.vel * dt;
            tf.rotation = Quat::from_scaled_axis(b.spin * dt) * tf.rotation;
            let p = tf.translation;
            let floor = ground.terrain.height(p.x, p.z);
            if p.y < floor && b.vel.y < 0.0 {
                // écrasé au sol
                b.landed = true;
                // (il ne traîne pas : la place est pour ceux qui volent)
                b.life = b.life.min(b.age + 0.5);
                tf.translation.y = floor;
                tf.rotation = Quat::IDENTITY;
            }
        }
        // il rapetisse à la fin, au lieu de disparaître d'un coup
        let k = ((b.life - b.age) / (b.life * 0.35)).min(1.0);
        tf.scale = if b.landed { Vec3::new(1.3, 0.5, 1.3) * b.size * k } else { Vec3::splat(b.size * k) };
    }
}

/// Événement « invisible » : le modèle du camion n'est plus dessiné (ni son
/// ombre). Ses bruits, ses fumées, la boue et les étincelles restent, et on
/// peut toujours lui rentrer dedans ou monter dessus.
// (bac à sable : pas de camion)
pub(crate) fn hide_truck(ev: Res<TruckEvent>, mut trucks: Query<&mut Visibility, With<Truck>>) {
    for mut vis in &mut trucks {
        vis.set_if_neq(if ev.ghost() || in_sandbox() { Visibility::Hidden } else { Visibility::Inherited });
    }
}
