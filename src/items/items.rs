//! Objets (huile, roquettes, mines...) : apparition, utilisation, explosions.

use crate::shop::prizes::Blow;
use crate::*;

/// Les objets ramassables dans la zone verte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ItemKind {
    Booster,
    Oil,
    Rocket,
    Mine,
    Shield,
    Smoke,
    /// Boule à piques tirée derrière la voiture (`flail.rs`)
    Flail,
    /// La balle du mode Foot, ou le baril : présente seulement quand on la porte
    Ball,
}

/// Ordre de sélection des objets (molette, boutons de la manette)
pub(crate) const ITEM_ORDER: [ItemKind; 8] = [ItemKind::Booster, ItemKind::Oil, ItemKind::Rocket, ItemKind::Mine, ItemKind::Shield, ItemKind::Smoke, ItemKind::Flail, ItemKind::Ball];

/// Les sortes d'huile. L'objet est le même (`ItemKind::Oil`) : c'est la zone
/// verte qui tire la sorte au sort (`OilKind::draw`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub(crate) enum OilKind {
    /// Le goudron : on glisse
    #[default]
    Tar,
    /// Multicolore : on glisse, et la vue se brouille (`fx/glitch.rs`)
    Rainbow,
    /// Mauve : elle colle, on est freiné mais on ne glisse pas
    Glue,
}

impl OilKind {
    pub(crate) const ALL: [OilKind; 3] = [OilKind::Tar, OilKind::Rainbow, OilKind::Glue];

    pub(crate) fn from_number(n: u8) -> Self {
        Self::ALL.get(n as usize).copied().unwrap_or_default()
    }

    /// Sorte tirée d'un nombre de 0 à 1 : 3, 2 et 1 chances sur 6 d'office
    pub(crate) fn draw(roll: f32) -> Self {
        let odds = [&OIL_ODDS_TAR, &OIL_ODDS_RAINBOW, &OIL_ODDS_GLUE].map(|k| k.get().max(0.0));
        let mut left = roll * odds.iter().sum::<f32>();
        for (kind, chance) in Self::ALL.into_iter().zip(odds) {
            if left < chance {
                return kind;
            }
            left -= chance;
        }
        OilKind::Tar
    }

    pub(crate) fn slides(self) -> bool {
        self != OilKind::Glue
    }
}

/// Une mine posée : elle reste là jusqu'à ce qu'une roue touche son bouton
/// (ou que la partie soit relancée)
pub(crate) struct MineObj {
    pub(crate) id: u32,
    pub(crate) pos: Vec2,
    /// Numéro de la voiture qui l'a posée (élimination attribuée à elle)
    pub(crate) owner: u8,
}

/// Une explosion : roquette, ou mine déclenchée par une voiture
#[derive(Clone, Copy, Debug)]
pub(crate) struct Boom {
    pub(crate) pos: Vec2,
    /// Voiture à qui l'explosion est attribuée (tireur, poseur de la mine)
    pub(crate) owner: u8,
    /// Mine : la voiture qui l'a déclenchée (`None` : roquette)
    pub(crate) mine: Option<u8>,
    /// Numéro de la roquette ou de la mine
    pub(crate) id: u32,
}

pub(crate) struct OilSlick {
    pub(crate) id: u32,
    pub(crate) pos: Vec2,
    /// Vers où roulait la voiture : le ruban multicolore s'étire derrière
    pub(crate) dir: Vec2,
    pub(crate) kind: OilKind,
    pub(crate) spawned: Instant,
    /// Durée de vie (les flaques lâchées par le camion sèchent plus vite)
    pub(crate) life: Duration,
    /// Taille par rapport à `OIL_RADIUS` (1, sauf modificateurs de Survie 2)
    pub(crate) size: f32,
    /// Qui l'a lâchée, et ce qui a roulé dedans (chez l'hôte)
    pub(crate) owner: u8,
    pub(crate) wear: super::puddles::Wear,
}

