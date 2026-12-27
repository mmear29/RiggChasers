//! Hors partie (menus, éditeur), il n'y a pas de scène 3D :
//! - la caméra 3D est coupée (rien n'est dessiné en 3D) ;
//! - les grandes étapes du jeu (`GameSet` : camion, physique, réseau...) ne
//!   tournent pas ;
//! - le monde du circuit n'est pas construit (voir `apply_circuit`) : il l'est
//!   au lancement d'une partie ou d'un essai depuis l'éditeur, et retiré en
//!   revenant aux menus ;
//! - la fenêtre ne se redessine que quand il se passe quelque chose (souris,
//!   clavier), et au plus 30 fois par seconde.
//!
//! Derrière les menus : une image fixe (`assets/images/menu_fond.png`, les
//! trois voitures voxel en selfie sur la bosse).

use crate::*;
use bevy::winit::{UpdateMode, WinitSettings};

/// Caméra de l'interface (menus, HUD), dessinée par-dessus la caméra 3D
#[derive(Component)]
pub(crate) struct UiCamera;

/// Image de fond des menus
#[derive(Component)]
pub(crate) struct MenuBackdrop;

pub(crate) const MENU_BACKDROP: &str = "images/menu_fond.png";

/// Une partie est en cours : la scène 3D existe, s'affiche et vit (partie,
/// écran de fin, paramètres ouverts pendant la partie)
pub(crate) fn in_match(screen: &AppState, ret: &SettingsReturn) -> bool {
    matches!(screen, AppState::Playing | AppState::GameOver) || (*screen == AppState::Settings && ret.0 == AppState::Playing)
}

/// Condition de système : une partie est en cours
pub(crate) fn match_running(screen: Res<State<AppState>>, ret: Res<SettingsReturn>) -> bool {
    in_match(screen.get(), &ret)
}

/// Condition de système : le jeu tourne (partie, ou ébauche de sphère)
pub(crate) fn world_running(screen: Res<State<AppState>>, ret: Res<SettingsReturn>) -> bool {
    in_match(screen.get(), &ret) || *screen.get() == AppState::Sphere
}

pub(crate) fn setup_backdrop(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        Camera2d,
        Camera { order: 10, clear_color: ClearColorConfig::Default, ..default() },
        IsDefaultUiCamera,
        UiCamera,
    ));
    // L'image couvre tout l'écran sans être déformée (rognée si la fenêtre
    // n'est pas en 16:9)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.53, 0.75, 0.95)),
            GlobalZIndex(-1000),
            MenuBackdrop,
        ))
        .with_children(|p| {
            p.spawn((
                ImageNode::new(asset_server.load(MENU_BACKDROP)),
                Node {
                    width: Val::Vw(100.0),
                    min_width: Val::Vh(100.0 * 16.0 / 9.0),
                    aspect_ratio: Some(16.0 / 9.0),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
        });
}

/// Allume ou éteint la scène 3D selon l'écran, et masque l'interface de
/// partie (HUD, barre de vie...) dans les menus
#[allow(clippy::too_many_arguments)]
pub(crate) fn scene_presence(
    screen: Res<State<AppState>>,
    ret: Res<SettingsReturn>,
    mut cam3d: Query<&mut Camera, (With<PlayerView>, Without<UiCamera>)>,
    mut ui_cam: Query<&mut Camera, With<UiCamera>>,
    mut backdrop: Query<&mut Visibility, With<MenuBackdrop>>,
    winit: Option<ResMut<WinitSettings>>,
    mut menus: Query<&mut BackgroundColor, Added<ScreenUi>>,
    mut game_ui: Query<(Entity, &mut Visibility), (With<Node>, Without<Parent>, Without<ScreenUi>, Without<MenuBackdrop>)>,
    mut hidden: Local<Vec<(Entity, Visibility)>>,
    mut last: Local<Option<(bool, bool, bool)>>,
    lobby: Res<Lobby>,
) {
    let on = in_match(screen.get(), &ret);
    // (Garage, ébauche de sphère : la 3D aussi, mais sans l'interface de partie)
    let studio = in_studio(screen.get()) || *screen.get() == AppState::Sphere;
    let online = lobby.active();
    if !on {
        // menus sur la photo : voile plus léger que sur la partie en pause
        for mut bg in &mut menus {
            if bg.0.alpha() > 0.0 {
                // (téléphone debout : l'image est très agrandie, il faut mieux lire)
                bg.0.set_alpha(if touch_portrait() { 0.68 } else { 0.55 });
            }
        }
        // interface de partie masquée (on garde sa visibilité pour la rendre)
        for (e, mut vis) in &mut game_ui {
            if *vis != Visibility::Hidden {
                hidden.push((e, *vis));
                *vis = Visibility::Hidden;
            }
        }
    }
    if *last == Some((on, studio, online)) {
        return;
    }
    *last = Some((on, studio, online));
    if on {
        for (e, vis) in hidden.drain(..) {
            if let Ok((_, mut v)) = game_ui.get_mut(e) {
                *v = vis;
            }
        }
    }
    let on = on || studio;
    for mut c in &mut cam3d {
        c.is_active = on;
    }
    for mut c in &mut ui_cam {
        // en partie, l'interface se dessine par-dessus la 3D sans l'effacer
        c.clear_color = if on { ClearColorConfig::None } else { ClearColorConfig::Default };
    }
    for mut v in &mut backdrop {
        *v = if on { Visibility::Hidden } else { Visibility::Inherited };
    }
    // (pas de fenêtre : banc d'essai sans affichage)
    let Some(mut winit) = winit else { return };
    *winit = if on {
        WinitSettings::game()
    } else {
        WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_secs_f64(1.0 / 30.0)),
            // (partie en réseau ouverte : le salon doit rester à l'écoute même
            // quand la fenêtre n'est pas au premier plan)
            unfocused_mode: if online {
                UpdateMode::reactive(Duration::from_secs_f64(1.0 / 30.0))
            } else {
                UpdateMode::reactive_low_power(Duration::from_secs(1))
            },
        }
    };
}
