//! Panneaux de l'éditeur : barre du haut, outils, barre d'état, fenêtres de confirmation.

use super::strokes::{StrokeAct, StrokeTool};
use super::*;

pub(crate) enum Action {
    /// Bac à sable : retour au menu, avec celui-ci derrière
    TrySandbox,
    None,
    Quit,
    /// Essayer le circuit, avec ce nombre de PNJ
    Test(u8),
}

const ZONE_COLORS: [egui::Color32; 3] = [
    egui::Color32::from_rgb(60, 200, 80),
    egui::Color32::from_rgb(200, 200, 200),
    egui::Color32::from_rgb(230, 60, 50),
];

pub(crate) fn zone_color(k: ZoneKind) -> egui::Color32 {
    match k {
        ZoneKind::Pickup => ZONE_COLORS[0],
        ZoneKind::Neutral => ZONE_COLORS[1],
        ZoneKind::Use => ZONE_COLORS[2],
    }
}

pub(crate) fn top_bar(ui: &mut egui::Ui, st: &mut EditorState) -> Action {
    let mut action = Action::None;
    ui.horizontal_wrapped(|ui| {
        ui.heading(if st.data.sandbox { "Bac à sable du menu" } else { "Éditeur de circuit" });
        ui.separator();
        ui.label("Nom :");
        ui.add(egui::TextEdit::singleline(&mut st.data.name).desired_width(120.0));
        ui.separator();
        if st.data.sandbox {
            ui.menu_button("📄 Nouveau", |ui| {
                if ui.button("Bac de saison, d'après celui-ci").on_hover_text("Un autre fichier : le bac d'aujourd'hui ne change pas").clicked() {
                    let mut data = st.data.clone();
                    data.name = "Bac de saison".into();
                    data.season = Some([[15, 12], [5, 1]]);
                    st.load("", data);
                    st.saved.name.clear(); // (jamais enregistré)
                    st.message = "Nouveau bac de saison : choisis ses dates à gauche".into();
                    ui.close_menu();
                }
                if ui.button("Revenir au bac d'origine").on_hover_text("Celui livré avec le jeu ; Ctrl+Z pour annuler").clicked() {
                    if let Some(original) = crate::sandbox::original_sandbox() {
                        st.data = CircuitData { name: st.data.name.clone(), season: st.data.season, ..original };
                        st.reset_shape_base();
                    }
                    ui.close_menu();
                }
            });
        } else {
        ui.menu_button("📄 Nouveau", |ui| {
            ui.label("Partir d'une forme de base :");
            for p in ShapePreset::ALL {
                if ui.button(p.label()).clicked() {
                    if st.unsaved() {
                        st.confirm_new = Some(p);
                    } else {
                        new_circuit(st, p);
                    }
                    ui.close_menu();
                }
            }
        });
        }
        ui.menu_button("📂 Ouvrir", |ui| {
            // (la planète ne se dessine pas ici : ses réglages sont dans F1)
            for (id, name) in st.circuits.clone().into_iter().filter(|c| c.0 != PLANET_CIRCUIT_ID) {
                let label = if id == BASE_CIRCUIT_ID { format!("{name} (lecture seule)") } else { name.clone() };
                if ui.button(label).clicked() {
                    match load_circuit(&id) {
                        Ok(mut data) => {
                            if id == BASE_CIRCUIT_ID {
                                // on travaille sur une copie
                                data.name = "Copie du circuit de base".into();
                                st.load("", data);
                            } else {
                                st.load(&id, data);
                            }
                            st.message = format!("Circuit « {} » ouvert", st.data.name);
                        }
                        Err(e) => st.message = format!("Impossible d'ouvrir : {e}"),
                    }
                    ui.close_menu();
                }
            }
        });
        if ui.button("💾 Enregistrer").clicked() {
            save(st, false);
        }
        if ui.button("Enregistrer sous").on_hover_text("Nouveau fichier, d'après le nom du circuit").clicked() {
            save(st, true);
        }
        let can_delete = !st.id.is_empty() && st.id != BASE_CIRCUIT_ID && st.id != crate::sandbox::SANDBOX_ID;
        if ui.add_enabled(can_delete, egui::Button::new("🗑 Supprimer")).clicked() {
            st.confirm_delete = true;
        }
        ui.separator();
        if ui.add_enabled(!st.undo.is_empty(), egui::Button::new("Annuler")).on_hover_text("Ctrl+Z").clicked() {
            st.undo();
        }
        if ui.add_enabled(!st.redo.is_empty(), egui::Button::new("Rétablir")).on_hover_text("Ctrl+Y").clicked() {
            st.redo();
        }
        ui.separator();
        if ui.button("🎯 Recentrer").clicked() {
            st.view.fit_pending = true;
        }
        if st.data.sandbox {
            if ui.button(egui::RichText::new("▶ Enregistrer et essayer").strong()).on_hover_text("Retour au menu, avec ce bac derrière (même hors saison)").clicked() {
                save(st, false);
                if !st.unsaved() {
                    action = Action::TrySandbox;
                }
            }
            if ui.button("Quitter").clicked() {
                if st.unsaved() {
                    st.confirm_quit = true;
                } else {
                    action = Action::Quit;
                }
            }
            return;
        }
        let test = ui.button(egui::RichText::new("▶ Tester").strong()).on_hover_text("Essayer ce circuit : choisir le mode et le nombre de PNJ");
        if test.clicked() {
            st.test_panel = if st.test_panel.is_some() { None } else { Some(test.rect.left_bottom() + egui::vec2(0.0, 8.0)) };
        }
        if ui.button("Quitter").clicked() {
            if st.unsaved() {
                st.confirm_quit = true;
            } else {
                action = Action::Quit;
            }
        }
    });
    action
}

