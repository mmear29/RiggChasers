//! Menu de debug détaché : une vraie fenêtre de Windows, à poser sur un autre
//! écran pendant qu'on joue. Son contenu est celui du menu dans le jeu
//! (`debug_menu.rs`) ; ici, on ne fait qu'ouvrir, placer et fermer la fenêtre.
//!
//! Pas de caméra : egui remplit la fenêtre à lui seul.

use super::debug_menu::DebugMenu;
use crate::*;
use bevy::window::{Monitor, PresentMode, PrimaryWindow, WindowCloseRequested, WindowLevel, WindowResizeConstraints, WindowResolution};
use bevy::winit::WinitWindows;
use serde::{Deserialize, Serialize};

const PLACE_FILE: &str = saves!("menu_debug.json");

/// La fenêtre du menu détaché
#[derive(Component)]
pub(crate) struct DebugWindow;

/// Ce qu'on retrouve la fois suivante
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct DebugPlace {
    pub(crate) detached: bool,
    /// Reste devant les autres fenêtres
    pub(crate) front: bool,
    /// Coin haut gauche, en pixels, tous écrans confondus
    at: Option<IVec2>,
    size: Vec2,
}

impl Default for DebugPlace {
    fn default() -> Self {
        DebugPlace { detached: false, front: true, at: None, size: Vec2::new(720.0, 900.0) }
    }
}

impl DebugPlace {
    pub(crate) fn load() -> Self {
        std::fs::read_to_string(PLACE_FILE).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(saves!(""));
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(PLACE_FILE, t);
        }
    }
}

/// La barre de titre d'une fenêtre posée là se voit sur un de ces écrans
/// (place, taille) : sinon on ne pourrait plus l'attraper
fn reachable(at: IVec2, screens: &[(IVec2, IVec2)]) -> bool {
    let grip = at + IVec2::new(120, 15);
    screens.iter().any(|(p, s)| grip.cmpge(*p).all() && grip.cmplt(*p + *s).all())
}

/// Où ouvrir la fenêtre : là où on l'avait laissée, sinon sur un écran où le
/// jeu n'est pas, sinon dans un coin du seul écran
fn opening_place(kept: Option<IVec2>, screens: &[(IVec2, IVec2)], game: Option<IVec2>) -> Option<IVec2> {
    kept.filter(|at| reachable(*at, screens)).or_else(|| {
        let other = screens.iter().find(|(p, _)| Some(*p) != game).or(screens.first());
        other.map(|(p, _)| *p + IVec2::splat(60))
    })
}

/// Ouvre et ferme la fenêtre, et retient sa place. Au tout début de l'image :
/// egui doit connaître la fenêtre avant de commencer la sienne.
#[allow(clippy::too_many_arguments)]
pub(crate) fn debug_window(
    mut commands: Commands,
    mut menu: ResMut<DebugMenu>,
    mut windows: Query<(Entity, &mut Window), With<DebugWindow>>,
    game: Query<Entity, With<PrimaryWindow>>,
    monitors: Query<&Monitor>,
    winit: Option<NonSend<WinitWindows>>,
    mut closes: EventReader<WindowCloseRequested>,
    time: Res<Time<Real>>,
    // (fenêtre que Bevy ferme déjà, ce qui est écrit dans le fichier, dernier changement)
    mut closing: Local<Option<Entity>>,
    mut written: Local<Option<DebugPlace>>,
    mut moved: Local<f32>,
) {
    // la croix de la fenêtre ferme le menu (Bevy retire la fenêtre)
    for e in closes.read() {
        if windows.contains(e.window) {
            *closing = Some(e.window);
            menu.open = false;
        }
    }
    let screens: Vec<_> = monitors.iter().map(|m| (m.physical_position, m.physical_size().as_ivec2())).collect();
    // (jeu fermé : sans cela, il continuerait sans sa fenêtre)
    let game = game.get_single().ok();
    let wanted = menu.open && menu.place.detached && game.is_some();
    match windows.get_single_mut() {
        Ok((e, _)) if *closing == Some(e) => {}
        Ok((e, _)) if !wanted => commands.entity(e).despawn(),
        Ok((_, mut w)) => {
            let level = if menu.place.front { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
            if w.window_level != level {
                w.window_level = level;
            }
            // (réduite dans la barre des tâches : sa place n'en est plus une)
            if let WindowPosition::At(at) = w.position {
                if reachable(at, &screens) && w.width() > 100.0 && w.height() > 100.0 {
                    menu.place.at = Some(at);
                    menu.place.size = Vec2::new(w.width(), w.height());
                }
            }
        }
        Err(_) if wanted => {
            let on = game.and_then(|g| winit.as_ref()?.get_window(g)?.current_monitor()).map(|m| IVec2::new(m.position().x, m.position().y));
            commands.spawn((
                DebugWindow,
                // (tout de suite : ajouté par egui à l'image suivante, il
                // manquerait l'arrivée de la fenêtre et n'y dessinerait rien)
                bevy_egui::EguiContext::default(),
                Window {
                    title: "Ring Racers : menu de debug (F1)".into(),
                    position: opening_place(menu.place.at, &screens, on).map_or(WindowPosition::Automatic, WindowPosition::At),
                    resolution: WindowResolution::new(menu.place.size.x, menu.place.size.y),
                    resize_constraints: WindowResizeConstraints { min_width: 560.0, min_height: 300.0, ..default() },
                    // (attendre l'écran ici ralentirait aussi le jeu)
                    present_mode: PresentMode::AutoNoVsync,
                    window_level: if menu.place.front { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal },
                    ..default()
                },
            ));
        }
        Err(_) => {}
    }
    // fichier : une seconde après le dernier changement, ou à la fermeture
    let written = written.get_or_insert_with(|| menu.place.clone());
    if *written == menu.place {
        *moved = time.elapsed_secs();
    } else if !wanted || time.elapsed_secs() - *moved > 1.0 {
        menu.place.save();
        *written = menu.place.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_opens_where_it_can_be_seen() {
        let two = [(IVec2::ZERO, IVec2::new(1920, 1080)), (IVec2::new(-1920, 0), IVec2::new(1920, 1080))];
        let game = Some(IVec2::ZERO);
        // jamais ouverte : l'écran où le jeu n'est pas
        assert_eq!(opening_place(None, &two, game), Some(IVec2::new(-1860, 60)));
        // là où on l'avait laissée
        assert_eq!(opening_place(Some(IVec2::new(-900, 200)), &two, game), Some(IVec2::new(-900, 200)));
        // cet écran a été débranché : sur celui qui reste
        assert_eq!(opening_place(Some(IVec2::new(-900, 200)), &two[..1], game), Some(IVec2::new(60, 60)));
        assert_eq!(opening_place(None, &[], None), None);
    }
}
