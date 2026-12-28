//! Menu de debug (F1, pendant un essai de circuit lancé depuis l'éditeur).
//!
//! Un onglet par famille de réglages (conduite et voitures ; gameplay,
//! règles, modes, événements ; graphismes et éclairage), un sous-onglet par
//! groupe. Chaque réglage se change en direct, avec une info-bulle qui
//! explique ce qu'il fait. Le tout forme le « brouillon », qu'on enregistre
//! sous un nom dans un fichier de config (`assets/configs`).
//!
//! Deux sous-onglets touchent au contenu plutôt qu'aux lois du jeu : les
//! gabarits des voitures et le mode en cours. Ils s'enregistrent dans le
//! fichier de la voiture ou du mode (une voiture = un fichier, un mode = un
//! fichier), pas dans la config.
//!
//! Il se détache dans une vraie fenêtre, pour un autre écran (`debug_window.rs`).

use super::debug_window::{DebugPlace, DebugWindow};
use crate::config::knobs::{find_knob, Apply, Entry, Family, FixedEntry, Kind, KnobVal};
use crate::config::tuning::{fixed_list, knob_list};
use crate::*;
use bevy::input::mouse::MouseWheel;
use bevy_egui::{egui, EguiContexts};

/// Sous-onglet « contenu » de la famille Conduite
const CARS_TAB: &str = "Fichiers des voitures";
/// Sous-onglet « contenu » de la famille Gameplay
const MODE_TAB: &str = "Mode en cours";

const YELLOW: egui::Color32 = egui::Color32::from_rgb(255, 210, 90);
const GREEN: egui::Color32 = egui::Color32::from_rgb(130, 220, 130);
const RED: egui::Color32 = egui::Color32::from_rgb(255, 120, 110);

#[derive(Resource)]
pub(crate) struct DebugMenu {
    pub(crate) open: bool,
    /// La souris est sur le menu (pas de tir ni de caméra)
    pub(crate) pointer_over: bool,
    /// On écrit dans une case de texte (pas de conduite ni de raccourcis)
    pub(crate) typing: bool,
    family: Family,
    /// Sous-onglet choisi dans chaque famille
    group: [String; 3],
    search: String,
    only_modified: bool,
    save_name: String,
    /// Deuxième clic attendu pour remplacer / supprimer
    confirm: Option<&'static str>,
    message: Option<(String, bool)>,
    car: usize,
    /// Le gabarit d'une voiture a été changé (relu des fichiers en fin d'essai)
    cars_edited: bool,
    paused: bool,
    /// Dans une fenêtre à part, et où
    pub(crate) place: DebugPlace,
}

impl Default for DebugMenu {
    fn default() -> Self {
        DebugMenu {
            open: false,
            pointer_over: false,
            typing: false,
            family: Family::Driving,
            group: Default::default(),
            search: String::new(),
            only_modified: false,
            save_name: String::new(),
            confirm: None,
            message: None,
            car: 0,
            cars_edited: false,
            paused: false,
            place: DebugPlace::load(),
        }
    }
}

impl DebugMenu {
    fn say(&mut self, text: impl Into<String>, ok: bool) {
        self.message = Some((text.into(), ok));
    }
}

/// Le menu est permis : essai de circuit en cours, ou ébauche de sphère
fn allowed(screen: &State<AppState>, test: &crate::editor::EditorTest) -> bool {
    test.0 && *screen.get() == AppState::Playing
}

/// F1 ouvre / ferme le menu
pub(crate) fn debug_menu_key(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<AppState>>,
    test: Res<crate::editor::EditorTest>,
    mut menu: ResMut<DebugMenu>,
    mut time: ResMut<Time<Virtual>>,
) {
    if !allowed(&screen, &test) {
        if menu.open && *screen.get() != AppState::Settings {
            menu.open = false;
        }
    } else if keys.just_pressed(KeyCode::F1) {
        menu.open = !menu.open;
    }
    if !menu.open {
        menu.pointer_over = false;
        menu.typing = false;
        if menu.paused {
            menu.paused = false;
            time.unpause();
        }
    }
}

/// Souris sur le menu : pas de tir ni de molette pour la voiture ; on écrit
/// dans une case : pas de conduite ni de raccourcis clavier
pub(crate) fn debug_menu_input_guard(
    menu: Res<DebugMenu>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut wheel: ResMut<Events<MouseWheel>>,
) {
    if !menu.open {
        return;
    }
    if menu.typing {
        keys.reset_all();
    }
    if menu.pointer_over {
        mouse.reset_all();
        wheel.clear();
    }
}

