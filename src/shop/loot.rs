//! En ligne, les voxels perdus en Survie 2 : ceux d'une voiture n'existent que
//! sur le PC qui la simule, et tout le monde doit pouvoir les ramasser.
//!
//! Chacun envoie donc la liste des siens (`TAG_LOOT`), en quatre parts
//! (numéro modulo 4), et les autres en affichent une copie. Pour en prendre
//! un, on le demande à son PC : lui seul le donne, une seule fois. L'accord
//! voyage dans la même liste, où ce voxel n'est plus : un message perdu ne
//! coûte rien, et aucun voxel n'est pris deux fois.

use crate::*;

/// Numéro d'un de nos voxels, pour les autres PC
#[derive(Component)]
pub(super) struct LootId(u16);

/// Copie d'un voxel qui vit sur un autre PC
#[derive(Component)]
pub(crate) struct LootCopy {
    from: u8,
    id: u16,
    at: Vec3,
    /// Demandé : temps avant de redemander (s), et pour quelle voiture
    asked: Option<(f32, u8)>,
}

/// Une part de la liste d'un PC : ce qu'il vient de donner (numéro, voiture),
/// et ses voxels (numéro, place, couleur)
#[derive(Default, Clone, Debug, PartialEq)]
pub(crate) struct LootList {
    given: Vec<(u16, u8)>,
    voxels: Vec<(u16, Vec3, [u8; 3])>,
}

const PARTS: u16 = 4;
/// Le plus de voxels par part (un message tient dans un paquet)
const PART_MAX: usize = 110;
const LIST: u8 = 0;
const CLAIM: u8 = 1;

fn write_list(from: u8, part: u8, list: &LootList) -> Vec<u8> {
    let mut msg = vec![TAG_LOOT, LIST, from, part, list.given.len() as u8];
    for (id, to) in &list.given {
        msg.extend_from_slice(&id.to_le_bytes());
        msg.push(*to);
    }
    for (id, at, rgb) in &list.voxels {
        msg.extend_from_slice(&id.to_le_bytes());
        // (à 2 cm près)
        for v in at.to_array() {
            msg.extend_from_slice(&((v * 50.0).round() as i16).to_le_bytes());
        }
        msg.extend_from_slice(rgb);
    }
    msg
}

fn read_list(body: &[u8]) -> Option<(u8, u8, LootList)> {
    let &[LIST, from, part, given, ref rest @ ..] = body else { return None };
    let (gifts, voxels) = rest.split_at_checked(given as usize * 3)?;
    let id = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let place = |b: &[u8]| i16::from_le_bytes([b[0], b[1]]) as f32 / 50.0;
    Some((
        from,
        part,
        LootList {
            given: gifts.chunks_exact(3).map(|b| (id(b), b[2])).collect(),
            voxels: voxels.chunks_exact(11).map(|b| (id(b), Vec3::new(place(&b[2..]), place(&b[4..]), place(&b[6..])), [b[8], b[9], b[10]])).collect(),
        },
    ))
}

/// Un message reçu. L'hôte le passe aux autres ; un joueur ne parle que de ses
/// voxels, et ne demande que pour sa voiture
pub(crate) fn receive(net: &mut Net, data: &[u8], from: std::net::SocketAddr) {
    let host = matches!(net.role, Role::Host);
    let peer = net.peers.get(&from).map(|p| p.index);
    let body = &data[1..];
    if let Some((owner, part, list)) = read_list(body) {
        if part as u16 >= PARTS || Some(owner) == net.my_index || host && peer != Some(owner) {
            return;
        }
        if host {
            net.peers.keys().filter(|a| **a != from).for_each(|a| net.send(data, *a));
        }
        net.loot.insert((owner, part), list);
    } else if let &[CLAIM, owner, a, b, taker] = body {
        if host && peer != Some(taker) {
            return;
        }
        if Some(owner) == net.my_index {
            net.claims.push((u16::from_le_bytes([a, b]), taker));
        } else if host {
            net.peers.iter().filter(|p| p.1.index == owner).for_each(|p| net.send(data, *p.0));
        }
    }
}

