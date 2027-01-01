//! Cerveau d'un PNJ : il regarde le monde (`Perception`), choisit un but
//! (rouler, ramasser ses voxels, aller se soigner sur le camion, en chasser
//! un squatteur), et en tire les commandes de sa voiture — exactement les
//! mêmes que celles du clavier du joueur (`VehicleControls`). Il n'a aucun
//! privilège : mêmes règles, même physique, mêmes objets.
//!
//! Tout ce qui dépend du niveau (réflexes, précision, prudence...) vient du
//! profil (`BotProfile`) : le même cerveau sert à tous les niveaux.

use crate::*;

/// Ce que le PNJ cherche à faire en ce moment
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Goal {
    /// Rouler, et embêter les autres au passage
    Race,
    /// Aller ramasser ses voxels perdus
    Collect,
    /// Monter sur le camion et y rester pour se soigner
    Heal,
    /// Chasser un adversaire qui squatte le camion
    Evict(Entity),
    /// Foot : aller prendre la balle libre
    Ball,
    /// Foot : porter la balle sur le camion
    Score,
    /// Foot : poursuivre l'adversaire qui a la balle
    Chase(Entity),
    /// Chariot : monter sur le camion pour le faire avancer
    Push,
    /// Baril : se garer avec dans une place de station
    Fuel,
    /// Patate chaude : rester loin de celui qui l'a
    Flee(Entity),
    /// Baril : garé au bord de la piste, moteur au repos
    Save,
    /// Survie 2 : se garer à la station pour y prendre des modificateurs
    Shop,
}

/// Ce que le PNJ sait de lui-même
pub(crate) struct SelfView<'a> {
    pub(crate) car: &'a CarView,
    /// Vitesse d'avancement (par rapport au sol ou au plateau du camion)
    pub(crate) speed: f32,
    pub(crate) health: &'a Health,
    pub(crate) inv: &'a Inventory,
    pub(crate) race: &'a RaceProgress,
    pub(crate) boosting: bool,
    /// Baril : part du réservoir qui reste
    pub(crate) fuel: f32,
    /// Survie 2 : son or et ses affaires à la station
    pub(crate) shop: Option<Errand>,
    /// Tire la boule du fléau
    pub(crate) towing: bool,
    /// Aucune roue au sol (saut)
    pub(crate) airborne: bool,
    /// Voxels ramassés traînés derrière lui
    pub(crate) carried: usize,
    /// Ses voxels perdus qui traînent sur la piste (ramassables)
    pub(crate) loose: &'a [Vec2],
}

/// Ce que la boutique de Survie 2 change pour un PNJ
#[derive(Clone, Copy, Default)]
pub(crate) struct Errand {
    /// Il a une récompense à prendre, ou de quoi acheter : ça vaut le détour
    pub(crate) worth: bool,
    /// Il lui reste quelque chose à prendre (il ne repart pas avant)
    pub(crate) more: bool,
    /// Le camion achète les voxels en ce moment
    pub(crate) market: bool,
    /// Garé : sans collisions
    pub(crate) parked: bool,
    pub(crate) bag: usize,
}

pub(crate) struct BotBrain {
    pub(crate) goal: Goal,
    think_in: f32,
    rng: u32,
    // main pas tout à fait sûre
    noise: f32,
    noise_target: f32,
    noise_timer: f32,
    // rayon visé sur la piste (lissé) et rayon voulu
    lane: f32,
    lane_target: f32,
    // réactions retardées
    flip_wait: f32,
    dead_wait: f32,
    dead_patience: f32,
    // esquive d'une roquette
    dodge_side: f32,
    dodge_time: f32,
    /// Délai avant de réagir à une nouvelle charge au booster
    ram_dodge_cooldown: f32,
    rockets_seen: Vec<(u32, f32, bool)>,
    // sortie du camion (marche arrière)
    leaving: bool,
    /// Après le camion : on le double par le côté
    clear_truck: f32,
    // approche des rampes ratée : on recule un peu et on recommence
    retry: f32,
    /// Calé en montant sur le camion depuis (s)
    stall: f32,
    /// Adversaire qui tient bon sur le camion : on redescend prendre de
    /// l'élan (temps restant pour le faire)
    runup: f32,
    // voiture coincée : petite marche arrière
    stuck_time: f32,
    unstuck_time: f32,
    unstuck_steer: f32,
    last_steer: f32,
    // visée d'une roquette / charge au booster
    hunt: Option<Entity>,
    hunt_time: f32,
    ram_target: Option<Entity>,
    // objet décidé, utilisé après un temps de réaction
    pending_item: Option<(ItemKind, f32)>,
    /// Fléau : temps avant de lâcher la boule (s)
    tow_left: f32,
    // adversaire repéré sur le camion depuis...
    squat: Option<(Entity, f32)>,
    // garé sur le plateau sans être soigné (un autre est prioritaire) depuis...
    blocked_time: f32,
    /// Survie 2 : temps passé à attendre la zone rouge sur le camion, et à
    /// chercher une place (négatif : il a renoncé pour un moment)
    market_wait: f32,
    errand_time: f32,
    // itinéraire par les routes ajoutées (None : la piste d'origine)
    route: Option<Route>,
    /// Distance déjà parcourue dessus
    at: f32,
    replan_in: f32,
    #[cfg(feature = "banc")]
    last_fwd: Vec2,
    /// Où il est, et demi-largeur de la route devant lui
    here: Vec2,
    half: f32,
    /// Détour pour flâner : où, et temps restant ; puis délai avant un autre
    stroll: Option<(Vec2, f32)>,
    stroll_in: f32,
    /// Baril : la place de station choisie (on n'en change pas en route)
    bay: Option<Vec2>,
    /// Baril : depuis combien de temps il veut s'arrêter d'attaquer le camion (s)
    calm: f32,
    /// Baril : temps passé à chercher ses voxels (s)
    search: f32,
    /// Voxel qu'il vise de tout près : depuis combien de temps (s), et ce qu'il
    /// avait alors dans le sac
    reach: (f32, usize),
    /// Voxel hors d'atteinte (contre un mur, sous un tremplin...) : où, et
    /// pendant combien de temps il ne s'en occupe plus
    shun: Option<(Vec2, f32)>,
    /// Station : depuis combien de temps il recule sans bouger (s) ; négatif,
    /// il avance pour se dégager
    jam: f32,
    /// Dernière raison de décision (pour le débogage)
    pub(crate) note: &'static str,
    /// Valeurs internes de la dernière image (pour le débogage) :
    /// rayon visé, volant (conduite), volant (après évitement)
    pub(crate) debug: [f32; 3],
}

impl BotBrain {
    pub(crate) fn new(seed: u32) -> Self {
        BotBrain {
            goal: Goal::Race,
            think_in: 0.0,
            rng: seed | 1,
            noise: 0.0,
            noise_target: 0.0,
            noise_timer: 0.0,
            lane: lane_r(-0.15),
            lane_target: lane_r(-0.15),
            flip_wait: 0.0,
            dead_wait: 0.0,
            dead_patience: 2.5,
            dodge_side: 0.0,
            dodge_time: 0.0,
            ram_dodge_cooldown: 0.0,
            rockets_seen: Vec::new(),
            leaving: false,
            clear_truck: 0.0,
            retry: 0.0,
            stall: 0.0,
            runup: 0.0,
            stuck_time: 0.0,
            unstuck_time: 0.0,
            unstuck_steer: 0.0,
            last_steer: 0.0,
            hunt: None,
            hunt_time: 0.0,
            ram_target: None,
            pending_item: None,
            tow_left: 0.0,
            squat: None,
            blocked_time: 0.0,
            market_wait: 0.0,
            errand_time: 0.0,
            route: None,
            at: 0.0,
            replan_in: 0.0,
            #[cfg(feature = "banc")]
            last_fwd: Vec2::X,
            here: Vec2::ZERO,
            half: layout().half_w,
            stroll: None,
            stroll_in: 4.0 + (seed % 7) as f32,
            bay: None,
            calm: 0.0,
            search: 0.0,
            reach: (0.0, 0),
            shun: None,
            jam: 0.0,
            note: "",
            debug: [0.0; 3],
        }
    }

    /// Planète : les endroits qu'il a en tête, reportés dans un autre repère
    pub(crate) fn carry(&mut self, to: impl Fn(Vec2) -> Vec2) {
        self.here = to(self.here);
        if let Some((p, _)) = &mut self.stroll {
            *p = to(*p);
        }
        self.bay = self.bay.map(&to);
        self.shun = self.shun.map(|(p, t)| (to(p), t));
    }

    fn rand(&mut self) -> f32 {
        bot_rand(&mut self.rng)
    }

    /// Une image de réflexion : renvoie les commandes de la voiture
    pub(crate) fn update(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, dt: f32) -> VehicleControls {
        let mut out = VehicleControls::default();
        self.update_noise(p, dt);
        self.retry = (self.retry - dt).max(0.0);
        self.clear_truck = (self.clear_truck - dt).max(0.0);
        self.dodge_time = (self.dodge_time - dt).max(0.0);
        self.ram_dodge_cooldown = (self.ram_dodge_cooldown - dt).max(0.0);
        for r in self.rockets_seen.iter_mut() {
            r.1 += dt;
        }
        self.rockets_seen.retain(|r| world.rockets.iter().any(|w| w.0 == r.0));

        // ── Hors service : on attend, puis on passe la fumée (Espace) ──
        if me.car.dead {
            self.dead_wait += dt;
            if self.dead_wait > self.dead_patience {
                out.action = true;
                self.dead_wait = 0.0;
                self.dead_patience = 1.5 + p.reaction * 4.0 + self.rand() * 2.0;
            }
            self.reset_after_trouble();
            return out;
        }
        self.dead_wait = 0.0;
        // ── Retournée : un temps de réaction, puis Espace ──
        if me.car.flipped {
            self.flip_wait += dt;
            if self.flip_wait > 0.4 + p.reaction * 2.0 {
                out.action = true;
                self.flip_wait = 0.0;
            }
            self.reset_after_trouble();
            return out;
        }
        self.flip_wait = 0.0;

        // ── Décision (pas à chaque image : un humain ne change pas d'avis si vite) ──
        self.think_in -= dt;
        if self.think_in <= 0.0 {
            self.think_in = p.think_interval * (0.7 + 0.6 * self.rand());
            self.think(p, me, world);
        }

        // ── Par où passer ──
        self.here = me.car.pos2;
        #[cfg(feature = "banc")]
        {
            self.last_fwd = me.car.fwd;
        }
        self.shun = self.shun.map(|(p, t)| (p, t - dt)).filter(|(_, t)| *t > 0.0);
        self.stroll_in -= dt;
        self.stroll = self.stroll.map(|(p, t)| (p, t - dt)).filter(|(p, t)| *t > 0.0 && p.distance(me.car.pos2) > 8.0);
        self.replan_in -= dt;
        if self.replan_in <= 0.0 {
            self.replan_in = 0.35;
            let old = self.route.clone();
            self.plan_route(me, world);
            // le même chemin, un peu plus loin : on garde la ligne d'avant (la
            // nouvelle, qui part de la voiture, aurait oublié le virage en cours)
            let same = |o: &Route, n: &Route| !n.nodes.is_empty() && o.nodes.ends_with(&n.nodes);
            match (&self.route, old) {
                (Some(n), Some(o)) if same(&o, n) && self.along_from(&o, self.at).1.abs() < 5.0 => self.route = Some(o),
                (Some(r), _) => self.at = if r.nodes.is_empty() { r.line.uv(self.here).0 } else { r.line.uv_within(self.here, 0.0, 40.0).0 },
                _ => {}
            }
        }
        if let Some(r) = &self.route {
            self.at = self.along_from(r, self.at).0;
        }
        self.half = match &self.route {
            Some(r) => {
                let s = self.along(self.here).0;
                (0..=3).map(|k| r.line.half(s + k as f32 * 4.0)).fold(f32::MAX, f32::min)
            }
            None => layout().half_w,
        };

        // ── Conduite selon le but ──
        let (steer, throttle, brake, careful) = match self.goal {
            Goal::Heal => self.drive_truck(p, me, world, false, dt),
            Goal::Evict(target) => self.drive_evict(p, me, world, target, dt),
            Goal::Collect => self.drive_collect(p, me, world, dt),
            Goal::Race => self.drive_race(p, me, world, dt),
            Goal::Ball => self.drive_ball(p, me, world, dt),
            Goal::Score | Goal::Push => self.drive_truck(p, me, world, false, dt),
            Goal::Chase(target) => self.drive_chase(p, me, world, target, dt),
            Goal::Fuel | Goal::Shop => self.drive_fuel(p, me, world, dt),
            Goal::Flee(target) => self.drive_flee(p, me, world, target, dt),
            Goal::Save => self.drive_save(me, dt),
        };
        out.steer = steer;
        out.throttle = throttle;
        out.brake = brake;
        self.debug = [self.lane_target, steer, 0.0];
        // (les carrefours sont bien plus serrés que la piste)
        if !careful && me.speed > 5.0 {
            let max = self.corner_speed(me.car.fwd);
            if me.speed > max + 0.5 {
                out.throttle = false;
                out.brake = me.speed > max + 2.0;
            }
        }

        // ── Ne pas emboutir ce qu'on ne vise pas (voitures, camion) ──
        if !careful || self.goal == Goal::Collect {
            self.avoid(me, world, &mut out);
        }

        self.debug[2] = out.steer;
        // ── Objets : roquette, booster, huile ──
        self.use_items(p, me, world, &mut out, dt);

        // ── Esquive d'une roquette qui arrive ──
        self.dodge(p, me, world, &mut out);

        // ── Coincé contre quelque chose : petite marche arrière ──
        self.unstick(me, &mut out, dt);

        // Le volant n'est jamais parfaitement tenu (sauf manœuvre délicate)
        if !careful && me.speed > 6.0 {
            out.steer = (out.steer + self.noise).clamp(-1.0, 1.0);
        }
        // En plein saut : volant droit, pour retomber dans l'axe
        if me.airborne {
            out.steer = 0.0;
        }
        // Baril : le booster pousse tout seul, inutile d'accélérer en plus ;
        // et garé, c'est le frein à main qui tient la voiture
        if world.win == Some(WinRule::Barrel) {
            out.throttle &= !me.boosting;
            out.handbrake = self.goal == Goal::Save && !out.throttle && !out.brake && me.speed.abs() < 3.0;
        }
        self.last_steer = out.steer;
        out
    }

