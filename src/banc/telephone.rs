//! BANC_ESSAIS="s,cas,cas..." : ce qui coûte cher à dessiner. Toutes les `s`
//! secondes, on retire autre chose de l'image et on écrit les images/s
//! (ligne ESSAI). Fait pour le téléphone (`outils/exporter_android.py banc`),
//! marche aussi sur PC.
//!
//! Cas : tout (rien de retiré), ciel, lumieres, sol, objets (tout sauf le
//! sol), vide (aucun modèle), station (toute), modele (son modèle seul), halos,
//! boosters, tremplins, decor, bouge (ce qui bouge dans le décor), fixe (le
//! reste du décor), loin (ses petits objets à plus de 60 m) ; lampes (celles de la station, retirées pour de bon : à
//! mettre en dernier ; direct : sans l'image à part de `last_pass.rs`).

use crate::world::station_lights::{GlowMaterial, StationLamp};
use crate::world::surface::GroundMaterial;
use crate::*;
use bevy::core_pipeline::Skybox;
use bevy::render::view::NoFrustumCulling;

#[derive(Default)]
pub(super) struct Trial {
    index: usize,
    since: f32,
    frames: u32,
    /// Ce qu'on a caché, et comment c'était
    hidden: Vec<(Entity, Visibility)>,
}

#[allow(clippy::type_complexity)]
pub(super) fn trials(
    time: Res<Time<Real>>,
    screen: Res<State<AppState>>,
    mut commands: Commands,
    mut t: Local<Trial>,
    skies: Query<Entity, With<Skybox>>,
    lights: Query<Entity, Or<(With<PointLight>, With<SpotLight>)>>,
    ground: Query<Entity, With<MeshMaterial3d<GroundMaterial>>>,
    meshes: Query<(Entity, Has<MeshMaterial3d<GroundMaterial>>), With<Mesh3d>>,
    mut visible: Query<&mut Visibility>,
    unculled: Query<(), With<NoFrustumCulling>>,
    (stations, lamps, glows): (Query<Entity, With<StationEntity>>, Query<Entity, With<StationLamp>>, Query<Entity, With<MeshMaterial3d<GlowMaterial>>>),
    (movers, bounds, eyes): (Query<Entity, With<crate::world::scenery::Mover>>, Query<(Entity, &GlobalTransform, &bevy::render::primitives::Aabb), With<Mesh3d>>, Query<&GlobalTransform, With<PlayerView>>),
    (pads, jumps, scenery, parents): (Query<Entity, With<BoostPadEntity>>, Query<Entity, With<TremplinEntity>>, Query<Entity, With<crate::world::scenery::SceneryEntity>>, Query<&Parent>),
) {
    if *screen.get() != AppState::Playing && !in_sandbox() {
        return;
    }
    let all = std::env::var("BANC_ESSAIS").unwrap_or_default();
    let mut parts = all.split(',').map(str::trim);
    let step: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(6.0);
    let cases: Vec<&str> = parts.collect();
    let now = time.elapsed_secs();
    if t.since == 0.0 {
        // (10 s pour charger le circuit et préparer les shaders)
        t.since = now + 10.0;
        println!("ESSAI objets={} sol={} lumieres={} sans_tri={}", meshes.iter().count(), ground.iter().count(), lights.iter().count(), unculled.iter().count());
    }
    let Some(case) = cases.get(t.index) else { return };
    // (la première seconde de chaque cas ne compte pas)
    let warm = 1.0;
    if now >= t.since + step {
        let fps = t.frames as f32 / (now - t.since - warm);
        println!("ESSAI {case} images/s={fps:.1} ({:.1} ms)", 1000.0 / fps.max(0.01));
        (t.index, t.since, t.frames) = (t.index + 1, now, 0);
        for (e, v) in std::mem::take(&mut t.hidden) {
            if let Ok(mut now) = visible.get_mut(e) {
                *now = v;
            }
        }
        return;
    }
    if now < t.since {
        return;
    }
    if now > t.since + warm {
        t.frames += 1;
    }
    crate::config::last_pass::DIRECT.store(*case == "direct", std::sync::atomic::Ordering::Relaxed);
    let targets: Vec<Entity> = match *case {
        "ciel" => {
            for e in &skies {
                commands.entity(e).remove::<Skybox>();
            }
            vec![]
        }
        "lumieres" => lights.iter().collect(),
        "sol" => ground.iter().collect(),
        "objets" => meshes.iter().filter(|m| !m.1).map(|m| m.0).collect(),
        "decor" => scenery.iter().collect(),
        // (une pièce suit ce à quoi elle est accrochée)
        "bouge" => movers.iter().collect(),
        "fixe" => scenery.iter().filter(|e| !movers.contains(*e) && !parents.iter_ancestors(*e).any(|p| movers.contains(p))).collect(),
        "loin" => {
            let eye = eyes.iter().next().map_or(Vec3::ZERO, |e| e.translation());
            let far = |(_, at, b): &(Entity, &GlobalTransform, &bevy::render::primitives::Aabb)| Vec3::from(b.half_extents).length() * at.compute_transform().scale.max_element() < 2.5 && at.translation().distance(eye) > 60.0;
            let ours = |e: Entity| scenery.contains(e) || parents.iter_ancestors(e).any(|p| scenery.contains(p));
            bounds.iter().filter(far).map(|b| b.0).filter(|e| ours(*e)).collect()
        }
        "station" => stations.iter().collect(),
        "boosters" => pads.iter().collect(),
        "tremplins" => jumps.iter().collect(),
        "halos" => glows.iter().collect(),
        "modele" => meshes.iter().map(|m| m.0).filter(|e| !glows.contains(*e) && parents.iter_ancestors(*e).any(|p| stations.contains(p))).collect(),
        "lampes" => {
            for e in &lamps {
                commands.entity(e).despawn_recursive();
            }
            vec![]
        }
        "vide" => meshes.iter().map(|m| m.0).collect(),
        _ => vec![],
    };
    for e in targets {
        if let Ok(mut v) = visible.get_mut(e) {
            if *v != Visibility::Hidden {
                t.hidden.push((e, *v));
                *v = Visibility::Hidden;
            }
        }
    }
}