fn new_circuit(st: &mut EditorState, p: ShapePreset) {
    let mut data = CircuitData::from_preset(p, 1.0, 1.0);
    data.name = format!("Circuit {}", p.label().to_lowercase());
    st.preset = p;
    st.load("", data);
    st.saved = CircuitData::from_preset(ShapePreset::Ring, 0.0, 1.0); // (jamais enregistré)
    st.message = format!("Nouveau circuit : {}", p.label());
}

fn save(st: &mut EditorState, as_new: bool) {
    if st.data.name.trim().is_empty() {
        st.message = "Donne un nom au circuit avant de l'enregistrer".into();
        return;
    }
    let mut id = if as_new || st.id.is_empty() || st.id == BASE_CIRCUIT_ID { String::new() } else { st.id.clone() };
    if id.is_empty() {
        // nouveau fichier : nom tiré du nom du circuit, sans écraser un autre
        let base = circuit_file_id(&st.data.name);
        id = base.clone();
        let mut k = 2;
        while std::path::Path::new(&format!("{CIRCUITS_DIR}/{id}.json")).exists() {
            id = format!("{base}_{k}");
            k += 1;
        }
    }
    // (circuit sans auteur, ou copie du circuit de base : il devient à nous)
    if !st.data.sandbox && (st.data.author.is_empty() || st.data.author == "Ring Racers") {
        st.data.author = st.author_tag.clone();
    }
    match save_circuit(&id, &st.data) {
        Ok(id) => {
            st.id = id.clone();
            st.saved = st.data.clone();
            st.message = format!("Enregistré dans {CIRCUITS_DIR}/{id}.json");
            st.refresh_files();
        }
        Err(e) => st.message = format!("Échec de l'enregistrement : {e}"),
    }
}

pub(crate) fn status_bar(ui: &mut egui::Ui, st: &EditorState) {
    ui.horizontal_wrapped(|ui| {
        let lay = &st.layout;
        ui.label(format!("Longueur : {:.0} m   Largeur : {:.0} m", lay.length, lay.half_w * 2.0));
        ui.separator();
        let file = if st.id.is_empty() { "pas encore enregistré".to_string() } else { format!("{}.json", st.id) };
        ui.label(format!("Fichier : {file}{}", if st.unsaved() { " (modifié)" } else { "" }));
        if !st.message.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new(&st.message).color(egui::Color32::from_rgb(140, 200, 255)));
        }
    });
    for p in &st.problems {
        ui.label(egui::RichText::new(format!("⚠ {p}")).color(egui::Color32::from_rgb(255, 170, 60)));
    }
}

pub(crate) fn tool_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.horizontal_wrapped(|ui| {
        for (t, label) in [(Tool::Shape, "Forme"), (Tool::Brush, "Pinceau"), (Tool::Start, "Départ"), (Tool::Truck, "Camion"), (Tool::Zones, "Zones"), (Tool::Bumps, "Déployables"), (Tool::Props, "Décor"), (Tool::Sky, "Ciel")] {
            // (bac à sable : ni course, ni camion ; chacun choisit son décor)
            if st.data.sandbox && !matches!(t, Tool::Shape | Tool::Brush | Tool::Bumps | Tool::Props) {
                continue;
            }
            if ui.selectable_label(st.tool == t, egui::RichText::new(label).size(16.0)).clicked() {
                st.tool = t;
                st.drawing.clear();
                st.selection.clear();
            }
        }
    });
    ui.separator();
    if st.data.sandbox {
        season_panel(ui, st);
        ui.separator();
    }
    match st.tool {
        Tool::Shape => shape_panel(ui, st),
        Tool::Brush => brush_panel(ui, st),
        Tool::Start => start_panel(ui, st),
        Tool::Truck => truck_panel(ui, st),
        Tool::Zones => zones_panel(ui, st),
        Tool::Bumps => bumps_panel(ui, st),
        Tool::Props => props_panel(ui, st),
        Tool::Sky => sky_panel(ui, st),
    }
    ui.add_space(12.0);
    ui.separator();
    ui.small("Vue : molette = zoom, clic droit (ou molette) glissé = déplacer");
}

const MONTHS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

/// Bac à sable : toute l'année, ou seulement entre deux dates
fn season_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    if st.id == crate::sandbox::SANDBOX_ID {
        ui.small("Le bac de toute l'année. Pour un événement : « Nouveau », puis « Bac de saison ».");
        return;
    }
    let mut seasonal = st.data.season.is_some();
    if ui.checkbox(&mut seasonal, "Seulement à certaines dates").on_hover_text("Il remplace alors le bac de toute l'année, chaque année entre ces deux dates").changed() {
        st.data.season = seasonal.then_some([[15, 12], [5, 1]]);
    }
    let Some(season) = st.data.season.as_mut() else {
        ui.small("Sans dates, il ne se montre jamais tout seul : seulement avec « Essayer ».");
        return;
    };
    for (n, (day, name)) in season.iter_mut().zip(["Du", "au"]).enumerate() {
        ui.horizontal(|ui| {
            ui.label(name);
            ui.add(egui::DragValue::new(&mut day[0]).range(1..=31));
            egui::ComboBox::from_id_salt(("mois", n)).selected_text(MONTHS[(day[1] as usize).clamp(1, 12) - 1]).show_ui(ui, |ui| {
                for (m, name) in MONTHS.iter().enumerate() {
                    ui.selectable_value(&mut day[1], m as u8 + 1, *name);
                }
            });
        });
    }
}

