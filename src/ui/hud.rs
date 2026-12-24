//! Texte d'informations en haut à gauche (touche « ² ») et polices des menus.
//! Le HUD de course est dans `race_hud.rs`.

use crate::*;

#[derive(Component)]
pub(crate) struct Hud;

/// Polices des menus : normale et grasse.
/// (Fichiers dans `assets/fonts/`, à côté de Cargo.toml.)
#[derive(Resource)]
pub(crate) struct HudFonts {
    pub(crate) regular: Handle<Font>,
    pub(crate) bold: Handle<Font>,
}

pub(crate) fn fmt_time(t: Option<f32>) -> String {
    t.map_or("--".to_string(), |t| format!("{t:.2}s"))
}

pub(crate) fn update_hud(
    net: Res<Net>,
    car: Query<(&VehicleBody, &Health, &RaceProgress, Option<&PlayerProfile>), With<LocalCar>>,
    mut hud: Query<&mut Text, With<Hud>>,
    mut hud_vis: Query<&mut Visibility, With<Hud>>,
    settings: Res<Settings>,
    real: Res<Time<Real>>,
    mut fps_acc: Local<(f32, u32, f32)>,
) {
    // images par seconde : on compte les images pendant une seconde,
    // et le chiffre affiché n'est mis à jour qu'une fois par seconde
    let (ref mut elapsed, ref mut frames, ref mut shown) = *fps_acc;
    *elapsed += real.delta_secs();
    *frames += 1;
    if *elapsed >= 1.0 {
        *shown = *frames as f32 / *elapsed;
        *elapsed = 0.0;
        *frames = 0;
    }
    let fps = *shown;
    // Paramètre "masquer le HUD" : seul le texte blanc en haut à gauche est
    // concerné (le HUD de course reste affiché)
    if let Ok(mut vis) = hud_vis.get_single_mut() {
        let want = if settings.hide_hud { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
    }
    let (Ok((body, health, race, profile)), Ok(mut text)) = (car.get_single(), hud.get_single_mut()) else {
        return;
    };
    let players = net.remote.len() + 1;
    let status = match (net.role, net.my_index) {
        (Role::Host, _) => format!("HOTE (UDP {PORT}) - {players} joueur(s)"),
        (Role::Client(_), None) => "Connexion a l'hote...".to_string(),
        (Role::Client(_), Some(_)) => format!("Connecte - {players} joueur(s)"),
    };
    let powers = profile.map(|p| p.powers()).unwrap_or_default();
    let zone_label = match race.zone {
        _ if powers.items_anywhere => "Objets utilisables partout : clic gauche (molette pour choisir)",
        Zone::Pickup => "ZONE VERTE : Booster, Huile et Roquette recharges",
        Zone::Neutral => "Zone neutre",
        Zone::Use => "ZONE ROUGE : clic gauche pour utiliser l'objet choisi (molette pour choisir)",
    };
    let health_label = if body.flipped && !health.dead {
        "VOITURE RETOURNEE - appuie sur ESPACE pour la remettre sur la piste".to_string()
    } else if health.dead {
        format!(
            "VOITURE HORS SERVICE - reapparition dans {:.0}s (ESPACE pour reapparaitre tout de suite)",
            (RESPAWN_DELAY.get() - health.dead_wait).max(0.0).ceil()
        )
    } else if health.immune > 0.0 {
        format!("{} PV - invulnerable {:.1}s", health.hp, health.immune)
    } else {
        format!("{} PV", health.hp)
    };
    // mode en cours (et nombre de tours à faire s'il se gagne aux tours)
    let mode = active_mode();
    let laps_goal = if mode.rules.win == WinRule::Laps { format!("/{}", mode.rules.laps) } else { String::new() };
    let mut status = format!("{status}   [{}]", mode.name);
    // profil spécial du joueur (essai depuis l'éditeur...)
    if let Some(p) = profile.filter(|p| p.0 != ProfileKind::Joueur) {
        status.push_str(&format!("   PROFIL {}", p.0.name().to_uppercase()));
        if p.powers().car_swap {
            status.push_str(&format!(" (1-{} = changer de voiture)", car_count().min(9)));
        }
    }
    text.0 = format!(
        "{status}   {:.0} FPS\n{health_label}\nTour {}{laps_goal}   Chrono {:.1}s\nDernier {}   Meilleur {}\n{} km/h\n{zone_label}\n\nFleches ou WASD/ZQSD pour conduire - Espace = frein a main - touche sous Echap = afficher/masquer ce texte",
        fps,
        race.laps + 1,
        race.lap_time,
        fmt_time(race.last),
        fmt_time(race.best),
        (body.speed.abs() * 3.6) as i32,
    );
}

/// Touche « ² » (sous Échap, à gauche du 1) : affiche ou masque le texte
/// blanc du HUD (même réglage que « Masquer le HUD » dans les paramètres)
pub(crate) fn toggle_hud_key(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<Settings>) {
    if keys.just_pressed(KeyCode::Backquote) {
        settings.hide_hud = !settings.hide_hud;
    }
}