/// BANC_TEMPS=1 : temps passé à chaque étape d'une image (ligne TEMPS, en ms),
/// toutes les 5 secondes
#[derive(Resource)]
struct Laps {
    last: Instant,
    end: Instant,
    sums: Vec<(&'static str, f32)>,
    frames: u32,
    since: Instant,
}

impl Laps {
    fn add(&mut self, name: &'static str, from: Instant) {
        let ms = from.elapsed().as_secs_f32() * 1000.0;
        match self.sums.iter_mut().find(|s| s.0 == name) {
            Some(s) => s.1 += ms,
            None => self.sums.push((name, ms)),
        }
    }
}

fn mark(name: &'static str) -> impl FnMut(ResMut<Laps>) {
    move |mut laps: ResMut<Laps>| {
        let from = laps.last;
        laps.add(name, from);
        laps.last = Instant::now();
    }
}

pub(super) fn plug_times(app: &mut App) {
    let now = Instant::now();
    app.insert_resource(Laps { last: now, end: now, sums: vec![], frames: 0, since: now });
    use GameSet::*;
    app.add_systems(First, |mut l: ResMut<Laps>| {
        // (entre deux images : attente de l'affichage)
        let end = l.end;
        l.add("attente", end);
        l.last = Instant::now();
    });
    app.add_systems(PreUpdate, mark("pre").after(bevy::input::InputSystem));
    app.add_systems(Update, mark("avant").before(Input));
    app.add_systems(Update, mark("input").after(Input).before(NetReceive));
    app.add_systems(Update, mark("reseau").after(NetReceive).before(Truck));
    app.add_systems(Update, mark("camion").after(Truck).before(Items));
    app.add_systems(Update, mark("objets").after(Items).before(Physics));
    app.add_systems(Update, mark("physique").after(Physics).before(VehicleVisuals));
    app.add_systems(Update, mark("roues").after(VehicleVisuals).before(Camera));
    app.add_systems(Update, mark("envoi").after(NetSend).before(ItemVisuals));
    app.add_systems(Update, mark("objets_vus").after(ItemVisuals).before(Terrain));
    app.add_systems(Update, mark("fumee").after(crate::fx::smoke_field::update_smoke_field).before(Terrain));
    app.add_systems(Update, mark("creuser").after(ramp_grooves).before(update_terrain_meshes));
    app.add_systems(Update, mark("maillage_sol").after(update_terrain_meshes).before(animate_grass));
    app.add_systems(Update, mark("herbe").after(Terrain).before(Hud));
    app.add_systems(Update, mark("hud").after(Hud));
    app.add_systems(PostUpdate, mark("fin_update").before(bevy::transform::TransformSystem::TransformPropagate));
    app.add_systems(Last, |mut l: ResMut<Laps>| {
        let from = l.last;
        l.add("post", from);
        l.end = Instant::now();
        l.frames += 1;
        if l.since.elapsed().as_secs_f32() > 5.0 {
            let n = l.frames as f32;
            let list: Vec<String> = l.sums.iter().map(|(k, v)| format!("{k}={:.1}", v / n)).collect();
            println!("TEMPS {:.1} images/s {}", n / l.since.elapsed().as_secs_f32(), list.join(" "));
            l.sums.clear();
            (l.frames, l.since) = (0, Instant::now());
        }
    });
}
