//! Bouche une fuite de mémoire vidéo de Bevy 0.15 : quand un maillage est
//! modifié (sol creusé, carrosserie cabossée, volutes...), Bevy lui donne une
//! nouvelle place sans libérer l'ancienne. La carte graphique finissait pleine,
//! et le jeu lent jusqu'à sa fermeture, même en relançant une partie.
//!
//! À retirer en passant à une version de Bevy qui libère elle-même l'ancienne
//! place (vérifier avec `BANC_PARTIES` : la mémoire doit rester stable).

use crate::*;
use bevy::render::mesh::allocator::allocate_and_free_meshes;
use bevy::render::mesh::RenderMesh;
use bevy::render::render_asset::ExtractedAssets;
use bevy::render::{Render, RenderApp, RenderSet};

pub(super) struct MeshMemoryPlugin;

impl Plugin for MeshMemoryPlugin {
    fn build(&self, app: &mut App) {
        // (pas de carte graphique dans la simulation du banc)
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.add_systems(Render, free_old_places.in_set(RenderSet::PrepareAssets).before(allocate_and_free_meshes));
    }
}

/// Juste avant que Bevy range les maillages nouveaux ou modifiés : on lui fait
/// d'abord libérer la place qu'ils occupaient déjà (rien pour les nouveaux)
fn free_old_places(world: &mut World) {
    let Some(mut meshes) = world.get_resource_mut::<ExtractedAssets<RenderMesh>>() else { return };
    if meshes.extracted.is_empty() {
        return;
    }
    let extracted = std::mem::take(&mut meshes.extracted);
    let removed = std::mem::replace(&mut meshes.removed, extracted.iter().map(|(id, _)| *id).collect());
    if let Err(e) = world.run_system_cached(allocate_and_free_meshes) {
        warn_once!("Mémoire des maillages non libérée : {e}");
    }
    let mut meshes = world.resource_mut::<ExtractedAssets<RenderMesh>>();
    meshes.extracted = extracted;
    meshes.removed = removed;
}
