//! La voiture du joueur local et son état de jeu (PV, vies, objets...).

use crate::*;

// ───────────────────────────── Jeu ─────────────────────────────

#[derive(Component)]
pub(crate) struct LocalCar {
    pub(crate) speed: f32,
    pub(crate) yaw: f32,
    /// Vitesse du centre de gravité dans le monde
    pub(crate) vel: Vec3,
    /// Rotation complète de la voiture (tangage, roulis, lacet)
    pub(crate) rot: Quat,
    /// Vitesse de rotation (monde, rad/s)
    pub(crate) ang_vel: Vec3,
    /// Débattement de chaque roue calculé par la physique (pour l'affichage)
    pub(crate) wheel_offset: [f32; 4],
    /// Temps passé sans aucune roue au sol
    pub(crate) no_wheel_time: f32,
    /// Retournée (sur le toit ou le flanc, immobilisée) : Espace pour la remettre
    pub(crate) flipped: bool,
    pub(crate) last_angle: f32,
    pub(crate) progress: f32, // angle parcouru depuis le dernier tour (0..TAU)
    pub(crate) laps: u32,
    pub(crate) lap_time: f32,
    pub(crate) last: Option<f32>,
    pub(crate) best: Option<f32>,
    pub(crate) placed_as: Option<u8>,
    pub(crate) body: Handle<StandardMaterial>,
    /// Inventaire : un emplacement par type d'objet (0 ou 1, pas d'empilement)
    pub(crate) inv_booster: u8,
    pub(crate) inv_oil: u8,
    pub(crate) inv_rocket: u8,
    /// Objet actuellement sélectionné (molette / 1-2-3), utilisé au clic gauche
    pub(crate) selected: ItemKind,
    /// Décompte du boost en cours, s'il y en a un
    pub(crate) boost_timer: Option<Timer>,
    /// Décompte de l'étourdissement après avoir pris une roquette
    pub(crate) stun_timer: Option<Timer>,
    /// Zone de la piste où se trouve la voiture (pour le HUD et les règles)
    pub(crate) zone: Zone,
    /// Vrai si on est entré dans la zone rouge en venant de la fin de la zone
    /// grise (sens normal de course) : seule condition pour utiliser les objets.
    pub(crate) use_armed: bool,
    /// Décompte avant la prochaine trace de pneu pendant un dérapage prolongé
    pub(crate) skid_timer: f32,
    /// Dernier point posé de la traînée de dérapage, roue gauche et droite
    pub(crate) skid_prev: Option<[Vec3; 2]>,
    /// Points de vie (0..MAX_HP)
    pub(crate) hp: i32,
    /// Temps d'invulnérabilité restant après une réapparition
    pub(crate) immune: f32,
    /// Hors service (plus de points de vie) : en attente de réapparition
    pub(crate) dead: bool,
    /// Temps passé immobilisé depuis la mise hors service
    pub(crate) dead_wait: f32,
    /// Délai avant de pouvoir reprendre des dégâts de collision
    pub(crate) hit_cooldown: f32,
    /// Fraction de point de vie accumulée en stationnant sur le plateau
    pub(crate) heal_acc: f32,
    /// Vies restantes : une de perdue à chaque mise hors service
    pub(crate) lives: u8,
    /// Ce que la physique laisse aux sons pour cette image (voir `car_audio`) :
    /// intensité du crissement et du frottement (0..1), plus forte vitesse de
    /// choc, vitesse d'atterrissage, et accélérateur enfoncé
    pub(crate) snd_skid: f32,
    pub(crate) snd_scrape: f32,
    pub(crate) snd_impact: f32,
    pub(crate) snd_land: f32,
    pub(crate) snd_throttle: bool,
    /// Intensité du bruit de roulage dans la boue (0..1)
    pub(crate) snd_mud: f32,
    /// Mode de contact de chaque point (caisse puis 4 roues) avec les obstacles
    pub(crate) contact_modes: [u8; BODY_POINT_COUNT + 4],
}

impl LocalCar {
    pub(crate) fn can_take_damage(&self) -> bool {
        !self.dead && self.immune <= 0.0
    }

    pub(crate) fn damage(&mut self, amount: i32) {
        if !self.can_take_damage() {
            return;
        }
        self.hp = (self.hp - amount).max(0);
        if self.hp == 0 {
            self.dead = true;
            self.dead_wait = 0.0;
            self.boost_timer = None;
            self.lives = self.lives.saturating_sub(1);
        }
    }

    /// Choc contre un mur ou un véhicule, `speed` = vitesse d'impact
    /// perpendiculaire à la surface touchée (m/s).
    pub(crate) fn impact(&mut self, speed: f32) {
        // le son du choc, lui, se joue même sans dégâts (invulnérable, délai)
        self.snd_impact = self.snd_impact.max(speed);
        if self.hit_cooldown > 0.0 {
            return;
        }
        let dmg = if speed >= BIG_IMPACT_SPEED {
            BIG_IMPACT_DAMAGE
        } else if speed >= SMALL_IMPACT_SPEED {
            SMALL_IMPACT_DAMAGE
        } else {
            0
        };
        if dmg > 0 && self.can_take_damage() {
            self.damage(dmg);
            self.hit_cooldown = COLLISION_COOLDOWN;
        }
    }

    pub(crate) fn status(&self) -> f32 {
        if self.dead {
            STATUS_DEAD
        } else if self.immune > 0.0 {
            STATUS_IMMUNE
        } else {
            STATUS_OK
        }
    }
}

/// Publie les événements de vie des voitures (dégâts, mise hors service,
/// retour en jeu) en comparant leur état d'une image à l'autre : peu importe
/// d'où viennent les dégâts (choc, roquette, explosion...), tout le monde est
/// prévenu de la même façon.
pub(crate) fn emit_vehicle_events(
    cars: Query<(Entity, &Transform, &LocalCar)>,
    mut seen: Local<HashMap<Entity, (i32, bool)>>,
    mut damaged: EventWriter<VehicleDamaged>,
    mut destroyed: EventWriter<VehicleDestroyed>,
    mut respawned: EventWriter<VehicleRespawned>,
) {
    for (entity, tf, car) in &cars {
        let now = (car.hp, car.dead);
        let Some(before) = seen.insert(entity, now) else { continue };
        if now.0 < before.0 {
            damaged.send(VehicleDamaged { entity, amount: before.0 - now.0, hp_left: now.0 });
        }
        if now.1 && !before.1 {
            destroyed.send(VehicleDestroyed { entity, position: tf.translation, lives_left: car.lives });
        } else if !now.1 && before.1 {
            respawned.send(VehicleRespawned { entity });
        }
    }
}
