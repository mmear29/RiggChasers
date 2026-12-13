//! Menus : principal, paramètres, choix du mode, game over.

use crate::*;

/// Racine de l'interface de l'écran en cours (retirée à chaque changement d'écran)
#[derive(Component)]
pub(crate) struct ScreenUi;

#[derive(Component, Clone, Copy)]
pub(crate) enum MenuAction {
    Play,
    OpenSettings,
    Quit,
    CloseSettings,
    ToggleHud,
    Solo,
    Multi,
    BackToMain,
    BackToModes,
    Replay,
    MusicDown,
    MusicUp,
    SfxDown,
    SfxUp,
    ToggleMute,
    ToggleFreezeNpcs,
    OpenLeaderboard,
    ToggleTestRockets,
    ToggleFastTruckEvents,
    /// Choix de la voiture : affronter un PNJ (solo)
    ToggleNpc,
    /// Choix de la voiture : niveau du PNJ
    CycleDifficulty,
    /// Menu principal -> menu de l'éditeur
    OpenEditorMenu,
    /// Menu de l'éditeur -> éditeur de circuit
    OpenCircuitEditor,
}

/// Reconstruit l'interface quand l'écran change
pub(crate) fn rebuild_screen_ui(
    mut commands: Commands,
    screen: Res<State<AppState>>,
    settings: Res<Settings>,
    settings_return: Res<SettingsReturn>,
    net: Res<Net>,
    setup: Res<MatchSetup>,
    fonts: Res<HudFonts>,
    asset_server: Res<AssetServer>,
    outcome: Res<MatchOutcome>,
    old: Query<Entity, With<ScreenUi>>,
) {
    if !screen.is_changed() && !settings.is_changed() && !setup.is_changed() {
        return;
    }
    for e in &old {
        commands.entity(e).despawn_recursive();
    }
    let f = &*fonts;
    match screen.get() {
        AppState::MainMenu => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Ring Racers", 64.0);
                menu_button(p, f, "Jouer", MenuAction::Play);
                menu_button(p, f, "Paramètres", MenuAction::OpenSettings);
                menu_button(p, f, "Classement", MenuAction::OpenLeaderboard);
                menu_button(p, f, "Éditeur", MenuAction::OpenEditorMenu);
                menu_button(p, f, "Quitter", MenuAction::Quit);
            });
        }
        AppState::Settings => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Paramètres", 48.0);
                let mark = |on: bool| if on { "☑" } else { "☐" };
                menu_columns(p, |row| {
                    menu_column(row, f, "Affichage et son", |c| {
                        menu_button(c, f, &format!("{}  Masquer le HUD", mark(settings.hide_hud)), MenuAction::ToggleHud);
                        menu_note(c, f, "La barre de vie et les objets restent affichés");
                        menu_volume_row(c, f, "Musique", settings.music_volume, MenuAction::MusicDown, MenuAction::MusicUp);
                        menu_volume_row(c, f, "Effets", settings.sfx_volume, MenuAction::SfxDown, MenuAction::SfxUp);
                        menu_button(c, f, &format!("{}  Couper le son", mark(settings.muted)), MenuAction::ToggleMute);
                    });
                    menu_column(row, f, "Tests", |c| {
                        menu_button(c, f, &format!("{}  Figer les PNJ", mark(settings.freeze_npcs)), MenuAction::ToggleFreezeNpcs);
                        menu_button(c, f, &format!("{}  Roquettes test", mark(settings.test_rockets)), MenuAction::ToggleTestRockets);
                        menu_note(c, f, &format!("Une toutes les {} s, en travers de la bosse", TEST_ROCKET_INTERVAL as i32));
                        menu_button(c, f, &format!("{}  Événements camion rapides", mark(settings.fast_truck_events)), MenuAction::ToggleFastTruckEvents);
                        menu_note(c, f, &format!("Un toutes les {} s au lieu de {} s", TRUCK_EVENT_TEST_INTERVAL as i32, TRUCK_EVENT_INTERVAL as i32));
                    });
                });
                if settings_return.0 == AppState::Playing {
                    menu_button(p, f, "Reprendre", MenuAction::CloseSettings);
                    menu_button(p, f, "Quitter la partie", MenuAction::BackToMain);
                    if !net.enabled {
                        menu_note(p, f, "Partie en pause");
                    }
                } else {
                    menu_button(p, f, "Fermer", MenuAction::CloseSettings);
                }
                menu_note(p, f, "Échap : ouvrir / fermer ce menu");
            });
        }
        AppState::ModeSelect => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Mode de jeu", 48.0);
                menu_button(p, f, "Solo", MenuAction::Solo);
                menu_note(p, f, "Toi et le camion");
                menu_button(p, f, "Multijoueur", MenuAction::Multi);
                let how = match net.launch_role {
                    Role::Host => format!("Tu héberges la partie (port UDP {PORT})"),
                    Role::Client(addr) => format!("Connexion à l'hôte {addr}"),
                };
                menu_note(p, f, &how);
                menu_button(p, f, "Retour", MenuAction::BackToMain);
            });
        }
        AppState::CarSelect => spawn_car_menu(&mut commands, &asset_server, f, &setup, net.enabled),
        AppState::GameOver => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, if outcome.won { "Vous avez gagné !" } else { "Vous avez perdu !" }, 56.0);
                menu_button(p, f, "Rejouer", MenuAction::Replay);
                menu_button(p, f, "Menu principal", MenuAction::BackToMain);
            });
        }
        AppState::Leaderboard => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Classement", 48.0);
                menu_note(p, f, "Aucun score pour l'instant");
                menu_button(p, f, "Retour", MenuAction::BackToMain);
            });
        }
        AppState::EditorMenu => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Éditeur", 48.0);
                menu_button(p, f, "Circuit", MenuAction::OpenCircuitEditor);
                menu_note(p, f, "Formes, zones, bosses, décor... enregistrés dans assets/circuits");
                menu_button(p, f, "Retour", MenuAction::BackToMain);
            });
        }
        AppState::Playing | AppState::Editor => {}
    }
}

