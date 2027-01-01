//! Éditeur de circuit (ébauche) : vue de dessus, en 2D, avec egui.
//!
//! On y choisit la forme de la piste (formes de base ou dessin à main
//! levée), sa largeur, la ligne de départ, les zones (règle de jeu et sol),
//! les déployables (bosses, creux, stations, tremplins, boosters), et le décor (arbres peints au pinceau, objets
//! importés posés un par un). Annuler / rétablir, enregistrer, supprimer, et
//! tester le circuit en jeu.
//!
//! Le circuit est enregistré en JSON dans assets/circuits (voir
//! `world/layout.rs` pour le format) : seules ces données sont sauvées, la
//! scène est reconstruite au chargement.

mod canvas;
mod panels;
mod scale;
pub(crate) mod strokes;

use crate::*;
use bevy_egui::{egui, EguiContexts};
use std::sync::Arc;
use strokes::{Snap, StrokeAct, StrokeTool};

pub(crate) struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorState>()
            .init_resource::<EditorTest>()
            .init_resource::<SelectedCircuit>()
            .add_systems(OnEnter(AppState::Editor), enter_editor)
            .add_systems(Update, editor_ui.run_if(in_state(AppState::Editor)))
            .add_systems(OnEnter(AppState::LocalLobby), refresh_circuit_list);
    }
}

/// Partie lancée depuis l'éditeur (« Jouer ») : en la quittant, on revient
/// dans l'éditeur au lieu du menu principal, et le choix de PNJ du menu solo
/// (avec ou sans, combien) redevient ce qu'il était
#[derive(Resource, Default)]
pub(crate) struct EditorTest(pub(crate) bool, pub(crate) (bool, u8));

/// Circuit et mode choisis à l'accueil
#[derive(Resource)]
pub(crate) struct SelectedCircuit {
    pub(crate) id: String,
    pub(crate) list: Vec<(String, String)>,
    /// Mode choisi pour la partie
    pub(crate) mode: String,
}

impl Default for SelectedCircuit {
    fn default() -> Self {
        SelectedCircuit {
            id: BASE_CIRCUIT_ID.into(),
            list: vec![(BASE_CIRCUIT_ID.into(), "Circuit de base".into())],
            mode: DEFAULT_MODE_ID.into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tool {
    Shape,
    /// Pinceau : ajouter ou gommer de la piste
    Brush,
    Start,
    /// Départ et trajet du camion
    Truck,
    Zones,
    Bumps,
    Props,
    /// Ciel et lumière du circuit
    Sky,
}

/// Ce que pose un clic sur la piste dans l'onglet « Déployables »
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NewItem {
    Bump,
    Dip,
    Station,
    Tremplin,
    Booster,
}

/// Poignée d'une bosse : bout avant / arrière (longueur), côté (largeur)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BumpHandle {
    Length,
    Width,
}

/// Poignée d'un tremplin, d'un booster ou d'une station : bout (longueur),
/// côté (largeur), rond au bout de sa tige (rotation)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BoxHandle {
    Length,
    Width,
    Turn,
}

/// Un élément sélectionné (plusieurs à la fois avec Maj)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sel {
    Bump(usize),
    Object(usize),
    Station(usize),
    Tremplin(usize),
    Booster(usize),
}

