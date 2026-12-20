//! Éditeur de circuit (ébauche) : vue de dessus, en 2D, avec egui.
//!
//! On y choisit la forme de la piste (formes de base ou dessin à main
//! levée), sa largeur, la ligne de départ, les zones (règle de jeu et sol),
//! les bosses et creux, et le décor (arbres peints au pinceau, objets
//! importés posés un par un). Annuler / rétablir, enregistrer, supprimer, et
//! tester le circuit en jeu.
//!
//! Le circuit est enregistré en JSON dans assets/circuits (voir
//! `world/layout.rs` pour le format) : seules ces données sont sauvées, la
//! scène est reconstruite au chargement.

mod canvas;
mod panels;

use crate::*;
use bevy_egui::{egui, EguiContexts};
use std::sync::Arc;

pub(crate) struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorState>()
            .init_resource::<EditorTest>()
            .init_resource::<SelectedCircuit>()
            .add_systems(OnEnter(AppState::Editor), enter_editor)
            .add_systems(Update, editor_ui.run_if(in_state(AppState::Editor)))
            .add_systems(OnEnter(AppState::CarSelect), refresh_circuit_list)
            .add_systems(OnEnter(AppState::ModeSelect), refresh_circuit_list)
            .add_systems(Update, circuit_picker_ui.run_if(in_state(AppState::CarSelect)));
    }
}

/// Partie lancée depuis l'éditeur (« Tester ») : en la quittant, on revient
/// dans l'éditeur au lieu du menu principal
#[derive(Resource, Default)]
pub(crate) struct EditorTest(pub(crate) bool);

/// Circuit choisi dans la liste de l'écran de choix de la voiture
#[derive(Resource)]
pub(crate) struct SelectedCircuit {
    pub(crate) id: String,
    pub(crate) list: Vec<(String, String)>,
    /// Mode choisi pour la partie
    pub(crate) mode: String,
    /// Pseudo en cours de saisie
    pub(crate) pseudo: String,
}