/// Ciel du circuit : une vignette par panorama. La lumière suit le ciel.
fn sky_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.label(egui::RichText::new("Ciel du circuit").strong());
    ui.small("Le soleil, les ombres et la lumière ambiante s'accordent au ciel choisi. « ▶ Tester » pour voir le résultat.");
    ui.add_space(6.0);
    let current = circuit_sky(&st.data).map(|s| s.id);
    let mut pick: Option<&'static str> = None;
    for (i, sky) in SKIES.iter().enumerate() {
        let selected = current == Some(sky.id);
        if let Some(tex) = st.sky_previews.get(i) {
            let img = egui::Image::new((*tex, egui::vec2(280.0, 105.0)));
            if ui.add(egui::ImageButton::new(img).selected(selected)).clicked() {
                pick = Some(sky.id);
            }
        }
        if ui.selectable_label(selected, egui::RichText::new(sky.label).size(16.0)).clicked() {
            pick = Some(sky.id);
        }
        ui.small(sky.about);
        ui.add_space(8.0);
    }
    if ui.selectable_label(current.is_none(), egui::RichText::new("Couleur unie").size(16.0)).clicked() {
        pick = Some(SKY_PLAIN);
    }
    ui.small("L'ancien ciel ; couleur et lumière selon les réglages du menu de debug");
    if let Some(id) = pick {
        st.data.sky = Some(id.into());
    }
    if SKY_CHOICE.get() as usize != SKY_FROM_CIRCUIT {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("⚠ La config en cours impose un ciel à tous les circuits (menu de debug, « Ciel »).").color(egui::Color32::from_rgb(255, 170, 60)));
    }
}

fn shape_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.label(egui::RichText::new("Forme de base").strong());
    egui::Grid::new("presets").num_columns(2).show(ui, |ui| {
        for (k, p) in ShapePreset::ALL.into_iter().enumerate() {
            let selected = st.data.shape.preset == p.id();
            if ui.selectable_label(selected, p.label()).clicked() {
                st.preset = p;
                st.set_points(&p.points(1.0, 1.0));
                st.data.shape.preset = p.id().into();
                st.view.fit_pending = true;
                st.freehand = false;
            }
            if k % 2 == 1 {
                ui.end_row();
            }
        }
    });
    ui.add_space(6.0);
    ui.add(egui::Slider::new(&mut st.stretch, 0.4..=2.5).text("Étirement")).on_hover_text("Plus long d'un côté, plus court de l'autre ; routes ajoutées et déployables suivent");
    // (routes ajoutées : trop long à recalculer à chaque image)
    if !typing(ui.ctx()) && (!ui.input(|i| i.pointer.any_down()) || st.data.paint.is_empty() && st.size == st.applied.0) {
        st.apply_scale();
    }
    ui.add(free_slider(&mut st.data.track_width, 8.0..=60.0).text("Largeur de piste (m)"));
    ui.small("Taille du circuit entier : curseur « Échelle » en bas.");
    ui.add_space(6.0);
    ui.separator();
    ui.label(egui::RichText::new("Dessin à main levée").strong());
    let label = if st.freehand { "✏ Dessin activé (clic gauche glissé)" } else { "✏ Dessiner une forme" };
    if ui.selectable_label(st.freehand, label).clicked() {
        st.freehand = !st.freehand;
        st.drawing.clear();
    }
    ui.small("Le sens du dessin donne le sens de la course. La boucle se referme toute seule.");
    ui.separator();
    ui.label(egui::RichText::new("Retoucher la forme").strong());
    ui.small("Glisse un point blanc de la ligne centrale : les voisins suivent selon le rayon d'influence.");
    ui.add(egui::Slider::new(&mut st.influence, 0.0..=40.0).text("Rayon d'influence (m)"));
    ui.horizontal(|ui| {
        if ui.button("Lisser").clicked() {
            let mut pts: Vec<Vec2> = st.data.shape.points.iter().map(|p| Vec2::new(p[0], p[1])).collect();
            smooth_loop(&mut pts, 2);
            st.set_points(&pts);
            st.reset_shape_base();
        }
        if ui.button("Inverser le sens").clicked() {
            reverse_direction(&mut st.data);
            st.reset_shape_base();
        }
    });
}

/// Lissage d'une boucle (chaque point se rapproche de ses voisins)
pub(crate) fn smooth_loop(pts: &mut [Vec2], passes: usize) {
    let n = pts.len();
    if n < 4 {
        return;
    }
    for _ in 0..passes {
        let old = pts.to_vec();
        for i in 0..n {
            pts[i] = old[i] * 0.5 + (old[(i + n - 1) % n] + old[(i + 1) % n]) * 0.25;
        }
    }
}

/// On roule dans l'autre sens : la forme est parcourue à l'envers, et les
/// positions le long de la boucle (départ, zones, bosses) sont retournées
pub(crate) fn reverse_direction(c: &mut CircuitData) {
    c.shape.points.reverse();
    // le premier point reste le même (u = 0 au même endroit)
    c.shape.points.rotate_right(1);
    let flip = |f: f32| (1.0 - f).rem_euclid(1.0);
    c.start = flip(c.start);
    c.truck_start = flip(c.truck_start);
    for z in &mut c.zones {
        let (s, e) = (flip(z.end), flip(z.start));
        z.start = s;
        z.end = e;
    }
    for b in &mut c.bumps {
        b.at = flip(b.at);
        b.offset = -b.offset;
    }
}

/// Curseur qui ne ramène pas dans ses bornes une valeur déjà au-delà (circuit
/// agrandi) tant qu'on n'y touche pas
fn free_slider(v: &mut f32, range: std::ops::RangeInclusive<f32>) -> egui::Slider<'_> {
    egui::Slider::new(v, range).clamping(egui::SliderClamping::Edits)
}

fn pct(ui: &mut egui::Ui, v: &mut f32, text: &str) -> bool {
    let mut p = *v * 100.0;
    let changed = ui.add(egui::Slider::new(&mut p, 0.0..=100.0).text(text).suffix(" %").fixed_decimals(1)).changed();
    if changed {
        *v = (p / 100.0).rem_euclid(1.0);
    }
    changed
}

fn start_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.label(egui::RichText::new("Ligne de départ / arrivée").strong());
    ui.small("Clique sur la piste pour placer la ligne (ou glisse-la). Les voitures partent juste derrière.");
    pct(ui, &mut st.data.start, "Ligne de départ");
}