/// Fin d'un essai : les voitures et le mode retrouvent leurs fichiers (ce
/// qui n'a pas été enregistré est oublié), le jeu reprend
pub(crate) fn debug_menu_end_of_test(
    test: Res<crate::editor::EditorTest>,
    mut was: Local<bool>,
    mut menu: ResMut<DebugMenu>,
    mut cars_version: ResMut<CarsVersion>,
    mut mode: ResMut<ActiveModeId>,
    mut time: ResMut<Time<Virtual>>,
) {
    if *was && !test.0 {
        if menu.cars_edited {
            set_cars(load_cars().0);
            cars_version.0 += 1;
            menu.cars_edited = false;
        }
        let id = mode.id.clone();
        mode.set(&id);
        menu.open = false;
        if menu.paused {
            menu.paused = false;
            time.unpause();
        }
    }
    *was = test.0;
}

/// Le menu lui-même
#[allow(clippy::too_many_arguments)]
pub(crate) fn debug_menu_ui(
    mut contexts: EguiContexts,
    mut menu: ResMut<DebugMenu>,
    screen: Res<State<AppState>>,
    test: Res<crate::editor::EditorTest>,
    mut time: ResMut<Time<Virtual>>,
    mut setup: ResMut<MatchSetup>,
    mut local: Query<&mut DrivenCar, With<LocalCar>>,
    windows: Query<(Entity, &Window), With<DebugWindow>>,
) {
    if !menu.open {
        return;
    }
    let menu = &mut *menu;
    let mut restart = false;
    if menu.place.detached {
        // (elle s'ouvre au début de l'image suivante)
        let Ok((entity, window)) = windows.get_single() else { return };
        let Some(ctx) = contexts.try_ctx_for_entity_mut(entity) else { return };
        let playing = allowed(&screen, &test);
        egui::CentralPanel::default().show(ctx, |ui| {
            if playing {
                menu_body(ui, menu, &mut time, &mut restart);
            } else {
                ui.centered_and_justified(|ui| ui.label("Le menu revient quand l'essai reprend."));
            }
        });
        // sur cette fenêtre, la souris et le texte ne sont pas pour le jeu ;
        // les autres touches si : on conduit sans avoir à cliquer sur le jeu
        menu.pointer_over = window.focused || window.cursor_position().is_some() || ctx.is_using_pointer();
        menu.typing = window.focused && writing(ctx);
        restart_test(restart, &mut local, &mut setup);
        return;
    }
    if !allowed(&screen, &test) {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let screen_h = ctx.screen_rect().height();
    egui::Window::new("Menu de debug  (F1)")
        .id(egui::Id::new("debug_menu"))
        .default_pos(egui::pos2(12.0, 12.0))
        .default_size(egui::vec2(640.0, (screen_h - 40.0).max(300.0)))
        .resizable(true)
        .collapsible(true)
        .show(ctx, |ui| menu_body(ui, menu, &mut time, &mut restart));
    menu.pointer_over = ctx.is_pointer_over_area() || ctx.is_using_pointer();
    menu.typing = writing(ctx);
    restart_test(restart, &mut local, &mut setup);
}

/// On écrit dans une case de texte
fn writing(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| egui::widgets::text_edit::TextEditState::load(ctx, id).is_some())
}

/// Comme « Rejouer » : retour sur la grille, monde remis à neuf, et le
/// brouillon appliqué (valeurs « à la prochaine partie » comprises)
fn restart_test(asked: bool, local: &mut Query<&mut DrivenCar, With<LocalCar>>, setup: &mut MatchSetup) {
    if !asked {
        return;
    }
    if let Ok(mut car) = local.get_single_mut() {
        car.placed_as = None;
        car.out = false;
    }
    setup.start_match();
}

/// Tout le contenu du menu, dans le jeu ou dans sa fenêtre
fn menu_body(ui: &mut egui::Ui, menu: &mut DebugMenu, time: &mut Time<Virtual>, restart: &mut bool) {
    toolbar(ui, menu, time, restart);
    ui.separator();
    // onglets des familles
    ui.horizontal(|ui| {
        for fam in Family::ALL {
            let n = knob_list().iter().filter(|e| e.family == fam && e.modified()).count();
            let text = if n > 0 { format!("{}  ({n})", fam.label()) } else { fam.label().to_string() };
            let sel = menu.family == fam && menu.search.is_empty();
            if ui.selectable_label(sel, egui::RichText::new(text).strong()).clicked() {
                menu.family = fam;
                menu.search.clear();
            }
        }
    });
    if menu.search.is_empty() {
        sub_tabs(ui, menu);
    }
    ui.separator();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if !menu.search.is_empty() {
            search_results(ui, menu);
        } else {
            let fi = family_index(menu.family);
            let group = menu.group[fi].clone();
            match group.as_str() {
                CARS_TAB => cars_panel(ui, menu),
                MODE_TAB => mode_panel(ui, menu),
                _ => knob_grid(ui, &group, entries_of(menu.family, &group, menu.only_modified), fixed_of(menu.family, &group)),
            }
        }
    });
}

fn family_index(f: Family) -> usize {
    Family::ALL.iter().position(|x| *x == f).unwrap_or(0)
}