/// Un élément copié (Ctrl+C), avec sa position par rapport au centre du groupe
#[derive(Clone, Debug)]
pub(crate) enum ClipItem {
    Bump(BumpData, Vec2),
    Object(PropObject, Vec2),
    Station(StationData, Vec2),
    Tremplin(TremplinData, Vec2),
    Booster(BoostPadData, Vec2),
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
    /// Trajet du camion attrapé ici
    TruckPath(Vec2),
    /// Étape du trajet du camion
    TruckVia(usize),
    Draw,
    Paint,
    /// Pinceau de piste
    Brush,
    /// Poignée de taille d'une bosse
    BumpHandle(usize, BumpHandle),
    /// Poignée de taille ou de rotation d'un autre déployable
    BoxHandle(Sel, BoxHandle),
    /// Trait droit et cercle (son centre) du pinceau de piste
    Line,
    Circle(Vec2),
    Station(usize),
    Tremplin(usize),
    Booster(usize),
    /// Rectangle d'un nouveau booster, depuis ce coin
    NewBooster(Vec2),
    /// Plusieurs éléments sélectionnés déplacés ensemble
    Group,
    /// Rectangle de sélection (Maj + glisser), depuis ce point
    BoxSelect(Vec2),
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
    /// Ce qu'on vient modifier : le bac à sable du menu, ou un circuit
    pub(crate) wants_sandbox: bool,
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
    /// Panneau « Tester » : ouvert ici (coin), mode et nombre de PNJ choisis
    pub(crate) test_panel: Option<egui::Pos2>,
    pub(crate) test_mode: String,
    pub(crate) test_bots: u8,
    /// Un essai a déjà été lancé
    pub(crate) tried: bool,
    pub(crate) drag: Drag,
    pub(crate) drag_last: Vec2,
    // forme
    pub(crate) preset: ShapePreset,
    // échelle et étirement (scale.rs) : le circuit de départ, ce qu'on en a
    // tiré la dernière fois, les choix, ceux déjà appliqués, les échelles permises
    pub(crate) base: CircuitData,
    pub(crate) based: CircuitData,
    pub(crate) size: f32,
    pub(crate) stretch: f32,
    pub(crate) applied: (f32, f32),
    pub(crate) sizes: (f32, f32),
    pub(crate) freehand: bool,
    pub(crate) drawing: Vec<Vec2>,
    pub(crate) influence: f32,
    // trajet du camion pendant qu'on le tire : souris, et résultat
    pub(crate) reroute: Option<(Vec2, Result<Arc<TrackLayout>, &'static str>)>,
    // zones
    pub(crate) selected_zone: Option<usize>,
    // bosses, creux, stations et tremplins
    pub(crate) selected_bump: Option<usize>,
    pub(crate) selected_station: Option<usize>,
    pub(crate) selected_tremplin: Option<usize>,
    pub(crate) selected_booster: Option<usize>,
    pub(crate) new_item: NewItem,
    // pinceau de piste
    pub(crate) stroke_tool: StrokeTool,
    pub(crate) stroke_act: StrokeAct,
    /// Couleur de zone du pinceau (None : ne pas changer la zone)
    pub(crate) stroke_zone: Option<ZoneKind>,
    pub(crate) stroke_snap: bool,
    pub(crate) circle_full: bool,
    /// D'où part le trait en cours
    pub(crate) stroke_from: Option<Snap>,
    /// Main levée : le début du trait en cours dans `data.paint`
    pub(crate) hand_start: usize,
    pub(crate) track_brush_radius: f32,
    /// Murs de la piste peinte, calculés une fois par tracé
    pub(crate) wall_cache: Option<(Arc<TrackLayout>, Arc<Vec<Vec<Vec2>>>)>,
    /// Image de la piste peinte, une fois par tracé
    pub(crate) paint_picture: Option<(Arc<TrackLayout>, egui::TextureHandle)>,
    // sélection multiple et presse-papier
    pub(crate) selection: Vec<Sel>,
    pub(crate) clipboard: Vec<ClipItem>,
    /// Position de la souris dans la vue (m), pour coller
    pub(crate) mouse_world: Option<Vec2>,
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
    /// Vignettes des ciels (dans l'ordre de `SKIES`)
    pub(crate) sky_previews: Vec<egui::TextureId>,
}

impl Default for EditorState {
    fn default() -> Self {
        let mut data = CircuitData::base();
        data.name = "Mon circuit".into();
        let layout = Arc::new(TrackLayout::build(&data));
        EditorState {
            base: data.clone(),
            based: data.clone(),
            saved: data.clone(),
            committed: data.clone(),
            problems: layout.problems(),
            fill_cache: None,
            layout,
            data,
            wants_sandbox: false,
            id: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            tool: Tool::Shape,
            view: View { center: Vec2::ZERO, zoom: 4.0, fit_pending: true },
            test_panel: None,
            test_mode: DEFAULT_MODE_ID.into(),
            test_bots: 3,
            tried: false,
            drag: Drag::None,
            drag_last: Vec2::ZERO,
            preset: ShapePreset::Ring,
            size: 1.0,
            stretch: 1.0,
            applied: (1.0, 1.0),
            sizes: (1.0, 1.0),
            freehand: false,
            drawing: Vec::new(),
            influence: 12.0,
            reroute: None,
            selected_zone: None,
            selected_bump: None,
            selected_station: None,
            selected_tremplin: None,
            selected_booster: None,
            new_item: NewItem::Bump,
            stroke_tool: StrokeTool::Hand,
            stroke_act: StrokeAct::Add,
            stroke_zone: None,
            stroke_snap: true,
            circle_full: false,
            stroke_from: None,
            hand_start: 0,
            track_brush_radius: 4.0,
            wall_cache: None,
            paint_picture: None,
            selection: Vec::new(),
            clipboard: Vec::new(),
            mouse_world: None,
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
            sky_previews: Vec::new(),
        }
    }
}

impl EditorState {
    /// Recalcule le tracé si la forme ou la largeur a changé
    pub(crate) fn refresh_layout(&mut self) {
        let l = &self.layout.data;
        // (pendant un coup de pinceau, la piste peinte n'est recalculée qu'à
        // la fin : en attendant, la vue montre les cercles du pinceau)
        if self.drag == Drag::Brush && l.paint != self.data.paint {
            let mut a = l.clone();
            a.paint = self.data.paint.clone();
            if a == self.data {
                return;
            }
        }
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
        self.selected_station = None;
        self.selected_tremplin = None;
        self.selected_booster = None;
        self.selection.clear();
        self.selected_zone = None;
        self.view.fit_pending = true;
        self.refresh_layout();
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
        self.selected_station = self.selected_station.filter(|i| *i < self.data.stations.len());
        self.selected_tremplin = self.selected_tremplin.filter(|i| *i < self.data.tremplins.len());
        self.selected_booster = self.selected_booster.filter(|i| *i < self.data.boosters.len());
        self.clean_selection();
        self.refresh_layout();
    }

