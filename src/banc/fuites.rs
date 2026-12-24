//! BANC_PARTIES="nombre,secondes" : enchaîne des parties (retour au menu entre
//! deux, une fois sur deux) et écrit toutes les 5 s ce qui existe. Ce qui reste
//! d'une partie à la suivante est une fuite. Se ferme tout seul.

use super::simulation::env_or;
use crate::ai::MatchSetup;
use crate::*;

#[derive(Default)]
pub(super) struct Watch {
    match_n: u32,
    /// Temps dans l'état en cours, images comptées, dernier relevé
    t: f32,
    frames: u32,
    since: f32,
    next: f32,
    in_menu: bool,
    before: HashMap<String, usize>,
}

/// Composants présents dans le monde, et combien de fois
fn census(world: &World) -> HashMap<String, usize> {
    let mut n: HashMap<String, usize> = HashMap::new();
    for a in world.archetypes().iter().filter(|a| !a.is_empty()) {
        for c in a.components() {
            if let Some(info) = world.components().get_info(c) {
                *n.entry(info.name().to_string()).or_default() += a.len();
            }
        }
    }
    n
}

pub(super) fn chain_matches(world: &mut World, mut w: Local<Watch>) {
    let spec: Vec<f32> = env_or("BANC_PARTIES", String::new()).split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let (count, length) = (spec.first().copied().unwrap_or(4.0) as u32, spec.get(1).copied().unwrap_or(20.0));
    let state = *world.resource::<State<AppState>>().get();
    let dt = world.resource::<Time<Real>>().delta_secs();
    if w.match_n == 0 {
        if state != AppState::Playing {
            return;
        }
        w.match_n = 1;
        w.next = 5.0;
    }
    w.t += dt;
    w.since += dt;
    w.frames += 1;
    if !w.in_menu && w.t >= w.next {
        let now = census(world);
        let fps = w.frames as f32 / w.since;
        println!(
            "PARTIE {} t={:.0} FPS={fps:.0} entites={} maillages={} matieres={} images={} fumee={}",
            w.match_n,
            w.t,
            world.entities().len(),
            world.resource::<Assets<Mesh>>().len(),
            world.resource::<Assets<StandardMaterial>>().len(),
            world.resource::<Assets<Image>>().len(),
            world.resource::<crate::fx::smoke_field::SmokeField>().brick_count(),
        );
        // premier relevé de chaque partie : ce qui a grandi depuis celui de la partie d'avant
        if w.next == 5.0 {
            let mut grown: Vec<(i64, &String)> = now.iter().map(|(k, v)| (*v as i64 - w.before.get(k).copied().unwrap_or(0) as i64, k)).filter(|(d, _)| *d > 3).collect();
            grown.sort_by(|a, b| b.0.cmp(&a.0));
            if w.match_n > 1 {
                for (d, k) in grown.iter().take(12) {
                    println!("   +{d} {k}");
                }
            }
            w.before = now;
        }
        w.next += 5.0;
        w.frames = 0;
        w.since = 0.0;
    }
    if w.in_menu {
        if w.t > 1.0 {
            w.in_menu = false;
        } else {
            return;
        }
    } else if w.t < length {
        return;
    } else if w.match_n >= count {
        world.send_event(AppExit::Success);
        return;
    } else if w.match_n % 2 == 1 {
        // par le menu, comme « Quitter la partie »
        world.resource_mut::<MatchSetup>().end_match();
        world.resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
        (w.in_menu, w.t) = (true, 0.0);
        return;
    }
    // nouvelle partie, comme « Rejouer »
    for mut car in world.query_filtered::<&mut DrivenCar, With<LocalCar>>().iter_mut(world) {
        car.placed_as = None;
        car.out = false;
    }
    world.resource_mut::<MatchSetup>().start_match();
    world.resource_mut::<NextState<AppState>>().set(AppState::Playing);
    w.match_n += 1;
    (w.t, w.next, w.frames, w.since) = (0.0, 5.0, 0, 0.0);
}
