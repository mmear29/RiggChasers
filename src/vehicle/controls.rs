//! Commandes d'un véhicule pour cette image. Remplies par le clavier pour le
//! joueur (`keyboard_controls`), et plus tard par le cerveau d'un PNJ : la
//! conduite et la physique ne savent pas qui tient le volant.

use crate::*;

#[derive(Component, Default, Clone, Copy, Debug)]
pub(crate) struct VehicleControls {
    pub(crate) throttle: bool,
    pub(crate) brake: bool,
    /// -1 (droite) .. 1 (gauche)
    pub(crate) steer: f32,
    pub(crate) handbrake: bool,
    /// Action ponctuelle (Espace) : remettre la voiture sur ses roues, passer
    /// la fumée de la mise hors service
    pub(crate) action: bool,
    /// Utiliser l'objet sélectionné (clic gauche)
    pub(crate) use_item: bool,
    /// Lâcher la boule du fléau
    pub(crate) detach: bool,
    /// Faire défiler les objets : +1 suivant, -1 précédent, 0 rien
    pub(crate) select_step: i32,
    /// Choisir directement un objet (utilisé par les PNJ ; le joueur passe par la molette)
    pub(crate) select: Option<ItemKind>,
}