    pub(crate) fn unsaved(&self) -> bool {
        self.data != self.saved
    }

    pub(crate) fn refresh_files(&mut self) {
        self.circuits = if self.data.sandbox { crate::sandbox::list_sandboxes().into_iter().map(|(id, d)| (id, d.name)).collect() } else { list_circuits() };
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
        if self.selection.len() > 1 {
            let n = self.selection.len();
            self.delete_selection();
            self.message = format!("{n} éléments supprimés");
            return;
        }
        if self.tool == Tool::Bumps {
            if let Some(i) = self.selected_station.take().filter(|i| *i < self.data.stations.len()) {
                self.data.stations.remove(i);
                self.selection.clear();
                self.message = "Station supprimée".into();
                return;
            }
            if let Some(i) = self.selected_tremplin.take().filter(|i| *i < self.data.tremplins.len()) {
                self.data.tremplins.remove(i);
                self.selection.clear();
                self.message = "Tremplin supprimé".into();
                return;
            }
            if let Some(i) = self.selected_booster.take().filter(|i| *i < self.data.boosters.len()) {
                self.data.boosters.remove(i);
                self.selection.clear();
                self.message = "Booster supprimé".into();
                return;
            }
        }
        self.selection.clear();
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

impl EditorState {
    /// Retire de la sélection ce qui n'existe plus
    pub(crate) fn clean_selection(&mut self) {
        let (nb, no, ns, nt) = (self.data.bumps.len(), self.data.props.objects.len(), self.data.stations.len(), self.data.tremplins.len());
        self.selection.retain(|s| match s {
            Sel::Bump(i) => *i < nb,
            Sel::Object(i) => *i < no,
            Sel::Station(i) => *i < ns,
            Sel::Tremplin(i) => *i < nt,
            Sel::Booster(i) => *i < self.data.boosters.len(),
        });
    }

    /// Supprime tous les éléments sélectionnés
    pub(crate) fn delete_selection(&mut self) {
        let mut bumps: Vec<usize> = self.selection.iter().filter_map(|s| if let Sel::Bump(i) = s { Some(*i) } else { None }).collect();
        let mut objects: Vec<usize> = self.selection.iter().filter_map(|s| if let Sel::Object(i) = s { Some(*i) } else { None }).collect();
        let mut stations: Vec<usize> = self.selection.iter().filter_map(|s| if let Sel::Station(i) = s { Some(*i) } else { None }).collect();
        let mut tremplins: Vec<usize> = self.selection.iter().filter_map(|s| if let Sel::Tremplin(i) = s { Some(*i) } else { None }).collect();
        let mut boosters: Vec<usize> = self.selection.iter().filter_map(|s| if let Sel::Booster(i) = s { Some(*i) } else { None }).collect();
        for v in [&mut bumps, &mut objects, &mut stations, &mut tremplins, &mut boosters] {
            v.sort_unstable();
            v.dedup();
        }
        for i in bumps.into_iter().rev() {
            if i < self.data.bumps.len() {
                self.data.bumps.remove(i);
            }
        }
        for i in objects.into_iter().rev() {
            if i < self.data.props.objects.len() {
                self.data.props.objects.remove(i);
            }
        }
        for i in stations.into_iter().rev() {
            if i < self.data.stations.len() {
                self.data.stations.remove(i);
            }
        }
        for i in tremplins.into_iter().rev() {
            if i < self.data.tremplins.len() {
                self.data.tremplins.remove(i);
            }
        }
        for i in boosters.into_iter().rev() {
            if i < self.data.boosters.len() {
                self.data.boosters.remove(i);
            }
        }
        self.selection.clear();
        self.selected_bump = None;
        self.selected_object = None;
        self.selected_station = None;
        self.selected_tremplin = None;
        self.selected_booster = None;
    }

    /// Centre (m) d'un élément sélectionnable
    pub(crate) fn sel_pos(&self, s: Sel) -> Option<Vec2> {
        let lay = &self.layout;
        match s {
            Sel::Bump(i) => self.data.bumps.get(i).map(|b| lay.point(b.at * TAU, lay.mid_r + b.offset)),
            Sel::Object(i) => self.data.props.objects.get(i).map(|o| Vec2::new(o.pos[0], o.pos[2])),
            Sel::Station(i) => self.data.stations.get(i).map(|s| s.center()),
            Sel::Tremplin(i) => self.data.tremplins.get(i).map(|t| t.center()),
            Sel::Booster(i) => self.data.boosters.get(i).map(|b| b.center()),
        }
    }

    /// Déplace un élément de `delta` (m)
    pub(crate) fn move_sel(&mut self, s: Sel, delta: Vec2) {
        let lay = self.layout.clone();
        match s {
            Sel::Bump(i) => {
                if let Some(b) = self.data.bumps.get_mut(i) {
                    let p = lay.point(b.at * TAU, lay.mid_r + b.offset) + delta;
                    let (u, r) = lay.uv(p);
                    b.at = u / TAU;
                    if b.width < lay.half_w * 2.0 || lay.mask.is_some() {
                        b.offset = r - lay.mid_r;
                    }
                }
            }
            Sel::Object(i) => {
                if let Some(o) = self.data.props.objects.get_mut(i) {
                    o.pos[0] += delta.x;
                    o.pos[2] += delta.y;
                }
            }
            Sel::Station(i) => {
                if let Some(s) = self.data.stations.get_mut(i) {
                    s.x += delta.x;
                    s.z += delta.y;
                }
            }
            Sel::Tremplin(i) => {
                if let Some(t) = self.data.tremplins.get_mut(i) {
                    t.x += delta.x;
                    t.z += delta.y;
                }
            }
            Sel::Booster(i) => {
                if let Some(b) = self.data.boosters.get_mut(i) {
                    b.x += delta.x;
                    b.z += delta.y;
                }
            }
        }
    }

    /// Ctrl+C : copie la sélection (ou l'élément choisi)
    pub(crate) fn copy_selection(&mut self) {
        let mut items = self.selection.clone();
        if items.is_empty() {
            match self.tool {
                Tool::Bumps => {
                    items.extend(self.selected_bump.map(Sel::Bump));
                    items.extend(self.selected_station.map(Sel::Station));
                    items.extend(self.selected_tremplin.map(Sel::Tremplin));
                    items.extend(self.selected_booster.map(Sel::Booster));
                }
                Tool::Props => items.extend(self.selected_object.map(Sel::Object)),
                _ => {}
            }
        }
        let pos: Vec<(Sel, Vec2)> = items.iter().filter_map(|s| self.sel_pos(*s).map(|p| (*s, p))).collect();
        if pos.is_empty() {
            self.message = "Rien à copier : sélectionne des éléments (Maj + clic, ou Maj + glisser)".into();
            return;
        }
        let center = pos.iter().fold(Vec2::ZERO, |a, (_, p)| a + *p) / pos.len() as f32;
        self.clipboard = pos
            .into_iter()
            .filter_map(|(s, p)| {
                let rel = p - center;
                match s {
                    Sel::Bump(i) => self.data.bumps.get(i).map(|b| ClipItem::Bump(b.clone(), rel)),
                    Sel::Object(i) => self.data.props.objects.get(i).map(|o| ClipItem::Object(o.clone(), rel)),
                    Sel::Station(i) => self.data.stations.get(i).map(|s| ClipItem::Station(s.clone(), rel)),
                    Sel::Tremplin(i) => self.data.tremplins.get(i).map(|t| ClipItem::Tremplin(t.clone(), rel)),
                    Sel::Booster(i) => self.data.boosters.get(i).map(|b| ClipItem::Booster(b.clone(), rel)),
                }
            })
            .collect();
        self.message = format!("{} élément(s) copié(s) : Ctrl+V pour les coller sous la souris", self.clipboard.len());
    }

    /// Ctrl+V : colle le groupe copié, centré sous la souris
    pub(crate) fn paste(&mut self) {
        if self.clipboard.is_empty() {
            return;
        }
        let lay = self.layout.clone();
        let at = self.mouse_world.unwrap_or(self.view.center);
        let mut new_sel = Vec::new();
        for item in self.clipboard.clone() {
            match item {
                ClipItem::Bump(mut b, rel) => {
                    let (u, r) = lay.uv(at + rel);
                    b.at = u / TAU;
                    if b.width < lay.half_w * 2.0 || lay.mask.is_some() {
                        b.offset = r - lay.mid_r;
                    }
                    self.data.bumps.push(b);
                    new_sel.push(Sel::Bump(self.data.bumps.len() - 1));
                }
                ClipItem::Object(mut o, rel) => {
                    o.pos[0] = at.x + rel.x;
                    o.pos[2] = at.y + rel.y;
                    self.data.props.objects.push(o);
                    new_sel.push(Sel::Object(self.data.props.objects.len() - 1));
                }
                ClipItem::Station(mut s, rel) => {
                    s.x = at.x + rel.x;
                    s.z = at.y + rel.y;
                    self.data.stations.push(s);
                    new_sel.push(Sel::Station(self.data.stations.len() - 1));
                }
                ClipItem::Tremplin(mut t, rel) => {
                    t.x = at.x + rel.x;
                    t.z = at.y + rel.y;
                    self.data.tremplins.push(t);
                    new_sel.push(Sel::Tremplin(self.data.tremplins.len() - 1));
                }
                ClipItem::Booster(mut b, rel) => {
                    b.x = at.x + rel.x;
                    b.z = at.y + rel.y;
                    self.data.boosters.push(b);
                    new_sel.push(Sel::Booster(self.data.boosters.len() - 1));
                }
            }
        }
        self.message = format!("{} élément(s) collé(s)", new_sel.len());
        self.selection = new_sel;
        self.selected_bump = None;
        self.selected_object = None;
        self.selected_station = None;
        self.selected_tremplin = None;
        self.selected_booster = None;
        self.commit();
    }
}

/// Un champ de texte a le clavier (nom du circuit...) : pas de raccourcis.
/// (`wants_keyboard_input` d'egui est vrai dès qu'un widget quelconque a le
/// focus, même la vue du circuit après un clic : on ne s'en sert pas.)
fn typing(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| egui::widgets::text_edit::TextEditState::load(ctx, id).is_some())
}

fn enter_editor(mut st: ResMut<EditorState>, profile: Res<PlayerIdentity>, sel: Res<SelectedCircuit>) {
    // (d'abord le mode choisi à l'accueil ; ensuite, le dernier essayé)
    if !st.tried {
        st.test_mode = sel.mode.clone();
    }
    st.author_tag = profile.author_tag();
    crate::sandbox::try_sandbox(None);
    // (l'éditeur garde ce qu'on y faisait, sauf en passant des circuits au bac)
    if st.wants_sandbox && !st.data.sandbox {
        let (id, data) = crate::sandbox::sandbox_of_the_day();
        st.load(&id, data);
        (st.tool, st.message) = (Tool::Bumps, String::new());
    } else if !st.wants_sandbox && st.data.sandbox {
        let fresh = EditorState::default();
        st.load("", fresh.data);
        (st.tool, st.message) = (Tool::Shape, String::new());
    }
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
    (mut choice, mut mode): (ResMut<CarChoice>, ResMut<ActiveModeId>),
    mut local: Query<(&mut DrivenCar, &mut PlayerProfile), With<LocalCar>>,
    keys: Res<ButtonInput<KeyCode>>,
    asset_server: Res<AssetServer>,
) {
    let st = &mut *st;
    if st.tool == Tool::Sky && st.sky_previews.is_empty() {
        st.sky_previews = SKIES.iter().map(|s| contexts.add_image(asset_server.load(s.preview))).collect();
    }
    let Some(ctx) = contexts.try_ctx_mut() else { return };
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
        // Ctrl+C / Ctrl+V : copier / coller un groupe d'éléments (lus sur le
        // clavier directement : egui les transforme en « presse-papier
        // système », qui peut être vide ou indisponible)
        let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
        let copy = ctrl && keys.just_pressed(KeyCode::KeyC);
        let paste = ctrl && keys.just_pressed(KeyCode::KeyV);
        if copy && st.drag == Drag::None {
            st.copy_selection();
        }
        if paste && st.drag == Drag::None {
            st.paste();
        }
    }