/// Avertissement orange
fn caution(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(egui::Color32::from_rgb(255, 170, 60)));
}

/// Onglet « Camion » : d'où il part, et par où il passe
fn truck_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.label(egui::RichText::new("Trajet du camion").strong());
    ui.small("Attrape la ligne bleue, tire-la sur une autre route et lâche : le trajet est recalculé et passe par là, toujours au milieu de la route.");
    ui.small("Une étape est un rond blanc : tu peux la déplacer. Remets-la sur le reste du trajet pour l'enlever.");
    ui.add_space(4.0);
    let lay = st.layout.clone();
    ui.label(format!("Tour du camion : {:.0} m", lay.truck_r * TAU));
    if lay.net().is_empty() {
        ui.small("Ce circuit n'a pas d'autre route. Traces-en une avec le pinceau, reliée à la piste aux deux bouts.");
    }
    if !st.data.truck_via.is_empty() {
        let n = lay.net().via_spots(&st.data.truck_via, lay.truck_path.as_deref()).iter().flatten().count();
        ui.label(format!("{n} étape(s)"));
        let lost = lay.net().lost_vias(&st.data.truck_via);
        if lost > 0 {
            caution(ui, &format!("⚠ {lost} étape(s) sans effet : la route a été gommée, ou ne rejoint plus le trajet"));
        }
        if ui.button("Revenir à la piste d'origine").clicked() {
            let l = lay.rerouted(Vec::new());
            st.data.truck_via.clear();
            st.data.truck_start = l.data.truck_start;
        }
    }
    let blocked = (0..400).any(|k| lay.edge_distance(lay.truck_frame(k as f32 / 400.0 * TAU).0) > -TRUCK_HALF_WIDTH);
    if blocked {
        caution(ui, "⚠ Une partie du trajet est gommée ou trop étroite : le camion passerait à travers les murs");
    }
    if st.data.stations.iter().any(|s| station_on_truck_path(&lay, s)) {
        caution(ui, "⚠ Le trajet traverse une station : le camion ne l'évite pas");
    }
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Départ du camion").strong());
    ui.small("Glisse le camion bleu le long de son trajet.");
    pct(ui, &mut st.data.truck_start, "Camion");
}

fn zones_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.label(egui::RichText::new("Zones de la piste").strong());
    ui.small("Chaque zone va de sa ligne de début à sa ligne de fin (dans le sens de la course). Glisse les poignées dans la vue. Hors zone : neutre, béton.");
    let mut remove = None;
    for (i, z) in st.data.zones.iter_mut().enumerate() {
        let selected = st.selected_zone == Some(i);
        egui::Frame::group(ui.style())
            .stroke(egui::Stroke::new(if selected { 2.0_f32 } else { 1.0 }, zone_color(z.kind)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.selectable_label(selected, format!("Zone {}", i + 1)).clicked() {
                        st.selected_zone = Some(i);
                    }
                    if ui.small_button("🗑").on_hover_text("Supprimer cette zone").clicked() {
                        remove = Some(i);
                    }
                });
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt(("kind", i)).selected_text(z.kind.label()).show_ui(ui, |ui| {
                        for k in ZoneKind::ALL {
                            ui.selectable_value(&mut z.kind, k, k.label());
                        }
                    });
                    egui::ComboBox::from_id_salt(("soil", i)).selected_text(z.soil.label()).show_ui(ui, |ui| {
                        for s in Soil::ALL {
                            ui.selectable_value(&mut z.soil, s, s.label());
                        }
                    });
                });
                pct(ui, &mut z.start, "Début");
                pct(ui, &mut z.end, "Fin");
            });
    }
    if let Some(i) = remove {
        st.data.zones.remove(i);
        st.selected_zone = None;
    }
    if ui.button("➕ Ajouter une zone").clicked() {
        let start = st.data.zones.last().map_or(0.0, |z| z.end);
        st.data.zones.push(ZoneData { kind: ZoneKind::Neutral, soil: Soil::Concrete, start, end: (start + 0.1).rem_euclid(1.0) });
        st.selected_zone = Some(st.data.zones.len() - 1);
    }
    ui.add_space(6.0);
    ui.small("Sols : terre + herbe (marque un peu), béton (lisse, rien ne s'y marque), boue (très molle, ornières et éclaboussures).");
}