    fn reset_after_trouble(&mut self) {
        self.leaving = false;
        self.hunt = None;
        self.ram_target = None;
        self.pending_item = None;
        self.stuck_time = 0.0;
        self.unstuck_time = 0.0;
    }

    fn update_noise(&mut self, p: &BotProfile, dt: f32) {
        self.noise_timer -= dt;
        if self.noise_timer <= 0.0 {
            self.noise_timer = 0.4 + self.rand() * 0.9;
            self.noise_target = (self.rand() * 2.0 - 1.0) * p.steer_noise;
        }
        self.noise += (self.noise_target - self.noise) * (1.0 - (-3.0 * dt).exp());
    }

    /// PV que le camion peut encore lui rendre (les voxels perdus limitent
    /// les soins à ceux qu'il a ramassés)
    fn heal_potential(me: &SelfView) -> f32 {
        let h = me.health;
        let missing = (MAX_HP.get() - h.hp) as f32;
        if h.voxels_lost == 0 {
            missing
        } else {
            (h.heal_credit + me.carried as f32 * HP_PER_VOXEL.get()).min(missing)
        }
    }

    /// Ses voxels perdus, sauf ceux qu'il a renoncé à atteindre
    fn wanted<'a>(&self, me: &SelfView<'a>) -> impl Iterator<Item = &'a Vec2> {
        let shun = self.shun;
        me.loose.iter().filter(move |v| shun.is_none_or(|(at, _)| at.distance(**v) > SHUN_AROUND))
    }

    /// Le plus proche de ses voxels perdus devant lui (le long de la piste)
    fn nearest_loose(&self, p: &BotProfile, me: &SelfView) -> Option<(Vec2, f32)> {
        self.wanted(me)
            .map(|v| {
                let d = me.car.pos2.distance(*v);
                let arc = if d < 7.0 { d } else { way_ahead(me.car.pos2, *v) };
                (*v, arc)
            })
            .filter(|(_, arc)| *arc < p.scavenge_range)
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
    }

    // ───────────────────────────── Décision ─────────────────────────────

    fn think(&mut self, p: &BotProfile, me: &SelfView, world: &Perception) {
        let hp = me.health.hp;
        let potential = Self::heal_potential(me);
        let on_truck = me.car.on_truck;

        // Un adversaire squatte le camion ?
        let squatter = world
            .cars
            .iter()
            .filter(|c| c.foe_of(me.car) && !c.dead && c.on_truck)
            .min_by(|a, b| a.pos2.distance(me.car.pos2).partial_cmp(&b.pos2.distance(me.car.pos2)).unwrap_or(std::cmp::Ordering::Equal));
        match (squatter, self.squat) {
            (Some(s), Some((e, _))) if s.entity == e => {}
            (Some(s), _) => self.squat = Some((s.entity, 0.0)),
            (None, _) => self.squat = None,
        }
        if let Some((_, t)) = self.squat.as_mut() {
            *t += p.think_interval;
        }

        if self.think_team(p, me, world, squatter.map(|s| s.entity)) {
            return;
        }

        // Déjà sur le camion pour se soigner : on y reste tant que ça soigne
        if self.goal == Goal::Heal && (on_truck || self.leaving) {
            // quelqu'un était garé avant nous : le plateau ne nous soigne pas
            if me.health.heal_blocked {
                self.blocked_time += p.think_interval;
                if self.blocked_time > 1.5 && !self.leaving {
                    self.leaving = true;
                    self.note = "le plateau est pris";
                }
            } else {
                self.blocked_time = 0.0;
            }
            // Survie 2 : il vend jusqu'au dernier voxel, quitte à attendre un peu
            // que le camion arrive en zone rouge ; sans station, il achète là
            if let Some(shop) = me.shop.filter(|s| me.carried > 0 || s.more && world.bays.is_empty()) {
                self.market_wait = if shop.market || me.carried == 0 { 0.0 } else { self.market_wait + p.think_interval };
                if !self.leaving && !me.health.heal_blocked && self.market_wait < 20.0 {
                    self.note = if shop.market { "je vends mes voxels" } else { "j'attends la zone rouge" };
                    return;
                }
            }
            let can_more = hp < MAX_HP.get() && (me.health.voxels_lost == 0 || me.health.heal_credit > 0.3 || me.carried > 0);
            if !self.leaving && (!can_more || hp >= p.heal_until) {
                self.leaving = true;
                self.note = "soigné : je descends";
            }
            return;
        }

        // Survie 2 : à la station s'il y a de quoi, sinon vendre un sac bien
        // rempli (il se soigne en même temps) ; il ramasse tout ce qui traîne
        let shop = me.shop.unwrap_or_default();
        self.errand_time += if self.goal == Goal::Shop && !shop.parked { p.think_interval } else if self.errand_time < 0.0 { p.think_interval } else { -self.errand_time };
        if self.errand_time > 50.0 {
            self.errand_time = -25.0;
        }
        let going = if self.goal == Goal::Shop { shop.worth || shop.more && shop.parked } else { shop.worth && self.errand_time >= 0.0 };
        if going && self.errand_time >= 0.0 && !world.bays.is_empty() && !on_truck && (hp > p.heal_below || shop.parked) {
            if self.goal != Goal::Shop {
                self.note = "à la station : j'ai de quoi !";
                self.bay = None;
                self.retry = 0.0;
            }
            self.goal = Goal::Shop;
            return;
        }
        // (Chariot : c'est décidé plus haut, et le plateau est à celui qui pousse)
        let convoy = matches!(world.win, Some(WinRule::Convoy | WinRule::TruckTime));
        let taken = convoy && world.cars.iter().any(|c| c.entity != me.car.entity && c.on_truck);
        // Chasser le squatteur (s'il est là depuis un moment et qu'on a du cran)
        if let Some((e, t)) = self.squat {
            let brave = p.aggression > 0.2 && (hp > 25 || me.inv.rocket > 0);
            if t > p.reaction && brave && !on_truck && !convoy {
                if self.goal != Goal::Evict(e) {
                    self.note = "un squatteur sur le camion !";
                }
                self.goal = Goal::Evict(e);
                return;
            }
        }

        let full = me.shop.is_some() && (me.carried * 3 >= shop.bag.min(75) || me.carried > 0 && self.goal == Goal::Heal);
        let errand = shop.worth && world.bays.is_empty();
        if (full || errand) && !taken && world.truck.is_some() {
            if self.goal != Goal::Heal {
                self.note = "je vais vendre mes voxels";
                self.retry = 0.0;
                self.market_wait = 0.0;
            }
            self.goal = Goal::Heal;
            return;
        }
        let collectable = (me.health.voxels_lost > 0 || me.shop.is_some() && me.carried < shop.bag) && self.nearest_loose(p, me).is_some();
        let wants_heal = hp < p.heal_below || (self.goal == Goal::Heal && hp < p.heal_until);
        if wants_heal && !taken && potential >= 8.0 && (!collectable || hp < 25) && world.truck.is_some() {
            if self.goal != Goal::Heal {
                self.note = "je vais me soigner";
                self.retry = 0.0;
            }
            self.goal = Goal::Heal;
        } else if collectable {
            self.goal = Goal::Collect;
            self.note = "je ramasse mes voxels";
        } else {
            self.goal = Goal::Race;
        }
    }

    /// Modes en équipe : ce que la partie demande d'abord. Rend vrai si le but
    /// est choisi ; sinon il fait comme d'habitude (se soigner, attaquer...)
    fn think_team(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, squatter: Option<Entity>) -> bool {
        // (une descente commencée se finit)
        if self.leaving && me.car.on_truck {
            return self.goal != Goal::Heal;
        }
        let mate = |c: &&CarView| c.entity != me.car.entity && !c.foe_of(me.car) && !c.dead;
        // Un seul de l'équipe monte sur le camion à la fois : le mieux placé
        // (les autres le défendent ; à plusieurs, ils se coinceraient)
        let my_turn = || {
            let way = |p: Vec2| world.truck.map_or(0.0, |t| way_to_truck(p, t.world(t.u_tip, 0.0)));
            me.car.on_truck || !world.cars.iter().filter(mate).any(|c| c.on_truck || way(c.pos2) + 6.0 < way(me.car.pos2))
        };
        let goal = match world.win {
            Some(WinRule::Goals) => {
                if me.car.has_ball {
                    self.note = "je porte la balle au camion";
                    Goal::Score
                } else if let Some(c) = world.cars.iter().find(|c| c.has_ball && c.foe_of(me.car)) {
                    self.note = "il a la balle !";
                    Goal::Chase(c.entity)
                } else if world.ball.is_some() && me.health.hp > p.heal_below / 2 {
                    self.note = "à moi la balle";
                    Goal::Ball
                } else {
                    // (les nôtres l'ont : on attaque ceux qui les gênent)
                    self.forget_team_goal();
                    return false;
                }
            }
            Some(WinRule::Potato) => {
                let foes = || world.cars.iter().filter(|c| c.foe_of(me.car) && !c.dead);
                let near = |c: &&CarView| {
                    // (devant nous d'abord : faire demi-tour coûte cher)
                    let d = c.pos2.distance(me.car.pos2);
                    let ahead = way_ahead(me.car.pos2, c.pos2);
                    (d.min(ahead) + if c.immune || c.shielded { 40.0 } else { 0.0 }) as i32
                };
                if me.car.has_ball {
                    let Some(c) = foes().min_by_key(near) else { return false };
                    self.note = "tiens, la patate !";
                    Goal::Chase(c.entity)
                } else if let Some(c) = foes().find(|c| c.has_ball && c.pos2.distance(me.car.pos2) < 45.0) {
                    self.note = "il a la patate, je m'éloigne";
                    Goal::Flee(c.entity)
                } else {
                    self.forget_team_goal();
                    return false;
                }
            }
            Some(WinRule::Barrel) => {
                let goal = self.think_barrel(p, me, world, squatter, my_turn());
                // (sur le camion, il faut d'abord redescendre, en marche arrière)
                let stays = matches!(goal, Goal::Push | Goal::Evict(_) | Goal::Score) || matches!(goal, Goal::Chase(e) if world.car(e).is_some_and(|c| c.on_truck));
                if me.car.on_truck && !stays {
                    self.goal = Goal::Heal;
                    self.leaving = true;
                    return true;
                }
                goal
            }
            Some(WinRule::Convoy | WinRule::TruckTime) => {
                if let Some(foe) = squatter.filter(|_| my_turn()) {
                    self.note = "ils sont sur le camion !";
                    Goal::Evict(foe)
                } else if squatter.is_none() && my_turn() {
                    self.note = "je fais avancer le camion";
                    Goal::Push
                } else {
                    // (un équipier s'en occupe : on le défend)
                    self.forget_team_goal();
                    return false;
                }
            }
            _ => return false,
        };
        if goal != self.goal {
            self.leaving = false;
            self.retry = 0.0;
        }
        self.goal = goal;
        true
    }

    /// Baril d'essence : le réservoir d'abord. Rouler coûte, attendre et se
    /// faire porter par le camion ne coûtent rien : pas de tours pour rien.
    fn think_barrel(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, squatter: Option<Entity>, my_turn: bool) -> Goal {
        let pos = me.car.pos2;
        let hp = me.health.hp;
        let low = me.fuel <= BOT_FUEL_LOW.get();
        let full = me.fuel >= BOT_FUEL_FULL.get();
        // Le camion vaut-il le trajet ? On compte l'essence qu'il faut pour le
        // rattraper (environ 75 m par seconde de gaz) : plus le réservoir
        // baisse, moins on y met. Trop loin, on l'attend garé, il repassera ;
        // en réserve, on n'y va que s'il est tout près devant
        let lap = layout().truck_r * TAU;
        let climbing = matches!(self.goal, Goal::Push | Goal::Evict(_));
        let truck = world.truck.map_or(0.0, |t| t.speed().abs());
        let pace = p.cruise * MAX_SPEED.get() * 0.65;
        let spend = (me.fuel - BOT_FUEL_LOW.get()).max(0.0) * 0.35 * active_mode().rules.tank;
        let reach = (spend * 75.0 * (1.0 - truck / pace).max(0.1)).clamp(60.0, (lap - 100.0).max(lap * 0.6)) + if climbing { 40.0 } else { 0.0 };
        let gap = world.truck.map_or(f32::MAX, |t| way_to_truck(pos, t.world(t.u_tip, 0.0)));
        let near = me.car.on_truck || gap < reach || climbing && gap > lap - 12.0 && gap <= lap;
        // très abîmé, avec le camion à portée : les soins d'abord
        let urgent = hp < p.heal_below / 2 && near && squatter.is_none() && Self::heal_potential(me) >= 8.0;

        if me.car.has_ball {
            self.note = "je vais faire le plein";
            return if world.bays.is_empty() { Goal::Score } else { Goal::Fuel };
        }
        self.bay = None;
        if let Some(c) = world.cars.iter().find(|c| c.has_ball && c.foe_of(me.car) && !c.dead).filter(|_| !full && !urgent) {
            self.note = "il a le baril !";
            return Goal::Chase(c.entity);
        }
        if world.ball.is_some_and(|b| !full && !urgent || pos.distance(b) < 25.0 && way_ahead(pos, b) < 40.0) {
            self.note = "à moi le baril";
            return Goal::Ball;
        }
        // Ses voxels perdus tout près : sans eux, le camion ne le soigne pas
        // (hors d'atteinte : on ne tourne pas autour pendant des heures)
        let loose = self.nearest_loose(p, me).is_some_and(|(_, d)| d < if low { 15.0 } else { 60.0 });
        let searching = self.goal == Goal::Collect;
        self.search = if searching { self.search + p.think_interval } else { (self.search - p.think_interval * 0.5).max(0.0) };
        if me.health.voxels_lost > 0 && loose && !me.car.on_truck && self.search < if searching { 7.0 } else { 2.0 } {
            self.note = "je ramasse mes voxels";
            return Goal::Collect;
        }
        if let Some(foe) = squatter {
            let brave = p.aggression > 0.2 && (hp > 25 || me.inv.rocket > 0);
            if near && brave && (!low || me.car.on_truck) {
                self.calm = 0.0;
                self.note = "un squatteur sur le camion !";
                return Goal::Evict(foe);
            }
        } else if near && my_turn {
            self.calm = 0.0;
            self.note = if hp < p.heal_until { "je vais me soigner" } else { "je garde le camion" };
            return Goal::Push;
        }
        // (pas de volte-face : freiner et repartir sans arrêt gâche tout)
        self.calm += p.think_interval;
        if climbing && !low && self.calm < 2.0 {
            return Goal::Push;
        }
        self.note = if low { "réserve : j'économise" } else { "j'attends, moteur au repos" };
        Goal::Save
    }

    fn forget_team_goal(&mut self) {
        if matches!(self.goal, Goal::Ball | Goal::Score | Goal::Chase(_) | Goal::Push | Goal::Fuel | Goal::Flee(_) | Goal::Save) {
            self.goal = Goal::Race;
        }
    }

    // ───────────────────────────── Itinéraire ─────────────────────────────

    /// Par où passer pour son but : la piste d'origine, ou les routes ajoutées
    /// quand c'est plus court (ou quand le but s'y trouve)
    fn plan_route(&mut self, me: &SelfView, world: &Perception) {
        let lay = layout();
        let net = lay.net();
        if net.is_empty() {
            self.route = None;
            return;
        }
        let pos = me.car.pos2;
        let old = self.route.take();
        let laps = matches!(world.win, Some(WinRule::Laps));
        let riding = |e: Entity| world.car(e).is_some_and(|c| c.on_truck);
        let to_truck = matches!(self.goal, Goal::Heal | Goal::Score | Goal::Push | Goal::Evict(_)) || matches!(self.goal, Goal::Chase(e) if riding(e)) || me.car.on_truck;
        let (mut goal, mut heading) = (None, None);
        // (fraction du tour qu'un raccourci peut sauter)
        let mut skip = 1.0;
        if let (true, Some(t)) = (to_truck, world.truck) {
            let tip = t.world(t.u_tip, 0.0);
            // tout près de lui, on suit la même ligne que lui
            if let Some(line) = &lay.truck_path {
                let (s, off) = line.uv(pos);
                if off.abs() < 9.0 && (-45.0..60.0).contains(&line.gap(s, line.uv(tip).0)) {
                    self.route = Some(Route { line: line.clone(), nodes: Vec::new() });
                    return;
                }
            }
            // il avance : on vise là où il sera
            let wait = ((pos.distance(tip) - 40.0).max(0.0) / me.speed.max(18.0)).min(12.0);
            let (u, _) = lay.truck_uv(tip);
            let (p, dir, _, _) = lay.truck_frame(u + t.speed() * wait / lay.truck_r);
            (goal, heading) = (Some(p), Some(dir));
        } else {
            match self.goal {
                Goal::Collect => goal = self.wanted(me).copied().min_by(|a, b| way_ahead(pos, *a).total_cmp(&way_ahead(pos, *b))),
                Goal::Ball => goal = world.ball,
                Goal::Chase(e) => goal = world.car(e).map(|c| c.pos2 + c.vel2 * (c.pos2.distance(pos) / 25.0).min(1.5)),
                Goal::Fuel | Goal::Shop => {
                    if let Some((bay, axis)) = self.pick_bay(pos, world) {
                        (goal, heading) = (Some(bay_gate(bay, axis)), Some(axis));
                    }
                }
                // course en tours : la ligne d'arrivée (ou plus loin, si on y est)
                Goal::Race if laps && BOT_SHORTCUTS.get() => {
                    let u = lay.uv(pos).0;
                    let mut left = (lay.start_u - u).rem_euclid(TAU);
                    if left * lay.mid_r < 120.0 {
                        left += PI;
                    }
                    skip = 0.48;
                    let route = net.plan(&lay, pos, me.car.fwd, Some(lay.point(u + left, lay.mid_r)), Some(lay.frame(u + left).1), skip, 1.0 + BOT_SHORTCUT_GAIN.get(), old.as_ref());
                    // (seulement si le raccourci compte vraiment dans le tour)
                    if let Some(route) = route.filter(|r| lap_gain(&lay, &r.line, u + left) > left - 0.3) {
                        self.route = Some(route);
                        return;
                    }
                }
                Goal::Race if !laps => {
                    if self.stroll_in <= 0.0 {
                        self.stroll_in = 6.0 + self.rand() * 4.0;
                        let roll = self.rand();
                        self.stroll = (BOT_SHORTCUTS.get() && roll < BOT_STROLL.get()).then(|| {
                            let sides = net.pts.len() - net.main;
                            (net.pts[net.main + (self.rand() * sides as f32) as usize % sides], 14.0)
                        });
                        self.stroll = self.stroll.filter(|(p, _)| p.distance(pos) < 90.0);
                    }
                    goal = self.stroll.map(|s| s.0);
                }
                _ => {}
            }
        }
        // sans but précis : la piste, qu'on rejoint au plus court si on l'a quittée
        if goal.is_none() && on_main_road(pos) {
            return;
        }
        let side = if BOT_SHORTCUTS.get() { 1.0 + BOT_SHORTCUT_GAIN.get() } else { 4.0 };
        self.route = net.plan(&lay, pos, me.car.fwd, goal, heading, skip, side, old.as_ref());
    }

    /// (pour le banc d'essai) but, itinéraire et place dessus
    #[cfg(feature = "banc")]
    pub(crate) fn trace(&self) -> String {
        let (s, off) = self.along(self.here);
        let way = self.route.as_ref().map_or("piste".into(), |r| format!("route {:.0} m, à {s:.0} écart {off:.1} demi {:.1} max {:.0}", r.line.length, self.half, self.corner_speed(self.last_fwd)));
        format!("{:?} {way} / {}", self.goal, self.note)
    }

    /// Place d'un point le long de l'itinéraire, et écart
    fn along(&self, p: Vec2) -> (f32, f32) {
        match &self.route {
            // (la voiture elle-même : là où elle en était, la ligne peut
            // repasser au même endroit)
            Some(r) if p == self.here => self.along_from(r, self.at),
            Some(r) => r.line.uv(p),
            None => track_uv(p),
        }
    }

    /// La voiture sur cet itinéraire, autour de `at`
    fn along_from(&self, r: &Route, at: f32) -> (f32, f32) {
        if r.nodes.is_empty() { r.line.uv(self.here) } else { r.line.uv_within(self.here, (at - 12.0).max(0.0), at + 25.0) }
    }

    /// Comme `arc_signed`, le long de l'itinéraire. Un point qui n'est pas
    /// dessus est « très loin devant ».
    fn arc(&self, from: Vec2, to: Vec2) -> f32 {
        let Some(route) = &self.route else { return arc_signed(from, to) };
        let (a, b) = (self.along(from), self.along(to));
        if a.1.abs() > 14.0 || b.1.abs() > 14.0 { 1000.0 } else { route.line.gap(a.0, b.0) }
    }

    /// Position en travers de la route, comme `track_r`
    fn r(&self, p: Vec2) -> f32 {
        if self.route.is_some() { mid_r() + self.along(p).1 } else { track_r(p) }
    }

    /// Comme `lane_r`, dans la largeur de la route suivie
    fn lane_at(&self, frac: f32) -> f32 {
        if self.route.is_some() { mid_r() + frac * self.half } else { lane_r(frac) }
    }

    /// Avance le long de l'itinéraire, en restant entre ses murs
    fn follow_road(&mut self, line: &RoadLine, me: &SelfView, target_lane: f32, dt: f32) -> f32 {
        let (s, off) = self.along(me.car.pos2);
        let edge = (self.half - 1.6).max(0.0);
        self.lane_target = target_lane;
        let here = mid_r() + off;
        self.lane = self.lane.clamp(here - 2.5, here + 2.5);
        let step = 6.0 * dt;
        self.lane += (self.lane_target - self.lane).clamp(-step, step);
        let look = (me.speed.abs() * 0.45).clamp(6.0, 14.0);
        let target = line.point(s + look, (self.lane - mid_r()).clamp(-edge, edge));
        steer_towards(me.car.pos2, me.car.fwd, target, 2.4, false)
    }

    /// Vitesse à laquelle prendre les virages de l'itinéraire qui arrivent
    fn corner_speed(&self, fwd: Vec2) -> f32 {
        let Some(r) = &self.route else { return f32::MAX };
        let (s, side) = self.along(self.here);
        // de travers sur la route : doucement, le temps de se remettre dans
        // l'axe (rouler droit, mais sur le côté, n'est pas être de travers)
        let edge = (self.half - 1.6).max(0.0);
        let off = signed_angle(fwd, (r.line.point(s + 9.0, side.clamp(-edge, edge)) - self.here).normalize_or_zero()).abs();
        let askew = if off > 0.45 { (16.0 - 9.0 * off).max(6.0) } else { f32::MAX };
        // un tremplin avant le virage : en l'air, on ne freine pas
        let lay = layout();
        let jump = lay.data.tremplins.iter().filter_map(|t| {
            let (at, away) = r.line.uv(t.center());
            (away.abs() < t.size().1 * 0.5 + 1.0 && t.axes().0.dot(r.line.frame(at).1) > 0.6).then(|| r.line.gap(s, at))
        });
        let jump = jump.filter(|g| (-6.0..60.0).contains(g)).fold(f32::MAX, f32::min);
        (0..=30)
            .map(|k| {
                let d = k as f32 * 2.0;
                let bend = r.line.frame(s + d).3.abs().max(1e-3);
                let turn = (BOT_ROAD_GRIP.get() / bend).sqrt().min(STEER_RATE.get() * 0.6 / bend).max(5.0);
                let free = if d > jump { (d - 28.0).max(jump).max(0.0) } else { d };
                (turn * turn + 2.0 * 9.0 * free).sqrt()
            })
            .fold(askew, f32::min)
    }

    /// Tremplins et boosters de l'itinéraire : comme `tremplin_lane_cost` et
    /// `boost_pad_lane_cost`
    fn road_lane_cost(&self, lane: f32) -> f32 {
        let Some(route) = &self.route else { return 0.0 };
        let lay = layout();
        let s = self.along(self.here).0;
        let cost = |c: Vec2, f: Vec2, side: Vec2, l: f32, w: f32, ramp: bool| {
            let (at, off) = route.line.uv(c);
            let (gap, reach) = (route.line.gap(s, at), (l + w) * 0.5);
            if gap < -reach || gap > 40.0 + reach {
                return 0.0;
            }
            let (_, dir, out, _) = route.line.frame(at);
            let half = (f.dot(out) * l).abs() * 0.5 + (side.dot(out) * w).abs() * 0.5;
            let miss = (mid_r() + off - lane).abs();
            let hit = if ramp { miss < half + 1.6 && !(f.dot(dir) > 0.95 && miss < half - 1.2) } else { f.dot(dir) < 0.6 && miss < half + 1.2 };
            if hit { 60.0 } else { 0.0 }
        };
        let ramps = lay.data.tremplins.iter().map(|t| cost(t.center(), t.axes().0, t.axes().1, t.size().0, t.size().1, true)).sum::<f32>();
        let solid = |b: &Solid| {
            let (at, off) = route.line.uv(b.center);
            let (gap, reach) = (route.line.gap(s, at), b.half.length());
            let near = gap > -reach && gap < 40.0 + reach && (mid_r() + off - lane).abs() < b.across(route.line.frame(at).2) + 1.6;
            if near { 60.0 * SOLID_COST } else { 0.0 }
        };
        let solids = lay.solids.iter().filter(|b| b.blocks()).map(solid).sum::<f32>();
        ramps + solids + lay.data.boosters.iter().map(|b| cost(b.center(), b.axes().0, b.axes().1, b.size().0, b.size().1, false)).sum::<f32>()
    }

    // ───────────────────────────── Conduite ─────────────────────────────

    /// Choisit un rayon sur la piste : dégagé du camion, de l'huile et des
    /// autres voitures, proche du rayon préféré
    fn choose_lane(&self, me: &SelfView, world: &Perception, preferred: f32, ignore: Option<Entity>) -> f32 {
        let pos = me.car.pos2;
        let here = self.r(pos);
        let mid = mid_r();
        let candidates = [preferred, self.lane_at(-0.65), self.lane_at(-0.45), self.lane_at(-0.15), self.lane_at(0.15), self.lane_at(0.45), self.lane_at(0.65)];
        let mut best = (f32::MAX, preferred);
        for &lane in &candidates {
            let mut cost = (lane - preferred).abs() * 0.6 + (lane - here).abs() * 0.8;
            // (s'il roule sur notre route, et pas sur une autre)
            if let Some(t) = world.truck.as_ref().filter(|t| (self.r(t.world(t.bed_start, 0.0)) - mid).abs() < 3.0) {
                // à côté du camion : impossible de passer de l'autre côté
                let (u, v) = t.local(pos);
                let beside = u > t.u_tip - 4.0 && u < t.u_end + 4.0 && v.abs() < 7.0;
                if beside && (lane - mid).signum() != (here - mid).signum() {
                    cost += 200.0;
                }
                // le camion occupe le centre de la piste sur toute sa longueur
                let rear = t.world(t.u_tip, 0.0);
                let front = t.world(t.u_end, 0.0);
                let a_rear = self.arc(pos, rear);
                let a_front = self.arc(pos, front);
                let ahead = a_front > -6.0 && a_rear < 45.0;
                if ahead && (lane - mid).abs() < t.half_width + 1.9 {
                    cost += 100.0;
                }
                if self.clear_truck > 0.0 && (lane - mid).abs() < 4.0 {
                    cost += 40.0;
                }
                // il arrive derrière nous et on n'est pas plus rapide que lui
                let behind = a_front < 0.0 && a_front > -30.0 && me.speed < t.speed() + 4.0;
                if behind && (lane - mid).abs() < t.half_width + 1.9 {
                    cost += 80.0;
                }
            }
            cost += if self.route.is_some() { self.road_lane_cost(lane) } else { tremplin_lane_cost(pos, lane) + boost_pad_lane_cost(pos, lane) + solid_lane_cost(pos, lane) };
            for o in &world.oil {
                let a = self.arc(pos, *o);
                if a > -2.0 && a < 40.0 && (self.r(*o) - lane).abs() < OIL_RADIUS.get() + 1.9 {
                    cost += 50.0;
                }
            }
            for c in &world.cars {
                if c.entity == me.car.entity || Some(c.entity) == ignore || c.dead && c.pos2.distance(pos) > 30.0 {
                    continue;
                }
                let a = self.arc(pos, c.pos2);
                if a > -1.0 && a < 22.0 && (self.r(c.pos2) - lane).abs() < 2.6 {
                    cost += if c.dead { 60.0 } else { 18.0 };
                }
            }
            if cost < best.0 {
                best = (cost, lane);
            }
        }
        best.1
    }

    /// Coup de volant qu'il faut garder pour suivre la courbure de la piste
    /// là où se trouve `pos`, à la vitesse `speed` : sans lui, la voiture
    /// reste toujours un peu à l'extérieur de sa trajectoire
    fn ring_feedforward(&self, speed: f32, pos: Vec2) -> f32 {
        let k = match &self.route {
            Some(r) => r.line.frame(self.along(pos).0).3,
            None => {
                let (u, r) = track_uv(pos);
                layout().curvature(u, r)
            }
        }
        .clamp(-0.2, 0.2);
        let ramp = (speed.abs() / 8.0).min(1.0).max(0.05);
        -(speed * k / (STEER_RATE.get() * ramp)).clamp(-0.6, 0.6)
    }

    /// Avance le long de la piste, sur la voie `self.lane` (position r)
    fn follow_lane(&mut self, me: &SelfView, target_lane: f32, dt: f32) -> f32 {
        if let Some(route) = self.route.clone() {
            return self.follow_road(&route.line, me, target_lane, dt);
        }
        // Avant la bosse : pas trop près du mur extérieur (en l'air, la
        // voiture file tout droit et se rapproche du bord)
        let to_bump = layout().nearest_jump(track_angle(me.car.pos2)).unwrap_or(f32::MAX);
        let mut target_lane = if (-3.0..45.0).contains(&to_bump) { target_lane.clamp(self.lane_at(-0.65), self.lane_at(-0.3)) } else { target_lane };
        // piste gommée au pinceau devant : on reste dans ce qui roule encore
        let lay = layout();
        if lay.mask.is_some() {
            let u_here = track_angle(me.car.pos2);
            let mut span = (f32::MIN, f32::MAX);
            for k in 1..=4 {
                let u = u_here + k as f32 * 6.0 / lay.mid_r;
                let (lo, hi) = lay.drivable_span(u, target_lane);
                span = (span.0.max(lo), span.1.min(hi));
            }
            if span.1 - span.0 > 3.0 {
                target_lane = target_lane.clamp(span.0 + 1.5, span.1 - 1.5);
            } else if span.1 > span.0 {
                target_lane = (span.0 + span.1) * 0.5;
            }
        }
        self.lane_target = target_lane;
        // (le rayon visé part toujours d'où l'on est vraiment)
        let here = self.r(me.car.pos2);
        self.lane = self.lane.clamp(here - 2.5, here + 2.5);
        let step = 6.0 * dt;
        self.lane += (self.lane_target - self.lane).clamp(-step, step);
        let look = (me.speed.abs() * 0.5).clamp(7.0, 18.0);
        let a = track_angle(me.car.pos2) + look / mid_r();
        let target = track_point(a, self.lane);
        // (viser un point de l'anneau tient déjà compte de sa courbure)
        steer_towards(me.car.pos2, me.car.fwd, target, 2.4, false)
    }

    /// Vitesse à ne pas dépasser à l'approche de la bosse (un saut trop
    /// rapide finit souvent en tonneau), et volant à garder droit au sommet
    fn bump_limit(&self, p: &BotProfile, me: &SelfView) -> (f32, bool) {
        if !on_main_road(me.car.pos2) {
            return (f32::MAX, false);
        }
        let to_bump = layout().nearest_jump(track_angle(me.car.pos2)).unwrap_or(f32::MAX);
        let limit = if (-4.0..35.0).contains(&to_bump) { p.bump_speed } else { f32::MAX };
        (limit, (-6.0..10.0).contains(&to_bump))
    }

    fn drive_race(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, dt: f32) -> (f32, bool, bool, bool) {
        // en chasse : on vise la cible (voir `use_items`)
        if let Some(target) = self.hunt.or(self.ram_target).and_then(|e| world.car(e)) {
            let t = (target.pos2.distance(me.car.pos2) / ROCKET_SPEED.get()).min(0.5);
            let aim = target.pos2 + target.vel2 * t;
            let steer = steer_towards(me.car.pos2, me.car.fwd, aim, 2.6, false);
            let (th, br) = speed_control(me.speed, p.cruise * MAX_SPEED.get(), 0.5);
            return (steer, th, br, true);
        }
        let lane = self.choose_lane(me, world, self.lane_at(-0.15), None);
        let mut steer = self.follow_lane(me, lane, dt);
        let (limit, crest) = self.bump_limit(p, me);
        if crest {
            steer *= 0.3;
        }
        let (th, br) = speed_control(me.speed, (p.cruise * MAX_SPEED.get()).min(limit), 0.5);
        (steer, th, br, crest)
    }

    fn drive_collect(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, dt: f32) -> (f32, bool, bool, bool) {
        let Some((v, arc)) = self.nearest_loose(p, me) else {
            return self.drive_race(p, me, world, dt);
        };
        let direct = arc < 14.0 && in_sight(me.car.pos2, v);
        // tout près depuis trop longtemps sans rien ramasser : il y renonce
        // (sinon il fonce, recule et recommence jusqu'à la fin de la partie)
        if me.carried > self.reach.1 {
            self.reach.0 = 0.0;
        }
        self.reach = (if direct { self.reach.0 + dt } else { (self.reach.0 - dt).max(0.0) }, me.carried);
        if self.reach.0 > BOT_PICK_TIME.get() {
            self.reach.0 = 0.0;
            self.shun = Some((v, SHUN_TIME));
        }
        let steer = if direct {
            steer_towards(me.car.pos2, me.car.fwd, v, 2.4, false)
        } else {
            let lane = self.r(v).clamp(self.lane_at(-0.75), self.lane_at(0.75));
            self.follow_lane(me, lane, dt)
        };
        let target_speed = if arc < 20.0 { 17.0 } else { p.cruise * MAX_SPEED.get() };
        let (th, br) = speed_control(me.speed, target_speed, 0.5);
        (steer, th, br, direct)
    }

    /// Rouler sur la balle
    fn drive_ball(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, dt: f32) -> (f32, bool, bool, bool) {
        let Some(ball) = world.ball else { return self.drive_race(p, me, world, dt) };
        let d = me.car.pos2.distance(ball);
        let gap = self.arc(me.car.pos2, ball);
        let off = signed_angle(me.car.fwd, (ball - me.car.pos2).normalize_or_zero()).abs();
        if d < 16.0 && off < 1.2 && in_sight(me.car.pos2, ball) {
            let steer = steer_towards(me.car.pos2, me.car.fwd, ball, 2.4, false);
            // (de travers : doucement, sinon on tourne autour)
            let (th, br) = speed_control(me.speed, if off > 0.5 { 9.0 } else { 18.0 }, 0.5);
            return (steer, th, br, true);
        }
        // tout près derrière nous : marche arrière dessus ; sinon, un tour
        if d < 9.0 && gap < 0.0 && off > 2.2 {
            let steer = steer_towards(me.car.pos2, me.car.fwd, ball, 2.0, true);
            let (th, br) = speed_control(me.speed, -6.0, 0.5);
            return (steer, th, br, true);
        }
        let lane = if (0.0..45.0).contains(&gap) { self.r(ball).clamp(self.lane_at(-0.8), self.lane_at(0.8)) } else { self.choose_lane(me, world, self.lane_at(-0.15), None) };
        let steer = self.follow_lane(me, lane, dt);
        let (limit, _) = self.bump_limit(p, me);
        let (th, br) = speed_control(me.speed, (p.cruise * MAX_SPEED.get()).min(limit), 0.5);
        (steer, th, br, false)
    }

    /// Coller au porteur de la balle (les roquettes : voir `use_items`)
    fn drive_chase(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, target: Entity, dt: f32) -> (f32, bool, bool, bool) {
        let Some(tc) = world.car(target).copied().filter(|c| !c.dead) else { return self.drive_race(p, me, world, dt) };
        if tc.on_truck {
            return self.drive_evict(p, me, world, target, dt);
        }
        let d = tc.pos2.distance(me.car.pos2);
        if (0.0..30.0).contains(&self.arc(me.car.pos2, tc.pos2)) && d < 30.0 && in_sight(me.car.pos2, tc.pos2) {
            let aim = tc.pos2 + tc.vel2 * (d / 30.0).min(0.5);
            let steer = steer_towards(me.car.pos2, me.car.fwd, aim, 2.6, false);
            let (th, br) = speed_control(me.speed, MAX_SPEED.get(), 0.5);
            return (steer, th, br, true);
        }
        self.drive_race(p, me, world, dt)
    }

    /// Loin de la patate : à fond si elle est derrière ; si elle est devant,
    /// on lève le pied et on se tient de l'autre côté de la piste
    fn drive_flee(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, target: Entity, dt: f32) -> (f32, bool, bool, bool) {
        let Some(tc) = world.car(target).copied() else { return self.drive_race(p, me, world, dt) };
        let gap = self.arc(me.car.pos2, tc.pos2);
        let far_side = if self.r(tc.pos2) > mid_r() { self.lane_at(-0.6) } else { self.lane_at(0.6) };
        let lane = self.choose_lane(me, world, far_side, Some(target));
        let steer = self.follow_lane(me, lane, dt);
        let (limit, _) = self.bump_limit(p, me);
        let speed = if (0.0..30.0).contains(&gap) { (tc.vel2.length() - 5.0).max(5.0) } else { MAX_SPEED.get() };
        let (th, br) = speed_control(me.speed, speed.min(limit), 0.5);
        (steer, th, br, false)
    }

    /// En roue libre jusqu'au bord de la piste, hors du chemin du camion,
    /// puis plus un geste : une voiture à l'arrêt ne consomme rien
    fn drive_save(&mut self, me: &SelfView, dt: f32) -> (f32, bool, bool, bool) {
        let pos = me.car.pos2;
        let off = self.r(pos) - mid_r();
        let lane = self.lane_at(if off < 0.0 { -0.75 } else { 0.75 });
        let steer = self.follow_lane(me, lane, dt);
        let clear = layout().truck_off(pos).abs() > TRUCK_HALF_WIDTH + 2.0 || off.abs() > self.half - 2.0;
        if clear {
            return (steer, false, false, me.speed < 4.0);
        }
        let (th, _) = speed_control(me.speed, 7.0, 0.5);
        (steer, th, false, false)
    }

    /// La place où faire le plein : celle déjà choisie tant qu'elle est libre
    fn pick_bay(&mut self, pos: Vec2, world: &Perception) -> Option<(Vec2, Vec2)> {
        // (Survie 2 : toutes sont dans la liste, sauf celles d'une autre voiture)
        let taken = |b: Vec2| world.win != Some(WinRule::Barrel) && world.cars.iter().any(|c| c.pos2.distance(b) < 3.0 && c.pos2.distance(pos) > 0.3);
        let free: Vec<(Vec2, Vec2)> = world.bays.iter().filter(|b| !taken(b.0)).copied().collect();
        let kept = self.bay.and_then(|b| free.iter().find(|x| x.0.distance(b) < 1.0).copied());
        // (tout près de la station : celle dont l'entrée est la plus proche)
        let gate = |b: &&(Vec2, Vec2)| (bay_gate(b.0, b.1).distance(pos) * 10.0) as i32;
        let beside = || free.iter().filter(|b| b.0.distance(pos) < 40.0).min_by_key(gate).copied();
        let bay = kept.or_else(beside).or_else(|| nearest_bay(pos, &free));
        self.bay = bay.map(|b| b.0);
        bay
    }

    /// Se garer dans une place de station, dans le sens de la piste : d'abord
    /// l'entrée, un point dans l'axe derrière la place, puis tout droit. Raté :
    /// on retourne à l'entrée (en reculant si elle est tout près).
    fn drive_fuel(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, dt: f32) -> (f32, bool, bool, bool) {
        let pos = me.car.pos2;
        let Some((bay, axis)) = self.pick_bay(pos, world) else {
            return if self.goal == Goal::Shop { self.drive_race(p, me, world, dt) } else { self.drive_truck(p, me, world, false, dt) };
        };
        // (dans l'axe de la place : u devant, v sur le côté)
        let d = pos - bay;
        let (u, v) = (d.dot(axis), d.dot(Vec2::new(-axis.y, axis.x)));
        let gate = bay_gate(bay, axis);
        if d.length() > 34.0 || !in_sight(pos, gate) {
            let gap = self.arc(pos, bay);
            let lane = if (0.0..60.0).contains(&gap) { self.r(bay).clamp(self.lane_at(-0.85), self.lane_at(0.85)) } else { self.choose_lane(me, world, self.lane_at(-0.15), None) };
            let steer = self.follow_lane(me, lane, dt);
            let (limit, _) = self.bump_limit(p, me);
            // (pas trop vite en arrivant : il faut encore tourner vers la place)
            let near = 12.0 + (d.length() - 34.0).max(0.0) * 0.5;
            let (th, br) = speed_control(me.speed, (p.cruise * MAX_SPEED.get()).min(limit).min(near), 0.5);
            return (steer, th, br, false);
        }
        let along = me.car.fwd.dot(axis);
        if u.abs() < 0.7 && v.abs() < 0.75 && along > 0.9 {
            // garé : frein (sans repartir en arrière)
            self.jam = 0.0;
            return (0.0, me.speed < -0.4, me.speed > 0.4, true);
        }
        let close = d.length() < 16.0;
        if self.jam < 0.0 {
            // quelqu'un est derrière : un peu plus loin, puis on réessaie
            self.jam = (self.jam + dt).min(0.0);
            return (0.0, me.speed < 5.0, false, true);
        }
        // Dans l'entonnoir de la place : tout droit dedans
        let aligned = u < 0.7 && v.abs() < 0.3 + 0.2 * (-u).max(0.0) && (u < -7.0 || along > 0.85);
        if aligned && self.retry <= 0.0 {
            let ahead = (u + 5.0).min(3.0);
            let steer = steer_towards(pos, me.car.fwd, bay + axis * ahead, 2.6, false);
            let speed = if along < 0.7 { 5.0 } else { ((-u).max(0.0) * 1.1).clamp(1.2, 13.0) };
            let (th, br) = speed_control(me.speed, speed, 0.4);
            return (steer, th, br, close);
        }
        // Sinon : à l'entrée
        let to = gate - pos;
        let off = signed_angle(me.car.fwd, to.normalize_or_zero()).abs();
        self.note = "raté, je me regare";
        // (trop près pour redresser : on recule pour de bon avant de réessayer)
        self.retry = if to.length() < 2.5 || u < -11.0 {
            0.0
        } else if self.retry <= 0.0 && u > -8.0 {
            2.5
        } else {
            self.retry
        };
        if off > 1.7 && to.length() < 18.0 {
            self.jam = if me.speed.abs() < 0.8 { self.jam + dt } else { 0.0 };
            if self.jam > 1.4 {
                self.jam = -1.6;
                self.retry = 0.0;
                self.bay = None;
            }
            let steer = steer_towards(pos, me.car.fwd, gate, 2.0, true);
            let (th, br) = speed_control(me.speed, -7.0, 0.4);
            return (steer, th, br, true);
        }
        let steer = steer_towards(pos, me.car.fwd, gate, 2.6, false);
        let (th, br) = speed_control(me.speed, if off > 0.7 { 6.0 } else { (to.length() * 0.9).clamp(5.0, 13.0) }, 0.4);
        (steer, th, br, close)
    }

    /// Faire une passe : un équipier devant, bien dans l'axe, qui est plus
    /// près du camion que nous ou qui nous débarrasse d'un poursuivant
    fn wants_pass(&mut self, me: &SelfView, world: &Perception) -> bool {
        if !me.car.has_ball || me.car.on_truck {
            return false;
        }
        let pos = me.car.pos2;
        let to_truck = |p: Vec2| world.truck.map_or(0.0, |t| way_to_truck(p, t.world(t.u_tip, 0.0)));
        let chased = world.cars.iter().any(|c| c.foe_of(me.car) && !c.dead && c.pos2.distance(pos) < 10.0);
        let good = world.cars.iter().any(|c| {
            let to = c.pos2 - pos;
            let mate = c.entity != me.car.entity && !c.foe_of(me.car) && !c.dead;
            let placed = (9.0..26.0).contains(&to.length()) && signed_angle(me.car.fwd, to.normalize_or_zero()).abs() < 0.14;
            mate && placed && (chased || c.on_truck || to_truck(c.pos2) + 12.0 < to_truck(pos))
        });
        good && self.rand() < BOT_PASS.get()
    }

    /// Monter sur le camion (par les rampes, bien dans l'axe), s'y garer au
    /// milieu du plateau, puis en redescendre en marche arrière.
    /// `charge` : monter vite pour pousser un squatteur.
    fn drive_truck(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, charge: bool, dt: f32) -> (f32, bool, bool, bool) {
        let Some(t) = world.truck else { return self.drive_race(p, me, world, dt) };
        let pos = me.car.pos2;
        let (u, v) = t.local(pos);
        let truck_speed = t.speed();
        let tvel = t.vel_at(pos);
        // vitesse par rapport au camion, le long de son axe
        let rel = (me.car.vel2 - tvel).dot(t.fwd);

        // ── Descente : marche arrière jusqu'en bas des rampes ──
        if self.leaving {
            if !me.car.on_truck && u < t.u_tip - 1.0 {
                self.leaving = false;
                self.goal = Goal::Race;
                self.clear_truck = 4.0;
                self.lane = self.lane.min(self.lane_at(-0.4));
                self.note = "descendu du camion";
                return self.drive_race(p, me, world, dt);
            }
            let aim = t.world(u - 6.0, 0.0);
            let steer = steer_towards(pos, me.car.fwd, aim, 2.0, true);
            let (th, br) = speed_control(rel, -4.5, 0.4);
            return (steer, th, br, true);
        }

        // ── À moitié tombé du plateau (camion secoué, choc) : on redescend ──
        if me.car.on_truck && u > t.bed_start && v.abs() > t.half_width - 0.35 && !me.health.healing {
            self.leaving = true;
            self.note = "je glisse, je redescends";
        }
        // ── Garé sur le plateau : on suit le camion au milieu du plateau ──
        if me.car.on_truck && u > t.bed_start - 0.8 {
            let want = ((t.park_u() - u) * 1.6).clamp(-3.0, 3.0);
            let want = if charge { want.max(1.5) } else { want };
            let err = want - rel;
            let throttle = err > 0.35;
            let brake = err < -0.35;
            let aim = t.world(u + 5.0, -v * 0.3);
            let steer = steer_towards(pos, me.car.fwd, aim, 2.0, false);
            return (steer, throttle, brake, true);
        }

        let gap = self.arc(pos, t.world(t.u_tip, 0.0));
        // Le camion est loin devant : on roule pour le rattraper
        if gap > 45.0 {
            let lane = self.choose_lane(me, world, mid_r(), None);
            let steer = self.follow_lane(me, lane, dt);
            let (th, br) = speed_control(me.speed, p.cruise * MAX_SPEED.get(), 0.5);
            return (steer, th, br, false);
        }
        // ── Dans l'axe, sur les rampes ou juste derrière : on monte, bien droit ──
        let in_line = u > t.u_tip - 2.0 && u < t.bed_start + 0.5 && v.abs() < t.half_width + 0.4;
        // (monté de travers, une roue dans le vide : il ne bouge plus ; il
        // redescend un peu et recommence)
        let climbing = (in_line || me.car.on_truck) && self.retry <= 0.0;
        self.stall = if climbing && rel.abs() < 0.6 { self.stall + dt } else { 0.0 };
        if self.stall > 1.1 {
            self.stall = 0.0;
            self.retry = if truck_speed < 3.0 { 2.4 } else { 1.4 } + self.rand() * 0.8;
            self.note = "calé sur la rampe, je recule";
        }
        if climbing && self.retry <= 0.0 {
            let aim = t.world(u + 4.5, 0.0);
            let ff = self.ring_feedforward(me.speed, pos) * 0.8;
            let steer = (steer_towards(pos, me.car.fwd, aim, 2.6, false) + ff).clamp(-1.0, 1.0);
            let (th, br) = speed_control(rel, if charge { 11.0 } else { 5.5 }, 0.4);
            return (steer, th, br, true);
        }
        // On est à côté de lui ou devant : on le laisse passer par le côté
        // (s'il est loin derrière, il revient plus vite en faisant un tour)
        let front_gap = self.arc(t.world(t.u_end, 0.0), pos);
        if u > t.u_tip - 1.0 && self.retry <= 0.0 {
            // (camion arrêté : inutile de l'attendre, on refait un tour)
            if front_gap > 40.0 || truck_speed < 5.0 {
                let lane = self.choose_lane(me, world, self.lane_at(-0.15), None);
                let steer = self.follow_lane(me, lane, dt);
                let (th, br) = speed_control(me.speed, p.cruise * MAX_SPEED.get(), 0.5);
                return (steer, th, br, false);
            }
            // (route trop étroite pour qu'il nous double : on file devant)
            if self.half < 5.5 {
                let steer = self.follow_lane(me, mid_r(), dt);
                let (th, br) = speed_control(me.speed, p.cruise * MAX_SPEED.get(), 0.5);
                return (steer, th, br, false);
            }
            let side = if self.r(me.car.pos2) < mid_r() { self.lane_at(-0.55) } else { self.lane_at(0.55) };
            let steer = self.follow_lane(me, side, dt);
            let (th, br) = speed_control(me.speed, (truck_speed - 7.0).max(4.0), 0.5);
            self.note = "je laisse passer le camion";
            return (steer, th, br, false);
        }

        // ── Derrière le camion : on s'aligne dans l'axe des rampes ──
        let near_ramp = u > t.u_tip - 2.0;
        let misaligned = v.abs() > p.ramp_tolerance + 0.1 || signed_angle(t.fwd, me.car.fwd).abs() > 0.25;
        if near_ramp && misaligned && self.retry <= 0.0 {
            // trop de travers pour monter : on recule un peu et on recommence
            self.retry = if truck_speed < 3.0 { 2.0 } else { 1.0 } + self.rand() * 0.6;
            self.note = "raté, je me réaligne";
        }
        let look = (5.0 + (u - t.u_tip).abs().min(20.0) * 0.25).clamp(4.0, 9.0);
        let aim = t.world(u + look, 0.0);
        let ff = self.ring_feedforward(me.speed, pos) * 0.8;
        let steer = if self.retry > 0.0 && me.speed < 0.0 {
            // en reculant, on se remet dans l'axe
            steer_towards(pos, me.car.fwd, t.world(u - 7.0, 0.0), 2.0, true)
        } else {
            (steer_towards(pos, me.car.fwd, aim, 2.6, false) + ff).clamp(-1.0, 1.0)
        };
        let rel_target = if self.retry > 0.0 {
            -4.0
        } else if u < t.u_tip - 16.0 {
            11.0
        } else if u < t.u_tip - 2.5 {
            if charge {
                12.0
            } else {
                6.5
            }
        } else if charge {
            10.0
        } else {
            5.5
        };
        let (th, br) = speed_control(rel, rel_target, 0.4);
        (steer, th, br, u > t.u_tip - 12.0)
    }

    fn drive_evict(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, target: Entity, dt: f32) -> (f32, bool, bool, bool) {
        let Some(tc) = world.car(target).copied() else {
            self.goal = Goal::Race;
            return self.drive_race(p, me, world, dt);
        };
        if !tc.on_truck {
            self.goal = Goal::Race;
            return self.drive_race(p, me, world, dt);
        }
        // Tous les deux dessus, ou élan à prendre
        if let Some(t) = world.truck {
            let (u, v) = t.local(me.car.pos2);
            let rel = (me.car.vel2 - t.vel_at(me.car.pos2)).dot(t.fwd);
            self.runup = (self.runup - dt).max(0.0);
            let back = |speed: f32| {
                let steer = steer_towards(me.car.pos2, me.car.fwd, t.world(u - 7.0, 0.0), 2.0, true);
                let (th, br) = speed_control(rel, speed, 0.4);
                (steer, th, br, true)
            };
            if self.runup > 0.0 {
                if u > t.u_tip - 7.0 && v.abs() < 5.0 {
                    return back(-8.0);
                }
                self.runup = 0.0;
            }
            if me.car.on_truck && u > t.bed_start - 0.5 {
                let foe_u = t.local(tc.pos2).0;
                if foe_u < u {
                    // il est derrière nous : on le pousse en marche arrière
                    self.stall = 0.0;
                    self.note = "je le pousse dehors";
                    return if u > t.bed_start + 0.8 { back(-7.0) } else { (0.0, false, false, true) };
                }
                // il est devant, contre la cabine : inutile de forcer longtemps
                self.stall = if rel.abs() < 0.8 { self.stall + dt } else { 0.0 };
                if self.stall > 0.9 {
                    self.stall = 0.0;
                    self.runup = 5.0;
                    self.note = "je prends de l'élan";
                }
            }
        }
        // Une roquette prête : on se place pour tirer (voir `use_items`)
        if me.inv.rocket > 0 && me.race.zone == Zone::Use {
            if let Some(t) = world.truck {
                let gap = self.arc(me.car.pos2, tc.pos2);
                if gap > 6.0 && gap < 30.0 {
                    // roquette par le côté du camion : on vise depuis une voie latérale
                    self.hunt = Some(target);
                    self.hunt_time = self.hunt_time.max(0.5);
                    let _ = t;
                    return self.drive_race(p, me, world, dt);
                }
            }
        }
        // De l'huile et le camion juste derrière nous : on la pose sur sa route
        if me.inv.oil > 0 && me.race.zone == Zone::Use {
            if let Some(t) = world.truck {
                let behind = self.arc(t.world(t.u_end, 0.0), me.car.pos2);
                if behind > 2.0 && behind < 40.0 {
                    let steer = self.follow_lane(me, mid_r(), dt);
                    let (th, br) = speed_control(me.speed, t.speed() + 3.0, 0.5);
                    return (steer, th, br, false);
                }
            }
        }
        // Sinon : on monte derrière lui pour le pousser hors du plateau
        self.drive_truck(p, me, world, true, dt)
    }

    // ───────────────────────────── Objets ─────────────────────────────

    fn use_items(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, out: &mut VehicleControls, dt: f32) {
        self.hunt_time = (self.hunt_time - dt).max(0.0);
        if self.hunt_time <= 0.0 {
            self.hunt = None;
        }
        if me.boosting {
            // pendant la charge : droit sur la cible
            if let Some(tc) = self.ram_target.and_then(|e| world.car(e)) {
                out.steer = steer_towards(me.car.pos2, me.car.fwd, tc.pos2, 2.6, false);
            }
        } else {
            self.ram_target = None;
        }
        if self.wants_pass(me, world) {
            out.select = Some(ItemKind::Ball);
            out.use_item = true;
            self.note = "passe !";
            return;
        }
        // ── Fléau : la boule traîne un moment, puis part vers celui qui suit ──
        if me.towing {
            self.tow_left -= dt;
            let turning = me.speed > 10.0;
            out.detach = self.tow_left <= 0.0 && turning || self.tow_left < -6.0;
        } else {
            self.tow_left = 3.0 + self.rand() * 5.0;
        }
        let can_use = me.race.zone == Zone::Use;
        if !can_use {
            self.pending_item = None;
            self.hunt = None;
            return;
        }
        // objet décidé il y a un instant : on appuie (temps de réaction)
        if let Some((kind, wait)) = self.pending_item.as_mut() {
            *wait -= dt;
            if *wait <= 0.0 {
                out.select = Some(*kind);
                out.use_item = true;
                if *kind == ItemKind::Rocket {
                    self.hunt = None;
                    self.hunt_time = 0.0;
                }
                self.pending_item = None;
            }
            return;
        }
        let pos = me.car.pos2;
        let fwd = me.car.fwd;
        let opponents: Vec<&CarView> = world.cars.iter().filter(|c| c.foe_of(me.car) && !c.dead).collect();
        let squatter = match self.goal {
            Goal::Evict(e) => Some(e),
            // (le porteur de la balle est une cible de choix ; sur le camion,
            // on le chasse comme un squatteur)
            Goal::Chase(e) => Some(e),
            _ => None,
        };
        let blocking = squatter.filter(|e| world.car(*e).is_some_and(|c| c.on_truck));
        let angle_now = (track_angle(pos)).rem_euclid(TAU);
        let zone_ending = zone_at(angle_now) == Zone::Use && layout().zone_remaining(angle_now) < 7.0;

        // ── Bouclier : une roquette arrive droit sur nous, un adversaire nous
        // charge au booster, ou fin de zone en mauvais état ──
        if me.inv.shield > 0 && me.health.shield <= 0.0 {
            let rocket_coming = world.rockets.iter().any(|(_, rp, rd)| {
                let to_me = pos - *rp;
                let d = to_me.length();
                d < 16.0 && rd.dot(to_me.normalize_or_zero()) > 0.9
            });
            let ram_coming = opponents.iter().any(|c| {
                let to_me = pos - c.pos2;
                let d = to_me.length();
                d < 12.0 && c.vel2.length() > 18.0 && c.fwd.dot(to_me.normalize_or_zero()) > 0.85
            });
            let weak_end = zone_ending && me.health.hp < MAX_HP.get() / 2;
            if (rocket_coming || ram_coming) && self.rand() < 0.3 + p.aggression * 0.3 || weak_end && self.rand() < 0.5 {
                self.pending_item = Some((ItemKind::Shield, p.reaction * 0.3));
                self.note = "bouclier !";
                return;
            }
        }

        // ── Fléau : un adversaire dans nos roues ──
        if me.inv.flail > 0 && !me.towing {
            let chased = opponents.iter().any(|c| {
                let to_me = pos - c.pos2;
                (3.0..16.0).contains(&to_me.length()) && fwd.dot(to_me) > 0.0 && c.vel2.length() > 6.0
            });
            if chased && self.rand() < BOT_FLAIL.get() * (0.5 + p.aggression) || zone_ending && self.rand() < BOT_FLAIL.get() * 0.5 {
                self.pending_item = Some((ItemKind::Flail, p.reaction * 0.4));
                self.note = "le fléau !";
                return;
            }
        }

        // ── Fumée : un adversaire nous suit de près, une roquette arrive dans
        // notre dos, ou fin de zone (autant s'en servir) ──
        if me.inv.smoke > 0 {
            let behind = |p: Vec2, dir: Vec2, near: f32, far: f32| {
                let to_me = pos - p;
                let d = to_me.length();
                (near..far).contains(&d) && dir.dot(to_me.normalize_or_zero()) > 0.85 && fwd.dot(to_me) > 0.0
            };
            let chased = opponents.iter().any(|c| c.vel2.length() > 8.0 && behind(c.pos2, c.fwd, 4.0, 22.0));
            let rocket = world.rockets.iter().any(|(_, rp, rd)| behind(*rp, *rd, 6.0, 25.0));
            if (chased || rocket) && self.rand() < 0.04 + p.aggression * 0.06 || zone_ending && self.rand() < 0.05 {
                self.pending_item = Some((ItemKind::Smoke, p.reaction * 0.3));
                self.note = "fumée !";
                return;
            }
        }

        // ── Roquette ──
        if me.inv.rocket > 0 {
            let mut best: Option<(f32, Entity, bool)> = None;
            for c in &opponents {
                let d = c.pos2.distance(pos);
                // (chercheuse : il suffit d'être à peu près en face ; double : plus large)
                let tier = me.inv.rocket_tier;
                if c.immune || c.shielded || !(6.0..if tier == 3 { 60.0 } else { 36.0 }).contains(&d) {
                    continue;
                }
                // (caché par la fumée : il ne le voit pas, comme un joueur)
                if world.hidden(pos, c.pos2) {
                    continue;
                }
                let tolerance = match tier {
                    3 => d * 0.6,
                    2 => p.fire_tolerance + ROCKET_PAIR_GAP.get() * 0.5,
                    _ => p.fire_tolerance,
                };
                let t = d / ROCKET_SPEED.get();
                let predicted = c.pos2 + c.vel2 * t;
                let from = pos + fwd * ITEM_FIRE_AHEAD.get();
                let to = predicted - from;
                let along = to.dot(fwd);
                let miss = (to - fwd * along).length();
                let wall = ray_to_wall(from, fwd);
                let clear = along > 0.0 && along < wall + 1.5;
                let priority = if Some(c.entity) == squatter { 0.0 } else { 1.0 };
                let score = priority * 10.0 + miss;
                if best.map_or(true, |b| score < b.0) {
                    best = Some((score, c.entity, (clear || tier == 3 && along > 0.0) && miss < tolerance));
                }
                // pas encore dans l'axe : on tourne pour viser (si l'envie y est)
                let off = signed_angle(fwd, to.normalize_or_zero()).abs();
                if !(clear && miss < tolerance) && off < 0.6 && self.hunt.is_none() && !matches!(self.goal, Goal::Heal | Goal::Collect | Goal::Ball | Goal::Score | Goal::Push | Goal::Save | Goal::Shop) {
                    let roll = self.rand();
                    if roll < p.aggression * 0.08 || Some(c.entity) == squatter {
                        self.hunt = Some(c.entity);
                        self.hunt_time = 1.2 + p.aggression * 1.5;
                    }
                }
            }
            if let Some((_, e, ready)) = best {
                if ready && (self.hunt == Some(e) || self.rand() < 0.25 + p.aggression * 0.5) {
                    // un peu d'erreur de visée au moment du tir
                    out.steer = (out.steer + (self.rand() * 2.0 - 1.0) * p.aim_error * 4.0).clamp(-1.0, 1.0);
                    self.pending_item = Some((ItemKind::Rocket, p.reaction * 0.4));
                    self.note = "roquette !";
                    return;
                }
            }
        }

        // ── Booster : charger un adversaire pour le retourner ──
        // (pas juste avant la bosse : à cette vitesse, c'est le tonneau assuré)
        let to_bump = layout().nearest_jump(track_angle(pos)).unwrap_or(f32::MAX);
        let bump_near = (-5.0..70.0).contains(&to_bump);
        // (sous bouclier, la charge ne nous coûte rien : on fonce sans compter)
        let shielded = me.health.shield > 0.0;
        // (tier 3 allumé : autant en profiter tant qu'il dure, en ligne droite)
        // (baril : garé, on ne gâche pas un booster ; en route vers le baril ou
        // la station, il emmène sans consommer d'essence)
        if world.win == Some(WinRule::Barrel) && me.inv.booster > 0 {
            let far = match self.goal {
                Goal::Save | Goal::Push => return,
                Goal::Ball => world.ball.is_some_and(|b| way_ahead(pos, b) > 70.0),
                Goal::Fuel => self.bay.is_some_and(|b| way_ahead(pos, b) > 160.0 && b.distance(pos) > 120.0),
                _ => false,
            };
            if far && !me.boosting && !me.car.on_truck && !bump_near && me.speed > 10.0 && out.steer.abs() < 0.15 && self.rand() < 0.1 {
                self.pending_item = Some((ItemKind::Booster, 0.05));
                self.note = "booster : c'est de l'essence en moins";
                return;
            }
        }
        if me.inv.booster > 0 && me.inv.booster_time > 0.0 && !me.boosting && !me.car.on_truck && !bump_near && out.steer.abs() < 0.2 && self.rand() < 0.1 {
            self.pending_item = Some((ItemKind::Booster, 0.05));
            self.note = "booster à volonté !";
            return;
        }
        if me.inv.booster > 0 && (me.health.hp >= p.ram_min_hp || shielded) && !me.car.on_truck && !bump_near {
            for c in &opponents {
                if c.immune || c.shielded || c.on_truck && Some(c.entity) != squatter {
                    continue;
                }
                let to = c.pos2 - pos;
                let d = to.length();
                let off = signed_angle(fwd, to.normalize_or_zero()).abs();
                let closing = (me.car.vel2 - c.vel2).dot(to.normalize_or_zero());
                // (pas contre plus costaud que soi : le choc fait mal aux deux ;
                // sous bouclier, peu importe ;
                // et le porteur de la balle vaut toujours le coup)
                let worth_it = shielded || c.has_ball || me.health.hp + 20 >= c.hp;
                if (4.0..14.0).contains(&d) && off < 0.18 && closing > -2.0 && worth_it && self.rand() < p.aggression * if shielded { 0.7 } else { 0.35 } {
                    // abîmé, avec un bouclier en poche : d'abord le bouclier,
                    // la charge suivra (elle ne nous coûtera rien)
                    if !shielded && me.inv.shield > 0 && me.health.hp < MAX_HP.get() / 2 {
                        self.pending_item = Some((ItemKind::Shield, p.reaction * 0.3));
                        self.note = "bouclier, puis je le charge";
                        return;
                    }
                    self.pending_item = Some((ItemKind::Booster, p.reaction * 0.3));
                    self.ram_target = Some(c.entity);
                    self.note = "je le charge !";
                    return;
                }
            }
            // monter en force sur le camion occupé
            if let (Some(_), Some(t)) = (blocking, world.truck) {
                let (u, v) = t.local(pos);
                let aligned = v.abs() < p.ramp_tolerance && signed_angle(t.fwd, fwd).abs() < 0.15;
                if u > t.u_tip - 7.0 && u < t.u_tip - 2.0 && aligned {
                    self.pending_item = Some((ItemKind::Booster, p.reaction * 0.3));
                    self.note = "je monte en force";
                    return;
                }
            }
        }

        // ── Huile : un adversaire nous colle, ou le camion arrive derrière ──
        // (jamais sur la route du camion, sauf exprès : il glisserait et
        // secouerait ceux qui se soignent dessus... dont nous, bientôt)
        let truck_off = layout().truck_off(pos);
        let on_truck_path = truck_off < TRUCK_HALF_WIDTH + OIL_RADIUS.get() + 1.1;
        if me.inv.oil > 0 && (!on_truck_path || blocking.is_some()) {
            for c in &opponents {
                let behind = self.arc(c.pos2, pos);
                let same_lane = (self.r(c.pos2) - self.r(pos)).abs() < 2.3;
                if (3.0..22.0).contains(&behind) && same_lane && c.vel2.length() > 8.0 && self.rand() < 0.2 + p.aggression * 0.4 {
                    self.pending_item = Some((ItemKind::Oil, p.reaction * 0.5));
                    self.note = "de l'huile pour toi";
                    return;
                }
            }
            if let (Some(_), Some(t)) = (blocking, world.truck) {
                let behind = self.arc(t.world(t.u_end, 0.0), pos);
                if (4.0..24.0).contains(&behind) && truck_off < 1.6 {
                    self.pending_item = Some((ItemKind::Oil, p.reaction * 0.3));
                    self.note = "de l'huile devant le camion";
                    return;
                }
            }
            // fin de la zone rouge : on pose quand même un piège si quelqu'un suit
            if zone_ending && opponents.iter().any(|c| (0.0..60.0).contains(&self.arc(c.pos2, pos))) && self.rand() < 0.3 {
                self.pending_item = Some((ItemKind::Oil, p.reaction * 0.5));
                return;
            }
        }

        // ── Mine : comme l'huile, un piège posé derrière soi (elle reste
        // jusqu'à ce que quelqu'un roule dessus) ──
        // (pas sur la route du camion : il la ferait sauter pour rien ;
        // ni à côté d'une autre mine)
        let mine_spot_ok = truck_off > TRUCK_HALF_WIDTH + 1.0 && !world.mines.iter().any(|m| m.distance(pos) < 4.0);
        if me.inv.mine > 0 && mine_spot_ok {
            for c in &opponents {
                let behind = self.arc(c.pos2, pos);
                let same_lane = (self.r(c.pos2) - self.r(pos)).abs() < 1.8;
                if (4.0..25.0).contains(&behind) && same_lane && c.vel2.length() > 6.0 && self.rand() < 0.15 + p.aggression * 0.4 {
                    self.pending_item = Some((ItemKind::Mine, p.reaction * 0.5));
                    self.note = "une mine pour toi";
                    return;
                }
            }
            if zone_ending && self.rand() < 0.4 {
                self.pending_item = Some((ItemKind::Mine, p.reaction * 0.5));
                return;
            }
        }
    }

    // ───────────────────────────── Réflexes ─────────────────────────────

    fn dodge(&mut self, p: &BotProfile, me: &SelfView, world: &Perception, out: &mut VehicleControls) {
        if self.dodge_time > 0.0 {
            out.steer = self.dodge_side;
            out.throttle = true;
            out.brake = false;
            return;
        }
        if me.car.on_truck {
            return;
        }
        let pos = me.car.pos2;
        // Une charge au booster arrive sur nous : sans bouclier, on s'écarte
        // d'un coup de volant (de son côté libre), une fois par charge
        if me.health.shield <= 0.0 && self.ram_dodge_cooldown <= 0.0 {
            for c in &world.cars {
                if c.entity == me.car.entity || !c.boosting || c.dead {
                    continue;
                }
                let to_me = pos - c.pos2;
                let d = to_me.length();
                let aim = c.fwd.dot(to_me.normalize_or_zero());
                let closing = (c.vel2 - me.car.vel2).dot(to_me.normalize_or_zero());
                if !(2.5..16.0).contains(&d) || aim < 0.8 || closing < 6.0 {
                    continue;
                }
                self.ram_dodge_cooldown = 1.5;
                if bot_rand(&mut self.rng) < p.dodge {
                    let left = Vec2::new(me.car.fwd.y, -me.car.fwd.x);
                    // on part à l'opposé de l'endroit où il vise
                    let off = to_me - c.fwd * to_me.dot(c.fwd);
                    let side = if off.dot(left) >= 0.0 { -1.0 } else { 1.0 };
                    self.dodge_side = side;
                    self.dodge_time = 0.5;
                    self.note = "il me charge, j'esquive !";
                }
                break;
            }
        }
        for &(id, rp, dir) in &world.rockets {
            let entry = match self.rockets_seen.iter_mut().find(|r| r.0 == id) {
                Some(e) => e,
                None => {
                    self.rockets_seen.push((id, 0.0, false));
                    self.rockets_seen.last_mut().unwrap()
                }
            };
            if entry.2 || entry.1 < p.reaction {
                continue; // déjà décidé, ou pas encore vue
            }
            entry.2 = true;
            let to_me = pos - rp;
            let along = to_me.dot(dir);
            if along <= 0.0 || along > ROCKET_SPEED.get() * 0.9 {
                continue; // elle s'éloigne, ou elle est encore loin
            }
            let miss = (to_me - dir * along).length();
            if miss > BLAST_RADIUS.get() + 1.2 {
                continue;
            }
            let roll = bot_rand(&mut self.rng);
            if roll < p.dodge {
                // on braque à fond du côté opposé à la trajectoire
                let left = Vec2::new(me.car.fwd.y, -me.car.fwd.x);
                let side = if (to_me - dir * along).dot(left) >= 0.0 { 1.0 } else { -1.0 };
                self.dodge_side = side;
                self.dodge_time = 0.45;
                self.note = "esquive !";
            }
        }
    }

    /// Évite les voitures (sauf celle qu'on charge) et le camion (sauf quand
    /// on veut y monter) qui vont croiser notre route dans l'instant
    fn avoid(&mut self, me: &SelfView, world: &Perception, out: &mut VehicleControls) {
        let pos = me.car.pos2;
        let fwd = me.car.fwd;
        let left = Vec2::new(fwd.y, -fwd.x);
        let mut obstacles: Vec<(Vec2, Vec2, f32)> = Vec::new();
        for c in &world.cars {
            if c.entity == me.car.entity || Some(c.entity) == self.ram_target || c.immune {
                continue;
            }
            obstacles.push((c.pos2, c.vel2, 2.4));
        }
        // les mines (sous bouclier, on passe dessus sans risque)
        if me.health.shield <= 0.0 {
            for m in &world.mines {
                obstacles.push((*m, Vec2::ZERO, 1.5));
            }
        }
        // les objets du circuit : une file de ronds sur leur longueur
        for s in layout().solids.iter().filter(|s| s.blocks() && s.distance(pos) < 30.0) {
            let (f, r) = s.axes();
            let (axis, long, short) = if s.half.x > s.half.y { (f, s.half.x, s.half.y) } else { (r, s.half.y, s.half.x) };
            let n = ((long / short.max(0.6)).ceil() as i32).clamp(1, 12);
            for k in 0..n {
                let at = ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * (long - short).max(0.0);
                obstacles.push((s.center + axis * at, Vec2::ZERO, short + 1.1));
            }
        }
        let climbing = matches!(self.goal, Goal::Heal | Goal::Evict(_) | Goal::Score | Goal::Push);
        if let (Some(t), false) = (&world.truck, climbing) {
            let mut u = t.u_tip;
            while u <= t.u_end {
                let p = t.world(u, 0.0);
                obstacles.push((p, t.vel_at(p), t.half_width + 1.1));
                u += 2.0;
            }
        }
        let mut push = 0.0_f32;
        let mut brake = false;
        let mut side_speed: Option<bool> = None;
        // une voiture collée à notre flanc : on s'en écarte (sinon elle
        // risque de nous faire partir en tête-à-queue)
        for c in &world.cars {
            if c.entity == me.car.entity || Some(c.entity) == self.ram_target || c.immune || c.dead {
                continue;
            }
            let rp = c.pos2 - pos;
            let along = rp.dot(fwd);
            let lat = rp.dot(left);
            if along.abs() < 4.5 && lat.abs() < 3.3 {
                let away = if lat > 0.0 { -1.0 } else { 1.0 };
                push += away * (3.3 - lat.abs()) * 0.35;
                // côte à côte : on se décale aussi en vitesse (elle est un peu
                // devant : on la laisse filer ; un peu derrière : on accélère)
                side_speed = Some(along < -0.8);
            }
        }
        if let Some(go) = side_speed {
            if go {
                out.throttle = true;
                out.brake = false;
            } else if me.speed > 8.0 {
                out.throttle = false;
            }
        }
        for (c, v, radius) in obstacles {
            let rp = c - pos;
            if rp.length() > 40.0 {
                continue;
            }
            let rv = v - me.car.vel2;
            let vv = rv.length_squared();
            let t = if vv > 0.01 { (-rp.dot(rv) / vv).clamp(0.0, 1.4) } else { 0.0 };
            let closest = rp + rv * t;
            let miss = closest.length();
            if miss > radius + 1.0 || rp.dot(fwd) < -1.0 {
                continue;
            }
            // de quel côté passer : à l'opposé de l'obstacle
            let side = if closest.dot(left) > 0.0 { -1.0 } else { 1.0 };
            let urgency = (1.0 - t / 1.4) * (1.0 - miss / (radius + 1.0)).max(0.15);
            push += side * urgency * 1.6;
            if t < 0.45 && rp.dot(fwd) > 0.0 && miss < radius * 0.7 {
                brake = true;
            }
        }
        if push != 0.0 {
            out.steer = (out.steer + push).clamp(-1.0, 1.0);
        }
        if brake && me.speed > 6.0 {
            out.throttle = false;
            out.brake = true;
        }
    }

    fn unstick(&mut self, me: &SelfView, out: &mut VehicleControls, dt: f32) {
        if self.unstuck_time > 0.0 {
            self.unstuck_time -= dt;
            out.throttle = false;
            out.brake = true;
            out.steer = self.unstuck_steer;
            return;
        }
        let parked = me.car.on_bed || self.leaving;
        if out.throttle && me.speed.abs() < 1.2 && !parked {
            self.stuck_time += dt;
            if self.stuck_time > 1.6 {
                self.stuck_time = 0.0;
                // (avec un moteur plus doux que celui par défaut, il faut
                // reculer plus longtemps pour s'éloigner autant du mur)
                self.unstuck_time = 0.9 * (22.0 / ACCEL.get().max(1.0)).max(1.0).powf(0.7);
                self.unstuck_steer = if self.last_steer >= 0.0 { -1.0 } else { 1.0 };
                self.note = "coincé, je recule";
            }
        } else {
            // (contre un mur, la voiture tremble : elle n'est pas libre pour autant)
            self.stuck_time = if me.speed > 4.0 || parked { 0.0 } else { (self.stuck_time - dt).max(0.0) };
        }
    }
}

