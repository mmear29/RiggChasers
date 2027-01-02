//! Nouveaux sons des voitures (réglage `CAR_SOUNDS` à 2 ; les anciens restent
//! dans `car.rs`), calculés par `outils/sons_voitures.py`.
//!
//! Le moteur a des vitesses, pour l'oreille seulement : le régime monte, on
//! passe la suivante, il retombe. Quatre boucles enregistrées à des régimes
//! différents se fondent l'une dans l'autre, et une autre pied levé. Les pneus
//! crient sur le dur et raclent sur la terre ; les freins ont leur bruit.
//! Une boucle n'existe que tant qu'on l'entend.

use super::car::CarAudioState;
use crate::*;

/// Régimes (tours par minute) des boucles : ceux de l'outil (`RPM`)
const IDLE: f32 = 1000.0;
const MID: f32 = 2600.0;
const HIGH: f32 = 5200.0;
/// On passe la vitesse suivante à ce régime, et la précédente à celui-ci
const SHIFT_UP: f32 = 5900.0;
const SHIFT_DOWN: f32 = 2500.0;
/// Part de la vitesse maximum où chaque rapport arrive à 6000 tours
const GEARS: [f32; 5] = [0.20, 0.36, 0.57, 0.82, 1.25];

const LOOPS: [&str; 11] = ["moteur_ralenti", "moteur_moyen", "moteur_haut", "moteur_leve", "pneus", "glisse", "route", "boue", "freins", "racle", "plateau"];

pub(crate) struct RealSounds {
    loops: [Handle<AudioSource>; LOOPS.len()],
    small: [Handle<AudioSource>; 3],
    big: [Handle<AudioSource>; 3],
    landing: [Handle<AudioSource>; 2],
    deck_hit: Handle<AudioSource>,
    mud_hit: Handle<AudioSource>,
    booster: Handle<AudioSource>,
    gear: Handle<AudioSource>,
    pub(crate) truck: Handle<AudioSource>,
}

impl RealSounds {
    pub(crate) fn load(assets: &AssetServer) -> Self {
        let get = |name: &str| assets.load(asset_path(&format!("sounds/v2_{name}.ogg")));
        RealSounds {
            loops: LOOPS.map(get),
            small: [1, 2, 3].map(|n| get(&format!("choc_petit_{n}"))),
            big: [1, 2, 3].map(|n| get(&format!("choc_gros_{n}"))),
            landing: [1, 2].map(|n| get(&format!("atterrissage_{n}"))),
            deck_hit: get("plateau_choc"),
            mud_hit: get("boue_choc"),
            booster: get("booster"),
            gear: get("vitesse"),
            truck: get("camion"),
        }
    }
}

/// A-t-on choisi les nouveaux sons ?
pub(crate) fn real_sounds() -> bool {
    CAR_SOUNDS.get() != 1
}

/// Le moteur et les boucles d'une voiture
pub(crate) struct RealVoice {
    loops: [Option<Entity>; LOOPS.len()],
    level: [f32; LOOPS.len()],
    /// Depuis quand on n'entend plus chacune (s)
    quiet: [f32; LOOPS.len()],
    gear: usize,
    rpm: f32,
    /// Accélérateur, lissé (0 à 1)
    load: f32,
    /// Débrayé, le temps de changer de vitesse (s)
    shifting: f32,
    cooldown: f32,
}

impl Default for RealVoice {
    fn default() -> Self {
        RealVoice { loops: default(), level: default(), quiet: default(), gear: 0, rpm: IDLE, load: 0.0, shifting: 0.0, cooldown: 0.0 }
    }
}

/// Ce que le son doit savoir de la voiture à cet instant
pub(crate) struct Heard {
    /// Vitesse de ses roues, 1 au maximum
    pub(crate) ratio: f32,
    /// Gain général (distance et volume des effets ; 0 : loin ou en pause)
    pub(crate) gain: f32,
    /// Elle est en piste, et son moteur tourne
    pub(crate) alive: bool,
    pub(crate) engine: bool,
    /// Chaque modèle a son timbre (1 : normal)
    pub(crate) tone: f32,
    /// Un nombre au hasard (0 à 1)
    pub(crate) luck: f32,
}

impl RealVoice {
    pub(crate) fn despawn(&mut self, commands: &mut Commands) {
        for e in self.loops.iter_mut().filter_map(Option::take) {
            if let Some(ec) = commands.get_entity(e) {
                ec.despawn_recursive();
            }
        }
    }

    #[cfg(feature = "banc")]
    pub(crate) fn report(&self) -> String {
        let on: Vec<String> = LOOPS.iter().zip(self.level).filter(|l| l.1 > 0.01).map(|(n, v)| format!("{n} {v:.2}")).collect();
        format!("vitesse {} régime {:.0} : {}", self.gear + 1, self.rpm, on.join(", "))
    }