impl Default for SelectedCircuit {
    fn default() -> Self {
        SelectedCircuit {
            id: BASE_CIRCUIT_ID.into(),
            list: vec![(BASE_CIRCUIT_ID.into(), "Circuit de base".into())],
            mode: DEFAULT_MODE_ID.into(),
            pseudo: String::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tool {
    Shape,
    Start,
    Zones,
    Bumps,
    Props,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PropMode {
    Paint,
    Erase,
    Place,
}

/// Ce qu'on est en train de faire glisser dans la vue
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Drag {
    None,
    Point(usize),
    Bump(usize),
    Object(usize),
    ZoneEdge(usize, bool),
    Start,
    TruckStart,
    Draw,
    Paint,
}

pub(crate) struct View {
    /// Point du monde (x, z) au centre de la vue
    pub(crate) center: Vec2,
    /// Pixels par mètre
    pub(crate) zoom: f32,
    pub(crate) fit_pending: bool,
}

#[derive(Resource)]
pub(crate) struct EditorState {
    pub(crate) data: CircuitData,
    /// Fichier du circuit ("" : pas encore enregistré ; "base" : circuit de base)
    pub(crate) id: String,
    /// Dernier état enregistré (pour prévenir avant de quitter)
    pub(crate) saved: CircuitData,
    pub(crate) undo: Vec<CircuitData>,
    pub(crate) redo: Vec<CircuitData>,
    /// Dernier état validé (une modification en cours n'y est pas encore)
    pub(crate) committed: CircuitData,
    /// Tracé calculé (refait quand la forme ou la largeur change)
    pub(crate) layout: Arc<TrackLayout>,
    pub(crate) problems: Vec<String>,
    /// Piste peinte : coins des bandes qui appartiennent à leur partie de piste (par tracé)
    pub(crate) fill_cache: Option<(Arc<TrackLayout>, Arc<Vec<bool>>)>,
    pub(crate) tool: Tool,
    pub(crate) view: View,
    pub(crate) drag: Drag,
    pub(crate) drag_last: Vec2,
    // forme
    pub(crate) preset: ShapePreset,
    pub(crate) shape_base: Vec<Vec2>,
    pub(crate) size: f32,
    pub(crate) stretch: f32,
    pub(crate) freehand: bool,
    pub(crate) drawing: Vec<Vec2>,
    pub(crate) influence: f32,
    // départ
    pub(crate) place_truck: bool,
    // zones
    pub(crate) selected_zone: Option<usize>,
    // bosses
    pub(crate) selected_bump: Option<usize>,
    pub(crate) new_bump_dip: bool,
    // décor
    pub(crate) prop_mode: PropMode,
    pub(crate) brush_prop: String,
    pub(crate) brush_radius: f32,
    pub(crate) brush_density: f32,
    pub(crate) place_model: String,
    pub(crate) selected_object: Option<usize>,
    pub(crate) models: Vec<String>,
    pub(crate) scatter_cache: (Vec<PaintStroke>, Vec<Vec2>),
    // fichiers
    pub(crate) circuits: Vec<(String, String)>,
    pub(crate) message: String,
    pub(crate) confirm_delete: bool,
    pub(crate) confirm_quit: bool,
    pub(crate) confirm_new: Option<ShapePreset>,
    /// Signature du joueur, mise sur les circuits qu'il enregistre
    pub(crate) author_tag: String,
}

impl Default for EditorState {
    fn default() -> Self {
        let mut data = CircuitData::base();
        data.name = "Mon circuit".into();
        let layout = Arc::new(TrackLayout::build(&data));
        let shape_base = data.shape.points.iter().map(|p| Vec2::new(p[0], p[1])).collect();
        EditorState {
            saved: data.clone(),
            committed: data.clone(),
            problems: layout.problems(),
            fill_cache: None,
            layout,
            data,
            id: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            tool: Tool::Shape,
            view: View { center: Vec2::ZERO, zoom: 4.0, fit_pending: true },
            drag: Drag::None,
            drag_last: Vec2::ZERO,
            preset: ShapePreset::Ring,
            shape_base,
            size: 1.0,
            stretch: 1.0,
            freehand: false,
            drawing: Vec::new(),
            influence: 12.0,
            place_truck: false,
            selected_zone: None,
            selected_bump: None,
            new_bump_dip: false,
            prop_mode: PropMode::Paint,
            brush_prop: PROP_TREE.into(),
            brush_radius: 10.0,
            brush_density: 1.5,
            place_model: PROP_TREE.into(),
            selected_object: None,
            models: Vec::new(),
            scatter_cache: (Vec::new(), Vec::new()),
            circuits: Vec::new(),
            message: String::new(),
            confirm_delete: false,
            confirm_quit: false,
            confirm_new: None,
            author_tag: String::new(),
        }
    }
}

impl EditorState {
    /// Recalcule le tracé si la forme ou la largeur a changé
    pub(crate) fn refresh_layout(&mut self) {
        let l = &self.layout.data;
        if l.shape != self.data.shape || l.track_width != self.data.track_width {
            self.layout = Arc::new(TrackLayout::build(&self.data));
            self.problems = self.layout.problems();
        } else if l != &self.data {
            // (le reste ne change pas la géométrie : on garde la grille)
            let mut lay = TrackLayout::build_light(&self.layout, &self.data);
            lay.data = self.data.clone();
            self.layout = Arc::new(lay);
        }
    }

    /// Remplace tout le circuit (ouverture, nouveau)
    pub(crate) fn load(&mut self, id: &str, data: CircuitData) {
        self.id = id.to_string();
        self.saved = data.clone();
        self.committed = data.clone();
        self.data = data;
        self.undo.clear();
        self.redo.clear();
        self.reset_shape_base();
        self.selected_bump = None;
        self.selected_object = None;
        self.selected_zone = None;
        self.view.fit_pending = true;
        self.refresh_layout();
    }

    pub(crate) fn reset_shape_base(&mut self) {
        self.shape_base = self.data.shape.points.iter().map(|p| Vec2::new(p[0], p[1])).collect();
        self.size = 1.0;
        self.stretch = 1.0;
    }

    pub(crate) fn set_points(&mut self, pts: &[Vec2]) {
        self.data.shape.points = pts.iter().map(|p| [p.x, p.y]).collect();
    }

    /// Valide l'état actuel pour annuler / rétablir (une fois la souris lâchée)
    pub(crate) fn commit(&mut self) {
        if self.data != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, self.data.clone()));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    pub(crate) fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.data, prev));
            self.committed = self.data.clone();
            self.after_history();
        }
    }

    pub(crate) fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.data, next));
            self.committed = self.data.clone();
            self.after_history();
        }
    }

    fn after_history(&mut self) {
        self.reset_shape_base();
        self.selected_bump = self.selected_bump.filter(|i| *i < self.data.bumps.len());
        self.selected_object = self.selected_object.filter(|i| *i < self.data.props.objects.len());
        self.selected_zone = self.selected_zone.filter(|i| *i < self.data.zones.len());
        self.refresh_layout();
    }

    pub(crate) fn unsaved(&self) -> bool {
        self.data != self.saved
    }

    pub(crate) fn refresh_files(&mut self) {
        self.circuits = list_circuits();
        self.models = list_prop_models();
    }
}

