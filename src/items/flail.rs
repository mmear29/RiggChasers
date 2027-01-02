//! Objet « fléau » : une boule de métal à piques, tirée au bout d'une chaîne
//! derrière la voiture. Elle cogne ceux qui suivent. Le joueur peut la
//! lâcher : elle part avec son élan, cogne encore, puis s'arrête et disparaît.
//!
//! Le PC qui fait rouler la voiture calcule sa boule et l'envoie 30 fois par
//! seconde (l'hôte fait suivre). Les dégâts sont décidés par le PC qui fait
//! rouler la voiture touchée. La boule ne tire jamais sur la voiture : la
//! conduite est la même avec ou sans elle ; son poids ne compte que dans les
//! chocs.

use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::truck::events::crate_contact;
use crate::*;

/// Ce que la voiture demande (`ActiveEffects::flail`)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Tow {
    #[default]
    None,
    /// L'objet vient d'être utilisé
    Launch,
    /// La boule est au bout de la chaîne
    On,
    /// Le joueur veut la lâcher
    Release,
}

/// Sans nouvelles d'une boule depuis ce temps (s) : elle n'existe plus
const LOST: f32 = 0.4;

/// Nouvelles d'une boule, telles qu'elles voyagent : voiture, numéro,
/// attachée ou non, place et vitesse
pub(crate) type FlailNews = (u8, u8, bool, Vec3, Vec3);
pub(crate) const FLAIL_BYTES: usize = 27;