/// La multicolore : un ruban en zigzag, fait de ronds (place à droite et en
/// arrière du début, rayon), à l'échelle de `OIL_RADIUS`
pub(crate) fn ribbon(id: u32, size: f32) -> [(Vec2, f32); 10] {
    let k = size / 1.8;
    let start = (id % 7) as f32;
    std::array::from_fn(|n| {
        let n = n as f32;
        (Vec2::new(((n * 0.9 + start).sin() - start.sin() * (1.0 - n / 3.0).max(0.0)) * 0.8, n * 0.66) * k, 0.62 * k)
    })
}

impl OilSlick {
    pub(crate) fn radius(&self) -> f32 {
        OIL_RADIUS.get() * self.size
    }

    /// Les ronds où l'on glisse (centre, rayon), la flaque étant en `at`,
    /// tournée vers `dir` (vue d'une voiture : voir `sphere`)
    pub(crate) fn spots(&self, (at, dir): (Vec2, Vec2)) -> Vec<(Vec2, f32)> {
        let size = self.radius();
        if self.kind != OilKind::Rainbow {
            return vec![(at, size)];
        }
        let right = Vec2::new(-dir.y, dir.x);
        ribbon(self.id, size).iter().map(|(p, r)| (at + right * p.x - dir * p.y, *r)).collect()
    }
}

pub(crate) struct RocketObj {
    pub(crate) id: u32,
    pub(crate) pos: Vec2,
    pub(crate) dir: Vec2,
    pub(crate) spawned: Instant,
    /// Modèle de roquette (celui de la voiture qui l'a tirée, voir
    /// `rocket_style_for_model`)
    pub(crate) style: u8,
    /// Numéro de la voiture qui l'a tirée (`KILLER_NONE` : roquette de test)
    pub(crate) owner: u8,
    /// 1 simple, 2 double (deux roquettes), 3 chercheuse (`tiers.rs`)
    pub(crate) tier: u8,
    /// Chercheuse, chez l'hôte : la voiture visée, et celle dont la fumée
    /// l'a brouillée
    pub(crate) target: Option<u8>,
    pub(crate) blind: Option<u8>,
}

/// Crée une flaque d'huile (subtype 1), une roquette (subtype 2) ou une mine
/// (subtype 3), lance la balle (subtype 4 : `dir` est son élan) ou la fait
/// perdre (subtype 5 : attaque au boost subie). Appelée
/// par l'hôte, que la demande vienne du réseau ou de son propre joueur.
/// `style` : roquette (modèle et tier, `pack_rocket`), ou sorte d'huile (`OilKind`).
pub(crate) fn spawn_item(net: &mut Net, subtype: u8, pos: Vec2, dir: Vec2, style: u8, owner: u8) {
    let id = net.next_item_id;
    net.next_item_id = net.next_item_id.wrapping_add(1);
    match subtype {
        1 => net.oil.push(OilSlick { id, pos, dir: dir.try_normalize().unwrap_or(Vec2::NEG_Y), kind: OilKind::from_number(style), spawned: Instant::now(), life: OIL_LIFETIME.get().mul_f32(1.0 + perk(owner, Stat::OilLife)), size: 1.0 + perk(owner, Stat::OilSize), owner, wear: default() }),
        2 => {
            let (style, tier) = unpack_rocket(style);
            for (k, pos) in muzzles(pos, dir, tier).into_iter().enumerate() {
                net.rockets.push(RocketObj { id: id.wrapping_add(k as u32), pos, dir: dir.normalize_or_zero(), spawned: Instant::now(), style, owner, tier, target: None, blind: None });
                net.next_item_id = id.wrapping_add(k as u32 + 1);
            }
        }
        3 => net.mines.push(MineObj { id, pos, owner }),
        4 => net.throws.push((owner, pos, dir.clamp_length_max(120.0))),
        5 => net.knocks.push(owner),
        _ => {}
    }
}

