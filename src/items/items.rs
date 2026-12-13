//! Objets (huile, roquettes...) : apparition, utilisation, explosions.

use crate::*;

/// Les trois objets ramassables dans la zone verte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ItemKind {
    Booster,
    Oil,
    Rocket,
}

pub(crate) struct OilSlick {
    pub(crate) id: u32,
    pub(crate) pos: Vec2,
    pub(crate) spawned: Instant,
    /// Durée de vie (les flaques lâchées par le camion sèchent plus vite)
    pub(crate) life: Duration,
}

pub(crate) struct RocketObj {
    pub(crate) id: u32,
    pub(crate) pos: Vec2,
    pub(crate) dir: Vec2,
    pub(crate) spawned: Instant,
    /// Modèle de roquette (celui de la voiture qui l'a tirée, voir
    /// `rocket_style_for_model`)
    pub(crate) style: u8,
}

/// Crée une flaque d'huile (subtype 1) ou une roquette (subtype 2). Appelée
/// par l'hôte, que la demande vienne du réseau ou de son propre joueur.
/// `style` : modèle de roquette.
pub(crate) fn spawn_item(net: &mut Net, subtype: u8, pos: Vec2, dir: Vec2, style: u8) {
    let id = net.next_item_id;
    net.next_item_id = net.next_item_id.wrapping_add(1);
    match subtype {
        1 => net.oil.push(OilSlick { id, pos, spawned: Instant::now(), life: OIL_LIFETIME }),
        2 => net.rockets.push(RocketObj {
            id,
            pos,
            dir: dir.normalize_or_zero(),
            spawned: Instant::now(),
            style: style.min(ROCKET_STYLES as u8 - 1),
        }),
        _ => {}
    }
}

/// Demande l'utilisation d'un objet qui crée un objet dans le monde (huile ou
/// roquette) : envoyée à l'hôte si on est client, ou traitée directement si
/// on est l'hôte soi-même.
pub(crate) fn request_item_use(net: &mut Net, subtype: u8, pos: Vec2, dir: Vec2, style: u8) {
    match net.role {
        Role::Host => spawn_item(net, subtype, pos, dir, style),
        Role::Client(server) => {
            let mut msg = vec![TAG_USE_ITEM, subtype];
            msg.extend_from_slice(&pos.x.to_le_bytes());
            msg.extend_from_slice(&pos.y.to_le_bytes());
            msg.extend_from_slice(&dir.x.to_le_bytes());
            msg.extend_from_slice(&dir.y.to_le_bytes());
            msg.push(style);
            let _ = net.socket.send_to(&msg, server);
        }
    }
}

/// Hôte uniquement : une roquette explose en `pos`. On la traite localement
/// et on prévient tous les clients, qui feront de même chez eux.
pub(crate) fn host_explode(net: &mut Net, pos: Vec2) {
    net.booms.push(pos);
    let mut msg = vec![TAG_BOOM];
    msg.extend_from_slice(&pos.x.to_le_bytes());
    msg.extend_from_slice(&pos.y.to_le_bytes());
    for addr in net.peers.keys() {
        let _ = net.socket.send_to(&msg, addr);
    }
}

