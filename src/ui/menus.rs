//! Menus faits de boutons : paramètres, éditeur, fin de partie. (Le menu
//! principal et le salon : `ui/home`.)

use super::picker::{spawn_picker, Choices, Pick, Picker};
use crate::*;

/// L'onglet « Test » des paramètres : seulement dans le jeu lancé sur le PC de
/// développement. `outils/exporter.py` (version à donner) et l'app Android
/// s'en passent
const TEST_TAB: bool = option_env!("RING_RACERS_EXPORT").is_none() && !cfg!(target_os = "android");

/// Racine de l'interface de l'écran en cours (retirée à chaque changement d'écran)
#[derive(Component)]
pub(crate) struct ScreenUi;

#[derive(Component, Clone, Copy)]
pub(crate) enum MenuAction {
    /// Multijoueur local : revenir au salon après une partie
    BackToCouch,
    CloseSettings,
    ToggleHud,
    /// Hôte, fin de partie : tout le monde revient au salon
    BackToLobby,
    BackToMain,
    Replay,
    MusicDown,
    MusicUp,
    SfxDown,
    SfxUp,
    ToggleMute,
    ToggleFreezeNpcs,
    ToggleRooms,
    ToggleTestRockets,
    ToggleFastTruckEvents,
    /// Ouvrir une page de choix, y choisir la ligne n, ou en sortir (picker.rs)
    OpenPick(Pick),
    Picked(u16),
    ClosePick,
    /// Niveau des PNJ
    CycleDifficulty,
    /// Menu de l'éditeur -> éditeur de circuit
    OpenCircuitEditor,
    OpenSandboxEditor,
    /// Menu de l'éditeur -> ébauche du circuit en sphère
    OpenSphere,
    OpenMudLab,
    /// Paramètres : onglets
    TabGeneral,
    TabGraphics,
    TabAudio,
    TabTest,
    /// Mini-carte et chat affichés ou non
    ToggleMinimap,
    /// Vue classique ou de haut
    ToggleView,
    /// Vue de haut : elle tourne avec la voiture ou non
    ToggleTurns,
    ToggleChat,
    /// Montre le dernier rapport de plantage (src/crash.rs)
    ShowReport,
    /// Graphismes (voir config/graphics.rs)
    CycleQuality,
    ToggleVsync,
    /// Ombres : sans, allégées, complètes
    CycleShadows,
    ToggleSimpleTrees,
    ToggleScenery,
    ToggleSandbox,
    ToggleFullscreen,
    /// Téléphone : console grise, ou à la couleur de la voiture
    ToggleShell,
    ToggleViewDistance,
    ToggleParallax,
    /// Image HDR et halo lumineux (fx/halo.rs)
    ToggleHalo,
    ToggleHollows,
    ToggleReflections,
    ToggleGrading,
    ToggleSpeedBlur,
    ToggleNeon,
    ToggleAutoRes,
    CycleSmoke,
    CycleMud,
    ToggleGpuMeshes,
    ToggleAntialiasing,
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

/// Nombre maximum de PNJ en solo
pub(crate) const MAX_SOLO_BOTS: u8 = 5;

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
    outcome: Res<MatchOutcome>,
    old: Query<Entity, With<ScreenUi>>,
    (graphics, tab, lobby): (Res<Graphics>, Res<SettingsTab>, Res<Lobby>),
    (controls, pad, rebinding, controls_tab): (Res<Controls>, Res<ActivePad>, Res<Rebinding>, Res<ControlsTab>),
    (picker, sel, choice, play, mut shown_edits): (Res<Picker>, Res<crate::editor::SelectedCircuit>, Res<crate::sandbox::LobbyChoice>, Res<LocalPlay>, Local<u32>),
    garage: Res<Garage>,
    (mut shown_way, mut waited, victory, points): (Local<bool>, Local<bool>, Res<Victory>, Res<MatchPoints>),
) {
    // (téléphone tourné : la page n'a plus la même forme)
    let turned = std::mem::replace(&mut *shown_way, touch_portrait()) != touch_portrait();
    // (danse du vainqueur : l'écran de fin attend qu'elle soit finie)
    let wait = *screen.get() == AppState::GameOver && victory.running();
    let waited = std::mem::replace(&mut *waited, wait) != wait;
    if !screen.is_changed()
        && !waited
        && !turned
        && !picker.is_changed()
        && !settings.is_changed()
        && !setup.is_changed()
        && !graphics.is_changed()
        && !tab.is_changed()
        && !(*screen.get() == AppState::Settings && (controls.is_changed() || pad.is_changed() || rebinding.is_changed() || controls_tab.is_changed()))
        && *shown_edits == play.edits
    {
        return;
    }
    *shown_edits = play.edits;
    // (multijoueur local : les touches du joueur qui a ouvert le menu)
    let seat = play.editing().filter(|_| *screen.get() == AppState::Settings);
    for e in &old {
        commands.entity(e).despawn_recursive();
    }
    let f = &*fonts;
    let choices = Choices { sel: &sel, setup: &setup, lobby: &lobby, garage: &garage, choice: &choice };
    if let Some(pick) = picker.open {
        spawn_picker(&mut commands, f, pick, &choices);
        return;
    }
    match screen.get() {
        AppState::Settings => {
            let name = match *tab {
                SettingsTab::General => "général",
                SettingsTab::Graphics => "graphismes",
                SettingsTab::Audio => "audio",
                SettingsTab::Controls => "contrôles",
                SettingsTab::Test => "test",
            };
            menu_page(&mut commands, name).with_children(|p| {
                menu_title(p, f, &seat.map_or("Paramètres".to_string(), |_| format!("Pause · {}", seat_name(play.menu as u8))), 48.0);
                let mark = |on: bool| if on { "☑" } else { "☐" };
                // (les options de test n'ont pas d'effet dans une vraie partie)
                let tests = TEST_TAB && (settings_return.0 != AppState::Playing || testing());
                let tab = if *tab == SettingsTab::Test && !tests { SettingsTab::General } else { *tab };
                let tabs =
                    [
                        ("Général", MenuAction::TabGeneral, tab == SettingsTab::General),
                        ("Graphismes", MenuAction::TabGraphics, tab == SettingsTab::Graphics),
                        ("Audio", MenuAction::TabAudio, tab == SettingsTab::Audio),
                        ("Contrôles", MenuAction::TabControls, tab == SettingsTab::Controls),
                        ("Test", MenuAction::TabTest, tab == SettingsTab::Test),
                    ];
                menu_tabs(p, f, &tabs[..if tests { 5 } else { 4 }]);
                if tab == SettingsTab::Graphics {
                    let g = &*graphics;
                    menu_columns(p, |row| {
                        menu_column(row, f, "Rendu", |c| {
                            let q = g.quality().map_or("Perso", |q| q.label());
                            menu_button(c, f, &format!("Qualité : {q}"), MenuAction::CycleQuality);
                            if touch_on() {
                                // (téléphone : toujours en plein écran)
                                menu_button(c, f, &format!("Console : {}", if g.grey_shell { "grise" } else { "voiture" }), MenuAction::ToggleShell);
                                menu_note(c, f, "Grise, ou à la couleur de la voiture ; téléphone tenu debout");
                            } else {
                                menu_button(c, f, &format!("{}  Plein écran", mark(g.fullscreen)), MenuAction::ToggleFullscreen);
                            }
                            menu_button(c, f, &format!("{}  Synchro écran", mark(g.vsync)), MenuAction::ToggleVsync);
                            if !touch_on() {
                                menu_button(c, f, &format!("{}  Résolution auto", mark(g.auto_res)), MenuAction::ToggleAutoRes);
                            }
                            menu_button(c, f, &format!("{}  Anticrénelage", mark(g.antialiasing)), MenuAction::ToggleAntialiasing);
                            let shadows = if !g.shadows { "sans" } else if g.light_shadows { "allégées" } else { "complètes" };
                            menu_button(c, f, &format!("Ombres : {shadows}"), MenuAction::CycleShadows);
                            if !touch_on() {
                                menu_button(c, f, &format!("Boue : {}", g.mud.short()), MenuAction::CycleMud);
                            }
                        });
                        menu_column(row, f, "Effets", |c| {
                            menu_button(c, f, &format!("{}  Parallax du sol", mark(g.parallax)), MenuAction::ToggleParallax);
                            menu_button(c, f, &format!("{}  Halo lumineux", mark(g.halo)), MenuAction::ToggleHalo);
                            menu_button(c, f, &format!("{}  Ombres des creux", mark(g.hollows)), MenuAction::ToggleHollows);
                            menu_button(c, f, &format!("{}  Reflets du ciel", mark(g.reflections)), MenuAction::ToggleReflections);
                            menu_button(c, f, &format!("{}  Couleurs du ciel", mark(g.grading)), MenuAction::ToggleGrading);
                            menu_button(c, f, &format!("{}  Flou de vitesse", mark(g.speed_blur)), MenuAction::ToggleSpeedBlur);
                            if !touch_on() {
                                menu_button(c, f, &format!("{}  Style néon", mark(g.neon)), MenuAction::ToggleNeon);
                            }
                        });
                        menu_column(row, f, "Décor", |c| {
                            menu_button(c, f, &format!("Fumées : {}", g.smoke.label()), MenuAction::CycleSmoke);
                            menu_button(c, f, &format!("{}  Décor 3D", mark(g.scenery)), MenuAction::ToggleScenery);
                            menu_button(c, f, &format!("{}  Bac à sable", mark(g.sandbox)), MenuAction::ToggleSandbox);
                            menu_button(c, f, &format!("{}  Arbres simplifiés", mark(g.simple_trees)), MenuAction::ToggleSimpleTrees);
                            menu_button(c, f, &format!("{}  Affichage limité", mark(g.view_distance)), MenuAction::ToggleViewDistance);
                            menu_button(c, f, &format!("{}  Mémoire vidéo", mark(g.gpu_only_meshes)), MenuAction::ToggleGpuMeshes);
                            menu_note(c, f, "Décor allégé ; à la prochaine partie");
                            menu_note(c, f, if touch_on() { "Fumées : images, belles ; boules, minimum" } else { "Fumées : volumes, belles ; images, légères" });
                        });
                    });
                } else if tab == SettingsTab::Audio {
                    menu_column(p, f, "Volume", |c| {
                        menu_volume_row(c, f, "Musique", settings.music_volume, MenuAction::MusicDown, MenuAction::MusicUp);
                        menu_volume_row(c, f, "Effets", settings.sfx_volume, MenuAction::SfxDown, MenuAction::SfxUp);
                        menu_button(c, f, &format!("{}  Couper le son", mark(settings.muted)), MenuAction::ToggleMute);
                    });
                } else if tab == SettingsTab::Controls {
                    match seat {
                        Some(s) => {
                            let on_pad = matches!(s.device, Some(LocalDevice::Pad(_)));
                            let own = ActivePad { style: s.style, name: format!("Manette de {}", seat_name(play.menu as u8)), count: on_pad as usize, ..default() };
                            controls_tab_ui(p, f, &s.controls, &own, &rebinding, on_pad, false);
                        }
                        None => controls_tab_ui(p, f, &controls, &pad, &rebinding, controls_tab.0, true),
                    }
                } else if tab == SettingsTab::Test {
                    menu_columns(p, |row| {
                    menu_column(row, f, "Garage", |c| {
                        menu_button(c, f, &format!("{}  Tous les garages", mark(garage.every_room)), MenuAction::ToggleRooms);
                        menu_note(c, f, "Sans les gagner, jusqu'à la fermeture du jeu : au Garage, « Fond du garage »");
                        menu_note(c, f, "Pendant un essai de circuit :");
                        menu_note(c, f, "F1 : menu de debug (réglages)");
                        menu_note(c, f, "Pavé 1 à 6 : événement du camion");
                        menu_note(c, f, "1 caisse · 2 fumée · 3 huile");
                        menu_note(c, f, "4 invisible · 5 spécial ×2 · 6 essence");
                    });
                    menu_column(row, f, "Tests", |c| {
                        menu_note(c, f, "Seulement pendant un essai de circuit");
                        menu_button(c, f, &format!("{}  Figer les PNJ", mark(settings.freeze_npcs)), MenuAction::ToggleFreezeNpcs);
                        menu_button(c, f, &format!("{}  Roquettes test", mark(settings.test_rockets)), MenuAction::ToggleTestRockets);
                        menu_note(c, f, &format!("Une toutes les {} s, en travers de la bosse", TEST_ROCKET_INTERVAL.get() as i32));
                        menu_button(c, f, &format!("{}  Événements camion rapides", mark(settings.fast_truck_events)), MenuAction::ToggleFastTruckEvents);
                        menu_note(c, f, &format!("Un toutes les {} s au lieu de {} s", TRUCK_EVENT_TEST_INTERVAL.get() as i32, TRUCK_EVENT_INTERVAL.get() as i32));
                    });
                    });
                } else {
                    menu_columns(p, |row| {
                        menu_column(row, f, "Affichage", |c| {
                            let own = seat.map_or(&*controls, |s| &s.controls);
                            menu_button(c, f, if own.top_view { "Vue : de haut" } else { "Vue : classique" }, MenuAction::ToggleView);
                            let key = if seat.map_or(controls.device == InputDevice::Gamepad, |s| matches!(s.device, Some(LocalDevice::Pad(_)))) {
                                let style = seat.map_or(pad.style, |s| s.style);
                                own.pad[Action::View.index()].iter().flatten().next().map(|b| style.button(*b).to_string())
                            } else {
                                own.keyboard[Action::View.index()].iter().flatten().next().map(|k| k.label())
                            };
                            match key.filter(|_| !touch_on()) {
                                Some(k) => menu_note(c, f, &format!("En course : {k}")),
                                None if touch_on() => menu_note(c, f, "En course : bouton VUE"),
                                None => menu_note(c, f, "Derrière la voiture, ou au-dessus d'elle"),
                            }
                            menu_button(c, f, &format!("{}  La vue de haut tourne", mark(own.top_turns)), MenuAction::ToggleTurns);
                            menu_note(c, f, "Coché : l'avant de la voiture reste en haut");
                            menu_button(c, f, &format!("{}  Masquer les infos (²)", mark(settings.hide_hud)), MenuAction::ToggleHud);
                            menu_note(c, f, "Texte blanc en haut à gauche");
                            menu_button(c, f, &format!("{}  Mini-carte", mark(settings.show_minimap)), MenuAction::ToggleMinimap);
                            menu_note(c, f, "En bas à droite pendant les parties");
                            menu_button(c, f, &format!("{}  Chat", mark(settings.show_chat)), MenuAction::ToggleChat);
                            menu_note(c, f, "Entrée pour écrire en partie");
                        });
                        if seat.is_none() && !touch_on() {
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
                        }
                        // config de jeu : les lois des prochaines parties
                        menu_column(row, f, "Partie", |c| {
                            menu_setting(c, f, "Config", &config_label(&selected_config()), MenuAction::OpenPick(Pick::Config));
                            menu_note(c, f, "Les lois des prochaines parties (conduite, dégâts, objets...)");
                            menu_note(c, f, "En réseau : la config de l'hôte, pour tout le monde");
                            menu_note(c, f, "Créer ou modifier : F1 pendant un essai de circuit");
                            if crate::crash::latest().is_some() {
                                menu_button(c, f, "Rapport de plantage", MenuAction::ShowReport);
                                menu_note(c, f, if touch_on() { "Le dernier, à partager avec l'auteur du jeu" } else { "Montre le dernier, à envoyer à l'auteur du jeu" });
                            }
                        });
                    });
                }
                if settings_return.0 == AppState::Playing {
                    p.spawn(Node { flex_direction: if touch_portrait() { FlexDirection::Column } else { FlexDirection::Row }, column_gap: Val::Px(16.0), row_gap: Val::Px(12.0), ..default() }).with_children(|row| {
                        menu_button(row, f, "Reprendre", MenuAction::CloseSettings);
                        menu_button(row, f, "Quitter la partie", MenuAction::BackToMain);
                    });
                    if !net.enabled {
                        menu_line(p, f, "Partie en pause");
                    }
                } else {
                    menu_button(p, f, "Fermer", MenuAction::CloseSettings);
                }
                let style = match seat {
                    Some(s) => matches!(s.device, Some(LocalDevice::Pad(_))).then_some(s.style),
                    None => (controls.device == InputDevice::Gamepad).then_some(pad.style),
                };
                if touch_on() {
                    // (téléphone : ni Échap, ni manette)
                } else if let Some(style) = style {
                    menu_line(p, f, &format!("{} : ouvrir / fermer ce menu · {} : retour", style.button(GamepadButton::Start), style.button(GamepadButton::East)));
                } else {
                    menu_line(p, f, "Échap : ouvrir / fermer ce menu");
                }
            });
        }
        AppState::GameOver if wait => {}
        AppState::GameOver => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, outcome.text.as_deref().unwrap_or(if outcome.won { "Vous avez gagné !" } else { "Vous avez perdu !" }), 56.0);
                if let Some(gain) = &points.gain {
                    super::level_bar::spawn_level_bar(p, f, gain);
                }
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
                        if play.on() {
                            menu_button(p, f, "Changer les réglages", MenuAction::BackToCouch);
                        }
                        menu_button(p, f, "Retour à l'accueil", MenuAction::BackToMain);
                    }
                }
            });
        }
        AppState::EditorMenu => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Éditeur", 48.0);
                menu_button(p, f, "Circuit", MenuAction::OpenCircuitEditor);
                menu_note(p, f, "Formes, zones, bosses, décor... enregistrés dans assets/circuits");
                menu_button(p, f, "Bac à sable", MenuAction::OpenSandboxEditor);
                menu_note(p, f, "Le terrain derrière le menu et le salon : forme, bosses, tremplins, décor, et bacs de saison");
                // (se conduit au clavier ou à la manette : pas sur téléphone)
                if !touch_on() {
                    menu_button(p, f, "Sphère (ébauche)", MenuAction::OpenSphere);
                    menu_note(p, f, "Essai sur une petite planète, avec 3 PNJ. Touches 1 à 5 : aller aux pôles, sur les routes, au camion");
                }
                if !touch_on() {
                    menu_button(p, f, "Essai de boue", MenuAction::OpenMudLab);
                    menu_note(p, f, "Un grand terrain, un PNJ et un camion à l'arrêt, booster sans fin. Touches 1, 2, 3 : les trois boues, 0 : l'actuelle, 4 : autre voiture");
                }
                menu_button(p, f, "Retour", MenuAction::BackToMain);
            });
        }
        // (écrans faits ailleurs)
        AppState::MainMenu | AppState::Playing | AppState::Editor | AppState::Join | AppState::Lobby | AppState::Garage | AppState::LocalLobby => {}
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
fn controls_tab_ui(p: &mut ChildBuilder, f: &HudFonts, controls: &Controls, pad: &ActivePad, rebinding: &Rebinding, pad_tab: bool, both: bool) {
    if both {
        menu_tabs(p, f, &[("Clavier / souris", MenuAction::ControlsSubTab(0), !pad_tab), ("Manette", MenuAction::ControlsSubTab(1), pad_tab)]);
    } else {
        menu_line(p, f, "Tes touches à toi, le temps de ces parties à plusieurs : celles du jeu ne changent pas");
    }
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
    menu_line(p, f, &hint);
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
    mut buttons: Query<(&Interaction, &MenuAction, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>,
    mut local: Query<&mut DrivenCar, With<LocalCar>>,
    // (pas d'éditeur dans les simulations sans fenêtre)
    (mut editor_test, mut editor): (ResMut<crate::editor::EditorTest>, Option<ResMut<crate::editor::EditorState>>),
    (mut graphics, mut tab, mut lobby, mut garage): (ResMut<Graphics>, ResMut<SettingsTab>, ResMut<Lobby>, ResMut<Garage>),
    (mut controls, mut rebinding, mut controls_tab, real): (ResMut<Controls>, ResMut<Rebinding>, ResMut<ControlsTab>, Res<Time<Real>>),
    (mut play, mut try_planet, active): (ResMut<LocalPlay>, EventWriter<crate::sphere::TryPlanet>, Res<ActiveCircuit>),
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
                        | MenuAction::ToggleRooms
                        | MenuAction::ToggleTestRockets
                        | MenuAction::ToggleFastTruckEvents
                        | MenuAction::ToggleVsync
                        | MenuAction::CycleShadows
                        | MenuAction::ToggleSimpleTrees
                        | MenuAction::ToggleScenery
                        | MenuAction::ToggleSandbox
                        | MenuAction::ToggleFullscreen
                        | MenuAction::ToggleViewDistance
                        | MenuAction::ToggleParallax
                        | MenuAction::ToggleHalo
                        | MenuAction::ToggleHollows
                        | MenuAction::ToggleReflections
                        | MenuAction::ToggleGrading
                        | MenuAction::ToggleSpeedBlur
                        | MenuAction::ToggleNeon
                        | MenuAction::ToggleAutoRes
                        | MenuAction::ToggleGpuMeshes
                        | MenuAction::ToggleAntialiasing
                        | MenuAction::ToggleMinimap
                        | MenuAction::ToggleView
                        | MenuAction::ToggleTurns
                        | MenuAction::ToggleChat
                ) {
                    &ui.toggle
                } else {
                    &ui.click
                };
                // (le son du clic se joue avec le réglage d'avant le clic)
                play_ui(&mut commands, &settings, snd, 0.6);
                match *action {
                MenuAction::OpenCircuitEditor | MenuAction::OpenSandboxEditor => {
                    if let Some(editor) = &mut editor {
                        editor.wants_sandbox = matches!(action, MenuAction::OpenSandboxEditor);
                    }
                    next_screen.set(AppState::Editor);
                }
                MenuAction::OpenSphere => {
                    try_planet.send(crate::sphere::TryPlanet { bots: 3, mud: false });
                }
                MenuAction::OpenMudLab => {
                    try_planet.send(crate::sphere::TryPlanet { bots: 1, mud: true });
                }
                MenuAction::CloseSettings => next_screen.set(settings_return.0),
                MenuAction::MusicDown => settings.music_volume = step_volume(settings.music_volume, -0.1),
                MenuAction::MusicUp => settings.music_volume = step_volume(settings.music_volume, 0.1),
                MenuAction::SfxDown => settings.sfx_volume = step_volume(settings.sfx_volume, -0.1),
                MenuAction::SfxUp => settings.sfx_volume = step_volume(settings.sfx_volume, 0.1),
                MenuAction::ToggleMute => settings.muted = !settings.muted,
                MenuAction::ToggleHud => settings.hide_hud = !settings.hide_hud,
                MenuAction::ToggleRooms => {
                    garage.every_room = !garage.every_room;
                    // (la page se refait avec les réglages)
                    settings.set_changed();
                }
                MenuAction::ToggleFreezeNpcs => settings.freeze_npcs = !settings.freeze_npcs,
                MenuAction::ToggleTestRockets => settings.test_rockets = !settings.test_rockets,
                MenuAction::ToggleFastTruckEvents => settings.fast_truck_events = !settings.fast_truck_events,
                // (voir `pick_actions`, picker.rs)
                MenuAction::OpenPick(_) | MenuAction::Picked(_) | MenuAction::ClosePick => {}
                MenuAction::CycleDifficulty => {
                    setup.difficulty = match setup.difficulty {
                        Difficulty::Easy => Difficulty::Average,
                        Difficulty::Average => Difficulty::Hard,
                        Difficulty::Hard => Difficulty::Easy,
                    }
                }
                MenuAction::ShowReport => {
                    if let Some(path) = crate::crash::latest() {
                        crate::crash::told(path).show();
                    }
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
                    play.edit_controls(&mut controls, |c| {
                        if pad {
                            c.pad = default_pad();
                        } else {
                            c.keyboard = default_keyboard();
                        }
                    });
                }
                MenuAction::PadSetting(k, d) => {
                    let d = d as f32;
                    play.edit_controls(&mut controls, |c| match k {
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
                    });
                }
                MenuAction::ToggleView => play.edit_controls(&mut controls, |c| c.top_view = !c.top_view),
                MenuAction::ToggleTurns => play.edit_controls(&mut controls, |c| c.top_turns = !c.top_turns),
                MenuAction::ToggleMinimap => settings.show_minimap = !settings.show_minimap,
                MenuAction::ToggleChat => settings.show_chat = !settings.show_chat,
                MenuAction::CycleQuality => graphics.next_quality(),
                MenuAction::ToggleVsync => graphics.vsync = !graphics.vsync,
                MenuAction::CycleShadows => {
                    (graphics.shadows, graphics.light_shadows) = match (graphics.shadows, graphics.light_shadows) {
                        (false, _) => (true, true),
                        (true, true) => (true, false),
                        (true, false) => (false, true),
                    }
                }
                MenuAction::ToggleSimpleTrees => graphics.simple_trees = !graphics.simple_trees,
                MenuAction::ToggleFullscreen => graphics.fullscreen = !graphics.fullscreen,
                MenuAction::ToggleShell => graphics.grey_shell = !graphics.grey_shell,
                MenuAction::ToggleScenery => graphics.scenery = !graphics.scenery,
                MenuAction::ToggleSandbox => graphics.sandbox = !graphics.sandbox,
                MenuAction::ToggleViewDistance => graphics.view_distance = !graphics.view_distance,
                MenuAction::CycleSmoke => graphics.smoke = graphics.smoke.next(),
                MenuAction::CycleMud => graphics.mud = graphics.mud.next(),
                MenuAction::ToggleParallax => graphics.parallax = !graphics.parallax,
                MenuAction::ToggleHalo => graphics.halo = !graphics.halo,
                MenuAction::ToggleHollows => graphics.hollows = !graphics.hollows,
                MenuAction::ToggleReflections => graphics.reflections = !graphics.reflections,
                MenuAction::ToggleGrading => graphics.grading = !graphics.grading,
                MenuAction::ToggleSpeedBlur => graphics.speed_blur = !graphics.speed_blur,
                MenuAction::ToggleNeon => graphics.neon = !graphics.neon,
                MenuAction::ToggleAutoRes => graphics.auto_res = !graphics.auto_res,
                MenuAction::ToggleGpuMeshes => graphics.gpu_only_meshes = !graphics.gpu_only_meshes,
                MenuAction::ToggleAntialiasing => graphics.antialiasing = !graphics.antialiasing,
                MenuAction::BackToCouch => {
                    setup.end_match();
                    settings_return.0 = AppState::MainMenu;
                    next_screen.set(AppState::LocalLobby);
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
                    play.seats.clear();
                    setup.end_match();
                    settings_return.0 = AppState::MainMenu;
                    // (partie de test lancée depuis l'éditeur : on y retourne)
                    if editor_test.0 {
                        editor_test.0 = false;
                        (setup.npc, setup.bots) = editor_test.1;
                        set_testing(false);
                        next_screen.set(if active.data.planet { AppState::EditorMenu } else { AppState::Editor });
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
    (mut play, mut tab, loading, picker, victory, home): (ResMut<LocalPlay>, ResMut<SettingsTab>, Res<super::loading::Loading>, Res<Picker>, Res<Victory>, Res<super::home::Home>),
) {
    // Échap, ou Start à la manette (et le bouton « retour » pour refermer les
    // paramètres). Éditeur et écrans du réseau : Échap n'ouvre pas les
    // paramètres ; en train d'écrire dans le chat, Échap annule le message ;
    // pendant une réassignation, Échap l'annule.
    let pressed = keys.just_pressed(KeyCode::Escape) || actions.pad_menu || (actions.pad_back && *screen.get() == AppState::Settings);
    if !pressed || picker.open.is_some() || victory.running() || loading.on() || chat.typing || rebinding.busy() || matches!(*screen.get(), AppState::Editor | AppState::Join | AppState::LocalLobby | AppState::Garage) {
        return;
    }
    // (à la station, Échap ferme son écran : `shop/screen.rs`)
    if crate::shop::screen_open() && *screen.get() == AppState::Playing && !actions.pad_menu {
        return;
    }
    // (à l'accueil, Échap ferme d'abord la fenêtre ouverte)
    if matches!(*screen.get(), AppState::MainMenu | AppState::Lobby) && (home.typing || home.page != super::home::Page::None) {
        return;
    }
    if *screen.get() == AppState::Settings {
        next_screen.set(settings_return.0);
    } else {
        settings_return.0 = *screen.get();
        if play.on() {
            // le menu est à celui qui l'ouvre (au clavier : au joueur qui s'en
            // sert, sinon au joueur 1), et s'ouvre sur ses touches
            let by_pad = play.seats.iter().position(|s| s.actions.pad_menu);
            let by_keys = play.seats.iter().position(|s| s.device == Some(LocalDevice::Keyboard));
            play.menu = by_pad.or(by_keys).unwrap_or(0);
            *tab = SettingsTab::Controls;
        }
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