pub(crate) fn write_flail(n: &FlailNews, out: &mut Vec<u8>) {
    out.extend_from_slice(&[n.0, n.1, n.2 as u8]);
    for v in n.3.to_array().into_iter().chain(n.4.to_array()) {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Lit les nouvelles d'un message (les nombres absurdes sont écartés)
pub(crate) fn read_flails(body: &[u8]) -> Vec<FlailNews> {
    let f = |b: &[u8], i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let v = |b: &[u8], i: usize| Vec3::new(f(b, i), f(b, i + 4), f(b, i + 8));
    let good = |v: Vec3| v.is_finite() && v.abs().max_element() < 1.0e5;
    body.chunks_exact(FLAIL_BYTES).take(32).map(|b| (b[0], b[1], b[2] != 0, v(b, 3), v(b, 15))).filter(|n| good(n.3) && good(n.4)).collect()
}

pub(crate) struct Flail {
    owner: u8,
    id: u8,
    /// Calculée ici (sinon : reçue par le réseau)
    mine: bool,
    towed: bool,
    pos: Vec3,
    vel: Vec3,
    rot: Quat,
    /// Temps depuis la sortie, depuis qu'elle est lâchée, depuis qu'elle ne
    /// bouge plus, et depuis qu'elle disparaît (s)
    age: f32,
    free: f32,
    still: f32,
    fade: Option<f32>,
    /// Réseau : temps sans nouvelles
    silent: f32,
    on_ground: bool,
    groove: Option<Vec2>,
    /// Délai avant de pouvoir recogner la même voiture
    cooldown: HashMap<Entity, f32>,
    ball: Entity,
    links: Vec<Entity>,
}

impl Flail {
    #[cfg(feature = "banc")]
    pub(crate) fn place(&self) -> Vec3 {
        self.pos
    }
    /// Planète : reportée dans un autre repère (`to` rend un point et la
    /// rotation à cet endroit)
    pub(crate) fn carry(&mut self, to: impl Fn(Vec3) -> (Vec3, f32)) {
        let (p, yaw) = to(self.pos);
        let q = Quat::from_rotation_y(yaw);
        (self.pos, self.vel, self.rot) = (p, q * self.vel, (q * self.rot).normalize());
        self.groove = self.groove.map(|g| to(Vec3::new(g.x, 0.0, g.y)).0.xz());
    }
}

#[derive(Resource, Default)]
pub(crate) struct Flails {
    pub(crate) list: Vec<Flail>,
    epoch: u32,
    next: u8,
    /// Coups portés (pour le banc d'essai)
    pub(crate) hits: u32,
}

#[derive(Resource)]
pub(crate) struct FlailAssets {
    hit: Handle<AudioSource>,
    thud: Handle<AudioSource>,
    roll: Handle<AudioSource>,
    release: Handle<AudioSource>,
    steel: Handle<StandardMaterial>,
    ball: Handle<Mesh>,
    link: Handle<Mesh>,
    size: f32,
}

/// Voxels du centre au bord de la boule (sans les piques)
const HALF: i32 = 5;
const SPIKE: i32 = 3;

fn ball_mesh(size: f32) -> Mesh {
    let c = |r, g, b| Color::srgb_u8(r, g, b).to_linear().to_f32_array_no_alpha();
    let (steel, dark, tip) = (c(112, 120, 134), c(62, 68, 80), c(214, 222, 232));
    let mut cells = VoxelShape::new();
    for x in -HALF..=HALF {
        for y in -HALF..=HALF {
            for z in -HALF..=HALF {
                let d = Vec3::new(x as f32, y as f32, z as f32).length();
                if d <= HALF as f32 + 0.3 {
                    // une ceinture plus sombre, comme deux moitiés soudées
                    cells.insert(IVec3::new(x, y, z), if y == 0 || (x + y * 3 + z * 5).rem_euclid(11) == 0 { dark } else { steel });
                }
            }
        }
    }
    // les piques : six sur les axes, huit dans les coins
    for a in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
        for k in 1..=SPIKE {
            cells.insert(a * (HALF + k), if k == SPIKE { tip } else { steel });
            if k == 1 {
                for b in [a.yzx(), a.zxy(), -a.yzx(), -a.zxy()] {
                    cells.insert(a * (HALF + 1) + b, dark);
                }
            }
        }
    }
    for s in 0..8 {
        let a = IVec3::new((s & 1) * 2 - 1, (s >> 1 & 1) * 2 - 1, (s >> 2 & 1) * 2 - 1);
        // (chaque case touche la suivante par une face : rien ne flotte)
        for k in 3..=5 {
            cells.insert(a * k, if k == 5 { tip } else { steel });
            if k < 5 {
                for b in [IVec3::X, IVec3::Y, IVec3::Z] {
                    cells.insert(a * k + a * b, steel);
                    cells.insert(a * (k + 1) - a * b, steel);
                }
            }
        }
    }
    voxels_mesh(&cells, size / (2 * HALF + 1) as f32)
}

/// Un maillon : un anneau allongé, plus long que large
fn link_mesh() -> Mesh {
    let c = Color::srgb_u8(92, 98, 110).to_linear().to_f32_array_no_alpha();
    let mut cells = VoxelShape::new();
    // (coins coupés : un anneau, avec un vrai trou au milieu)
    for x in -2..=2_i32 {
        for y in -4..=4_i32 {
            let (side, end) = (x.abs() == 2, y.abs() == 4);
            if side != end {
                cells.insert(IVec3::new(x, y, 0), c);
            }
        }
    }
    voxels_mesh(&cells, LINK / 9.0)
}
/// Longueur d'un maillon (m)
const LINK: f32 = 0.4;

pub(crate) fn load_flail(mut commands: Commands, assets: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let sound = |f: &str| assets.load(asset_path(f));
    let size = FLAIL_SIZE.get();
    commands.insert_resource(FlailAssets {
        hit: sound("sounds/fleau_choc.ogg"),
        thud: sound("sounds/fleau_sol.ogg"),
        roll: sound("sounds/fleau_roule.ogg"),
        release: sound("sounds/fleau_lache.ogg"),
        steel: materials.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.65, perceptual_roughness: 0.42, ..default() }),
        ball: meshes.add(ball_mesh(size)),
        link: meshes.add(link_mesh()),
        size,
    });
}

/// Où la chaîne s'accroche : au milieu du pare-chocs arrière
fn hook(car: &Transform, model: u8) -> Vec3 {
    let (_, bottom, _, _, rear) = car_dims(model).body;
    car.transform_point(Vec3::new(0.0, bottom + 0.2, rear))
}