/// Hôte uniquement : fait avancer les roquettes et supprime les objets expirés
/// ou sortis de la piste.
/// L'hôte décide seul des explosions : une roquette explose au contact d'un
/// mur, du camion ou de n'importe quelle voiture (sauf une voiture
/// invulnérable, que les roquettes traversent).
pub(crate) fn host_simulate_items(
    time: Res<Time>,
    mut net: ResMut<Net>,
    ground: Res<Ground>,
    driven: Query<(&Transform, &Health, &DrivenCar)>,
) {
    let net = &mut *net;
    if !matches!(net.role, Role::Host) {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for r in net.rockets.iter_mut() {
        r.pos += r.dir * ROCKET_SPEED * dt;
    }
    // Voitures pouvant être touchées : celles simulées ici (le joueur, les
    // PNJ) + celles des clients
    let mut cars: Vec<Vec2> = driven
        .iter()
        .filter(|(_, h, d)| h.immune <= 0.0 && !d.out && d.placed_as.is_some())
        .map(|(t, _, _)| t.translation.xz())
        .collect();
    for (s, _) in net.remote.values() {
        if status_base(s[7]) != STATUS_IMMUNE {
            cars.push(Vec2::new(s[0], s[2]));
        }
    }
    let now = Instant::now();
    let mut booms: Vec<Vec2> = Vec::new();
    let lay = layout();
    net.rockets.retain(|r| {
        let hit_wall = lay.wall_clamp(r.pos, 0.2).is_some();
        let hit_car = cars.iter().any(|c| c.distance(r.pos) < ROCKET_RADIUS);
        let hit_truck = ground.obstacles.iter().any(|o| o.top_at(r.pos.x, r.pos.y).is_some());
        if hit_wall || hit_car || hit_truck {
            booms.push(r.pos);
            false
        } else {
            now.duration_since(r.spawned) < ROCKET_LIFETIME
        }
    });
    for b in booms {
        host_explode(net, b);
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
    if !settings.test_rockets || !matches!(net.role, Role::Host) {
        // la première roquette part une seconde après avoir coché l'option
        *timer = TEST_ROCKET_INTERVAL - 1.0;
        return;
    }
    *timer += time.delta_secs();
    if *timer < TEST_ROCKET_INTERVAL {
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
    spawn_item(&mut net, 2, lay.point(a, lay.outer_r() - 0.6), -across, *shot);
}

/// Traite les explosions (chez l'hôte comme chez les clients) : cratère dans
/// la boue, boule de feu, fumée, et dégâts aux voitures simulées ici (le
/// joueur, les PNJ) qui sont dans le souffle.
pub(crate) fn apply_booms(
    mut commands: Commands,
    mut net: ResMut<Net>,
    mut ground: ResMut<Ground>,
    fx: Res<FxAssets>,
    mut q: Query<(Entity, &Transform, &mut VehicleBody, &mut Health, &mut Lives, &mut ActiveEffects), With<DrivenCar>>,
    mut bag: Query<(Entity, &Transform, &mut LooseVoxel), (With<Trailing>, Without<DrivenCar>)>,
    mut rocket_hits: EventWriter<RocketHit>,
    mut recent: ResMut<RecentBooms>,
    mut explosions: EventWriter<BoomSound>,
    mut seed: Local<u32>,
) {
    if net.booms.is_empty() {
        return;
    }
    let booms: Vec<Vec2> = net.booms.drain(..).collect();
    for b in booms {
        // (pour faire voler en éclats la roquette qui a explosé là)
        recent.0.push((b, 0.0));
        ground.terrain.crater(b.x, b.y);
        let h = ground_height_at(&ground, b.x, b.y);
        explosions.send(BoomSound(Vec3::new(b.x, h + 0.5, b.y)));
        commands.spawn((
            Mesh3d(fx.boom_mesh.clone()),
            MeshMaterial3d(fx.boom_mat.clone()),
            Transform::from_xyz(b.x, h + 0.6, b.y),
            Explosion { age: 0.0 },
        ));
        for k in 0..8 {
            let ang = k as f32 * TAU / 8.0;
            let drift = Vec3::new(ang.cos() * 1.5, 2.5, ang.sin() * 1.5);
            spawn_smoke(&mut commands, &fx, Vec3::new(b.x, h + 0.5, b.y), drift);
        }
        for (entity, tf, mut body, mut health, mut lives, mut effects) in &mut q {
            let me = Vec2::new(tf.translation.x, tf.translation.z);
            if me.distance(b) < BLAST_RADIUS && health.can_take_damage() {
                if health.damage(active_mode().tuning.rocket_damage) {
                    knock_out(&mut lives, &mut effects);
                }
                // bosse et voxels arrachés (un par PV perdu) du côté de l'explosion
                rocket_hits.send(RocketHit { entity, blast: Vec3::new(b.x, h + ROCKET_HOVER, b.y) });
                effects.stun = Some(Timer::from_seconds(STUN_DURATION, TimerMode::Once));
                // Le souffle soulève la voiture et la fait basculer : de quoi
                // partir en tonneau si l'explosion est sur le côté
                let away = (me - b).normalize_or_zero();
                body.vel = body.vel * 0.3 + Vec3::new(away.x * 6.0, 10.0, away.y * 6.0);
                body.ang_vel += Vec3::new(away.y, 0.0, -away.x) * 4.0;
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
                    lv.pickable_in = BAG_SCATTER_PICKUP_DELAY;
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
    net.oil.push(OilSlick { id, pos, spawned: Instant::now(), life });
}