    /// Le régime suit la vitesse dans le rapport engagé. Rend vrai quand on
    /// passe une vitesse de plus.
    fn turn(&mut self, ratio: f32, throttle: f32, dt: f32) -> bool {
        self.shifting -= dt;
        let at = |gear: usize| ratio / GEARS[gear] * 6000.0;
        let mut up = false;
        if self.shifting <= -0.25 {
            if at(self.gear) > SHIFT_UP && self.gear + 1 < GEARS.len() {
                (self.gear, self.shifting, up) = (self.gear + 1, 0.13, true);
            } else if self.gear > 0 && at(self.gear) < SHIFT_DOWN {
                (self.gear, self.shifting) = (self.gear - 1, 0.07);
            }
        }
        // (au démarrage l'embrayage patine : le moteur monte avant la voiture)
        let floor = if throttle > 0.5 && self.gear == 0 { 2300.0 } else { IDLE * 0.95 };
        let wanted = at(self.gear).clamp(floor, 6700.0);
        let quick = if self.shifting > 0.0 { 16.0 } else { 9.0 };
        self.rpm += (wanted - self.rpm) * (1.0 - (-quick * dt).exp());
        let load = if self.shifting > 0.0 { 0.0 } else { throttle };
        self.load += (load - self.load) * (1.0 - (-14.0 * dt).exp());
        up
    }

    /// Volume et vitesse de lecture des quatre boucles du moteur
    fn mix(&self) -> [(f32, f32); 4] {
        let share = |a: f32, b: f32| ((self.rpm / a).ln() / (b / a).ln()).clamp(0.0, 1.0);
        // (fondu à puissance égale : le volume ne creuse pas entre deux)
        let fade = |x: f32| ((x * FRAC_PI_2).cos().max(0.0), (x * FRAC_PI_2).sin());
        let (idle, above) = fade(share(IDLE * 1.15, MID * 0.85));
        let (mid, high) = fade(share(MID * 1.15, HIGH * 0.95));
        let (lifted, pushed) = fade(self.load);
        let strength = 0.24 + 0.16 * self.load + 0.12 * (self.rpm / 6000.0);
        [
            (strength * idle * 0.95, self.rpm / IDLE),
            (strength * above * mid * pushed, self.rpm / MID),
            (strength * above * high * pushed, self.rpm / HIGH),
            (strength * above * lifted * 0.75, self.rpm / MID),
        ]
    }