fn spawn_flail(commands: &mut Commands, art: &FlailAssets, news: FlailNews, mine: bool) -> Flail {
    let ball = commands
        .spawn((Mesh3d(art.ball.clone()), MeshMaterial3d(art.steel.clone()), Transform::from_translation(news.3)))
        .with_children(|p| {
            p.spawn((
                AudioPlayer::new(art.roll.clone()),
                PlaybackSettings::LOOP.with_volume(bevy::audio::Volume::new(0.0)),
                LoopVoice { base: 0.0 },
                FlailVoice,
            ));
        })
        .id();
    let count = (FLAIL_CHAIN.get() / (LINK * 0.8)).ceil().clamp(2.0, 60.0) as usize;
    let links = (0..count).map(|_| commands.spawn((Mesh3d(art.link.clone()), MeshMaterial3d(art.steel.clone()), Transform::from_translation(news.3))).id()).collect();
    Flail {
        owner: news.0,
        id: news.1,
        mine,
        towed: news.2,
        pos: news.3,
        vel: news.4,
        rot: Quat::IDENTITY,
        age: 0.0,
        free: 0.0,
        still: 0.0,
        fade: None,
        silent: 0.0,
        on_ground: false,
        groove: None,
        cooldown: HashMap::default(),
        ball,
        links,
    }
}

/// Le grondement de la boule qui roule
#[derive(Component)]
pub(crate) struct FlailVoice;

fn sparks(commands: &mut Commands, fx: &FxAssets, seed: &mut u32, at: Vec3, count: u32, power: f32) {
    for _ in 0..count {
        let turn = rand01(seed) * TAU;
        let dir = Vec3::new(turn.cos(), 0.3 + rand01(seed) * 0.9, turn.sin()).normalize();
        commands.spawn((
            Mesh3d(fx.spark_mesh.clone()),
            MeshMaterial3d(fx.spark_mat.clone()),
            Transform::from_translation(at),
            Spark { age: 0.0, life: 0.25 + rand01(seed) * 0.4, vel: dir * (3.0 + rand01(seed) * 5.0) * power },
        ));
    }
}

type Mover = (Without<DrivenCar>, Without<RemoteCar>);

