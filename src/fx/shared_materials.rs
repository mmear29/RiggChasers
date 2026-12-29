//! Une seule matière pour toutes les pièces qui ont la même. Chaque fichier de
//! pièce (capot, portes, roues... de chaque voiture) arrive avec sa propre copie
//! des mêmes peintures et des mêmes chromes : une centaine de matières, pour
//! une vingtaine de vraiment différentes.
//!
//! Or DirectX 12 n'a que 2048 places pour les « échantillonneurs », chaque
//! matière en prend au moins six, et chaque caméra en prend aussi : à quatre
//! joueurs sur le même écran, le jeu s'arrêtait (« Not enough memory left »).
//! Pour compter : `BANC_MATIERES`.

use crate::*;

#[derive(Default)]
pub(super) struct Known {
    /// Contenu d'une matière, telle qu'elle arrive du fichier → celle qu'on garde
    kept: HashMap<String, Handle<StandardMaterial>>,
    /// Copies retirées → celle qui les remplace
    instead: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
}

/// À l'arrivée d'un modèle de voiture ou du camion : ses matières déjà connues
/// sont retirées, et ses pièces prennent celle qu'on a gardée
#[allow(clippy::type_complexity)]
pub(super) fn share_materials(
    server: Option<Res<AssetServer>>,
    mut events: EventReader<AssetEvent<StandardMaterial>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut known: Local<Known>,
    mut users: ParamSet<(
        Query<&mut MeshMaterial3d<StandardMaterial>>,
        Query<&mut MeshMaterial3d<StandardMaterial>, Added<MeshMaterial3d<StandardMaterial>>>,
    )>,
) {
    let (Some(server), Some(mut materials)) = (server, materials) else { return };
    let known = &mut *known;
    let mut more = false;
    for event in events.read() {
        let AssetEvent::Added { id } = event else { continue };
        let Some(path) = server.get_path(*id) else { continue };
        // (la station reconnaît ses matières une par une : on n'y touche pas)
        if !path.path().extension().is_some_and(|e| e == "glb") || path.path().to_string_lossy().contains("station") {
            continue;
        }
        let Some(key) = materials.get(*id).map(|m| format!("{m:?}")) else { continue };
        match known.kept.get(&key) {
            Some(first) if first.id() != *id && materials.contains(first) => {
                known.instead.insert(*id, first.clone());
                materials.remove(*id);
                more = true;
            }
            _ => {
                if let Some(handle) = server.get_id_handle(*id) {
                    known.kept.insert(key, handle);
                }
            }
        }
    }
    let swap = |mut m: Mut<MeshMaterial3d<StandardMaterial>>| {
        if let Some(h) = known.instead.get(&m.id()) {
            m.0 = h.clone();
        }
    };
    if more {
        users.p0().iter_mut().for_each(swap);
    } else if !known.instead.is_empty() {
        users.p1().iter_mut().for_each(swap);
    }
}