/// Demande l'utilisation d'un objet qui crée un objet dans le monde (huile ou
/// roquette) : envoyée à l'hôte si on est client, ou traitée directement si
/// on est l'hôte soi-même.
pub(crate) fn request_item_use(net: &mut Net, subtype: u8, pos: Vec2, dir: Vec2, style: u8, owner: u8) {
    // (planète : la voiture a pu être calculée dans son propre repère)
    let (settled, yaw) = crate::sphere::settle(pos);
    let (pos, dir) = (settled, crate::sphere::turned(dir, yaw));
    match net.role {
        Role::Host => spawn_item(net, subtype, pos, dir, style, owner),
        Role::Client(server) => {
            let (pos, dir) = crate::sphere::to_wire_dir(pos, dir);
            let mut msg = vec![TAG_USE_ITEM, subtype];
            msg.extend_from_slice(&pos.x.to_le_bytes());
            msg.extend_from_slice(&pos.y.to_le_bytes());
            msg.extend_from_slice(&dir.x.to_le_bytes());
            msg.extend_from_slice(&dir.y.to_le_bytes());
            msg.push(style);
            net.send(&msg, server);
        }
    }
}

/// Hôte uniquement : une roquette explose en `pos`. On la traite localement
/// et on prévient tous les clients, qui feront de même chez eux.
pub(crate) fn host_explode(net: &mut Net, pos: Vec2, owner: u8, id: u32) {
    host_boom(net, Boom { pos, owner, mine: None, id });
}

/// Hôte uniquement : une explosion (roquette ou mine), traitée ici et chez
/// tous les clients
pub(crate) fn host_boom(net: &mut Net, boom: Boom) {
    net.booms.push(boom);
    let mut msg = vec![TAG_BOOM];
    let pos = crate::sphere::to_wire(boom.pos).0;
    msg.extend_from_slice(&pos.x.to_le_bytes());
    msg.extend_from_slice(&pos.y.to_le_bytes());
    msg.push(boom.owner);
    // (mine : 1 puis la voiture qui l'a déclenchée)
    match boom.mine {
        Some(victim) => msg.extend_from_slice(&[1, victim]),
        None => msg.extend_from_slice(&[0, KILLER_NONE]),
    }
    msg.extend_from_slice(&boom.id.to_le_bytes());
    for addr in net.peers.keys() {
        net.send(&msg, *addr);
    }
}