/// Onglet « Pinceau » : ajouter, colorier ou gommer de la piste, à main levée,
/// en traits droits ou en cercles
fn brush_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.label(egui::RichText::new("Pinceau de piste").strong());
    ui.horizontal_wrapped(|ui| {
        for (t, label) in [(StrokeTool::Hand, "Main levée"), (StrokeTool::Line, "Trait droit"), (StrokeTool::Circle, "Cercle")] {
            if ui.selectable_label(st.stroke_tool == t, egui::RichText::new(label).size(15.0)).clicked() {
                st.stroke_tool = t;
            }
        }
    });
    ui.small(match st.stroke_tool {
        StrokeTool::Hand => "Clic gauche glissé dans la vue.",
        StrokeTool::Line => "Glisse d'un bout à l'autre. Maj : angles de 15 en 15 degrés.",
        StrokeTool::Circle => "Glisse du centre vers le bord.",
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(&mut st.stroke_act, StrokeAct::Add, "➕ Ajouter");
        ui.radio_value(&mut st.stroke_act, StrokeAct::Tint, "Colorier").on_hover_text("Change seulement la zone (règle et sol) de la piste déjà là, sans toucher à sa forme");
        ui.radio_value(&mut st.stroke_act, StrokeAct::Erase, "➖ Gommer");
    });
    if st.stroke_act != StrokeAct::Erase {
        ui.label("Couleur de zone :");
        ui.horizontal_wrapped(|ui| {
            for (z, label) in [(ZoneKind::Pickup, "Verte"), (ZoneKind::Neutral, "Neutre"), (ZoneKind::Use, "Rouge")] {
                let on = st.stroke_zone == Some(z) || (st.stroke_act == StrokeAct::Tint && st.stroke_zone.is_none() && z == ZoneKind::Neutral);
                if ui.selectable_label(on, egui::RichText::new(label).color(zone_color(z)).strong()).clicked() {
                    st.stroke_zone = Some(z);
                }
            }
            if st.stroke_act == StrokeAct::Add && ui.selectable_label(st.stroke_zone.is_none(), "Sans").on_hover_text("La piste déjà là garde sa zone ; la piste ajoutée est neutre").clicked() {
                st.stroke_zone = None;
            }
        });
    }
    if st.stroke_tool == StrokeTool::Circle {
        ui.checkbox(&mut st.circle_full, "Disque plein").on_hover_text("Sinon : seulement la bande du cercle, large comme le pinceau");
    }
    if !(st.stroke_tool == StrokeTool::Circle && st.circle_full) {
        let mut wide = st.track_brush_radius * 2.0;
        if ui.add(egui::Slider::new(&mut wide, 2.0..=60.0).text("Largeur du trait (m)")).changed() {
            st.track_brush_radius = wide * 0.5;
        }
    }
    ui.checkbox(&mut st.stroke_snap, "Aimant").on_hover_text("Accroche le trait au bout (rond jaune plein) ou au milieu (rond jaune vide) d'un autre. Au bout, il le prolonge : même direction, même largeur, puis passage en douceur.");
    ui.add(egui::Slider::new(&mut st.data.paint_round, 0.0..=PAINT_ROUND_MAX).fixed_decimals(1).text("Raccords arrondis (m)")).on_hover_text("Arrondit les coins là où deux traits se rejoignent. 0 : coins vifs. Sans effet sur la peinture des anciens circuits.");
    ui.add_space(6.0);
    ui.small("Les murs suivent tout seuls. Bosses, creux et stations se posent aussi sur la piste ajoutée. Vert : objets, herbe ; neutre : asphalte ; rouge : tir, boue.");
    ui.small(format!("{} coup(s) de pinceau", st.data.paint.len()));
    if ui.add_enabled(!st.data.paint.is_empty(), egui::Button::new("Tout effacer (retour au tracé d'origine)")).clicked() {
        st.data.paint.clear();
    }
    ui.add_space(6.0);
    ui.small("Une route reliée à la piste aux deux bouts sert de raccourci aux PNJ, et le camion peut y passer (onglet « Camion »). Ne gomme pas la piste là où passe le camion.");
}