/// Sortie, physique, chocs, réseau et affichage des boules
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn run_flails(
    time: Res<Time>,
    mut commands: Commands,
    (mut flails, mut art, fx): (ResMut<Flails>, ResMut<FlailAssets>, Res<FxAssets>),
    (setup, settings, listener, active): (Res<MatchSetup>, Res<Settings>, Res<Listener>, Res<TeamGame>),
    mut net: ResMut<Net>,
    mut ground: ResMut<Ground>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cars: Query<(Entity, &mut Transform, &mut VehicleBody, &CarModel, &mut Health, &mut Lives, &mut ActiveEffects, &mut CarAudioState, &DrivenCar)>,
    remotes: Query<(&Transform, &RemoteMotion, &RemoteCar), Without<DrivenCar>>,
    mut things: Query<(&mut Transform, &mut Visibility), Mover>,
    mut voices: Query<(&Parent, &mut LoopVoice), With<FlailVoice>>,
    mut impacts: EventWriter<VehicleImpact>,
    mut seed: Local<u32>,
) {
    let flails = &mut *flails;
    let net = &mut *net;
    let dt = time.delta_secs().min(0.05);
    if flails.epoch != setup.epoch {
        // nouvelle manche : plus aucune boule
        flails.epoch = setup.epoch;
        for f in flails.list.drain(..) {
            clear(&mut commands, &f);
        }
        net.flails.clear();
    }
    if art.size != FLAIL_SIZE.get() {
        art.size = FLAIL_SIZE.get();
        art.ball = meshes.add(ball_mesh(art.size));
        for f in &flails.list {
            commands.entity(f.ball).insert(Mesh3d(art.ball.clone()));
        }
    }
    let r = FLAIL_SIZE.get() * 0.5;

    // ── Les voitures d'ici : sortir la boule, la lâcher ──
    for (_, tf, body, model, health, _, mut fx_state, _, car) in &mut cars {
        let towed = flails.list.iter_mut().find(|f| f.mine && f.owner == car.slot && f.towed);
        let gone = car.out || health.dead;
        match fx_state.flail {
            Tow::Launch if !gone => {
                fx_state.flail = Tow::On;
                if towed.is_some() {
                    continue;
                }
                let h = hook(&tf, model.0);
                let back = -body.forward();
                let mut at = h + back * (r + 0.35);
                if let Some((p, _)) = layout().wall_clamp(at.xz(), r + 0.05) {
                    (at.x, at.z) = (p.x, p.y);
                }
                at.y = at.y.max(ground_support_at_y(&ground, at.x, at.z, at.y).0 + r);
                flails.next = flails.next.wrapping_add(1);
                let f = spawn_flail(&mut commands, &art, (car.slot, flails.next, true, at, body.vel), true);
                flails.list.push(f);
            }
            state => {
                let Some(f) = towed else {
                    if state != Tow::None {
                        fx_state.flail = Tow::None;
                    }
                    continue;
                };
                let long = FLAIL_TOW_TIME.get() > 0.0 && f.age > FLAIL_TOW_TIME.get() * (1.0 + perk(car.slot, Stat::FlailTime));
                let asked = state == Tow::Release && f.age >= FLAIL_HOLD.get();
                // (remise en piste ou hors service : la boule reste où elle est)
                if asked || long || gone || state == Tow::None {
                    f.towed = false;
                    fx_state.flail = Tow::None;
                    let g = FLAIL_VOLUME.get() * settings.sfx_gain() * listener.gain_at(f.pos);
                    play_at(&mut commands, &art.release, 0.8 * g, 1.0);
                    sparks(&mut commands, &fx, &mut seed, hook(&tf, model.0), 10, 0.7);
                } else {
                    fx_state.flail = Tow::On;
                }
            }
        }
    }

    // ── Celles des autres joueurs ──
    for news in std::mem::take(&mut net.flails) {
        match flails.list.iter_mut().find(|f| f.owner == news.0 && f.id == news.1) {
            Some(f) if !f.mine => {
                if f.towed && !news.2 {
                    let g = FLAIL_VOLUME.get() * settings.sfx_gain() * listener.gain_at(f.pos);
                    play_at(&mut commands, &art.release, 0.8 * g, 1.0);
                }
                f.towed = news.2;
                f.silent = 0.0;
                f.vel = news.4;
                f.pos = if f.pos.distance(news.3) > 6.0 { news.3 } else { f.pos.lerp(news.3, 0.5) };
            }
            Some(_) => {}
            None if active.epoch == Some(setup.epoch) => flails.list.push(spawn_flail(&mut commands, &art, news, false)),
            None => {}
        }
    }

    // Les crochets : où est chaque voiture, simulée ici ou non
    let mut hooks: HashMap<u8, (Transform, u8)> = cars.iter().map(|c| (c.8.slot, (*c.1, c.3 .0))).collect();
    hooks.extend(remotes.iter().map(|(tf, _, c)| (c.index, (*tf, c.model))));

    let Flails { list, hits, .. } = flails;
    for f in list.iter_mut() {
        // Planète, loin de la voiture suivie : la boule, sa voiture et celles
        // qu'elle peut toucher se calculent vues d'elle (elle ne bouge pas)
        let view = crate::sphere::around_far(f.pos.xz());
        let near = |p: Vec3| p.xz().distance(f.pos.xz()) < 25.0;
        let mut there: Vec<Entity> = Vec::new();
        let mut drawn = hooks.get(&f.owner).copied();
        if !view.same() {
            for (e, mut tf, mut body, ..) in &mut cars {
                if near(tf.translation) {
                    let (p, yaw) = view.turn(tf.translation.xz());
                    crate::sphere::carry_car(&mut tf, &mut body, p, yaw);
                    there.push(e);
                }
            }
            if let Some((tf, _)) = &mut drawn {
                let (p, yaw) = view.turn(tf.translation.xz());
                (tf.translation.x, tf.translation.z) = (p.x, p.y);
                tf.rotation = Quat::from_rotation_y(yaw) * tf.rotation;
            }
        }
        let owner = drawn.as_ref();
        view.over(ground.bypass_change_detection(), |ground| {
            if dt > 0.0 {
                f.age += dt;
                f.cooldown.values_mut().for_each(|v| *v -= dt);
                if !f.towed {
                    f.free += dt;
                }
                if !f.mine {
                    f.silent += dt;
                    if f.silent > LOST && f.fade.is_none() {
                        f.fade = Some(0.0);
                    }
                }
                let was = f.vel;
                roll(f, ground, owner.filter(|_| f.towed).map(|(tf, m)| hook(tf, *m)), r, dt);
                // elle retombe lourdement
                if f.on_ground && was.y < -2.5 {
                    let g = FLAIL_VOLUME.get() * settings.sfx_gain() * listener.gain_at(f.pos);
                    play_at(&mut commands, &art.thud, (-was.y * 0.12).min(1.0) * g, 0.9 + rand01(&mut seed) * 0.2);
                }
                let slow = f.vel.length() < FLAIL_STOP_SPEED.get();
                f.still = if !f.towed && slow { f.still + dt } else { 0.0 };
                if f.mine && f.fade.is_none() && (f.still > 0.35 || f.free > 20.0) {
                    f.fade = Some(0.0);
                    sparks(&mut commands, &fx, &mut seed, f.pos, 26, 0.9);
                }
                if let Some(t) = f.fade.as_mut() {
                    *t += dt;
                }
                // un sillon dans la terre
                let here = f.pos.xz();
                let moved = f.groove.map_or(f32::MAX, |g| g.distance(here));
                if moved > 0.3 {
                    f.groove = Some(here);
                    if f.on_ground && moved < 3.0 && FLAIL_GROOVE.get() > 0.0 && f.pos.y - r < ground.terrain.height(here.x, here.y) + 0.1 {
                        ground.terrain.dig(here.x, here.y, r * 0.9, moved * FLAIL_GROOVE.get(), 0.12, moved * 0.8, 0.01);
                    }
                }
            }

            // ── Les chocs ──
            if f.fade.is_none() {
                if let Some((tf, model)) = owner {
                    // (contre sa propre voiture : elle glisse le long, sans lui faire de mal)
                    if let Some((n, depth)) = crate_contact(tf, &car_dims(*model), f.pos, r) {
                        f.pos += n * depth;
                    }
                }
                for (e, mut ctf, mut body, model, mut health, mut lives, mut effects, mut snd, car) in &mut cars {
                    if car.slot == f.owner || car.out || car.placed_as.is_none() || parked(car.slot) {
                        continue;
                    }
                    let Some((n, depth)) = crate_contact(&ctf, &car_dims(model.0), f.pos, r) else { continue };
                    // la plus lourde des deux recule le moins
                    let mass = FLAIL_MASS.get().max(0.01);
                    let share = 1.0 / (1.0 + mass);
                    f.pos += n * depth * share;
                    ctf.translation -= n * depth * (1.0 - share);
                    let rel = (f.vel - body.vel).dot(n);
                    if rel >= 0.0 {
                        continue;
                    }
                    let j = -1.3 * rel / (1.0 / mass + 1.0);
                    f.vel += n * (j / mass);
                    body.vel -= n * j;
                    let cd = f.cooldown.entry(e).or_insert(0.0);
                    if -rel < FLAIL_HIT_SPEED.get() || *cd > 0.0 {
                        continue;
                    }
                    *cd = FLAIL_COOLDOWN.get();
                    *hits += 1;
                    let at = f.pos - n * r;
                    let g = FLAIL_VOLUME.get() * settings.sfx_gain() * listener.gain_at(at);
                    play_at(&mut commands, &art.hit, (0.55 - 0.03 * rel).min(1.0) * g, 0.92 + rand01(&mut seed) * 0.16);
                    sparks(&mut commands, &fx, &mut seed, at, FLAIL_SPARKS.get() as u32, (0.8 - rel * 0.05).min(2.2));
                    impacts.send(VehicleImpact { entity: e, position: at, normal: -n, speed: -rel, kind: ImpactKind::Truck });
                    if health.can_take_damage() {
                        snd.impact = snd.impact.max(BIG_IMPACT_SPEED.get());
                        health.hit_with(f.owner, crate::shop::prizes::Blow::Flail, None);
                        #[cfg(feature = "banc")]
                        crate::banc::equilibre::cause("fleau");
                        // (balle et baril sautent du sac)
                        if active.carrier() == Some(car.slot) {
                            request_item_use(net, 5, ctf.translation.xz(), Vec2::ZERO, 0, car.slot);
                        }
                        if health.damage((FLAIL_DAMAGE.get() as f32 * (1.0 + perk(f.owner, Stat::FlailDamage))).round() as i32) {
                            knock_out(&mut lives, &mut effects);
                        }
                    }
                }
                // (celles des autres joueurs poussent la boule ; leur PC compte les dégâts)
                for (tf, motion, car) in remotes.iter().filter(|c| c.2.index != f.owner && !c.1.parked) {
                    let mut tf = *tf;
                    let mut vel = Vec3::new(motion.vel.x, 0.0, motion.vel.y);
                    let yaw = view.see_all(&mut tf.translation, &mut vel);
                    tf.rotation = Quat::from_rotation_y(yaw) * tf.rotation;
                    let Some((n, depth)) = crate_contact(&tf, &car_dims(car.model), f.pos, r) else { continue };
                    f.pos += n * depth;
                    let rel = (f.vel - vel).dot(n);
                    if rel < 0.0 {
                        f.vel -= n * rel * 1.3;
                        if -rel > FLAIL_HIT_SPEED.get() {
                            let at = f.pos - n * r;
                            let cd = f.cooldown.entry(Entity::from_raw(car.index as u32)).or_insert(0.0);
                            if *cd <= 0.0 {
                                *cd = FLAIL_COOLDOWN.get();
                                let g = FLAIL_VOLUME.get() * settings.sfx_gain() * listener.gain_at(at);
                                play_at(&mut commands, &art.hit, (0.55 - 0.03 * rel).min(1.0) * g, 1.0);
                                sparks(&mut commands, &fx, &mut seed, at, FLAIL_SPARKS.get() as u32, 1.0);
                            }
                        }
                    }
                }
            }
        });
        for e in there {
            if let Ok((_, mut tf, mut body, ..)) = cars.get_mut(e) {
                let (p, yaw) = view.back(tf.translation.xz());
                crate::sphere::carry_car(&mut tf, &mut body, p, yaw);
            }
        }
        if !view.same() {
            f.carry(|p| {
                let (q, yaw) = view.back(p.xz());
                (Vec3::new(q.x, p.y, q.y), yaw)
            });
        }
        draw(f, hooks.get(&f.owner), &ground, r, &mut things);
        for (parent, mut voice) in &mut voices {
            if parent.get() == f.ball {
                let rolling = if f.on_ground && f.fade.is_none() { (f.vel.length() / 22.0).min(1.0) } else { 0.0 };
                voice.base = 0.55 * FLAIL_VOLUME.get() * rolling;
            }
        }
    }
    list.retain(|f| {
        let done = f.fade.is_some_and(|t| t >= FLAIL_FADE.get());
        if done {
            clear(&mut commands, f);
        }
        !done
    });

    // ── Réseau ──
    if net.enabled && net.send_timer.just_finished() {
        let host = matches!(net.role, Role::Host);
        let mut msg = vec![TAG_FLAIL];
        for f in list.iter().filter(|f| (f.mine || host) && f.fade.is_none()) {
            let (pos, vel) = crate::sphere::wired(crate::sphere::to_wire, f.pos, f.vel);
            write_flail(&(f.owner, f.id, f.towed, pos, vel), &mut msg);
        }
        if msg.len() > 1 {
            match net.role {
                Role::Host => net.peers.keys().for_each(|a| net.send(&msg, *a)),
                Role::Client(server) => net.send(&msg, server),
            }
        }
    }
}