/// Voxel hors d'atteinte : il oublie aussi ceux d'autour (m), et pendant
/// combien de temps (s)
const SHUN_AROUND: f32 = 5.0;
const SHUN_TIME: f32 = 20.0;

/// Sur la piste d'origine (et non sur une route ajoutée) ?
fn on_main_road(p: Vec2) -> bool {
    let lay = layout();
    (lay.uv(p).1 - lay.mid_r).abs() < lay.half_w + 1.0
}

/// Distance à parcourir jusqu'à `to` : le long de la piste, ou à peu près si
/// l'un des deux est sur une route ajoutée
fn way_ahead(from: Vec2, to: Vec2) -> f32 {
    if layout().net().is_empty() || on_main_road(from) && on_main_road(to) { arc_ahead(from, to) } else { from.distance(to) * 1.4 }
}

/// Distance jusqu'à l'arrière du camion, le long de son trajet
fn way_to_truck(from: Vec2, tip: Vec2) -> f32 {
    let lay = layout();
    if lay.truck_path.is_none() {
        return arc_ahead(from, tip);
    }
    let ((a, off), (b, _)) = (lay.truck_uv(from), lay.truck_uv(tip));
    (b - a).rem_euclid(TAU) * lay.truck_r + off.abs()
}

/// Aucun mur entre ces deux points (toujours vrai sans route ajoutée : la
/// piste seule se juge à l'angle)
fn in_sight(from: Vec2, to: Vec2) -> bool {
    let lay = layout();
    let n = (from.distance(to) / 1.5).ceil().max(1.0);
    lay.net().is_empty() || (1..n as i32).all(|k| lay.edge_distance(from.lerp(to, k as f32 / n)) < -0.4)
}