impl TrackLayout {
    /// Même géométrie que `geo`, autres zones / bosses / départ (sans refaire
    /// la grille de recherche)
    pub(crate) fn build_light(geo: &TrackLayout, data: &CircuitData) -> TrackLayout {
        geo.with_data(data)
    }
}

impl EditorState {
    /// Supprime l'élément sélectionné avec l'outil en cours (bosse ou creux,
    /// objet posé)
    fn delete_selected(&mut self) {
        match self.tool {
            Tool::Bumps => {
                if let Some(i) = self.selected_bump.take().filter(|i| *i < self.data.bumps.len()) {
                    let b = self.data.bumps.remove(i);
                    self.message = format!("{} supprimé{}", if b.height >= 0.0 { "Bosse" } else { "Creux" }, if b.height >= 0.0 { "e" } else { "" });
                }
            }
            Tool::Props => {
                if let Some(i) = self.selected_object.take().filter(|i| *i < self.data.props.objects.len()) {
                    self.data.props.objects.remove(i);
                    self.message = "Objet supprimé".into();
                }
            }
            _ => {}
        }
    }
}

/// Un champ de texte a le clavier (nom du circuit...) : pas de raccourcis.
/// (`wants_keyboard_input` d'egui est vrai dès qu'un widget quelconque a le
/// focus, même la vue du circuit après un clic : on ne s'en sert pas.)
fn typing(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| egui::widgets::text_edit::TextEditState::load(ctx, id).is_some())
}

fn enter_editor(mut st: ResMut<EditorState>, profile: Res<PlayerIdentity>) {
    st.author_tag = profile.author_tag();
    st.refresh_files();
    st.drag = Drag::None;
}

/// L'éditeur : barre du haut (fichier, annuler...), outils à gauche, vue au centre
#[allow(clippy::too_many_arguments)]
fn editor_ui(
    mut contexts: EguiContexts,
    mut st: ResMut<EditorState>,
    mut next_screen: ResMut<NextState<AppState>>,
    mut active: ResMut<ActiveCircuit>,
    mut test: ResMut<EditorTest>,
    mut net: ResMut<Net>,
    mut setup: ResMut<MatchSetup>,
    mut choice: ResMut<CarChoice>,
    mut local: Query<(&mut DrivenCar, &mut PlayerProfile), With<LocalCar>>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let st = &mut *st;
    // raccourcis clavier
    if !typing(ctx) {
        let (z, y, shift) = ctx.input(|i| (i.modifiers.command && i.key_pressed(egui::Key::Z), i.modifiers.command && i.key_pressed(egui::Key::Y), i.modifiers.shift));
        if z && !shift {
            st.undo();
        } else if y || (z && shift) {
            st.redo();
        }
        // Suppr : supprime la bosse (ou l'objet) sélectionné
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && st.drag == Drag::None {
            st.delete_selected();
        }
    }

    let mut action = panels::Action::None;
    egui::TopBottomPanel::top("editor_top").show(ctx, |ui| {
        action = panels::top_bar(ui, st);
    });
    egui::TopBottomPanel::bottom("editor_status").show(ctx, |ui| panels::status_bar(ui, st));
    egui::SidePanel::left("editor_tools").resizable(false).exact_width(310.0).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| panels::tool_panel(ui, st));
    });
    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(egui::Color32::from_rgb(34, 70, 38)))
        .show(ctx, |ui| canvas::canvas(ui, st));
    if let panels::Action::None = action {
        action = panels::dialogs(ctx, st);
    }

    // la forme a pu changer : tracé à jour
    st.refresh_layout();
    // une modification terminée (souris lâchée) devient une étape d'annulation
    let pointer_down = ctx.input(|i| i.pointer.any_down());
    if !pointer_down && st.drag == Drag::None {
        st.commit();
    }

    match action {
        panels::Action::None => {}
        panels::Action::Quit => {
            st.confirm_quit = false;
            next_screen.set(AppState::MainMenu);
        }
        panels::Action::Test => {
            // partie solo sur ce circuit, tel qu'il est dans l'éditeur
            let id = if st.id.is_empty() { "__editeur".to_string() } else { st.id.clone() };
            active.set(&id, st.data.clone());
            net.enabled = false;
            net.role = Role::Host;
            net.my_index = Some(0);
            net.remote.clear();
            if choice.0.is_none() {
                choice.0 = Some(0);
            }
            if let Ok((mut car, mut profile)) = local.get_single_mut() {
                car.placed_as = None;
                car.out = false;
                // essai du circuit : profil Dieu (objets partout et à volonté,
                // changement de voiture en roulant)
                profile.0 = ProfileKind::Dieu;
            }
            set_testing(true);
            // un PNJ par défaut pour essayer les attaques
            setup.npc = true;
            setup.bots = setup.bots.max(1);
            setup.start_match();
            test.0 = true;
            next_screen.set(AppState::Playing);
        }
    }
}