fn bumps_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.label(egui::RichText::new("Déployables").strong());
    ui.small("Clique sur la piste pour poser (tremplin et booster : partout ; booster : trace son rectangle), sur un élément pour le choisir ; glisse-le pour le déplacer. Flèches blanches : longueur et largeur ; rond jaune : tourner (Maj : de 15 en 15 degrés). Maj + clic (ou Maj + glisser) : plusieurs à la fois. Ctrl+C / Ctrl+V : copier / coller le groupe. Suppr pour supprimer.");
    ui.horizontal_wrapped(|ui| {
        ui.label("Poser :");
        ui.radio_value(&mut st.new_item, NewItem::Bump, "Bosse");
        ui.radio_value(&mut st.new_item, NewItem::Dip, "Creux");
        ui.radio_value(&mut st.new_item, NewItem::Station, "Station essence");
        ui.radio_value(&mut st.new_item, NewItem::Tremplin, "Tremplin");
        ui.radio_value(&mut st.new_item, NewItem::Booster, "Booster");
    });
    if st.selection.len() > 1 {
        ui.separator();
        ui.label(egui::RichText::new(format!("{} éléments sélectionnés", st.selection.len())).strong());
        ui.small("Glisse l'un d'eux pour tous les déplacer. Ctrl+C puis Ctrl+V pour dupliquer le groupe sous la souris.");
        if ui.button("🗑 Supprimer la sélection").clicked() {
            st.delete_selection();
        }
    }
    if let Some(i) = st.selected_station.filter(|i| *i < st.data.stations.len()) {
        ui.separator();
        let lay = st.layout.clone();
        let s = &mut st.data.stations[i];
        ui.label(egui::RichText::new(format!("Station essence n° {}", i + 1)).strong());
        ui.add(egui::Slider::new(&mut s.yaw, -180.0..=180.0).text("Orientation (°)"));
        if ui.button("Aligner sur la piste").clicked() {
            s.yaw = StationData::yaw_along(&lay, s.center());
        }
        if !station_on_track(&lay, s) {
            ui.label(egui::RichText::new("⚠ Hors de la piste : ses places de stationnement seront ignorées").color(egui::Color32::from_rgb(255, 170, 60)));
        }
        if station_on_truck_path(&lay, s) {
            ui.label(egui::RichText::new("⚠ Sur le chemin du camion : il passerait à travers").color(egui::Color32::from_rgb(255, 170, 60)));
        }
        if ui.button("🗑 Supprimer la station").on_hover_text("Touche Suppr").clicked() {
            st.data.stations.remove(i);
            st.selected_station = None;
            st.selection.clear();
        }
    }
    if let Some(i) = st.selected_tremplin.filter(|i| *i < st.data.tremplins.len()) {
        ui.separator();
        let lay = st.layout.clone();
        let warn = |ui: &mut egui::Ui, text: &str| {
            ui.label(egui::RichText::new(text).color(egui::Color32::from_rgb(255, 170, 60)));
        };
        let t = &mut st.data.tremplins[i];
        ui.label(egui::RichText::new(format!("Tremplin n° {}", i + 1)).strong());
        ui.add(egui::Slider::new(&mut t.height, TREMPLIN_HEIGHTS.0..=TREMPLIN_HEIGHTS.1).text("Hauteur (m)"));
        ui.add(free_slider(&mut t.length, TREMPLIN_LENGTHS.0..=20.0).text("Longueur (m)"));
        ui.add(free_slider(&mut t.width, TREMPLIN_WIDTHS.0..=20.0).text("Largeur (m)"));
        ui.add(egui::Slider::new(&mut t.yaw, -180.0..=180.0).text("Orientation (°)"));
        ui.horizontal(|ui| {
            if ui.button("Aligner sur la piste").clicked() {
                t.yaw = TremplinData::yaw_along(&lay, t.center());
            }
            if ui.button("Demi-tour").clicked() {
                t.yaw += if t.yaw > 0.0 { -180.0 } else { 180.0 };
            }
        });
        ui.label(format!("Pente : {:.0}°", t.angle()));
        if t.angle() > TREMPLIN_STEEP {
            warn(ui, "⚠ Très raide : les voitures risquent de s'y cogner au lieu de monter");
        }
        if ui.button("Mettre sur le chemin du camion").on_hover_text("Le centre sur la ligne que suit le camion, dans le sens de la course : il le prendra à chaque tour.").clicked() {
            let p = lay.truck_frame(lay.truck_uv(t.center()).0).0;
            (t.x, t.z) = (p.x, p.y);
            t.yaw = TremplinData::yaw_along(&lay, p);
        }
        if truck_takes(&lay, t) {
            ui.label(egui::RichText::new("Le camion prendra ce tremplin").color(egui::Color32::from_rgb(110, 210, 120)));
        } else if tremplin_on_truck_path(&lay, t) {
            warn(ui, "⚠ Sur le chemin du camion, mais il passerait à travers : il lui faut un tremplin centré, dans le sens de la course, d'au moins 3 m de large et 30° au plus");
        }
        if ui.button("🗑 Supprimer le tremplin").on_hover_text("Touche Suppr").clicked() {
            st.data.tremplins.remove(i);
            st.selected_tremplin = None;
            st.selection.clear();
        }
    }
    if let Some(i) = st.selected_booster.filter(|i| *i < st.data.boosters.len()) {
        ui.separator();
        let lay = st.layout.clone();
        let b = &mut st.data.boosters[i];
        ui.label(egui::RichText::new(format!("Booster n° {}", i + 1)).strong());
        ui.add(free_slider(&mut b.length, BOOST_PAD_LENGTHS.0..=40.0).text("Longueur (m)"));
        ui.add(free_slider(&mut b.width, BOOST_PAD_WIDTHS.0..=20.0).text("Largeur (m)"));
        ui.add(egui::Slider::new(&mut b.yaw, -180.0..=180.0).text("Orientation (°)"));
        ui.horizontal(|ui| {
            if ui.button("Aligner sur la piste").clicked() {
                b.yaw = TremplinData::yaw_along(&lay, b.center());
            }
            if ui.button("Demi-tour").clicked() {
                b.yaw += if b.yaw > 0.0 { -180.0 } else { 180.0 };
            }
        });
        ui.small("Les flèches montrent le sens de la poussée.");
        if ui.button("🗑 Supprimer le booster").on_hover_text("Touche Suppr").clicked() {
            st.data.boosters.remove(i);
            st.selected_booster = None;
            st.selection.clear();
        }
    }
    let hw = st.layout.half_w;
    let free = st.layout.mask.is_some();
    if let Some(i) = st.selected_bump.filter(|i| *i < st.data.bumps.len()) {
        ui.separator();
        let b = &mut st.data.bumps[i];
        ui.label(egui::RichText::new(format!("{} n° {}", if b.height >= 0.0 { "Bosse" } else { "Creux" }, i + 1)).strong());
        let mut dip = b.height < 0.0;
        ui.horizontal(|ui| {
            ui.radio_value(&mut dip, false, "Bosse");
            ui.radio_value(&mut dip, true, "Creux");
        });
        let mut h = b.height.abs();
        ui.add(free_slider(&mut h, 0.05..=4.0).text(if dip { "Profondeur (m)" } else { "Hauteur (m)" }));
        b.height = if dip { -h } else { h };
        ui.add(free_slider(&mut b.length, 1.0..=60.0).text("Longueur (m)"));
        ui.add(free_slider(&mut b.width, 1.0..=(hw * 2.0 + 20.0)).text("Largeur (m)"));
        pct(ui, &mut b.at, "Position");
        let reach = if free { hw + 60.0 } else { hw };
        ui.add(free_slider(&mut b.offset, -reach..=reach).text("Décalage (m)"));
        if ui.button("Toute la largeur").clicked() {
            b.width = hw * 2.0 + 20.0;
            b.offset = 0.0;
        }
        if ui.button("🗑 Supprimer").on_hover_text("Touche Suppr").clicked() {
            st.data.bumps.remove(i);
            st.selected_bump = None;
            st.selection.clear();
        }
    }
    ui.separator();
    ui.small(format!("{} bosse(s) / creux, {} station(s), {} tremplin(s), {} booster(s)", st.data.bumps.len(), st.data.stations.len(), st.data.tremplins.len(), st.data.boosters.len()));
}

