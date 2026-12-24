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
    /// Créer une partie en réseau (on héberge) / en rejoindre une
    HostGame,
    JoinGame,
    /// Hôte, fin de partie : tout le monde revient au salon
    BackToLobby,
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
    /// Choix de la voiture : liste du nombre de PNJ à affronter (solo)
    ToggleNpcList,
    PickNpcCount(u8),
    /// Choix de la voiture : niveau du PNJ
    CycleDifficulty,
    /// Menu principal -> menu de l'éditeur
    OpenEditorMenu,
    /// Menu de l'éditeur -> éditeur de circuit
    OpenCircuitEditor,
    /// Paramètres : onglets
    TabGeneral,
    TabGraphics,
    TabAudio,
    TabTest,
    /// Mini-carte et chat affichés ou non
    ToggleMinimap,
    ToggleChat,
    /// Graphismes (voir config/graphics.rs)
    CycleQuality,
    ToggleVsync,
    ToggleShadows,
    ToggleLightShadows,
    ToggleSimpleTrees,
    ToggleViewDistance,
    ToggleParallax,
    CycleSmoke,
    ToggleGpuMeshes,
    ToggleAntialiasing,
    /// Paramètres > Général : liste des configs de jeu (ouvrir / choisir)
    ToggleConfigList,
    PickConfig(u8),
    /// Paramètres > Contrôles
    TabControls,
    /// Sous-onglet : 0 clavier/souris, 1 manette
    ControlsSubTab(u8),
    /// Appareil de jeu : 0 clavier/souris, 1 manette
    SetDevice(u8),
    /// Réassigner (manette ?, action, case)
    Rebind(bool, u8, u8),
    /// Remettre les entrées par défaut (manette ?)
    ResetBindings(bool),
    /// Réglage de la manette (lequel, sens : -1, +1, ou 0 pour basculer)
    PadSetting(u8, i8),
}

/// Sous-onglet de Paramètres > Contrôles (vrai : manette)
#[derive(Resource, Default)]
pub(crate) struct ControlsTab(pub(crate) bool);

/// Liste déroulante du nombre de PNJ (choix de la voiture)
#[derive(Resource, Default)]
pub(crate) struct NpcMenu {
    pub(crate) open: bool,
}

/// Nombre maximum de PNJ en solo
pub(crate) const MAX_SOLO_BOTS: u8 = 5;

/// Liste déroulante des configs de jeu (Paramètres > Général)
#[derive(Resource, Default)]
pub(crate) struct ConfigMenu {
    pub(crate) open: bool,
    /// Identifiants des choix affichés ("" = par défaut)
    ids: Vec<String>,
}

