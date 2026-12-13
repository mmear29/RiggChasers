//! HUD de course : infos, objets, barre de vie, vies.

use crate::*;

#[derive(Component)]
pub(crate) struct Hud;

/// Un des trois compteurs d'inventaire affichés en bas à droite.
#[derive(Component)]
pub(crate) struct InvCounter(pub(crate) ItemKind);

/// Polices du HUD : la grasse sert à mettre en avant l'objet sélectionné.
/// (Fichiers dans `assets/fonts/`, à côté de Cargo.toml.)
#[derive(Resource)]
pub(crate) struct HudFonts {
    pub(crate) regular: Handle<Font>,
    pub(crate) bold: Handle<Font>,
}

pub(crate) fn fmt_time(t: Option<f32>) -> String {
    t.map_or("--".to_string(), |t| format!("{t:.2}s"))
}

/// Un carré de la barre de vie (son numéro, 0..MAX_HP)
#[derive(Component)]
pub(crate) struct HpPip(pub(crate) i32);

/// Texte des vies restantes (cœurs pleins / vides)
#[derive(Component)]
pub(crate) struct LivesText;

pub(crate) fn update_hp_bar(
    car: Query<(&Health, &Lives), With<LocalCar>>,
    mut pips: Query<(&HpPip, &mut BackgroundColor)>,
    mut lives_text: Query<&mut Text, With<LivesText>>,
) {
    let Ok((health, lives)) = car.get_single() else { return };
    if let Ok(mut t) = lives_text.get_single_mut() {
        let hearts: String = (0..START_LIVES)
            .map(|i| if i < lives.0 { "♥" } else { "♡" })
            .collect::<Vec<_>>()
            .join(" ");
        let want = format!("Vies  {hearts}");
        if t.0 != want {
            t.0 = want;
        }
    }
    for (pip, mut bg) in &mut pips {
        let want = if pip.0 < health.hp { HP_GREEN } else { HP_RED };
        if bg.0 != want {
            bg.0 = want;
        }
    }
}

pub(crate) fn update_hud(
    net: Res<Net>,
    car: Query<(&VehicleBody, &Health, &Inventory, &RaceProgress), With<LocalCar>>,
    mut hud: Query<&mut Text, (With<Hud>, Without<InvCounter>)>,
    mut counters: Query<(&InvCounter, &mut Text, &mut TextFont), Without<Hud>>,
    mut hud_vis: Query<&mut Visibility, With<Hud>>,
    settings: Res<Settings>,
    fonts: Res<HudFonts>,
) {
    // Paramètre "masquer le HUD" : seul le texte blanc en haut à gauche est
    // concerné (la barre de vie et les objets restent affichés)
    if let Ok(mut vis) = hud_vis.get_single_mut() {
        let want = if settings.hide_hud { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
    }
    let (Ok((body, health, inv, race)), Ok(mut text)) = (car.get_single(), hud.get_single_mut()) else {
        return;
    };
    let players = net.remote.len() + 1;
    let status = match (net.role, net.my_index) {
        (Role::Host, _) => format!("HOTE (UDP {PORT}) - {players} joueur(s)"),
        (Role::Client(_), None) => "Connexion a l'hote...".to_string(),
        (Role::Client(_), Some(_)) => format!("Connecte - {players} joueur(s)"),
    };
    let zone_label = match race.zone {
        Zone::Pickup => "ZONE VERTE : Booster, Huile et Roquette recharges",
        Zone::Neutral => "Zone neutre",
        Zone::Use if race.use_armed => "ZONE ROUGE : molette (ou 1/2/3) pour choisir, clic gauche pour utiliser",
        Zone::Use => "ZONE ROUGE : objets bloques (il faut y entrer depuis la zone grise)",
    };
    let health_label = if body.flipped && !health.dead {
        "VOITURE RETOURNEE - appuie sur ESPACE pour la remettre sur la piste".to_string()
    } else if health.dead {
        format!(
            "VOITURE HORS SERVICE - reapparition dans {:.0}s (ESPACE pour reapparaitre tout de suite)",
            (RESPAWN_DELAY - health.dead_wait).max(0.0).ceil()
        )
    } else if health.immune > 0.0 {
        format!("{} PV - invulnerable {:.1}s", health.hp, health.immune)
    } else {
        format!("{} PV", health.hp)
    };
    text.0 = format!(
        "{status}\n{health_label}\nTour {}   Chrono {:.1}s\nDernier {}   Meilleur {}\n{} km/h\n{zone_label}\n\nFleches ou WASD/ZQSD pour conduire - Espace = frein a main",
        race.laps + 1,
        race.lap_time,
        fmt_time(race.last),
        fmt_time(race.best),
        (body.speed.abs() * 3.6) as i32,
    );

    for (counter, mut ctext, mut cfont) in &mut counters {
        let label = match counter.0 {
            ItemKind::Booster => format!("Booster x{}", inv.booster),
            ItemKind::Oil => format!("Huile x{}", inv.oil),
            ItemKind::Rocket => format!("Roquette x{}", inv.rocket),
        };
        // L'objet sélectionné : curseur devant, police grasse, plus grand.
        if counter.0 == inv.selected {
            ctext.0 = format!("▶ {label}");
            cfont.font = fonts.bold.clone();
            cfont.font_size = 30.0;
        } else {
            ctext.0 = label;
            cfont.font = fonts.regular.clone();
            cfont.font_size = 20.0;
        }
    }
}