fn props_panel(ui: &mut egui::Ui, st: &mut EditorState) {
    ui.label(egui::RichText::new("Décor").strong());
    ui.horizontal(|ui| {
        ui.radio_value(&mut st.prop_mode, PropMode::Paint, "Peindre");
        ui.radio_value(&mut st.prop_mode, PropMode::Erase, "Effacer");
        ui.radio_value(&mut st.prop_mode, PropMode::Place, "Objet");
    });
    let mut models = vec![PROP_TREE.to_string()];
    models.extend(st.models.iter().cloned());
    let name = |m: &str| if m == PROP_TREE { "Arbre".to_string() } else { m.trim_start_matches("props/").to_string() };
    match st.prop_mode {
        PropMode::Paint | PropMode::Erase => {
            if st.prop_mode == PropMode::Paint {
                ui.small("Peins (clic gauche glissé) la zone où les props apparaissent. Jamais sur la piste.");
                egui::ComboBox::from_label("Prop").selected_text(name(&st.brush_prop)).show_ui(ui, |ui| {
                    for m in &models {
                        ui.selectable_value(&mut st.brush_prop, m.clone(), name(m));
                    }
                });
                ui.add(egui::Slider::new(&mut st.brush_density, 0.1..=6.0).text("Densité (/100 m²)"));
            } else {
                ui.small("Efface les zones peintes et les objets sous le pinceau.");
            }
            ui.add(egui::Slider::new(&mut st.brush_radius, 2.0..=40.0).text("Rayon du pinceau (m)"));
            if ui.button("Tout effacer (zones peintes)").clicked() {
                st.data.props.painted.clear();
            }
        }
        PropMode::Place => {
            ui.small("Clique pour poser l'objet choisi, clique sur un objet pour le choisir, glisse-le pour le déplacer. Maj + clic (ou Maj + glisser) : plusieurs objets ; Ctrl+C / Ctrl+V : copier / coller le groupe.");
            if st.selection.len() > 1 {
                ui.label(egui::RichText::new(format!("{} objets sélectionnés", st.selection.len())).strong());
                if ui.button("🗑 Supprimer la sélection").clicked() {
                    st.delete_selection();
                }
            }
            egui::ComboBox::from_label("Objet").selected_text(name(&st.place_model)).show_ui(ui, |ui| {
                for m in &models {
                    ui.selectable_value(&mut st.place_model, m.clone(), name(m));
                }
            });
            if ui.button("↻ Rafraîchir la liste").on_hover_text(format!("Fichiers .glb, .gltf ou .obj du dossier {PROPS_DIR}")).clicked() {
                st.models = list_prop_models();
            }
            ui.small(format!("Pour importer un objet : copie-le dans {PROPS_DIR}"));
            ui.small("Arbres posés sur la piste (en rouge) : ils n'apparaissent pas en jeu.");
            if let Some(i) = st.selected_object.filter(|i| *i < st.data.props.objects.len()) {
                ui.separator();
                let lay = st.layout.clone();
                let o = &mut st.data.props.objects[i];
                ui.label(egui::RichText::new(format!("Objet : {}", name(&o.model))).strong());
                egui::Grid::new("obj").num_columns(2).show(ui, |ui| {
                    ui.label("Position x");
                    ui.add(egui::DragValue::new(&mut o.pos[0]).speed(0.2).suffix(" m"));
                    ui.end_row();
                    ui.label("Position z");
                    ui.add(egui::DragValue::new(&mut o.pos[2]).speed(0.2).suffix(" m"));
                    ui.end_row();
                    ui.label("Hauteur");
                    ui.add(egui::DragValue::new(&mut o.pos[1]).speed(0.05).suffix(" m"));
                    ui.end_row();
                });
                ui.add(egui::Slider::new(&mut o.rot[1], -180.0..=180.0).text("Rotation (°)"));
                ui.collapsing("Inclinaison", |ui| {
                    ui.add(egui::Slider::new(&mut o.rot[0], -180.0..=180.0).text("Autour de x (°)"));
                    ui.add(egui::Slider::new(&mut o.rot[2], -180.0..=180.0).text("Autour de z (°)"));
                });
                ui.add(egui::Slider::new(&mut o.scale, 0.05..=20.0).logarithmic(true).text("Échelle"));
                if o.model != PROP_TREE {
                    let same = solids_ui(ui, &lay, o);
                    if same {
                        let (model, solids) = (o.model.clone(), o.solids.clone());
                        for o in st.data.props.objects.iter_mut().filter(|o| o.model == model) {
                            o.solids = solids.clone();
                        }
                    }
                }
                if ui.button("🗑 Supprimer l'objet").on_hover_text("Touche Suppr").clicked() {
                    st.data.props.objects.remove(i);
                    st.selected_object = None;
                }
            }
        }
    }
    ui.separator();
    ui.small(format!("{} zone(s) peinte(s), {} objet(s)", st.data.props.painted.len(), st.data.props.objects.len()));
}

/// Collisions d'un objet importé ; vrai : à recopier sur ses semblables
fn solids_ui(ui: &mut egui::Ui, lay: &TrackLayout, o: &mut PropObject) -> bool {
    let mut on = !o.solids.is_empty();
    if ui.checkbox(&mut on, "Collisions").on_hover_text("Coché : voitures, roquettes, balle et fléau s'y cognent. Sinon, on passe au travers.").changed() {
        o.solids = if on { vec![solid_for(&o.model, false)] } else { Vec::new() };
    }
    if !on {
        return false;
    }
    ui.small("En rouge sur le plan. Une forme simple suffit ; ajoutes-en pour suivre un objet compliqué.");
    // (affiché en mètres sur la piste ; gardé avant l'échelle de l'objet)
    let scale = o.scale.abs().max(0.001);
    let mut gone = None;
    let mut twin = None;
    let model = o.model.clone();
    let many = o.solids.len();
    for (k, s) in o.solids.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!("Forme {}", k + 1)).id_salt(("forme", k)).default_open(many < 3).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.round, false, "Boîte");
                ui.radio_value(&mut s.round, true, "Rond");
            });
            let metres = |ui: &mut egui::Ui, name: &str, v: &mut f32, least: f32| {
                ui.label(name);
                let mut m = *v * scale;
                if ui.add(egui::DragValue::new(&mut m).speed(0.05).max_decimals(2).range(least..=200.0).suffix(" m")).changed() {
                    *v = m / scale;
                }
                ui.end_row();
            };
            egui::Grid::new(("mesures", k)).num_columns(2).show(ui, |ui| {
                if s.round {
                    metres(ui, "Diamètre", &mut s.size[0], 0.1);
                } else {
                    metres(ui, "Largeur", &mut s.size[0], 0.1);
                    metres(ui, "Longueur", &mut s.size[2], 0.1);
                }
                metres(ui, "Hauteur", &mut s.size[1], 0.1);
                metres(ui, "Décalage x", &mut s.pos[0], -200.0);
                metres(ui, "Décalage z", &mut s.pos[2], -200.0);
                metres(ui, "Au-dessus du sol", &mut s.pos[1], -200.0);
            });
            if !s.round {
                ui.add(egui::Slider::new(&mut s.yaw, -180.0..=180.0).text("Rotation (°)"));
            }
            ui.horizontal(|ui| {
                if ui.button("Taille de l'objet").on_hover_text("Remet cette forme à la taille du modèle").clicked() {
                    *s = solid_for(&model, s.round);
                }
                if ui.add_enabled(many < MOST_SOLIDS, egui::Button::new("Doubler")).on_hover_text("Ajoute une copie de cette forme, à côté").clicked() {
                    let mut t = s.clone();
                    t.pos[0] += t.size[0];
                    twin = Some(t);
                }
                if ui.button("🗑").on_hover_text("Retire cette forme").clicked() {
                    gone = Some(k);
                }
            });
        });
    }
    if let Some(k) = gone {
        o.solids.remove(k);
    }
    o.solids.extend(twin);
    let same = ui.button("Pareil pour ces objets").on_hover_text("Donne ces collisions à tous les objets du même modèle").clicked();
    let placed: Vec<Solid> = solids_of(o).collect();
    if placed.iter().any(|s| s.on_truck_path(lay)) {
        caution(ui, "⚠ Sur le chemin du camion : il passera à travers");
    }
    if placed.iter().any(|s| s.blocks() && lay.drivable(s.center) && !way_past(lay, s)) {
        caution(ui, "⚠ Il ne reste plus la place de passer à côté");
    }
    if o.rot[0] != 0.0 || o.rot[2] != 0.0 {
        ui.small("Objet incliné : la collision reste droite, à la taille de ce qu'il occupe.");
    }
    same
}