/// Hôte uniquement : fait avancer les roquettes et supprime les objets expirés
/// ou sortis de la piste.
/// L'hôte décide seul des explosions : une roquette explose au contact d'un
/// mur, du camion ou de n'importe quelle voiture (sauf une voiture
/// invulnérable, que les roquettes traversent).
pub(crate) fn host_simulate_items(
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut net: ResMut<Net>,
    ground: Res<Ground>,
    driven: Query<(&Transform, &Health, &DrivenCar, &ActiveEffects)>,
    game: Res<TeamGame>,
    mut cover: Local<super::tiers::Cover>,
) {
    let net = &mut *net;
    if !matches!(net.role, Role::Host) {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    // (jeu en pause : les objets ne vieillissent pas)
    let (late, early) = (real.delta().saturating_sub(time.delta()), time.delta().saturating_sub(real.delta()));
    let births = net.rockets.iter_mut().map(|r| &mut r.spawned).chain(net.oil.iter_mut().map(|o| &mut o.spawned));
    births.for_each(|t| *t = (*t + late).checked_sub(early).unwrap_or(*t));
    cover.pass(dt);
    // Voitures pouvant être touchées : celles simulées ici (le joueur, les
    // PNJ) + celles des clients (garée à la boutique, on passe à travers)
    let mut cars: Vec<Prey> = driven
        .iter()
        .filter(|(_, h, d, _)| h.immune <= 0.0 && !d.out && d.placed_as.is_some() && !parked(d.slot))
        .map(|(t, _, d, e)| Prey { slot: d.slot, pos: t.translation.xz(), hidden: cover.hides(d.slot, e.smoke_time > 0.0) })
        .collect();
    for (slot, (s, _)) in &net.remote {
        if ![STATUS_IMMUNE, STATUS_OUT].contains(&status_base(s[7])) && !state_parked(s) {
            cars.push(Prey { slot: *slot, pos: state_place(s).translation.xz(), hidden: cover.hides(*slot, state_smoking(s)) });
        }
    }
    for r in net.rockets.iter_mut() {
        if r.tier == 3 {
            seek(r, &cars, &game, dt);
        }
        let speed = if r.tier == 3 { HOMING_SPEED.get() } else { ROCKET_SPEED.get() };
        let yaw = crate::sphere::walk(&mut r.pos, r.dir * speed * dt);
        r.dir = crate::sphere::turned(r.dir, yaw);
    }
    let now = Instant::now();
    let mut booms: Vec<(Vec2, u8, u32)> = Vec::new();
    let lay = layout();
    net.rockets.retain(|r| {
        let hit_wall = lay.wall_clamp(r.pos, 0.2).is_some();
        // (la chercheuse ne se retourne jamais contre qui l'a tirée)
        let hit_car = cars.iter().any(|c| (r.tier != 3 || c.slot != r.owner) && crate::sphere::gap(r.pos, c.pos) < ROCKET_RADIUS.get());
        // (camion : toute son emprise ; décor fixe comme la station : ses
        // blocs à hauteur de roquette)
        let hit_truck = ground.obstacles.iter().any(|o| {
            if o.carrier {
                o.top_at(r.pos.x, r.pos.y).is_some()
            } else {
                o.solid_at(r.pos.x, r.pos.y, ground.terrain.height(r.pos.x, r.pos.y) + 0.8)
            }
        });
        if hit_wall || hit_car || hit_truck {
            booms.push((r.pos, r.owner, r.id));
            false
        } else {
            now.duration_since(r.spawned) < if r.tier == 3 { HOMING_LIFE.get() } else { ROCKET_LIFETIME.get() }
        }
    });
    for b in booms {
        host_explode(net, b.0, b.1, b.2);
    }
    net.oil.retain(|o| now.duration_since(o.spawned) < o.life);
}

/// Option de test : toutes les `TEST_ROCKET_INTERVAL` secondes, l'hôte tire
/// une roquette en travers du sommet de la bosse, du bord extérieur (à
/// gauche dans le sens de la course) vers le bord intérieur
pub(crate) fn test_rocket_launcher(
    time: Res<Time>,
    settings: Res<Settings>,
    mut net: ResMut<Net>,
    mut timer: Local<f32>,
    mut shot: Local<u8>,
) {
    if !(settings.test_rockets && testing()) || !matches!(net.role, Role::Host) {
        // la première roquette part une seconde après avoir coché l'option
        *timer = TEST_ROCKET_INTERVAL.get() - 1.0;
        return;
    }
    *timer += time.delta_secs();
    if *timer < TEST_ROCKET_INTERVAL.get() {
        return;
    }
    *timer = 0.0;
    // Angle de la brique rouge la plus haute de la bosse (briques rouges aux
    // numéros pairs) : la roquette va de celle du mur extérieur à celle du
    // mur intérieur, à `ROCKET_HOVER` au-dessus de la piste
    let lay = layout();
    let a = lay
        .bumps
        .iter()
        .filter(|b| b.height > 0.0)
        .max_by(|x, y| x.height.total_cmp(&y.height))
        .map_or(lay.start_u + FRAC_PI_2, |b| b.u);
    let (_, _, across, _) = lay.frame(a);
    // les trois modèles de roquettes chacun leur tour
    *shot = (*shot + 1) % ROCKET_STYLES as u8;
    spawn_item(&mut net, 2, lay.point(a, lay.outer_r() - 0.6), -across, *shot, KILLER_NONE);
}

/// Traite les explosions (chez l'hôte comme chez les clients) : cratère dans
/// la boue, boule de feu, fumée, et dégâts aux voitures simulées ici (le
/// joueur, les PNJ) qui sont dans le souffle.
pub(crate) fn apply_booms(
    mut commands: Commands,
    mut net: ResMut<Net>,
    mut ground: ResMut<Ground>,
    fx: Res<FxAssets>,
    mut q: Query<(Entity, &Transform, &DrivenCar, &mut VehicleBody, &mut Health, &mut Lives, &mut ActiveEffects)>,
    mut bag: Query<(Entity, &Transform, &mut LooseVoxel), (With<Trailing>, Without<DrivenCar>)>,
    mut rocket_hits: EventWriter<RocketHit>,
    mut recent: ResMut<RecentBooms>,
    mut explosions: EventWriter<BoomSound>,
    mut seed: Local<u32>,
    mut smoke: SmokeMaker,
) {
    if net.booms.is_empty() {
        return;
    }
    let booms: Vec<Boom> = net.booms.drain(..).collect();
    for boom in booms {
        let (b, owner) = (boom.pos, boom.owner);
        // (pour faire voler en éclats la roquette qui a explosé là)
        recent.0.push((b, 0.0));
        ground.terrain.crater(b.x, b.y);
        let h = ground_height_at(&ground, b.x, b.y);
        // (une mine : explosion moins puissante qu'une roquette)
        let power = if boom.mine.is_some() { MINE_BLAST_POWER.get() } else { 1.0 };
        explosions.send(BoomSound(Vec3::new(b.x, h + 0.5, b.y), power));
        let volumes = smoke.graphics.smoke == SmokeSystem::Volumes;
        if smoke.graphics.smoke != SmokeSystem::Boules {
            // le feu est une image (une des quatre) ; sa fumée, un vrai nuage
            let ground = Vec3::new(b.x, h, b.y);
            *seed ^= b.x.to_bits() ^ b.y.to_bits().rotate_left(16);
            spawn_boom_volute(&mut commands, ground, power, &mut seed, volumes);
            if volumes {
                commands.spawn(BoomCloud { ground, power, age: 0.0, done: 0 });
            }
        } else {
            commands.spawn((
                Mesh3d(fx.boom_mesh.clone()),
                MeshMaterial3d(fx.boom_mat.clone()),
                Transform::from_xyz(b.x, h + 0.6 * power, b.y),
                Explosion { age: 0.0, size: power },
            ));
            for k in 0..8 {
                let ang = k as f32 * TAU / 8.0;
                let drift = Vec3::new(ang.cos() * 1.5, 2.5, ang.sin() * 1.5) * power;
                smoke.puff(SmokeKind::Boom, Vec3::new(b.x, h + 0.5, b.y), drift, power);
            }
        }
        for (entity, tf, car, mut body, mut health, mut lives, mut effects) in &mut q {
            let me = Vec2::new(tf.translation.x, tf.translation.z);
            // (planète : l'explosion, vue de la voiture)
            let from = crate::sphere::around_far(me).see(b);
            // roquette : dégâts du mode dans le souffle ; mine : grosse perte
            // pour celle qui l'a déclenchée, moindre pour celles autour
            // (plus fortes avec les modificateurs de qui les a tirées : Survie 2)
            let more = |v: f32, stat: Stat| v * (1.0 + perk(owner, stat));
            let (radius, damage) = match boom.mine {
                None => (more(BLAST_RADIUS.get(), Stat::RocketBlast), more(active_mode().tuning.rocket_damage as f32, Stat::RocketDamage)),
                Some(v) if v == car.slot => (f32::INFINITY, more(MINE_TRIGGER_DAMAGE.get() as f32, Stat::MineDamage)),
                Some(_) => (more(MINE_BLAST_RADIUS.get(), Stat::MineBlast), more(MINE_BLAST_DAMAGE.get() as f32, Stat::MineDamage)),
            };
            let damage = damage.round() as i32;
            if me.distance(from) < radius && health.can_take_damage() {
                health.hit_with(owner, if boom.mine.is_some() { Blow::Mine } else { Blow::Rocket }, Some(boom.id));
                #[cfg(feature = "banc")]
                crate::banc::equilibre::cause(if owner == car.slot { "soi" } else if boom.mine.is_some() { "mine" } else { "roquette" });
                if health.damage(damage) {
                    knock_out(&mut lives, &mut effects);
                }
                // bosse et voxels arrachés (un par PV perdu) du côté de l'explosion
                rocket_hits.send(RocketHit { entity, blast: Vec3::new(b.x, h + ROCKET_HOVER.get(), b.y) });
                effects.stun = Some(Timer::from_seconds(STUN_DURATION.get(), TimerMode::Once));
                // Le souffle soulève la voiture et la fait basculer : de quoi
                // partir en tonneau si l'explosion est sur le côté
                let away = (me - from).normalize_or_zero();
                body.vel = body.vel * 0.3 + Vec3::new(away.x * 6.0, 10.0, away.y * 6.0) * power;
                body.ang_vel += Vec3::new(away.y, 0.0, -away.x) * 4.0 * power;
                // Touchée de plein fouet : son sac de voxels éclate et se
                // disperse dans l'explosion (on pourra les ramasser à nouveau)
                let blast = Vec3::new(b.x, h, b.y);
                for (e, vtf, mut lv) in &mut bag {
                    if lv.owner != entity {
                        continue;
                    }
                    let out = (vtf.translation - blast).normalize_or_zero();
                    let side = Vec3::new(rand01(&mut seed) - 0.5, 0.0, rand01(&mut seed) - 0.5);
                    let vel = (Vec3::new(out.x, 0.0, out.z) + side).normalize_or_zero() * (6.0 + rand01(&mut seed) * 8.0)
                        + Vec3::Y * (6.0 + rand01(&mut seed) * 6.0);
                    lv.pickable_in = BAG_SCATTER_PICKUP_DELAY.get();
                    commands.entity(e).remove::<Trailing>().insert(Debris {
                        vel,
                        ang_vel: Vec3::new(rand01(&mut seed) - 0.5, rand01(&mut seed) - 0.5, rand01(&mut seed) - 0.5) * 16.0,
                        age: 0.0,
                        half_h: VOXEL_SIZE * 0.5,
                        resting: false,
                    });
                }
            }
        }
    }
}

/// Flaque d'huile lâchée par le camion (événement), qui sèche plus vite
/// (hôte seulement : la liste des flaques est envoyée aux autres)
pub(crate) fn spawn_oil_lasting(net: &mut Net, pos: Vec2, life: Duration) {
    let id = net.next_item_id;
    net.next_item_id = net.next_item_id.wrapping_add(1);
    net.oil.push(OilSlick { id, pos, dir: Vec2::NEG_Y, kind: OilKind::Tar, spawned: Instant::now(), life, size: 1.0, owner: KILLER_TRUCK, wear: default() });
}

/// Chaque machine surveille ses propres voitures (le joueur, et les PNJ chez
/// l'hôte) : une roue sur le bouton rouge d'une mine la déclenche. L'hôte
/// décide (la mine peut avoir été déclenchée par quelqu'un d'autre juste
/// avant) ; un client le lui signale.
pub(crate) fn detect_mine_triggers(
    mut net: ResMut<Net>,
    ground: Res<Ground>,
    cars: Query<(&Transform, &DrivenCar, &CarModel, &Health)>,
    mut asked: Local<Vec<(u32, Instant)>>,
) {
    if net.mines.is_empty() {
        return;
    }
    asked.retain(|(_, t)| t.elapsed() < Duration::from_secs(1));
    let reach = MINE_TRIGGER_RADIUS.get();
    let mut hits: Vec<(u32, u8)> = Vec::new();
    for (tf, car, model, health) in &cars {
        // (voiture invulnérable ou en panne : elle passe sans rien déclencher)
        if car.out || car.placed_as.is_none() || health.dead || !health.can_take_damage() {
            continue;
        }
        let dims = car_dims(model.0);
        for m in net.mines.iter() {
            if hits.iter().any(|(id, _)| *id == m.id) || asked.iter().any(|(id, _)| *id == m.id) {
                continue;
            }
            let at = crate::sphere::around_far(tf.translation.xz()).see(m.pos);
            if tf.translation.xz().distance(at) > 4.0 {
                continue;
            }
            let ground_y = ground.fixed_height(m.pos.x, m.pos.y);
            let on_button = dims.wheels.iter().any(|&(wx, wz)| {
                // bas de la roue (le repère de la voiture est au ras du sol)
                let p = tf.transform_point(Vec3::new(wx, 0.0, wz));
                p.xz().distance(at) < reach * (1.0 + perk(m.owner, Stat::MineReach)) && p.y - ground_y < 0.35
            });
            if on_button {
                hits.push((m.id, car.slot));
            }
        }
    }
    // Le camion qui roule dessus la déclenche aussi (l'hôte en décide)
    if matches!(net.role, Role::Host) {
        for m in net.mines.iter() {
            if !hits.iter().any(|(id, _)| *id == m.id) && ground.obstacles.iter().any(|o| o.carrier && o.covers(m.pos.x, m.pos.y)) {
                info!("mine {} déclenchée par le camion", m.id);
                hits.push((m.id, KILLER_NONE));
            }
        }
    }
    for (id, victim) in hits {
        match net.role {
            Role::Host => host_trigger_mine(&mut net, id, victim),
            Role::Client(server) => {
                let mut msg = vec![TAG_MINE];
                msg.extend_from_slice(&id.to_le_bytes());
                msg.push(victim);
                net.send(&msg, server);
                asked.push((id, Instant::now()));
            }
        }
    }
}

/// Hôte : la mine `id` est déclenchée par la voiture `victim` (si elle est
/// encore là) : elle disparaît et explose
pub(crate) fn host_trigger_mine(net: &mut Net, id: u32, victim: u8) {
    let Some(i) = net.mines.iter().position(|m| m.id == id) else { return };
    let m = net.mines.swap_remove(i);
    host_boom(net, Boom { pos: m.pos, owner: m.owner, mine: Some(victim), id: m.id });
}

/// Donne à chaque nouvelle voiture sa graine de tirage (vrai hasard, sauf
/// graine imposée par le banc d'essai)
pub(crate) fn seed_draws(setup: Res<MatchSetup>, mut cars: Query<(&DrivenCar, &mut Inventory), Added<Inventory>>) {
    for (car, mut inv) in &mut cars {
        let seed = setup.seed.unwrap_or_else(crate::ai::seed_from_clock);
        inv.draws = seed.wrapping_add(car.slot as u32 + 1).wrapping_mul(2_654_435_761);
    }
}

#[cfg(test)]
mod oil_tests {
    use super::*;

    /// 3, 2 et 1 chances sur 6
    #[test]
    fn oil_odds() {
        let mut n = HashMap::new();
        let mut seed = 77;
        for _ in 0..60_000 {
            *n.entry(OilKind::draw(rand01(&mut seed))).or_insert(0) += 1;
        }
        for (kind, sixths) in [(OilKind::Tar, 3.0), (OilKind::Rainbow, 2.0), (OilKind::Glue, 1.0)] {
            let part = n[&kind] as f32 / 10_000.0;
            assert!((part - sixths).abs() < 0.08, "{kind:?} : {part} sixièmes");
        }
    }
}