/// Onglet ouvert dans les paramètres
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Graphics,
    Audio,
    Controls,
    Test,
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
    (graphics, tab, lobby, mut config_menu): (Res<Graphics>, Res<SettingsTab>, Res<Lobby>, ResMut<ConfigMenu>),
    (controls, pad, rebinding, controls_tab): (Res<Controls>, Res<ActivePad>, Res<Rebinding>, Res<ControlsTab>),
    npc_menu: Res<NpcMenu>,
    mut shown_error: Local<Option<String>>,
) {
    if !screen.is_changed()
        && !npc_menu.is_changed()
        && !settings.is_changed()
        && !setup.is_changed()
        && !graphics.is_changed()
        && !tab.is_changed()
        && !config_menu.is_changed()
        && !(*screen.get() == AppState::Settings && (controls.is_changed() || pad.is_changed() || rebinding.is_changed() || controls_tab.is_changed()))
        && !(*screen.get() == AppState::ModeSelect && *shown_error != lobby.error)
    {
        return;
    }
    // (du salon, l'écran « Mode de jeu » ne montre que l'erreur : le refaire à
    // chaque changement relancerait sans fin le son de survol)
    shown_error.clone_from(&lobby.error);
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
                menu_note(p, f, &format!("Version {}", crate::build_stamp()));
            });
        }
        AppState::Settings => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Paramètres", 48.0);
                let mark = |on: bool| if on { "☑" } else { "☐" };
                menu_tabs(
                    p,
                    f,
                    &[
                        ("Général", MenuAction::TabGeneral, *tab == SettingsTab::General),
                        ("Graphismes", MenuAction::TabGraphics, *tab == SettingsTab::Graphics),
                        ("Audio", MenuAction::TabAudio, *tab == SettingsTab::Audio),
                        ("Contrôles", MenuAction::TabControls, *tab == SettingsTab::Controls),
                        ("Test", MenuAction::TabTest, *tab == SettingsTab::Test),
                    ],
                );
                if *tab == SettingsTab::Graphics {
                    let g = &*graphics;
                    menu_columns(p, |row| {
                        menu_column(row, f, "Rendu", |c| {
                            let q = g.quality().map_or("Perso", |q| q.label());
                            menu_button(c, f, &format!("Qualité : {q}"), MenuAction::CycleQuality);
                            menu_note(c, f, "Règle toutes les options d'un coup");
                            menu_button(c, f, &format!("{}  Synchro écran", mark(g.vsync)), MenuAction::ToggleVsync);
                            menu_button(c, f, &format!("{}  Anticrénelage", mark(g.antialiasing)), MenuAction::ToggleAntialiasing);
                            menu_button(c, f, &format!("{}  Ombres", mark(g.shadows)), MenuAction::ToggleShadows);
                            menu_button(c, f, &format!("{}  Ombres allégées", mark(g.light_shadows)), MenuAction::ToggleLightShadows);
                            menu_note(c, f, "Jusqu'à 90 m au lieu de 1 km");
                            menu_button(c, f, &format!("{}  Parallax du sol", mark(g.parallax)), MenuAction::ToggleParallax);
                        });
                        menu_column(row, f, "Décor", |c| {
                            menu_button(c, f, &format!("Fumées : {}", g.smoke.label()), MenuAction::CycleSmoke);
                            menu_note(c, f, "Volumes : belles ; images : légères ; boules : minimum");
                            menu_button(c, f, &format!("{}  Arbres simplifiés", mark(g.simple_trees)), MenuAction::ToggleSimpleTrees);
                            menu_note(c, f, "Environ 100 triangles au lieu de 850");
                            menu_button(c, f, &format!("{}  Distance d'affichage", mark(g.view_distance)), MenuAction::ToggleViewDistance);
                            menu_note(c, f, &format!("Arbres jusqu'à {:.0} m, herbe jusqu'à {:.0} m", VIEW_DIST_TREE.get(), VIEW_DIST_GRASS.get()));
                            menu_button(c, f, &format!("{}  Décor en mémoire vidéo", mark(g.gpu_only_meshes)), MenuAction::ToggleGpuMeshes);
                            menu_note(c, f, "Moins de mémoire ; au prochain lancement de partie");
                        });
                    });
                } else if *tab == SettingsTab::Audio {
                    menu_column(p, f, "Volume", |c| {
                        menu_volume_row(c, f, "Musique", settings.music_volume, MenuAction::MusicDown, MenuAction::MusicUp);
                        menu_volume_row(c, f, "Effets", settings.sfx_volume, MenuAction::SfxDown, MenuAction::SfxUp);
                        menu_button(c, f, &format!("{}  Couper le son", mark(settings.muted)), MenuAction::ToggleMute);
                    });
                } else if *tab == SettingsTab::Controls {
                    controls_tab_ui(p, f, &controls, &pad, &rebinding, controls_tab.0);
                } else if *tab == SettingsTab::Test {
                    menu_column(p, f, "Tests", |c| {
                        menu_button(c, f, &format!("{}  Figer les PNJ", mark(settings.freeze_npcs)), MenuAction::ToggleFreezeNpcs);
                        menu_button(c, f, &format!("{}  Roquettes test", mark(settings.test_rockets)), MenuAction::ToggleTestRockets);
                        menu_note(c, f, &format!("Une toutes les {} s, en travers de la bosse", TEST_ROCKET_INTERVAL.get() as i32));
                        menu_button(c, f, &format!("{}  Événements camion rapides", mark(settings.fast_truck_events)), MenuAction::ToggleFastTruckEvents);
                        menu_note(c, f, &format!("Un toutes les {} s au lieu de {} s", TRUCK_EVENT_TEST_INTERVAL.get() as i32, TRUCK_EVENT_INTERVAL.get() as i32));
                        menu_note(c, f, "F1 pendant un essai de circuit (éditeur) : menu de debug, tous les réglages en direct");
                    });
                } else {
                    menu_columns(p, |row| {
                        menu_column(row, f, "Affichage", |c| {
                            menu_button(c, f, &format!("{}  Masquer les infos (²)", mark(settings.hide_hud)), MenuAction::ToggleHud);
                            menu_note(c, f, "Texte blanc en haut à gauche ; le HUD reste affiché");
                            menu_button(c, f, &format!("{}  Mini-carte", mark(settings.show_minimap)), MenuAction::ToggleMinimap);
                            menu_note(c, f, "En bas à droite pendant les parties");
                            menu_button(c, f, &format!("{}  Chat", mark(settings.show_chat)), MenuAction::ToggleChat);
                            menu_note(c, f, "Salle d'attente et partie (Entrée pour écrire en partie)");
                        });
                        menu_column(row, f, "Contrôles", |c| {
                            let dot = |on: bool| if on { "●" } else { "○" };
                            menu_button(c, f, &format!("{}  Clavier / souris", dot(controls.device == InputDevice::KeyboardMouse)), MenuAction::SetDevice(0));
                            menu_button(c, f, &format!("{}  Manette", dot(controls.device == InputDevice::Gamepad)), MenuAction::SetDevice(1));
                            if pad.count > 0 {
                                menu_note(c, f, &format!("Manette : {}", short(&pad.name, 34)));
                            } else {
                                menu_note(c, f, "Aucune manette branchée");
                            }
                            menu_note(c, f, "Une manette branchée est choisie d'office");
                        });
                        // config de jeu : les lois des prochaines parties
                        menu_column(row, f, "Partie", |c| {
                            let chosen = selected_config();
                            let arrow = if config_menu.open { "▴" } else { "▾" };
                            menu_button(c, f, &format!("Config : {}  {arrow}", config_label(&chosen)), MenuAction::ToggleConfigList);
                            if config_menu.open {
                                let mut ids = vec![String::new()];
                                ids.extend(list_configs().into_iter().map(|(id, _)| id));
                                ids.truncate(200);
                                for (k, id) in ids.iter().enumerate() {
                                    let tick = if *id == chosen { "●" } else { "○" };
                                    menu_option(c, f, &format!("{tick}  {}", config_label(id)), MenuAction::PickConfig(k as u8));
                                }
                                config_menu.bypass_change_detection().ids = ids;
                            } else {
                                menu_note(c, f, "Les lois des prochaines parties (conduite, dégâts, objets...)");
                                menu_note(c, f, "En réseau : la config de l'hôte, pour tout le monde");
                                menu_note(c, f, "Créer ou modifier : F1 pendant un essai de circuit");
                            }
                        });
                    });
                }
                if settings_return.0 == AppState::Playing {
                    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(16.0), ..default() }).with_children(|row| {
                        menu_button(row, f, "Reprendre", MenuAction::CloseSettings);
                        menu_button(row, f, "Quitter la partie", MenuAction::BackToMain);
                    });
                    if !net.enabled {
                        menu_note(p, f, "Partie en pause");
                    }
                } else {
                    menu_button(p, f, "Fermer", MenuAction::CloseSettings);
                }
                if controls.device == InputDevice::Gamepad {
                    menu_note(p, f, &format!("{} : ouvrir / fermer ce menu · {} : retour", pad.style.button(GamepadButton::Start), pad.style.button(GamepadButton::East)));
                } else {
                    menu_note(p, f, "Échap : ouvrir / fermer ce menu");
                }
            });
        }
        AppState::ModeSelect => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Mode de jeu", 48.0);
                menu_button(p, f, "Solo", MenuAction::Solo);
                menu_note(p, f, "Toi et le camion");
                menu_button(p, f, "Créer une partie", MenuAction::HostGame);
                menu_note(p, f, "En ligne : tu choisis le circuit et le mode, tes amis te rejoignent");
                menu_button(p, f, "Rejoindre", MenuAction::JoinGame);
                menu_note(p, f, "Une partie en ligne, avec l'adresse de l'hôte");
                if let Some(e) = &lobby.error {
                    menu_note(p, f, e);
                }
                menu_button(p, f, "Retour", MenuAction::BackToMain);
            });
        }
        AppState::CarSelect => spawn_car_menu(&mut commands, &asset_server, f, &setup, net.enabled, npc_menu.open),
        AppState::GameOver => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, if outcome.won { "Vous avez gagné !" } else { "Vous avez perdu !" }, 56.0);
                match lobby.role {
                    // partie en réseau : c'est l'hôte qui ramène tout le monde au salon
                    LobbyRole::Host => {
                        menu_button(p, f, "Retour au salon", MenuAction::BackToLobby);
                        menu_button(p, f, "Fermer la partie", MenuAction::BackToMain);
                    }
                    LobbyRole::Client => {
                        menu_note(p, f, "En attente de l'hôte (retour au salon)");
                        menu_button(p, f, "Quitter la partie", MenuAction::BackToMain);
                    }
                    _ => {
                        menu_button(p, f, "Rejouer", MenuAction::Replay);
                        menu_button(p, f, "Menu principal", MenuAction::BackToMain);
                    }
                }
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
        AppState::Playing | AppState::Editor | AppState::Join | AppState::Lobby => {}
    }
}