    let mut action = panels::Action::None;
    egui::TopBottomPanel::top("editor_top").show(ctx, |ui| {
        action = panels::top_bar(ui, st);
    });
    egui::TopBottomPanel::bottom("editor_status").show(ctx, |ui| {
        scale::scale_bar(ui, st);
        ui.separator();
        panels::status_bar(ui, st);
    });
    egui::SidePanel::left("editor_tools").resizable(false).exact_width(310.0).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| panels::tool_panel(ui, st));
    });
    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(egui::Color32::from_rgb(34, 70, 38)))
        .show(ctx, |ui| {
            let (k, mid) = (st.preview(), scale::middle(&st.data));
            if k == 1.0 {
                return canvas::canvas(ui, st);
            }
            // (échelle en train de changer : la même image, vue de plus près)
            let (center, zoom) = (st.view.center, st.view.zoom);
            (st.view.center, st.view.zoom) = (mid + (center - mid) / k, zoom * k);
            canvas::canvas(ui, st);
            (st.view.center, st.view.zoom) = (center, zoom);
        });
    let launch = panels::test_panel(ctx, st);
    if let panels::Action::None = action {
        action = panels::dialogs(ctx, st);
    }
    if launch {
        action = panels::Action::Test(st.test_bots);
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
        // (le menu le montre à son retour, même si ce n'est pas la saison)
        panels::Action::TrySandbox => {
            crate::sandbox::try_sandbox(Some(st.id.clone()));
            next_screen.set(AppState::MainMenu);
        }
        panels::Action::Test(bots) => {
            // partie sur ce circuit, tel qu'il est dans l'éditeur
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
            // (le mode avant que les vies soient distribuées)
            mode.set(&st.test_mode);
            (st.test_panel, st.tried) = (None, true);
            set_testing(true);
            *test = EditorTest(true, (setup.npc, setup.bots));
            setup.npc = bots > 0;
            setup.bots = bots;
            setup.start_match();
            next_screen.set(AppState::Playing);
        }
    }
}

fn refresh_circuit_list(mut sel: ResMut<SelectedCircuit>, active: Res<ActiveCircuit>) {
    crate::ui::home::refresh_circuits(&mut sel, &active);
}