/// L'entrée d'une place : dans son axe, derrière elle, encore sur la route
fn bay_gate(bay: Vec2, axis: Vec2) -> Vec2 {
    let lay = layout();
    let at = |g: f32| bay - axis * g;
    [14.0, 12.0, 10.0].into_iter().map(at).find(|p| lay.edge_distance(*p) < -1.5).unwrap_or(at(9.0))
}

/// La place de station libre la plus proche (milieu, et sens où se garer)
fn nearest_bay(pos: Vec2, bays: &[(Vec2, Vec2)]) -> Option<(Vec2, Vec2)> {
    let way = |b: &&(Vec2, Vec2)| {
        let gap = if on_main_road(pos) && on_main_road(b.0) { arc_signed(pos, b.0) } else { -100.0 };
        (if gap > -6.0 { gap.abs() } else { way_ahead(pos, b.0) } * 10.0) as i32
    };
    bays.iter().min_by_key(way).copied()
}

/// Ce que le compteur de tours compterait (rad) en suivant cette ligne
/// jusqu'en `end`. Une route qui coupe par le milieu du circuit peut ne pas
/// compter : on garde le pire de trois passages un peu décalés.
fn lap_gain(lay: &TrackLayout, line: &RoadLine, end: f32) -> f32 {
    let last = line.uv(lay.point(end, lay.mid_r)).0;
    let run = |off: f32| {
        let mut sum = 0.0;
        let mut prev = lay.uv(line.point(8.0, off)).0;
        for k in 9..=last.max(9.0) as i32 {
            let u = lay.uv(line.point(k as f32, off)).0;
            sum += wrap_pi(u - prev);
            prev = u;
        }
        sum
    };
    [-2.5, 0.0, 2.5].into_iter().map(run).fold(f32::MAX, f32::min)
}
