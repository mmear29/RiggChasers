//! Réglages et paramètres.

pub(crate) mod graphics;
pub(crate) mod settings;
pub(crate) mod tuning;
pub(crate) mod knobs;
pub(crate) mod configs;
pub(crate) mod controls;
pub(crate) mod playstation;
#[cfg(target_os = "android")]
pub(crate) mod mobile;
#[cfg(any(target_os = "android", feature = "banc"))]
pub(crate) mod last_pass;
#[cfg(any(target_os = "android", feature = "banc"))]
pub(crate) mod small_3d;