/// Texte raccourci (noms de manettes parfois très longs)
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

/// Paramètres > Contrôles : les entrées de chaque action, et les réglages de
/// la manette
fn controls_tab_ui(p: &mut ChildBuilder, f: &HudFonts, controls: &Controls, pad: &ActivePad, rebinding: &Rebinding, pad_tab: bool) {
    menu_tabs(p, f, &[("Clavier / souris", MenuAction::ControlsSubTab(0), !pad_tab), ("Manette", MenuAction::ControlsSubTab(1), pad_tab)]);
    let waiting = |i: usize, s: usize| rebinding.waiting.is_some_and(|(pd, a, sl)| pd == pad_tab && a.index() == i && sl == s);
    let chip = |i: usize, s: usize| -> (String, bool, MenuAction) {
        let text = if waiting(i, s) {
            if pad_tab { "Bouton ?".to_string() } else { "Touche ?".to_string() }
        } else if pad_tab {
            controls.pad[i][s].map(|b| pad.style.button(b).to_string()).unwrap_or_else(|| "—".into())
        } else {
            controls.keyboard[i][s].map(|k| k.label()).unwrap_or_else(|| "—".into())
        };
        (text, waiting(i, s), MenuAction::Rebind(pad_tab, i as u8, s as u8))
    };
    let half = ACTIONS.len().div_ceil(2);
    menu_columns(p, |row| {
        for (col, range) in [("Actions", 0..half), (" ", half..ACTIONS.len())] {
            menu_column_tight(row, f, col, |c| {
                for i in range {
                    menu_bind_row(c, f, ACTIONS[i].label(), [chip(i, 0), chip(i, 1)]);
                }
                if i_is_last(col) {
                    menu_chip(c, f, "Tout remettre par défaut", 260.0, false, MenuAction::ResetBindings(pad_tab));
                }
            });
        }
        if pad_tab {
            menu_column_tight(row, f, "Réglages de la manette", |c| {
                let pct = |x: f32| format!("{:.0} %", x * 100.0);
                menu_value_row(c, f, "Zone morte", &pct(controls.deadzone), MenuAction::PadSetting(0, -1), MenuAction::PadSetting(0, 1));
                menu_value_row(c, f, "Finesse volant", &format!("{:.1}", controls.steer_curve).replace('.', ","), MenuAction::PadSetting(1, -1), MenuAction::PadSetting(1, 1));
                menu_value_row(c, f, "Seuil gâchettes", &pct(controls.trigger_threshold), MenuAction::PadSetting(2, -1), MenuAction::PadSetting(2, 1));
                menu_value_row(c, f, "Vitesse caméra", &pct(controls.camera_speed), MenuAction::PadSetting(3, -1), MenuAction::PadSetting(3, 1));
                menu_value_row(c, f, "Vibrations", &if controls.rumble { pct(controls.rumble_strength) } else { "non".into() }, MenuAction::PadSetting(4, -1), MenuAction::PadSetting(4, 1));
                let mark = if controls.invert_camera_y { "☑" } else { "☐" };
                menu_chip(c, f, &format!("{mark}  Inverser la caméra (haut/bas)"), 300.0, false, MenuAction::PadSetting(5, 0));
                if pad.count > 0 {
                    menu_note(c, f, &format!("{} ({})", short(&pad.name, 30), pad.style.label()));
                } else {
                    menu_note(c, f, "Aucune manette branchée");
                }
                menu_note(c, f, "Stick gauche : diriger · stick droit : caméra");
            });
        }
    });
    let hint = if pad_tab {
        format!("Case, puis le bouton voulu · {} : annuler", pad.style.button(GamepadButton::Start))
    } else {
        "Case, puis la touche · Retour arrière : effacer · Échap : annuler".to_string()
    };
    menu_note(p, f, &hint);
}