/// Groupes d'une famille, dans l'ordre de déclaration (+ sous-onglet de contenu)
fn groups_of(f: Family) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for e in knob_list().iter().filter(|e| e.family == f) {
        if !v.contains(&e.group) {
            v.push(e.group);
        }
    }
    match f {
        Family::Driving => v.push(CARS_TAB),
        Family::Gameplay => v.push(MODE_TAB),
        Family::Graphics => {}
    }
    v
}

fn entries_of(f: Family, group: &str, only_modified: bool) -> Vec<&'static Entry> {
    knob_list().iter().filter(|e| e.family == f && e.group == group && (!only_modified || e.modified())).collect()
}

fn fixed_of(f: Family, group: &str) -> Vec<&'static FixedEntry> {
    fixed_list().iter().filter(|e| e.family == f && e.group == group).collect()
}

/// Barre du haut : config de départ, enregistrer, supprimer, recherche...
fn toolbar(ui: &mut egui::Ui, menu: &mut DebugMenu, time: &mut Time<Virtual>, restart: &mut bool) {
    let base = draft_base();
    let dirty = draft_dirty();
    let list = list_configs();
    ui.horizontal(|ui| {
        ui.label("Config de départ :");
        let shown = if dirty { format!("{}  • modifiée", config_label(&base)) } else { config_label(&base) };
        let mut pick: Option<String> = None;
        egui::ComboBox::from_id_salt("debug_base")
            .width(230.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui.selectable_label(base.is_empty(), DEFAULT_CONFIG).on_hover_text("La config du code (ne peut être ni modifiée ni supprimée)").clicked() {
                    pick = Some(String::new());
                }
                for (id, name) in &list {
                    if ui.selectable_label(*id == base, name).clicked() {
                        pick = Some(id.clone());
                    }
                }
            })
            .response
            .on_hover_text("Charge une config : ses valeurs remplacent tout de suite celles du menu (les changements non enregistrés sont perdus)");
        if let Some(id) = pick {
            match load_into_draft(&id) {
                Ok(w) if w.is_empty() => menu.say(format!("Config « {} » chargée", config_label(&id)), true),
                Ok(w) => menu.say(format!("Config chargée, avec {} avertissement(s) : {}", w.len(), w.join(" ; ")), false),
                Err(e) => menu.say(e, false),
            }
            menu.confirm = None;
        }
        // enregistrer dans la config chargée, sans retaper son nom
        let hint = if base.is_empty() {
            "La config par défaut ne peut pas être modifiée : utilise « Enregistrer sous »"
        } else if dirty {
            "Enregistre les changements dans cette config (même fichier, même nom)"
        } else {
            "Rien à enregistrer : aucun changement"
        };
        if ui.add_enabled(!base.is_empty() && dirty, egui::Button::new("💾 Enregistrer")).on_hover_text(hint).on_disabled_hover_text(hint).clicked() {
            let values = snapshot();
            match update_config(&base, &values) {
                Ok(()) => {
                    set_draft_base(&base, values);
                    menu.say(format!("Config « {} » enregistrée", config_label(&base)), true);
                }
                Err(e) => menu.say(e, false),
            }
            menu.confirm = None;
        }
        // supprimer la config de départ (jamais celle par défaut)
        let can_delete = !base.is_empty();
        let label = if menu.confirm == Some("delete") { "Supprimer vraiment ?" } else { "🗑 Supprimer" };
        let r = ui.add_enabled(can_delete, egui::Button::new(label)).on_hover_text(if can_delete {
            "Supprime le fichier de cette config (deux clics)"
        } else {
            "La config par défaut ne peut pas être supprimée"
        });
        if r.clicked() {
            if menu.confirm == Some("delete") {
                let name = config_label(&base);
                match delete_config(&base) {
                    Ok(()) => {
                        // (les valeurs du menu restent celles d'avant : seul le
                        // fichier disparaît ; le brouillon part de la config par défaut)
                        set_draft_base("", Overrides::new());
                        menu.say(format!("Config « {name} » supprimée"), true);
                    }
                    Err(e) => menu.say(e, false),
                }
                menu.confirm = None;
            } else {
                menu.confirm = Some("delete");
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Enregistrer sous :");
        ui.add(egui::TextEdit::singleline(&mut menu.save_name).hint_text("nom de la config").desired_width(200.0));
        let check = check_config_name(&menu.save_name);
        let exists = check.as_ref().is_ok_and(|id| list.iter().any(|(i, _)| i == id));
        let label = match (exists, menu.confirm == Some("save")) {
            (true, true) => "Remplacer vraiment ?",
            (true, false) => "💾 Remplacer",
            _ => "💾 Créer",
        };
        let r = ui.add_enabled(check.is_ok(), egui::Button::new(label)).on_hover_text(match &check {
            Ok(id) => format!("Enregistre les valeurs actuelles dans {CONFIGS_DIR}/{id}.json (seules les valeurs différentes de la config par défaut sont écrites)"),
            Err(e) => e.clone(),
        });
        if r.clicked() {
            if exists && menu.confirm != Some("save") {
                menu.confirm = Some("save");
            } else {
                let name = menu.save_name.trim().to_string();
                match save_config(&name, &snapshot()) {
                    Ok(id) => {
                        set_draft_base(&id, snapshot());
                        menu.say(format!("Config « {name} » enregistrée"), true);
                    }
                    Err(e) => menu.say(e, false),
                }
                menu.confirm = None;
            }
        }
        // la config de départ devient celle des parties
        let chosen = selected_config();
        let r = ui
            .add_enabled(chosen != base && !dirty, egui::Button::new("Utiliser pour mes parties"))
            .on_hover_text(format!(
                "Les parties normales se jouent avec la config choisie dans Paramètres > Général (actuellement : {}). Enregistre d'abord tes changements.",
                config_label(&chosen)
            ));
        if r.clicked() {
            select_config(&base);
            menu.say(format!("Les parties se joueront avec « {} »", config_label(&base)), true);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("↺ Tout remettre par défaut").on_hover_text("Toutes les valeurs reprennent celles de la config par défaut").clicked() {
            for e in knob_list() {
                e.reset();
            }
            draft_changed();
            menu.say("Toutes les valeurs sont revenues à la config par défaut", true);
        }
        if ui.button("⟳ Relancer l'essai").on_hover_text("Retour sur la grille, monde remis à neuf : les valeurs marquées ⟳ s'appliquent").clicked() {
            *restart = true;
        }
        let pause = if menu.paused { "▶ Reprendre" } else { "⏸ Pause" };
        if ui.button(pause).on_hover_text("Fige le jeu pendant les réglages").clicked() {
            menu.paused = !menu.paused;
            if menu.paused {
                time.pause();
            } else {
                time.unpause();
            }
        }
        ui.checkbox(&mut menu.only_modified, "Seulement les valeurs changées");
        if touch_on() {
            return;
        }
        ui.separator();
        if menu.place.detached {
            if ui.button("🗖 Remettre dans le jeu").on_hover_text("Le menu revient par-dessus l'image du jeu").clicked() {
                menu.place.detached = false;
            }
            ui.checkbox(&mut menu.place.front, "Toujours devant").on_hover_text("La fenêtre du menu reste devant les autres, même quand on clique sur le jeu");
        } else if ui.button("🗗 Détacher").on_hover_text("Met le menu dans une fenêtre à part, à poser sur un autre écran").clicked() {
            menu.place.detached = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("🔍");
        ui.add(egui::TextEdit::singleline(&mut menu.search).hint_text("chercher un réglage (nom, effet, nom dans le code...)").desired_width(380.0));
        if !menu.search.is_empty() && ui.small_button("✖").clicked() {
            menu.search.clear();
        }
    });
    let changed = knob_list().iter().filter(|e| e.modified()).count();
    ui.label(egui::RichText::new(format!("{changed} valeur(s) différente(s) de la config par défaut · partie en cours : {}", config_in_use())).weak());
    if let Some((text, ok)) = &menu.message {
        ui.label(egui::RichText::new(text).color(if *ok { GREEN } else { RED }));
    }
}

/// Sous-onglets de la famille choisie
fn sub_tabs(ui: &mut egui::Ui, menu: &mut DebugMenu) {
    let fi = family_index(menu.family);
    let groups = groups_of(menu.family);
    if !groups.iter().any(|g| *g == menu.group[fi]) {
        menu.group[fi] = groups.first().map(|g| g.to_string()).unwrap_or_default();
    }
    ui.horizontal_wrapped(|ui| {
        for g in groups {
            let n = knob_list().iter().filter(|e| e.family == menu.family && e.group == g && e.modified()).count();
            let text = if n > 0 { egui::RichText::new(format!("{g} ({n})")).color(YELLOW) } else { egui::RichText::new(g) };
            let text = if g == CARS_TAB || g == MODE_TAB { text.italics() } else { text };
            if ui.selectable_label(menu.group[fi] == g, text).clicked() {
                menu.group[fi] = g.to_string();
            }
        }
    });
}

fn search_results(ui: &mut egui::Ui, menu: &DebugMenu) {
    let q = menu.search.to_lowercase();
    let hit = |s: &str| s.to_lowercase().contains(&q);
    let mut any = false;
    for fam in Family::ALL {
        for g in groups_of(fam) {
            let list: Vec<&Entry> = knob_list()
                .iter()
                .filter(|e| e.family == fam && e.group == g && (!menu.only_modified || e.modified()) && (hit(e.label) || hit(e.key) || hit(e.tip)))
                .collect();
            if list.is_empty() {
                continue;
            }
            any = true;
            ui.label(egui::RichText::new(format!("{} › {g}", fam.label())).strong());
            knob_grid(ui, &format!("s{g}"), list, Vec::new());
            ui.add_space(6.0);
        }
    }
    if !any {
        ui.label("Aucun réglage ne correspond.");
    }
}

/// Info-bulle d'un réglage : ce qu'il fait, puis les détails
fn tooltip(e: &Entry) -> String {
    format!(
        "{}\n\nNom dans le code : {}\nPar défaut : {}   ·   plage : {} à {}\nEffet : {}",
        e.tip,
        e.key,
        e.knob.default_value().show(),
        KnobVal::Num(e.min as f64).show(),
        KnobVal::Num(e.max as f64).show(),
        e.apply.label()
    )
}

/// La grille des réglages d'un groupe
fn knob_grid(ui: &mut egui::Ui, id: &str, list: Vec<&'static Entry>, fixed: Vec<&'static FixedEntry>) {
    if list.is_empty() && fixed.is_empty() {
        ui.label("Aucune valeur changée dans ce groupe.");
        return;
    }
    ui.spacing_mut().slider_width = 210.0;
    egui::Grid::new(("debug_grid", id)).num_columns(3).striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
        for e in list {
            let modified = e.modified();
            let label = if modified { egui::RichText::new(e.label).color(YELLOW) } else { egui::RichText::new(e.label) };
            ui.label(label).on_hover_text(tooltip(e));
            let changed = knob_widget(ui, e);
            if changed {
                draft_changed();
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(modified, egui::Button::new("↺").small()).on_hover_text(format!("Revenir à la valeur par défaut ({})", e.knob.default_value().show())).clicked() {
                    e.reset();
                    draft_changed();
                }
                match e.apply {
                    Apply::Live => {}
                    Apply::Next => {
                        ui.label("⟳").on_hover_text("S'applique à la prochaine partie (ou avec « Relancer l'essai »)");
                    }
                    Apply::Launch => {
                        ui.label("⏻").on_hover_text("S'applique au prochain lancement du jeu");
                    }
                }
            });
            ui.end_row();
        }
        for f in fixed {
            ui.label(egui::RichText::new(f.label).weak()).on_hover_text(format!("{}\n\nNom dans le code : {}", f.tip, f.key));
            ui.label(egui::RichText::new(format!("🔒 {}", f.value)).weak()).on_hover_text(f.tip);
            ui.label("");
            ui.end_row();
        }
    });
}