fn clear(commands: &mut Commands, f: &Flail) {
    commands.entity(f.ball).despawn_recursive();
    for l in &f.links {
        commands.entity(*l).despawn_recursive();
    }
}

/// Retour aux menus : plus de boule
pub(crate) fn drop_flails(mut commands: Commands, mut flails: ResMut<Flails>) {
    for f in flails.list.drain(..) {
        clear(&mut commands, &f);
    }
}

/// Un pas de la boule : pesanteur, chaîne, murs, décor, sol
fn roll(f: &mut Flail, ground: &Ground, hook: Option<Vec3>, r: f32, dt: f32) {
    const STEPS: usize = 3;
    let dt = dt / STEPS as f32;
    f.on_ground = false;
    for _ in 0..STEPS {
        let was = f.pos;
        f.vel.y -= GRAVITY.get() * dt;
        let mut next = f.pos + f.vel * dt;
        // la chaîne : jamais plus loin que sa longueur
        let mut pulled = false;
        if let Some(h) = hook {
            let d = next - h;
            let most = FLAIL_CHAIN.get() + r;
            if d.length() > most {
                next = h + d.normalize() * most;
                pulled = true;
            }
        }
        if let Some((at, _)) = layout().wall_clamp(next.xz(), r + 0.05) {
            if (at - next.xz()).length_squared() > 1e-8 {
                (next.x, next.z) = (at.x, at.y);
                pulled = true;
            }
        }
        for o in &ground.obstacles {
            if !o.solid_at(next.x, next.z, next.y) {
                continue;
            }
            if o.carrier {
                let right = o.right();
                let v = (next.xz() - o.anchor).dot(right);
                let side = if v >= 0.0 { 1.0 } else { -1.0 };
                let at = next.xz() + right * (side * (o.half_width + r + 0.05) - v);
                (next.x, next.z) = (at.x, at.y);
            } else {
                (next.x, next.z) = (was.x, was.z);
            }
            pulled = true;
        }
        let fall = f.vel.y;
        if pulled {
            // (sa vitesse est celle que la chaîne ou le mur lui laisse)
            f.vel = ((next - was) / dt).clamp_length_max(90.0);
        }
        let (floor, under, _) = ground_support_at_y(ground, next.x, next.z, next.y);
        if next.y <= floor + r + 0.01 {
            next.y = floor + r;
            f.on_ground = true;
            f.vel.y = if fall < -3.0 { -fall * FLAIL_BOUNCE.get() } else { f.vel.y.max(0.0).min(2.0) };
            let drag = if f.towed { FLAIL_DRAG.get() } else { FLAIL_ROLL_DRAG.get() };
            let v = under + (f.vel.xz() - under) * (-drag * dt).exp();
            (f.vel.x, f.vel.z) = (v.x, v.y);
        }
        f.pos = next;
        let spin = Vec3::new(f.vel.z, 0.0, -f.vel.x) / r * dt;
        f.rot = (Quat::from_scaled_axis(spin) * f.rot).normalize();
    }
}