fn i_is_last(col: &str) -> bool {
    col == " "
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
    (mut graphics, mut tab, mut lobby, sel, mut config_menu): (ResMut<Graphics>, ResMut<SettingsTab>, ResMut<Lobby>, Res<crate::editor::SelectedCircuit>, ResMut<ConfigMenu>),
    (mut controls, mut rebinding, mut controls_tab, real): (ResMut<Controls>, ResMut<Rebinding>, ResMut<ControlsTab>, Res<Time<Real>>),
    mut npc_menu: ResMut<NpcMenu>,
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
                // (le clic qui vient d'être assigné à une action ne fait rien d'autre)
                if rebinding.busy() {
                    continue;
                }
                // son de clic (ou de case à cocher) pour tous les boutons
                let snd = if matches!(
                    *action,
                    MenuAction::ToggleHud
                        | MenuAction::ToggleMute
                        | MenuAction::ToggleFreezeNpcs
                        | MenuAction::ToggleTestRockets
                        | MenuAction::ToggleFastTruckEvents
                        | MenuAction::ToggleVsync
                        | MenuAction::ToggleShadows
                        | MenuAction::ToggleLightShadows
                        | MenuAction::ToggleSimpleTrees
                        | MenuAction::ToggleViewDistance
                        | MenuAction::ToggleParallax
                        | MenuAction::ToggleGpuMeshes
                        | MenuAction::ToggleAntialiasing
                        | MenuAction::ToggleMinimap
                        | MenuAction::ToggleChat
                ) {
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
                MenuAction::ToggleNpcList => npc_menu.open = !npc_menu.open,
                MenuAction::PickNpcCount(n) => {
                    setup.npc = n > 0;
                    if n > 0 {
                        setup.bots = n.min(MAX_SOLO_BOTS);
                    }
                    npc_menu.open = false;
                }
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
                MenuAction::TabGeneral => *tab = SettingsTab::General,
                MenuAction::TabGraphics => *tab = SettingsTab::Graphics,
                MenuAction::TabAudio => *tab = SettingsTab::Audio,
                MenuAction::TabTest => *tab = SettingsTab::Test,
                MenuAction::TabControls => *tab = SettingsTab::Controls,
                MenuAction::ControlsSubTab(k) => controls_tab.0 = k == 1,
                MenuAction::SetDevice(k) => {
                    controls.device = if k == 1 { InputDevice::Gamepad } else { InputDevice::KeyboardMouse };
                    controls.save();
                }
                MenuAction::Rebind(pad, i, slot) => {
                    if let Some(a) = ACTIONS.get(i as usize) {
                        rebinding.start(pad, *a, slot as usize, real.elapsed_secs());
                    }
                }
                MenuAction::ResetBindings(pad) => {
                    if pad {
                        controls.pad = default_pad();
                    } else {
                        controls.keyboard = default_keyboard();
                    }
                    controls.save();
                }
                MenuAction::PadSetting(k, d) => {
                    let d = d as f32;
                    let c = &mut *controls;
                    match k {
                        0 => c.deadzone = (c.deadzone + 0.05 * d).clamp(0.0, 0.5),
                        1 => c.steer_curve = (c.steer_curve + 0.25 * d).clamp(1.0, 3.0),
                        2 => c.trigger_threshold = (c.trigger_threshold + 0.05 * d).clamp(0.05, 0.95),
                        3 => c.camera_speed = (c.camera_speed + 0.1 * d).clamp(0.2, 3.0),
                        4 => {
                            if d < 0.0 && c.rumble && c.rumble_strength <= 0.11 {
                                c.rumble = false;
                            } else if d > 0.0 && !c.rumble {
                                c.rumble = true;
                                c.rumble_strength = 0.1;
                            } else if c.rumble {
                                c.rumble_strength = (c.rumble_strength + 0.1 * d).clamp(0.1, 1.0);
                            }
                        }
                        _ => c.invert_camera_y = !c.invert_camera_y,
                    }
                    controls.save();
                }
                MenuAction::ToggleMinimap => settings.show_minimap = !settings.show_minimap,
                MenuAction::ToggleChat => settings.show_chat = !settings.show_chat,
                MenuAction::CycleQuality => graphics.next_quality(),
                MenuAction::ToggleVsync => graphics.vsync = !graphics.vsync,
                MenuAction::ToggleShadows => graphics.shadows = !graphics.shadows,
                MenuAction::ToggleLightShadows => graphics.light_shadows = !graphics.light_shadows,
                MenuAction::ToggleSimpleTrees => graphics.simple_trees = !graphics.simple_trees,
                MenuAction::ToggleViewDistance => graphics.view_distance = !graphics.view_distance,
                MenuAction::CycleSmoke => graphics.smoke = graphics.smoke.next(),
                MenuAction::ToggleParallax => graphics.parallax = !graphics.parallax,
                MenuAction::ToggleGpuMeshes => graphics.gpu_only_meshes = !graphics.gpu_only_meshes,
                MenuAction::ToggleAntialiasing => graphics.antialiasing = !graphics.antialiasing,
                MenuAction::ToggleConfigList => config_menu.open = !config_menu.open,
                MenuAction::PickConfig(k) => {
                    if let Some(id) = config_menu.ids.get(k as usize).cloned() {
                        select_config(&id);
                    }
                    config_menu.open = false;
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
                MenuAction::HostGame => match host_create(&mut net, &mut lobby, &sel.id, &sel.mode) {
                    Ok(()) => next_screen.set(AppState::Lobby),
                    Err(e) => lobby.error = Some(e),
                },
                MenuAction::JoinGame => {
                    lobby.error = None;
                    next_screen.set(AppState::Join);
                }
                MenuAction::BackToLobby => {
                    host_back_to_lobby(&mut lobby);
                    net.enabled = false;
                    net.remote.clear();
                    net.oil.clear();
                    net.rockets.clear();
                    net.mines.clear();
                    settings_return.0 = AppState::MainMenu;
                    next_screen.set(AppState::Lobby);
                }
                MenuAction::BackToModes => next_screen.set(AppState::ModeSelect),
                MenuAction::BackToMain => {
                    // On quitte la partie : réseau coupé (les autres joueurs sont
                    // prévenus), plus d'autres joueurs ni d'objets
                    if lobby.active() {
                        leave(&mut net, &mut lobby, None);
                    }
                    lobby.error = None;
                    net.enabled = false;
                    net.remote.clear();
                    net.peers.clear();
                    net.oil.clear();
                    net.rockets.clear();
                    net.mines.clear();
                    choice.0 = None;
                    setup.end_match();
                    settings_return.0 = AppState::MainMenu;
                    // (partie de test lancée depuis l'éditeur : on y retourne)
                    if editor_test.0 {
                        editor_test.0 = false;
                        set_testing(false);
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
    (actions, rebinding): (Res<Actions>, Res<Rebinding>),
    screen: Res<State<AppState>>,
    mut next_screen: ResMut<NextState<AppState>>,
    mut settings_return: ResMut<SettingsReturn>,
    chat: Res<Chat>,
) {
    // Échap, ou Start à la manette (et le bouton « retour » pour refermer les
    // paramètres). Éditeur et écrans du réseau : Échap n'ouvre pas les
    // paramètres ; en train d'écrire dans le chat, Échap annule le message ;
    // pendant une réassignation, Échap l'annule.
    let pressed = keys.just_pressed(KeyCode::Escape) || actions.pad_menu || (actions.pad_back && *screen.get() == AppState::Settings);
    if !pressed || chat.typing || rebinding.busy() || matches!(*screen.get(), AppState::Editor | AppState::Join | AppState::Lobby) {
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
