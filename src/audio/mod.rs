//! Sons et musiques.

pub(crate) mod car;
pub(crate) mod ambience;

use crate::*;

pub(crate) struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (car_audio.after(drive), ambience_audio));
    }
}