/// L'élément d'interface d'un réglage ; vrai si la valeur a changé
fn knob_widget(ui: &mut egui::Ui, e: &'static Entry) -> bool {
    let (min, max) = (e.min, e.max);
    match (e.knob.kind(), e.knob.value()) {
        (Kind::Float | Kind::Seconds, KnobVal::Num(v)) => {
            let mut x = v as f32;
            let log = min > 0.0 && max / min >= 100.0;
            let mut s = egui::Slider::new(&mut x, min..=max).clamping(egui::SliderClamping::Always).max_decimals(4).logarithmic(log);
            if e.knob.kind() == Kind::Seconds {
                s = s.suffix(" s");
            }
            let r = ui.add(s);
            if r.drag_stopped() {
                r.surrender_focus();
            }
            r.changed() && e.knob.set_value(&KnobVal::Num(x as f64), min, max)
        }
        // choix du ciel : une liste avec les noms
        (Kind::Count, KnobVal::Num(v)) if std::ptr::addr_eq(e.knob, &SKY_CHOICE) => {
            let name = |i: usize| match i {
                0 => "Couleur unie",
                SKY_FROM_CIRCUIT.. => "Celui du circuit",
                k => SKIES[k - 1].label,
            };
            let mut x = (v.round() as usize).min(SKY_FROM_CIRCUIT);
            let before = x;
            egui::ComboBox::from_id_salt("ciel").selected_text(name(x)).show_ui(ui, |ui| {
                for i in [SKY_FROM_CIRCUIT].into_iter().chain(1..=SKIES.len()).chain([0]) {
                    ui.selectable_value(&mut x, i, name(i));
                }
            });
            x != before && e.knob.set_value(&KnobVal::Num(x as f64), min, max)
        }
        (Kind::Int | Kind::Count, KnobVal::Num(v)) => {
            let mut x = v.round() as i64;
            let r = ui.add(egui::Slider::new(&mut x, (min as i64)..=(max as i64)).clamping(egui::SliderClamping::Always));
            if r.drag_stopped() {
                r.surrender_focus();
            }
            r.changed() && e.knob.set_value(&KnobVal::Num(x as f64), min, max)
        }
        (Kind::Bool, KnobVal::Bool(b)) => {
            let mut x = b;
            let text = if x { "oui" } else { "non" };
            ui.checkbox(&mut x, text).changed() && e.knob.set_value(&KnobVal::Bool(x), min, max)
        }
        (Kind::Color, KnobVal::List(l)) if l.len() == 3 => {
            let mut c = [0u8; 3];
            for i in 0..3 {
                c[i] = (l[i].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            let r = ui.color_edit_button_srgb(&mut c);
            r.changed() && e.knob.set_value(&KnobVal::List(c.iter().map(|x| *x as f32 / 255.0).collect()), min, max)
        }
        (kind @ (Kind::Vec3 | Kind::Pair | Kind::Triple), KnobVal::List(mut l)) => {
            let names: &[&str] = match kind {
                Kind::Vec3 => &["x ", "y ", "z "],
                Kind::Pair => &["min ", "max "],
                _ => &["verte ", "grise ", "rouge "],
            };
            let speed = ((max - min) / 300.0).max(0.001);
            let mut changed = false;
            ui.horizontal(|ui| {
                for (i, v) in l.iter_mut().enumerate() {
                    let name = names.get(i).copied().unwrap_or("");
                    changed |= ui.add(egui::DragValue::new(v).speed(speed).range(min..=max).max_decimals(3).prefix(name)).changed();
                }
            });
            changed && e.knob.set_value(&KnobVal::List(l), min, max)
        }
        _ => {
            ui.label("?");
            false
        }
    }
}

// ───────────── Contenu : voitures et mode ─────────────

/// Un nombre du contenu, avec son info-bulle ; vrai si changé
fn content_slider(ui: &mut egui::Ui, label: &str, tip: &str, v: &mut f32, min: f32, max: f32) -> bool {
    ui.label(label).on_hover_text(tip);
    let r = ui.add(egui::Slider::new(v, min..=max).clamping(egui::SliderClamping::Always).max_decimals(3));
    if r.drag_stopped() {
        r.surrender_focus();
    }
    ui.end_row();
    r.changed()
}

fn cars_panel(ui: &mut egui::Ui, menu: &mut DebugMenu) {
    ui.label(
        egui::RichText::new(
            "Gabarit de chaque voiture (roues, caisse, toit, centre de gravité). Il agit tout de suite sur la physique ; \
             le dessin de la voiture suit à la prochaine partie. Une voiture = un fichier : ces valeurs s'enregistrent \
             dans le fichier de la voiture, pas dans la config. Non enregistrées, elles sont oubliées à la fin de l'essai.",
        )
        .weak(),
    );
    ui.add_space(4.0);
    let list = cars();
    if list.is_empty() {
        return;
    }
    menu.car = menu.car.min(list.len() - 1);
    ui.horizontal(|ui| {
        ui.label("Voiture :");
        egui::ComboBox::from_id_salt("debug_car").selected_text(list[menu.car].name.clone()).show_ui(ui, |ui| {
            for (i, c) in list.iter().enumerate() {
                ui.selectable_value(&mut menu.car, i, &c.name);
            }
        });
    });
    let mut def = list[menu.car].clone();
    let before = def.clone();
    ui.spacing_mut().slider_width = 210.0;
    egui::Grid::new("debug_car_grid").num_columns(2).striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(egui::RichText::new("Roues").strong());
        ui.end_row();
        let w = &mut def.wheels;
        content_slider(ui, "Rayon", "Rayon des roues (m). Plus grand : la voiture passe mieux les bosses et les ornières.", &mut w.radius, 0.3, 0.8);
        content_slider(ui, "Écart gauche-droite", "Distance (m) de chaque roue à l'axe de la voiture. Plus large : plus stable en virage, moins de tonneaux.", &mut w.x, 0.6, 1.1);
        content_slider(ui, "Essieu avant", "Position (m) de l'essieu avant (négatif = vers l'avant).", &mut w.front_z, -2.0, -0.7);
        content_slider(ui, "Essieu arrière", "Position (m) de l'essieu arrière. Empattement long : plus stable, tourne moins vite.", &mut w.rear_z, 0.7, 2.0);
        ui.label(egui::RichText::new("Caisse (ce qui touche le sol et les autres)").strong());
        ui.end_row();
        let b = &mut def.body;
        content_slider(ui, "Demi-largeur", "Demi-largeur (m) de la caisse pour les chocs.", &mut b.half_width, 0.6, 1.1);
        content_slider(ui, "Bas", "Hauteur (m) du bas de caisse : plus bas, la caisse touche le sol dans les creux.", &mut b.bottom, 0.05, 0.6);
        content_slider(ui, "Haut", "Hauteur (m) du haut de la caisse.", &mut b.top, 0.35, 1.6);
        content_slider(ui, "Avant", "Position (m) de l'avant de la caisse (négatif).", &mut b.front, -2.6, -1.3);
        content_slider(ui, "Arrière", "Position (m) de l'arrière de la caisse.", &mut b.rear, 1.3, 2.6);
        ui.label(egui::RichText::new("Toit").strong());
        ui.end_row();
        let r = &mut def.roof;
        content_slider(ui, "Demi-largeur du toit", "Demi-largeur (m) du toit (pas plus que la caisse).", &mut r.half_width, 0.3, 1.1);
        content_slider(ui, "Hauteur du toit", "Hauteur (m) du haut du toit : sur quoi la voiture se pose quand elle est retournée.", &mut r.top, 0.35, 2.2);
        content_slider(ui, "Avant du toit", "Position (m) de l'avant du toit.", &mut r.front, -2.6, 2.6);
        content_slider(ui, "Arrière du toit", "Position (m) de l'arrière du toit.", &mut r.rear, -2.6, 2.6);
        ui.label(egui::RichText::new("Équilibre et détails").strong());
        ui.end_row();
        content_slider(ui, "Centre de gravité", "Hauteur (m) du centre de gravité au-dessus du bas des roues. Bas : très stable ; haut : se couche et se retourne facilement.", &mut def.com_y, 0.4, 0.9);
        ui.label("Couleur des éclats").on_hover_text("Couleur des éclats de carrosserie arrachés");
        let lin = Color::linear_rgb(def.paint[0], def.paint[1], def.paint[2]).to_srgba();
        let mut c = [(lin.red * 255.0).round() as u8, (lin.green * 255.0).round() as u8, (lin.blue * 255.0).round() as u8];
        if ui.color_edit_button_srgb(&mut c).changed() {
            let l = Color::srgb_u8(c[0], c[1], c[2]).to_linear();
            def.paint = [l.red, l.green, l.blue];
        }
        ui.end_row();
        ui.label("Roquette").on_hover_text("Modèle de roquette tiré par cette voiture");
        egui::ComboBox::from_id_salt("debug_rocket").selected_text(rocket_name(def.rocket_style)).show_ui(ui, |ui| {
            for s in 0..ROCKET_STYLES as u8 {
                ui.selectable_value(&mut def.rocket_style, s, rocket_name(s));
            }
        });
        ui.end_row();
    });
    if def != before {
        let mut all: Vec<CarDef> = list.iter().cloned().collect();
        all[menu.car] = def.clone().sanitized();
        set_cars(all);
        menu.cars_edited = true;
    }
    ui.add_space(6.0);
    let def = cars()[menu.car].clone();
    ui.horizontal(|ui| {
        let path = format!("{CARS_DIR}/{}.json", def.id);
        if ui.button("💾 Enregistrer dans le fichier de la voiture").on_hover_text(path.clone()).clicked() {
            match std::fs::create_dir_all(CARS_DIR).and_then(|_| std::fs::write(&path, def.to_json())) {
                Ok(()) => menu.say(format!("Voiture enregistrée : {path}"), true),
                Err(e) => menu.say(format!("{path} : {e}"), false),
            }
        }
        if ui.button("↺ Relire les fichiers des voitures").on_hover_text("Oublie les changements non enregistrés").clicked() {
            set_cars(load_cars().0);
            menu.say("Voitures relues depuis leurs fichiers", true);
        }
    });
}