/// Fenêtres de confirmation
/// Panneau « Tester » : mode, nombre de PNJ, lancer, fermer (vrai : on lance)
pub(crate) fn test_panel(ctx: &egui::Context, st: &mut EditorState) -> bool {
    let Some(at) = st.test_panel else { return false };
    let (mut go, mut close) = (false, ctx.input(|i| i.key_pressed(egui::Key::Escape)));
    let most = crate::ai::MAX_TEST_BOTS;
    egui::Window::new("Tester le circuit").collapsible(false).resizable(false).default_pos(at).default_width(300.0).show(ctx, |ui| {
        ui.label(egui::RichText::new("Mode de jeu").strong());
        let list = modes();
        for pair in list.chunks(2) {
            ui.horizontal(|ui| {
                for m in pair {
                    if ui.add_sized([146.0, 24.0], egui::SelectableLabel::new(m.id == st.test_mode, &m.name)).clicked() {
                        st.test_mode = m.id.clone();
                    }
                }
            });
        }
        if let Some(m) = list.iter().find(|m| m.id == st.test_mode) {
            // (place fixe : les boutons ne bougent pas d'un mode à l'autre)
            ui.allocate_ui_with_layout(egui::vec2(300.0, 48.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_height(48.0);
                ui.add_space(4.0);
                ui.add(egui::Label::new(egui::RichText::new(&m.description).small()).wrap());
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("PNJ").strong());
            for n in [0, 1, 3, 5, 20] {
                ui.selectable_value(&mut st.test_bots, n, n.to_string());
            }
            ui.add(egui::DragValue::new(&mut st.test_bots).range(0..=most)).on_hover_text(format!("Un autre nombre : tape-le, ou glisse ({most} au plus)"));
        });
        ui.separator();
        ui.horizontal(|ui| {
            go = ui.add_sized([146.0, 32.0], egui::Button::new(egui::RichText::new("▶ Lancer").strong())).clicked();
            close |= ui.add_sized([146.0, 32.0], egui::Button::new("Fermer")).clicked();
        });
    });
    if close {
        st.test_panel = None;
    }
    go
}

pub(crate) fn dialogs(ctx: &egui::Context, st: &mut EditorState) -> Action {
    let mut action = Action::None;
    if st.confirm_delete {
        egui::Window::new("Supprimer le circuit ?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!("Le fichier {CIRCUITS_DIR}/{}.json sera supprimé.", st.id));
                ui.horizontal(|ui| {
                    if ui.button("Supprimer").clicked() {
                        match delete_circuit(&st.id) {
                            Ok(()) => {
                                st.message = format!("Circuit « {} » supprimé", st.data.name);
                                st.id.clear();
                                st.saved = CircuitData::from_preset(ShapePreset::Ring, 0.0, 1.0);
                                st.refresh_files();
                            }
                            Err(e) => st.message = e,
                        }
                        st.confirm_delete = false;
                    }
                    if ui.button("Annuler").clicked() {
                        st.confirm_delete = false;
                    }
                });
            });
    }
    if st.confirm_quit {
        egui::Window::new("Quitter l'éditeur ?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Les dernières modifications ne sont pas enregistrées.");
                ui.horizontal(|ui| {
                    if ui.button("Enregistrer et quitter").clicked() {
                        save(st, false);
                        if !st.unsaved() {
                            action = Action::Quit;
                        }
                    }
                    if ui.button("Quitter sans enregistrer").clicked() {
                        action = Action::Quit;
                    }
                    if ui.button("Annuler").clicked() {
                        st.confirm_quit = false;
                    }
                });
            });
    }
    if let Some(p) = st.confirm_new {
        egui::Window::new("Nouveau circuit ?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Les dernières modifications ne sont pas enregistrées.");
                ui.horizontal(|ui| {
                    if ui.button("Continuer sans enregistrer").clicked() {
                        new_circuit(st, p);
                        st.confirm_new = None;
                    }
                    if ui.button("Annuler").clicked() {
                        st.confirm_new = None;
                    }
                });
            });
    }
    action
}