/// Nos voxels : numérotés, donnés à qui les demande, et leur liste envoyée
#[allow(clippy::type_complexity)]
pub(super) fn share_loot(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut net: ResMut<Net>,
    materials: Res<Assets<StandardMaterial>>,
    voxels: Query<(Entity, &LooseVoxel, &Transform, &MeshMaterial3d<StandardMaterial>, Option<&LootId>), Without<Trailing>>,
    mut next: Local<u16>,
    mut given: Local<Vec<(u16, u8, f32)>>,
    mut clock: Local<(f32, u16)>,
    mut sent: Local<[(u64, u8); PARTS as usize]>,
) {
    let claims = std::mem::take(&mut net.claims);
    if !net.enabled || !SHOP_LOOT.get() {
        return;
    }
    let Some(me) = net.my_index else { return };
    let dt = time.delta_secs();
    given.retain_mut(|g| {
        g.2 -= dt;
        g.2 > 0.0
    });
    let mut gone: Vec<Entity> = Vec::new();
    for (id, taker) in claims {
        let Some(v) = voxels.iter().find(|v| v.4.is_some_and(|l| l.0 == id) && v.1.pickable_in <= 0.0 && !gone.contains(&v.0)) else { continue };
        commands.entity(v.0).despawn_recursive();
        gone.push(v.0);
        given.push((id, taker, 3.0));
    }
    for v in voxels.iter().filter(|v| v.4.is_none()) {
        *next = next.wrapping_add(1);
        commands.entity(v.0).insert(LootId(*next));
    }
    // (une part tous les 1/16 s : chacune quatre fois par seconde)
    clock.0 += dt;
    if clock.0 < 1.0 / 16.0 {
        return;
    }
    clock.0 = 0.0;
    clock.1 = (clock.1 + 1) % PARTS;
    let part = clock.1;
    let mut list = LootList { given: given.iter().filter(|g| g.0 % PARTS == part).map(|g| (g.0, g.1)).take(200).collect(), ..default() };
    for (e, _, tf, mat, id) in &voxels {
        let Some(id) = id.filter(|i| i.0 % PARTS == part && !gone.contains(&e)) else { continue };
        if list.voxels.len() >= PART_MAX {
            break;
        }
        let rgb = materials.get(&mat.0).map_or([200; 3], |m| m.base_color.to_linear().to_f32_array_no_alpha().map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
        let at = crate::sphere::wired(crate::sphere::to_wire, tf.translation, Vec3::ZERO).0;
        list.voxels.push((id.0, at, rgb));
    }
    let msg = write_list(me, part as u8, &list);
    // (rien n'a bougé : après trois envois, un seul toutes les 2 s)
    let print = content_hash(&msg);
    let old = &mut sent[part as usize];
    *old = if old.0 == print { (print, (old.1 + 1) % 11) } else { (print, 0) };
    if old.1 > 2 {
        return;
    }
    match net.role {
        Role::Host => net.peers.keys().for_each(|a| net.send(&msg, *a)),
        Role::Client(host) => net.send(&msg, host),
    }
}

/// Ceux des autres : affichés d'après leurs listes, et demandés quand une de
/// nos voitures passe à côté
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn show_loot(
    mut commands: Commands,
    time: Res<Time>,
    (mut net, setup): (ResMut<Net>, Res<MatchSetup>),
    fx: Res<FxAssets>,
    (mut chips, mut materials): (ResMut<VoxelChipMaterials>, ResMut<Assets<StandardMaterial>>),
    cars: Query<(Entity, &Transform, &Health, &DrivenCar), Without<LootCopy>>,
    bags: Query<&LooseVoxel, With<Trailing>>,
    mut copies: Query<(Entity, &mut LootCopy, &mut Transform), Without<DrivenCar>>,
    (sounds, settings, listener): (Res<CarSounds>, Res<Settings>, Res<Listener>),
    mut epoch: Local<u32>,
) {
    let live = net.enabled && shop_on() && SHOP_LOOT.get();
    if !live || *epoch != setup.epoch {
        *epoch = setup.epoch;
        copies.iter().for_each(|c| commands.entity(c.0).despawn_recursive());
        net.loot.clear();
        return;
    }
    let mut bag: HashMap<u8, usize> = HashMap::default();
    for v in &bags {
        if let Ok(car) = cars.get(v.owner) {
            *bag.entry(car.3.slot).or_default() += 1;
        }
    }
    let lists: HashMap<(u8, u8), LootList> = std::mem::take(&mut net.loot);
    let mut known: HashSet<(u8, u16)> = HashSet::default();
    let dt = time.delta_secs();
    for (e, mut copy, mut tf) in &mut copies {
        known.insert((copy.from, copy.id));
        // (son joueur est parti)
        if !net.remote.contains_key(&copy.from) {
            commands.entity(e).despawn_recursive();
            continue;
        }
        if let Some(list) = lists.get(&(copy.from, (copy.id % PARTS) as u8)) {
            match list.voxels.iter().find(|v| v.0 == copy.id) {
                Some(v) => copy.at = v.1,
                None => {
                    // il n'y est plus : pour nous, ou pris par un autre
                    let ours = list.given.iter().find(|g| g.0 == copy.id).and_then(|g| cars.iter().find(|c| c.3.slot == g.1));
                    let count = ours.map(|c| bag.entry(c.3.slot).or_default());
                    match (ours, count) {
                        (Some((car, _, health, driven)), Some(count)) if !health.dead && *count < bag_size(driven.slot) => {
                            *count += 1;
                            commands.entity(e).remove::<LootCopy>().insert((LooseVoxel { owner: car, pickable_in: 0.0 }, Trailing { offset: Vec3::ZERO, vel: Vec3::ZERO }));
                            let gain = settings.sfx_gain() * listener.gain_at(tf.translation) * listener.heal_gain(car);
                            play_at(&mut commands, &sounds.repair, 0.18 * gain, 1.7);
                        }
                        _ => commands.entity(e).despawn_recursive(),
                    }
                    continue;
                }
            }
        }
        // (il vole encore, ou une voiture l'a poussé)
        let at = crate::sphere::wired(crate::sphere::from_wire, copy.at, Vec3::ZERO).0;
        tf.translation = if tf.translation.distance(at) > 6.0 { at } else { tf.translation.lerp(at, (dt * 9.0).min(1.0)) };
    }
    for ((from, _), list) in &lists {
        for (id, at, rgb) in list.voxels.iter().filter(|v| net.remote.contains_key(from) && !known.contains(&(*from, v.0))) {
            let place = crate::sphere::wired(crate::sphere::from_wire, *at, Vec3::ZERO).0;
            commands.spawn((
                Mesh3d(fx.voxel_mesh.clone()),
                MeshMaterial3d(chip_material(&mut chips, &mut materials, rgb.map(|c| c as f32 / 255.0))),
                Transform::from_translation(place).with_rotation(Quat::from_rotation_y(*id as f32)),
                LootCopy { from: *from, id: *id, at: *at, asked: None },
            ));
        }
    }

    // ── Ceux qu'on veut : une demande, répétée tant qu'il est là ──
    for (_, copy, _) in &copies {
        if let Some((_, slot)) = copy.asked {
            *bag.entry(slot).or_default() += 1;
        }
    }
    for (_, mut copy, tf) in &mut copies {
        if let Some((left, slot)) = copy.asked {
            copy.asked = (left > dt).then_some((left - dt, slot));
            if copy.asked.is_none() {
                *bag.entry(slot).or_default() -= 1;
            }
            continue;
        }
        let near = |c: &(Entity, &Transform, &Health, &DrivenCar)| {
            let reach = VOXEL_PICKUP_RADIUS.get() * (1.0 + perk(c.3.slot, Stat::PickupRadius));
            let room = bag.get(&c.3.slot).copied().unwrap_or(0) < bag_size(c.3.slot);
            !c.2.dead && !c.3.out && room && tf.translation.distance(c.1.translation + Vec3::Y * 0.6) <= reach
        };
        let Some((.., car)) = cars.iter().find(near) else { continue };
        *bag.entry(car.slot).or_default() += 1;
        copy.asked = Some((0.6, car.slot));
        let [a, b] = copy.id.to_le_bytes();
        let msg = [TAG_LOOT, CLAIM, copy.from, a, b, car.slot];
        match net.role {
            Role::Host => net.peers.iter().filter(|p| p.1.index == copy.from).for_each(|p| net.send(&msg, *p.0)),
            Role::Client(host) => net.send(&msg, host),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_liste_voyage() {
        let list = LootList { given: vec![(7, 2)], voxels: vec![(300, Vec3::new(-120.5, 0.32, 88.0), [9, 200, 31]), (4, Vec3::ZERO, [0; 3])] };
        let msg = write_list(3, 1, &list);
        assert_eq!(read_list(&msg[1..]), Some((3, 1, list)));
        assert_eq!(read_list(&[LIST, 0, 0, 9, 1]), None);
        let full = LootList { given: vec![(1, 1); 20], voxels: vec![(1, Vec3::ZERO, [0; 3]); PART_MAX] };
        assert!(write_list(0, 0, &full).len() < 1400);
    }
}