fn rocket_name(s: u8) -> &'static str {
    match s {
        0 => "Rouge",
        1 => "Verte",
        _ => "Jaune",
    }
}

const WIN_RULES: [(WinRule, &str); 7] = [(WinRule::LastStanding, "Dernier debout"), (WinRule::Laps, "Tours"), (WinRule::Goals, "Foot"), (WinRule::Convoy, "Chariot"), (WinRule::TruckTime, "Temps sur le camion"), (WinRule::Potato, "Patate chaude"), (WinRule::Barrel, "Baril d'essence")];

fn mode_panel(ui: &mut egui::Ui, menu: &mut DebugMenu) {
    let m0 = active_mode();
    let mut m = (*m0).clone();
    ui.label(
        egui::RichText::new(format!(
            "Règles du mode joué ({}). Les vies et les tours au départ comptent en relançant l'essai. Un mode = un fichier : \
             ces valeurs s'enregistrent dans le fichier du mode, pas dans la config. Non enregistrées, elles sont oubliées à la fin de l'essai. \
             Un mode ne touche jamais à la conduite (règle d'intégrité).",
            m.name
        ))
        .weak(),
    );
    ui.add_space(4.0);
    ui.spacing_mut().slider_width = 210.0;
    egui::Grid::new("debug_mode_grid").num_columns(2).striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label("Comment on gagne").on_hover_text("Dernier debout : le dernier joueur encore en vie gagne. Tours : le premier à boucler les tours gagne. Foot et Chariot : en équipes.");
        egui::ComboBox::from_id_salt("debug_win")
            .selected_text(WIN_RULES.iter().find(|w| w.0 == m.rules.win).map_or("?", |w| w.1))
            .show_ui(ui, |ui| {
                for (rule, name) in WIN_RULES {
                    ui.selectable_value(&mut m.rules.win, rule, name);
                }
            });
        ui.end_row();
        ui.label("Vies au départ").on_hover_text("Nombre de vies (0 = illimitées)");
        ui.add(egui::Slider::new(&mut m.rules.lives, 0..=20));
        ui.end_row();
        if m.rules.win == WinRule::Laps {
            ui.label("Tours à faire").on_hover_text("Le premier à boucler ce nombre de tours gagne");
            ui.add(egui::Slider::new(&mut m.rules.laps, 1..=99));
            ui.end_row();
        }
        if m.rules.win == WinRule::Goals {
            ui.label("Points à marquer").on_hover_text("La première équipe à ce nombre de points gagne");
            ui.add(egui::Slider::new(&mut m.rules.goals, 1..=50));
            ui.end_row();
        }
        if m.rules.win == WinRule::Convoy {
            ui.label("Tours de camion").on_hover_text("La première équipe à faire faire ce nombre de tours de piste au camion gagne");
            ui.add(egui::Slider::new(&mut m.rules.convoy_laps, 0.1..=20.0).max_decimals(1));
            ui.end_row();
        }
        if m.rules.win == WinRule::TruckTime {
            ui.label("Temps à tenir (s)").on_hover_text("Le premier à passer ce temps sur le plateau du camion gagne (en équipes : le total de l'équipe)");
            ui.add(egui::Slider::new(&mut m.rules.hold_time, 5.0..=600.0).max_decimals(0));
            ui.end_row();
        }
        if m.rules.win == WinRule::Potato {
            ui.label("Durée de la mèche (s)").on_hover_text("Temps avant que la patate explose (un peu au hasard : voir F1, « Mode : patate chaude »)");
            ui.add(egui::Slider::new(&mut m.rules.fuse, 3.0..=120.0).max_decimals(0));
            ui.end_row();
        }
        if m.rules.win == WinRule::Barrel {
            ui.label("Un plein dure (s)").on_hover_text("Secondes d'accélérateur dans un réservoir plein");
            ui.add(egui::Slider::new(&mut m.rules.tank, 10.0..=1200.0).max_decimals(0));
            ui.end_row();
        }
        if m.rules.win.optional_teams() {
            ui.label("En équipes").on_hover_text("Bleue contre Rouge, ou chacun pour soi");
            ui.checkbox(&mut m.rules.by_team, "");
            ui.end_row();
        }
        ui.label("Manches").on_hover_text("Le premier à gagner la majorité des manches remporte la partie");
        ui.horizontal(|ui| {
            for n in ROUNDS {
                ui.selectable_value(&mut m.rules.rounds, n, format!("BO{n}"));
            }
        });
        ui.end_row();
        ui.label("Objets permis").on_hover_text("Objets reçus dans les zones vertes");
        ui.horizontal(|ui| {
            ui.checkbox(&mut m.rules.items.booster, "booster");
            ui.checkbox(&mut m.rules.items.oil, "huile");
            ui.checkbox(&mut m.rules.items.rocket, "roquette");
            ui.checkbox(&mut m.rules.items.mine, "mine");
            ui.checkbox(&mut m.rules.items.shield, "bouclier");
            ui.checkbox(&mut m.rules.items.smoke, "fumée");
            ui.checkbox(&mut m.rules.items.flail, "fléau");
        });
        ui.end_row();
        ui.label("Événements du camion").on_hover_text("Caisse tractée, fumée lourde, traînée d'huile");
        ui.checkbox(&mut m.rules.truck_events, "");
        ui.end_row();
        ui.label("Dégâts d'une roquette").on_hover_text("PV perdus par une voiture touchée par une roquette");
        ui.add(egui::Slider::new(&mut m.tuning.rocket_damage, 0..=100));
        ui.end_row();
        ui.label("Multiplicateur des dégâts").on_hover_text("Multiplie tous les dégâts reçus (2 = deux fois plus)");
        ui.add(egui::Slider::new(&mut m.tuning.damage_mult, 0.0..=4.0).max_decimals(2));
        ui.end_row();
        ui.label("Soins du plateau (PV/s)").on_hover_text("PV rendus par seconde avec les 4 roues sur le plateau du camion");
        ui.add(egui::Slider::new(&mut m.tuning.heal_per_sec, 0.0..=50.0).max_decimals(1));
        ui.end_row();
    });
    if m != *m0 {
        set_active_mode(m.sanitized());
    }
    ui.add_space(6.0);
    let m = active_mode();
    ui.horizontal(|ui| {
        let path = format!("{MODES_DIR}/{}.json", m.id);
        if ui.button("💾 Enregistrer dans le fichier du mode").on_hover_text(path.clone()).clicked() {
            match std::fs::create_dir_all(MODES_DIR).and_then(|_| std::fs::write(&path, m.to_json())) {
                Ok(()) => {
                    reload_modes();
                    menu.say(format!("Mode enregistré : {path}"), true);
                }
                Err(e) => menu.say(format!("{path} : {e}"), false),
            }
        }
        if ui.button("↺ Relire le fichier du mode").clicked() {
            if let Some(saved) = modes().iter().find(|x| x.id == m.id) {
                set_active_mode(saved.clone());
                menu.say("Mode relu depuis son fichier", true);
            }
        }
    });
}

/// (pour qu'une valeur change bien la sorte attendue : utilisé par les tests)
#[allow(dead_code)]
pub(crate) fn knob_value(key: &str) -> Option<KnobVal> {
    find_knob(key).map(|e| e.knob.value())
}