    pub(crate) fn play(&mut self, commands: &mut Commands, sounds: &RealSounds, sinks: &Query<&AudioSink>, parent: Option<Entity>, snd: &CarAudioState, car: Heard, dt: f32) {
        let throttle = if snd.throttle && car.engine { 1.0 } else { 0.0 };
        let shifted = self.turn(car.ratio, throttle, dt);
        let (hard, soft) = (1.0 - snd.soft, snd.soft);
        let on = if car.alive { 1.0 } else { 0.0 };
        let engine = if car.engine { CAR_ENGINE_VOLUME.get() } else { 0.0 };
        let tyres = on * CAR_TYRE_VOLUME.get();
        let mut wanted = [(0.0, 1.0); LOOPS.len()];
        for (w, (v, p)) in wanted.iter_mut().zip(self.mix()) {
            *w = (v * engine, p * car.tone);
        }
        wanted[4] = (snd.slide * hard * 0.34 * tyres, 0.88 + 0.20 * snd.slide);
        wanted[5] = (snd.slide.max(snd.brake * 0.5) * soft * 0.50 * tyres, 0.80 + 0.35 * snd.roll.min(1.0));
        wanted[6] = (snd.roll.min(1.0) * hard * 0.24 * tyres, 0.65 + 0.55 * snd.roll.min(1.2));
        wanted[7] = (snd.mud * (0.3 + 0.7 * soft) * 0.42 * tyres, 0.80 + 0.45 * snd.mud);
        wanted[8] = (snd.brake * (0.5 + 0.5 * hard) * 0.34 * tyres, 0.75 + 0.35 * snd.roll.min(1.0));
        wanted[9] = (snd.scrape * 0.34 * on * CAR_HIT_VOLUME.get(), 0.80 + 0.35 * snd.scrape);
        wanted[10] = (snd.deck * 0.34 * tyres, 0.80 + 0.45 * snd.deck);
        for (k, (volume, speed)) in wanted.into_iter().enumerate() {
            let quick = if k < 4 { 22.0 } else { 13.0 };
            self.level[k] += (volume - self.level[k]) * (1.0 - (-quick * dt).exp());
            let volume = self.level[k] * car.gain;
            // (inaudible : rendue au bout d'une seconde, et recréée au besoin)
            self.quiet[k] = if volume > 0.003 { 0.0 } else { self.quiet[k] + dt };
            match self.loops[k] {
                None if self.quiet[k] == 0.0 => {
                    let e = commands.spawn((AudioPlayer::new(sounds.loops[k].clone()), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)))).id();
                    if let Some(p) = parent {
                        commands.entity(p).add_child(e);
                    }
                    self.loops[k] = Some(e);
                }
                Some(e) if self.quiet[k] > 1.0 => {
                    if let Some(ec) = commands.get_entity(e) {
                        ec.despawn_recursive();
                    }
                    self.loops[k] = None;
                }
                Some(e) => {
                    if let Ok(sink) = sinks.get(e) {
                        sink.set_volume(volume);
                        sink.set_speed(speed.clamp(0.3, 2.5));
                    }
                }
                None => {}
            }
        }
        // ── Bruits joués une fois ──
        self.cooldown -= dt;
        if car.gain < 0.001 || !car.alive {
            return;
        }
        let mut once = |sound: &Handle<AudioSource>, volume: f32, speed: f32| {
            commands.spawn((AudioPlayer::new(sound.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::new(volume * car.gain)).with_speed(speed)));
        };
        if shifted && car.engine {
            once(&sounds.gear, 0.30 * engine, 0.95 + 0.1 * car.luck);
        }
        if snd.boost_start {
            once(&sounds.booster, 0.75 * engine.max(0.3), 0.96 + 0.08 * car.luck);
        }
        if self.cooldown > 0.0 {
            return;
        }
        let hits = CAR_HIT_VOLUME.get();
        let (small, big) = (SMALL_IMPACT_SPEED.get(), BIG_IMPACT_SPEED.get());
        // (jamais deux fois tout à fait le même : plusieurs versions, et la hauteur)
        let any = |n: usize| ((car.luck * 97.0) as usize) % n;
        let pitch = 0.92 + 0.16 * car.luck;
        if snd.impact >= small * 0.8 {
            if snd.impact >= big {
                once(&sounds.big[any(3)], 0.85 * hits, pitch);
            } else {
                // (un choc plus fort est aussi plus grave)
                let k = (snd.impact / big).min(1.0);
                once(&sounds.small[any(3)], (0.25 + 0.45 * k) * hits, pitch * (1.18 - 0.25 * k));
            }
            self.cooldown = 0.15;
        } else if snd.deck_hit >= small * 0.8 {
            once(&sounds.deck_hit, (0.18 + 0.35 * snd.deck_hit / big).min(0.5) * hits, pitch);
            self.cooldown = 0.2;
        } else if snd.mud_hit >= small * 0.8 {
            once(&sounds.mud_hit, (0.22 + 0.4 * snd.mud_hit / big).min(0.55) * hits, pitch);
            self.cooldown = 0.2;
        } else if snd.land > 3.0 {
            let k = (snd.land / 14.0).clamp(0.2, 1.0);
            once(&sounds.landing[any(2)], 0.8 * k * hits, pitch * (1.15 - 0.2 * k));
            self.cooldown = 0.15;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_climbs_through_its_gears() {
        let mut v = RealVoice::default();
        let mut seen = vec![0];
        let dt = 1.0 / 60.0;
        for k in 0..600 {
            v.turn((k as f32 / 480.0).min(1.0), 1.0, dt);
            assert!((IDLE * 0.9..6800.0).contains(&v.rpm), "{}", v.rpm);
            // (chaque boucle reste dans une hauteur naturelle quand on l'entend)
            for (volume, speed) in v.mix() {
                assert!((0.0..0.6).contains(&volume) && (volume < 0.02 || (0.35..2.4).contains(&speed)), "{volume} {speed} à {}", v.rpm);
            }
            if *seen.last().unwrap() != v.gear {
                seen.push(v.gear);
            }
        }
        assert_eq!(seen, [0, 1, 2, 3, 4]);
        // à vitesse constante, elle ne change plus de rapport sans arrêt
        for ratio in (0..=100).map(|k| k as f32 / 100.0) {
            (0..150).for_each(|_| _ = v.turn(ratio, 1.0, dt));
            let gear = v.gear;
            (0..120).for_each(|_| _ = v.turn(ratio, 1.0, dt));
            assert_eq!(gear, v.gear, "à {ratio}");
        }
        (0..300).for_each(|_| _ = v.turn(0.0, 0.0, dt));
        assert!(v.gear == 0 && v.rpm < IDLE);
    }
}