/// Place la boule et les maillons (la chaîne pend quand elle est molle)
fn draw(f: &Flail, owner: Option<&(Transform, u8)>, ground: &Ground, r: f32, things: &mut Query<(&mut Transform, &mut Visibility), Mover>) {
    let shrink = f.fade.map_or(1.0, |t| (1.0 - t / FLAIL_FADE.get().max(0.01)).clamp(0.0, 1.0));
    if let Ok((mut tf, _)) = things.get_mut(f.ball) {
        // (elle tourne sur elle-même en rapetissant)
        let turn = Quat::from_rotation_y((1.0 - shrink) * (1.0 - shrink) * 14.0);
        *tf = Transform::from_translation(f.pos).with_rotation(turn * f.rot).with_scale(Vec3::splat(shrink.max(0.001)));
    }
    let hook = owner.filter(|_| f.towed && f.fade.is_none()).map(|(tf, m)| hook(tf, *m));
    let n = f.links.len();
    for (k, e) in f.links.iter().enumerate() {
        let Ok((mut tf, mut vis)) = things.get_mut(*e) else { continue };
        let Some(a) = hook else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let b = f.pos + (a - f.pos).normalize_or_zero() * r * 0.9;
        let d = a.distance(b);
        let sag = 0.45 * ((FLAIL_CHAIN.get() - d).max(0.0) * FLAIL_CHAIN.get()).sqrt();
        let point = |t: f32| {
            let mut p = a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
            p.y = p.y.max(ground.terrain.height(p.x, p.z) + 0.06);
            p
        };
        let (p, q) = (point(k as f32 / n as f32), point((k + 1) as f32 / n as f32));
        vis.set_if_neq(Visibility::Inherited);
        let along = (q - p).normalize_or(Vec3::Y);
        // (un maillon sur deux est tourné d'un quart de tour)
        let quarter = Quat::from_rotation_y(if k % 2 == 0 { 0.0 } else { FRAC_PI_2 });
        *tf = Transform::from_translation((p + q) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, along) * quarter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_boule_voyage() {
        let news = [(3, 7, true, Vec3::new(1.0, 2.0, 3.0), Vec3::new(-4.0, 0.5, 6.0)), (1, 0, false, Vec3::ZERO, Vec3::X)];
        let mut b = Vec::new();
        news.iter().for_each(|n| write_flail(n, &mut b));
        assert_eq!(b.len(), FLAIL_BYTES * 2);
        assert_eq!(read_flails(&b), news);
        // message coupé, ou nombre absurde : écarté
        b[27 + 3..27 + 7].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(read_flails(&b), news[..1]);
        assert!(read_flails(&b[..20]).is_empty());
    }
}