/// Clics sur les boutons des menus (et effet de survol)
pub(crate) fn menu_actions(
    mut commands: Commands,
    ui: Res<UiSounds>,
    mut next_screen: ResMut<NextState<AppState>>,
    mut settings: ResMut<Settings>,
    mut settings_return: ResMut<SettingsReturn>,
    mut net: ResMut<Net>,
    mut choice: ResMut<CarChoice>,
    mut setup: ResMut<MatchSetup>,
    mut exit: EventWriter<AppExit>,
    mut buttons: Query<(&Interaction, &MenuAction, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>,
    mut local: Query<&mut DrivenCar, With<LocalCar>>,
    mut editor_test: ResMut<crate::editor::EditorTest>,
) {
    for (interaction, action, mut bg, mut border) in &mut buttons {
        match *interaction {
            Interaction::Hovered => {
                bg.0 = MENU_BUTTON_HOVER;
                border.0 = Color::WHITE;
                play_ui(&mut commands, &settings, &ui.hover, 0.35);
            }
            Interaction::None => {
                bg.0 = MENU_BUTTON_BG;
                border.0 = Color::srgba(1.0, 1.0, 1.0, 0.3);
            }
            Interaction::Pressed => {
                // son de clic (ou de case à cocher) pour tous les boutons
                let snd = if matches!(*action, MenuAction::ToggleHud | MenuAction::ToggleMute | MenuAction::ToggleFreezeNpcs | MenuAction::ToggleTestRockets | MenuAction::ToggleFastTruckEvents | MenuAction::ToggleNpc) {
                    &ui.toggle
                } else {
                    &ui.click
                };
                // (le son du clic se joue avec le réglage d'avant le clic)
                play_ui(&mut commands, &settings, snd, 0.6);
                match *action {
                MenuAction::Play => next_screen.set(AppState::ModeSelect),
                MenuAction::OpenEditorMenu => next_screen.set(AppState::EditorMenu),
                MenuAction::OpenCircuitEditor => next_screen.set(AppState::Editor),
                MenuAction::OpenLeaderboard => next_screen.set(AppState::Leaderboard),
                MenuAction::OpenSettings => {
                    settings_return.0 = AppState::MainMenu;
                    next_screen.set(AppState::Settings);
                }
                MenuAction::CloseSettings => next_screen.set(settings_return.0),
                MenuAction::MusicDown => settings.music_volume = step_volume(settings.music_volume, -0.1),
                MenuAction::MusicUp => settings.music_volume = step_volume(settings.music_volume, 0.1),
                MenuAction::SfxDown => settings.sfx_volume = step_volume(settings.sfx_volume, -0.1),
                MenuAction::SfxUp => settings.sfx_volume = step_volume(settings.sfx_volume, 0.1),
                MenuAction::ToggleMute => settings.muted = !settings.muted,
                MenuAction::ToggleHud => settings.hide_hud = !settings.hide_hud,
                MenuAction::ToggleFreezeNpcs => settings.freeze_npcs = !settings.freeze_npcs,
                MenuAction::ToggleTestRockets => settings.test_rockets = !settings.test_rockets,
                MenuAction::ToggleFastTruckEvents => settings.fast_truck_events = !settings.fast_truck_events,
                MenuAction::ToggleNpc => setup.npc = !setup.npc,
                MenuAction::CycleDifficulty => {
                    setup.difficulty = match setup.difficulty {
                        Difficulty::Easy => Difficulty::Average,
                        Difficulty::Average => Difficulty::Hard,
                        Difficulty::Hard => Difficulty::Easy,
                    }
                }
                MenuAction::Quit => {
                    exit.send(AppExit::Success);
                }
                MenuAction::Solo => {
                    // Partie locale : pas de réseau, on est "l'hôte" de sa propre partie
                    // (c'est lui qui fait vivre roquettes et flaques d'huile)
                    net.enabled = false;
                    net.role = Role::Host;
                    net.my_index = Some(0);
                    net.remote.clear();
                    next_screen.set(AppState::CarSelect);
                }
                MenuAction::Multi => {
                    net.role = net.launch_role;
                    net.my_index = if matches!(net.role, Role::Host) { Some(0) } else { None };
                    net.enabled = true;
                    next_screen.set(AppState::CarSelect);
                }
                MenuAction::BackToModes => next_screen.set(AppState::ModeSelect),
                MenuAction::BackToMain => {
                    // On quitte la partie : réseau coupé, plus d'autres joueurs ni d'objets
                    net.enabled = false;
                    net.remote.clear();
                    net.peers.clear();
                    net.oil.clear();
                    net.rockets.clear();
                    choice.0 = None;
                    setup.end_match();
                    settings_return.0 = AppState::MainMenu;
                    // (partie de test lancée depuis l'éditeur : on y retourne)
                    if editor_test.0 {
                        editor_test.0 = false;
                        next_screen.set(AppState::Editor);
                    } else {
                        next_screen.set(AppState::MainMenu);
                    }
                }
                MenuAction::Replay => {
                    if let Ok(mut car) = local.get_single_mut() {
                        car.placed_as = None; // retour sur la grille, 3 vies, chrono à zéro
                        car.out = false;
                    }
                    setup.start_match(); // PNJ recréés à neuf
                    next_screen.set(AppState::Playing);
                }
                }
            }
        }
    }
}

/// Volume par pas de 10 %, entre 0 et 100 %
fn step_volume(v: f32, step: f32) -> f32 {
    ((v + step) * 10.0).round().clamp(0.0, 10.0) / 10.0
}

/// Échap : ouvre les paramètres depuis n'importe quel écran (partie
/// comprise), et les referme pour revenir là où on était
pub(crate) fn escape_menu(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<AppState>>,
    mut next_screen: ResMut<NextState<AppState>>,
    mut settings_return: ResMut<SettingsReturn>,
) {
    if !keys.just_pressed(KeyCode::Escape) || *screen.get() == AppState::Editor {
        return;
    }
    if *screen.get() == AppState::Settings {
        next_screen.set(settings_return.0);
    } else {
        settings_return.0 = *screen.get();
        next_screen.set(AppState::Settings);
    }
}

/// En solo, ouvrir les paramètres pendant la partie la met en pause : le
/// temps du jeu s'arrête (voitures, camion, objets), pas celui des menus.
pub(crate) fn pause_on_settings(
    settings_return: Res<SettingsReturn>,
    net: Res<Net>,
    mut time: ResMut<Time<Virtual>>,
) {
    if settings_return.0 == AppState::Playing && !net.enabled {
        time.pause();
    }
}

pub(crate) fn resume_after_settings(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}
