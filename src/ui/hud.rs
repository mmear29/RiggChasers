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
    car: Query<(Entity, &Health, &Lives), With<LocalCar>>,
    carried: Query<&LooseVoxel, With<Trailing>>,
    mut pips: Query<(&HpPip, &mut BackgroundColor)>,
    mut lives_text: Query<&mut Text, With<LivesText>>,
) {
    let Ok((me, health, lives)) = car.get_single() else { return };
    if let Ok(mut t) = lives_text.get_single_mut() {
        let hearts = lives.hearts();
        // voxels ramassés qu'on traîne (à rapporter au camion)
        let n = carried.iter().filter(|lv| lv.owner == me).count();
        let mut want = if n > 0 { format!("Vies  {hearts}     Voxels  {n}") } else { format!("Vies  {hearts}") };
        // garé sur le plateau, mais quelqu'un y était avant nous
        if health.heal_blocked {
            want.push_str("     Plateau occupé !");
        }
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
    car: Query<(&VehicleBody, &Health, &Inventory, &RaceProgress, Option<&PlayerProfile>), With<LocalCar>>,
    mut hud: Query<&mut Text, (With<Hud>, Without<InvCounter>)>,
    mut counters: Query<(&InvCounter, &mut Text, &mut TextFont), Without<Hud>>,
    mut hud_vis: Query<&mut Visibility, With<Hud>>,
    settings: Res<Settings>,
    fonts: Res<HudFonts>,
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
    // concerné (la barre de vie et les objets restent affichés)
    if let Ok(mut vis) = hud_vis.get_single_mut() {
        let want = if settings.hide_hud { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
    }
    let (Ok((body, health, inv, race, profile)), Ok(mut text)) = (car.get_single(), hud.get_single_mut()) else {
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
        Zone::Use if race.use_armed => "ZONE ROUGE : clic gauche pour utiliser l'objet choisi (molette pour choisir)",
        Zone::Use => "ZONE ROUGE : objets bloques (il faut y entrer depuis la zone grise)",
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

    for (counter, mut ctext, mut cfont) in &mut counters {
        let count = |n: u8| if powers.items_unlimited { "∞".to_string() } else { n.to_string() };
        let label = match counter.0 {
            ItemKind::Booster => format!("Booster x{}", count(inv.booster)),
            ItemKind::Oil => format!("Huile x{}", count(inv.oil)),
            ItemKind::Rocket => format!("Roquette x{}", count(inv.rocket)),
            ItemKind::Mine => format!("Mine x{}", count(inv.mine)),
            ItemKind::Shield => format!("Bouclier x{}", count(inv.shield)),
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

/// Touche « ² » (sous Échap, à gauche du 1) : affiche ou masque le texte
/// blanc du HUD (même réglage que « Masquer le HUD » dans les paramètres)
pub(crate) fn toggle_hud_key(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<Settings>) {
    if keys.just_pressed(KeyCode::Backquote) {
        settings.hide_hud = !settings.hide_hud;
    }
}
