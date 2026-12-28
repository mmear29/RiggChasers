//! Résolution automatique (option graphique, PC) : quand le jeu n'arrive plus
//! à tenir `RES_FPS` images par seconde, la 3D est dessinée un peu plus petite
//! puis agrandie (config/small_3d.rs) ; elle revient dès que possible à la
//! finesse de l'écran. HUD et textes restent nets.
//!
//! Avec la synchro écran, on ne peut pas savoir s'il reste de la marge : on
//! essaie un cran plus fin de temps en temps, de moins en moins souvent si
//! l'essai rate. Et si réduire ne change rien (c'est le processeur qui est
//! trop lent), on rend la finesse et on n'insiste pas.

use crate::*;
use bevy::window::Monitor;

/// Durée d'une mesure (s)
const WINDOW: f32 = 0.6;
/// Attente avant d'essayer plus fin (s), et le plus long qu'elle devient
const RETRY: f32 = 5.0;
const RETRY_MAX: f32 = 120.0;

#[derive(Resource)]
pub(crate) struct AutoRes {
    /// Part de la hauteur de l'écran (1 : aussi fine que lui)
    pub(crate) scale: f32,
    sum: f32,
    frames: u32,
    /// Temps depuis le dernier changement (s)
    calm: f32,
    retry: f32,
    /// Ce qu'on vient d'essayer : (finesse d'avant, temps d'une image avant)
    tried: Option<(f32, f32)>,
}

impl Default for AutoRes {
    fn default() -> Self {
        AutoRes { scale: 1.0, sum: 0.0, frames: 0, calm: 0.0, retry: RETRY, tried: None }
    }
}

impl AutoRes {
    fn set(&mut self, scale: f32, before: Option<f32>) {
        self.tried = before.map(|ms| (self.scale, ms));
        self.scale = scale;
        self.calm = 0.0;
        (self.sum, self.frames) = (0.0, 0);
    }

    /// Une image a duré `dt` s ; `goal` : durée voulue ; `least` : finesse minimale
    fn frame(&mut self, dt: f32, goal: f32, least: f32) {
        self.scale = self.scale.max(least);
        // (chargement, fenêtre déplacée... : ne compte pas)
        if dt > 0.3 {
            return;
        }
        self.calm += dt;
        self.sum += dt;
        self.frames += 1;
        if self.sum < WINDOW {
            return;
        }
        let mean = self.sum / self.frames as f32;
        (self.sum, self.frames) = (0.0, 0);
        let slow = mean > goal * 1.07;
        match self.tried {
            // on vient de changer de taille : la première mesure ne compte pas
            Some(_) if self.calm < WINDOW * 1.5 => return,
            Some((from, before)) if from > self.scale => {
                self.tried = None;
                if slow && mean > before * 0.96 {
                    // réduire ne sert à rien
                    self.retry = RETRY_MAX;
                    self.set(from, None);
                    return;
                }
            }
            Some((from, _)) => {
                self.tried = None;
                if slow {
                    self.retry = (self.retry * 2.0).min(RETRY_MAX);
                    self.set(from, None);
                    return;
                }
                self.retry = RETRY;
            }
            None => {}
        }
        if slow && self.scale > least {
            // (au processeur de prouver qu'il va mieux avant de réessayer)
            if self.retry == RETRY_MAX && self.scale == 1.0 && self.calm < RETRY_MAX {
                return;
            }
            // le coût suit à peu près le nombre de points
            let want = self.scale * (goal * 0.97 / mean).sqrt();
            let step = ((want * 20.0).floor() / 20.0).min(self.scale - 0.05);
            self.set(step.max(least), Some(mean));
        } else if !slow && self.scale < 1.0 && (self.calm > self.retry || (mean < goal * 0.75 && self.calm > 2.0)) {
            self.set((self.scale + 0.1).min(1.0), Some(mean));
        }
    }
}

pub(crate) fn update_auto_res(
    time: Res<Time<Real>>,
    graphics: Res<Graphics>,
    screen: Res<State<AppState>>,
    loading: Res<crate::ui::loading::Loading>,
    monitors: Query<&Monitor>,
    mut auto: ResMut<AutoRes>,
) {
    if !graphics.auto_res || touch_on() {
        if auto.scale != 1.0 {
            *auto = AutoRes::default();
        }
        return;
    }
    if *screen.get() != AppState::Playing || loading.on() {
        (auto.sum, auto.frames) = (0.0, 0);
        return;
    }
    // (un écran lent, à 50 images par seconde par exemple, n'est pas un PC lent)
    let screen_rate = monitors.iter().filter_map(|m| m.refresh_rate_millihertz).max().map_or(f32::MAX, |r| r as f32 / 1000.0);
    let goal = 1.0 / if graphics.vsync { RES_FPS.get().min(screen_rate) } else { RES_FPS.get() };
    let before = auto.scale;
    auto.frame(time.delta_secs(), goal, RES_LEAST.get() / 100.0);
    if auto.scale != before {
        info!("Résolution automatique : 3D à {:.0} %", auto.scale * 100.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fait tourner `secs` secondes ; `cost(finesse)` : durée d'une image (ms)
    fn run(auto: &mut AutoRes, secs: f32, cost: impl Fn(f32) -> f32) {
        let mut t = 0.0;
        while t < secs {
            let dt = cost(auto.scale) / 1000.0;
            auto.frame(dt, 1.0 / 60.0, 0.6);
            t += dt;
        }
    }

    #[test]
    fn fast_pc_stays_sharp() {
        let mut a = AutoRes::default();
        run(&mut a, 60.0, |_| 16.7);
        assert_eq!(a.scale, 1.0);
    }

    #[test]
    fn slow_card_gets_smaller_then_recovers() {
        let mut a = AutoRes::default();
        // carte trop lente : 25 ms en pleine finesse, synchro écran
        run(&mut a, 10.0, |s| (5.0 + 20.0 * s * s).max(16.7));
        // (à quelques images par seconde près de ce qui est demandé)
        assert!(a.scale < 1.0 && 5.0 + 20.0 * a.scale * a.scale < 16.7 * 1.07, "{}", a.scale);
        // l'action se calme
        run(&mut a, 200.0, |s| (3.0 + 8.0 * s * s).max(16.7));
        assert_eq!(a.scale, 1.0);
    }

    #[test]
    fn slow_processor_keeps_its_sharpness() {
        let mut a = AutoRes::default();
        let mut small = 0.0;
        for _ in 0..600 {
            run(&mut a, 0.1, |_| 25.0);
            small += if a.scale < 1.0 { 0.1 } else { 0.0 };
        }
        assert!(small < 3.0, "{small}");
    }

    #[test]
    fn never_too_small() {
        let mut a = AutoRes::default();
        run(&mut a, 20.0, |s| 80.0 * s * s);
        assert_eq!(a.scale, 0.6);
    }
}