fn refresh_circuit_list(mut sel: ResMut<SelectedCircuit>, active: Res<ActiveCircuit>, mode: Res<ActiveModeId>, profile: Res<PlayerIdentity>) {
    sel.list = list_circuits();
    sel.mode = mode.id.clone();
    sel.pseudo = profile.pseudo.clone();
    // le circuit sur lequel on vient de jouer reste choisi
    if sel.list.iter().any(|(id, _)| *id == active.id) {
        sel.id = active.id.clone();
    }
    if !sel.list.iter().any(|(id, _)| *id == sel.id) {
        sel.id = BASE_CIRCUIT_ID.into();
    }
}

/// Listes déroulantes du circuit et du mode, et pseudo, en haut de l'écran
/// de choix de la voiture
fn circuit_picker_ui(mut contexts: EguiContexts, mut sel: ResMut<SelectedCircuit>, mut profile: ResMut<PlayerIdentity>) {
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let sel = &mut *sel;
    egui::Area::new(egui::Id::new("circuit_picker"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 34.0])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Circuit :").size(18.0).strong());
                    let current = sel.list.iter().find(|(id, _)| *id == sel.id).map_or("?".to_string(), |(_, n)| n.clone());
                    egui::ComboBox::from_id_salt("circuit_combo")
                        .width(220.0)
                        .selected_text(egui::RichText::new(current).size(18.0))
                        .show_ui(ui, |ui| {
                            for (id, name) in &sel.list {
                                ui.selectable_value(&mut sel.id, id.clone(), name);
                            }
                        });
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("Mode :").size(18.0).strong());
                    let all = modes();
                    let current = all.iter().find(|m| m.id == sel.mode).map_or("?".to_string(), |m| m.name.clone());
                    egui::ComboBox::from_id_salt("mode_combo")
                        .width(170.0)
                        .selected_text(egui::RichText::new(current).size(18.0))
                        .show_ui(ui, |ui| {
                            for m in all.iter() {
                                ui.selectable_value(&mut sel.mode, m.id.clone(), &m.name).on_hover_text(&m.description);
                            }
                        });
                });
                if let Some(m) = modes().iter().find(|m| m.id == sel.mode) {
                    ui.label(egui::RichText::new(format!("{} — {}", m.description, m.summary())).size(14.0));
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Pseudo :").size(16.0).strong());
                    let r = ui.add(egui::TextEdit::singleline(&mut sel.pseudo).desired_width(180.0).char_limit(20));
                    if r.lost_focus() {
                        let p = clean_pseudo(&sel.pseudo);
                        sel.pseudo = p.clone();
                        if p != profile.pseudo {
                            profile.pseudo = p;
                            profile.save();
                        }
                    }
                });
            });
        });
}
