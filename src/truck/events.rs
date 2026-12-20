//! Événements du camion : toutes les `TRUCK_EVENT_INTERVAL` secondes, le
//! camion klaxonne, accélère un peu et lance pendant `TRUCK_EVENT_DURATION`
//! secondes un événement tiré au sort :
//! - Caisse : il traîne une caisse métallique au bout d'un câble ; elle
//!   laboure la boue, et un coup franc de caisse fait `CRATE_HIT_DAMAGE` PV ;
//! - Fumée : une fumée épaisse et lourde, larguée derrière le plateau, qui
//!   masque les rampes (et se dissipe vite) ;
//! - Huile : il lâche une flaque d'huile toutes les `TRUCK_EVENT_OIL_EVERY`
//!   secondes (elles sèchent en `TRUCK_EVENT_OIL_LIFE` secondes).
//! Pendant l'événement, les soins du plateau sont multipliés par
//! `TRUCK_EVENT_HEAL_MULT`. Tout est réglable dans `config/tuning.rs`.

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TruckEventKind {
    Caisse,
    Fumee,
    Huile,
}

impl TruckEventKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            TruckEventKind::Caisse => "Caisse",
            TruckEventKind::Fumee => "Fumée",
            TruckEventKind::Huile => "Huile",
        }
    }
}

/// L'événement camion en cours, et le décompte jusqu'au suivant
#[derive(Resource, Default)]
pub(crate) struct TruckEvent {
    pub(crate) active: Option<TruckEventKind>,
    pub(crate) time_left: f32,
    /// Secondes avant le prochain événement
    pub(crate) next_in: f32,
    /// Nombre d'événements lancés depuis le début de la partie
    pub(crate) count: u32,
    epoch: Option<u32>,
    oil_timer: f32,
    smoke_timer: f32,
}

impl TruckEvent {
    /// Multiplicateur des effets du camion pendant un événement (soins...)
    pub(crate) fn mult(&self, base: f32) -> f32 {
        if self.active.is_some() { base } else { 1.0 }
    }
}

/// La caisse tractée
#[derive(Component)]
pub(crate) struct TowCrate {
    vel: Vec3,
    /// Vitesse de rotation (rad/s, axe monde) : elle peut basculer dans tous les sens
    spin: Vec3,
    /// Délai avant qu'une même voiture puisse reprendre des dégâts
    hit_cd: HashMap<Entity, f32>,
    last_groove: Option<Vec2>,
    /// Le câble : ses points (du camion à la caisse) et leur position à
    /// l'image précédente (corde simulée qui pend et se pose sur le sol)
    rope: Vec<Vec3>,
    rope_prev: Vec<Vec3>,
}

/// Le câble (deux morceaux, il pend un peu quand il n'est pas tendu)
#[derive(Component)]
pub(crate) struct TowCable(usize);

/// Une bouffée de fumée lourde
#[derive(Component)]
pub(crate) struct HeavySmoke {
    age: f32,
    vel: Vec3,
    size: f32,
}

/// Ce qui appartient à l'événement en cours (retiré à la fin)
#[derive(Component)]
pub(crate) struct TruckEventThing;

/// Texte de l'événement, sous la barre de vie
#[derive(Component)]
pub(crate) struct TruckEventText;

/// Point d'attache du câble : sous l'arrière du plateau, entre les rampes
fn hitch(obs: &Obstacle) -> Vec3 {
    let u = TRUCK_RAMP_LEN;
    let p = obs.anchor + obs.forward() * u;
    Vec3::new(p.x, obs.base_y + obs.slope * u + TRUCK_BED_BOTTOM + 0.15, p.y)
}

fn interval(settings: &Settings) -> f32 {
    if settings.fast_truck_events { TRUCK_EVENT_TEST_INTERVAL.get() } else { TRUCK_EVENT_INTERVAL.get() }
}

/// Décompte, tirage au sort, début et fin des événements
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_truck_events(
    time: Res<Time>,
    mut commands: Commands,
    mut ev: ResMut<TruckEvent>,
    mut heal: ResMut<HealSlot>,
    setup: Res<MatchSetup>,
    screen: Res<State<AppState>>,
    settings: Res<Settings>,
    sounds: Res<TruckSounds>,
    ground: Res<Ground>,
    truck: Query<Entity, With<Truck>>,
    things: Query<Entity, With<TruckEventThing>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    keys: Res<ButtonInput<KeyCode>>,
    local_profile: Query<&PlayerProfile, With<LocalCar>>,
) {
    // nouvelle partie : on repart de zéro
    if ev.epoch != Some(setup.epoch) {
        for e in &things {
            commands.entity(e).despawn_recursive();
        }
        *ev = TruckEvent { epoch: Some(setup.epoch), next_in: interval(&settings), ..default() };
    }
    let dt = time.delta_secs();
    if *screen.get() != AppState::Playing || dt <= 0.0 {
        return;
    }
    // l'option de test raccourcit l'attente en cours
    ev.next_in = ev.next_in.min(interval(&settings));
    match ev.active {
        Some(_) => {
            ev.time_left -= dt;
            if ev.time_left <= 0.0 {
                ev.active = None;
                ev.next_in = interval(&settings);
                for e in &things {
                    commands.entity(e).despawn_recursive();
                }
            }
        }
        None => {
            // raccourcis de debug : pavé numérique 1/2/3 (toujours), ou 1/2/3 du haut
            // du clavier quand l'option « Événements camion rapides » est cochée
            // (sauf si le profil du joueur s'en sert pour changer de voiture).
            // Ils ne marchent que si aucun événement n'est en cours (on est dans `None`).
            let top_row = settings.fast_truck_events && !local_profile.get_single().is_ok_and(|p| p.powers().car_swap);
            let pressed = |pad: KeyCode, top: KeyCode| keys.just_pressed(pad) || (top_row && keys.just_pressed(top));
            let forced = if pressed(KeyCode::Numpad1, KeyCode::Digit1) {
                Some(TruckEventKind::Caisse)
            } else if pressed(KeyCode::Numpad2, KeyCode::Digit2) {
                Some(TruckEventKind::Fumee)
            } else if pressed(KeyCode::Numpad3, KeyCode::Digit3) {
                Some(TruckEventKind::Huile)
            } else {
                None
            };
            ev.next_in -= dt;
            // (le mode en cours peut couper les événements, sauf raccourci de debug)
            if !active_mode().rules.truck_events && forced.is_none() {
                ev.next_in = ev.next_in.max(1.0);
            } else if ev.next_in <= 0.0 || forced.is_some() {
                // tirage au sort (suite fixe : le même chez tous les joueurs)
                let mut x = ev.count.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
                x ^= x >> 16;
                x = x.wrapping_mul(0x7FEB_352D);
                x ^= x >> 15;
                x = x.wrapping_mul(0x846C_A68B);
                x ^= x >> 16;
                let r = x as f32 / u32::MAX as f32;
                let kinds: Vec<TruckEventKind> = [
                    (TruckEventKind::Caisse, TRUCK_EVENT_CRATE_ON.get()),
                    (TruckEventKind::Fumee, TRUCK_EVENT_SMOKE_ON.get()),
                    (TruckEventKind::Huile, TRUCK_EVENT_OIL_ON.get()),
                ]
                .into_iter()
                .filter(|(_, on)| *on)
                .map(|(k, _)| k)
                .collect();
                let kind = match forced {
                    Some(k) => k,
                    None if kinds.is_empty() => {
                        ev.next_in = interval(&settings);
                        return;
                    }
                    None => kinds[((r * kinds.len() as f32) as usize).min(kinds.len() - 1)],
                };
                ev.count += 1;
                ev.active = Some(kind);
                ev.time_left = TRUCK_EVENT_DURATION.get();
                ev.oil_timer = 0.0;
                ev.smoke_timer = 0.0;
                // klaxon pour annoncer l'événement (on l'entend de partout)
                play_at(&mut commands, &sounds.horn, 0.9 * settings.sfx_gain(), 1.0);
                let Ok(truck_e) = truck.get_single() else { return };
                match kind {
                    TruckEventKind::Caisse => {
                        if let Some(obs) = ground.obstacles.first() {
                            spawn_crate(&mut commands, &mut meshes, &mut materials, &sounds, obs);
                        }
                    }
                    TruckEventKind::Fumee => {
                        // le « pschhh » de la fumée, porté par le camion
                        let v = commands
                            .spawn((
                                AudioPlayer::new(sounds.smoke.clone()),
                                PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
                                LoopVoice { base: 0.45 },
                                TruckEventThing,
                            ))
                            .id();
                        commands.entity(truck_e).add_child(v);
                    }
                    TruckEventKind::Huile => {}
                }
            }
        }
    }
    // soins du plateau renforcés pendant l'événement
    heal.1 = ev.mult(TRUCK_EVENT_HEAL_MULT.get());
}

fn spawn_crate(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sounds: &TruckSounds,
    obs: &Obstacle,
) {
    let h = hitch(obs);
    let back = -Vec3::new(obs.forward().x, 0.0, obs.forward().y);
    let start = h + back * (CRATE_CABLE_LEN.get() * 0.9);
    let start = Vec3::new(start.x, start.y.max(obs.base_y + CRATE_SIZE.get() * 0.5), start.z);
    let s = CRATE_SIZE.get();
    let steel = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.42, 0.46),
        metallic: 0.7,
        perceptual_roughness: 0.45,
        ..default()
    });
    let frame = materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.7, 0.05), perceptual_roughness: 0.6, ..default() });
    let box_mesh = meshes.add(Cuboid::new(s * 0.94, s * 0.94, s * 0.94));
    let bar = s * 0.09;
    let bar_x = meshes.add(Cuboid::new(s, bar, bar));
    let bar_y = meshes.add(Cuboid::new(bar, s, bar));
    let bar_z = meshes.add(Cuboid::new(bar, bar, s));
    let o = s * 0.5 - bar * 0.5;
    commands
        .spawn((
            Transform::from_translation(start),
            Visibility::default(),
            TowCrate { vel: Vec3::ZERO, spin: Vec3::ZERO, hit_cd: HashMap::new(), last_groove: None, rope: Vec::new(), rope_prev: Vec::new() },
            TruckEventThing,
        ))
        .with_children(|p| {
            p.spawn((Mesh3d(box_mesh), MeshMaterial3d(steel.clone()), Transform::default()));
            // cadre jaune : les 12 arêtes
            for a in [-o, o] {
                for b in [-o, o] {
                    p.spawn((Mesh3d(bar_x.clone()), MeshMaterial3d(frame.clone()), Transform::from_xyz(0.0, a, b)));
                    p.spawn((Mesh3d(bar_y.clone()), MeshMaterial3d(frame.clone()), Transform::from_xyz(a, 0.0, b)));
                    p.spawn((Mesh3d(bar_z.clone()), MeshMaterial3d(frame.clone()), Transform::from_xyz(a, b, 0.0)));
                }
            }
            // le raclement de la caisse traînée
            p.spawn((
                AudioPlayer::new(sounds.crate_drag.clone()),
                PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
                LoopVoice { base: 0.5 },
            ));
        });
    let cable = materials.add(StandardMaterial { base_color: Color::srgb(0.08, 0.08, 0.09), metallic: 0.5, ..default() });
    let cyl = meshes.add(Cylinder::new(CRATE_CABLE_RADIUS.get(), 1.0));
    for k in 0..CRATE_CABLE_SEGMENTS.get() {
        commands.spawn((Mesh3d(cyl.clone()), MeshMaterial3d(cable.clone()), Transform::default(), TowCable(k), TruckEventThing));
    }
}

/// Physique de la caisse tractée : câble, gravité, frottement (plus fort
/// dans la boue, qu'elle laboure), murs, et chocs avec les voitures
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_tow_crate(
    time: Res<Time>,
    mut commands: Commands,
    mut ground: ResMut<Ground>,
    sounds: Res<TruckSounds>,
    settings: Res<Settings>,
    listener: Res<Listener>,
    mut crates: Query<(&mut TowCrate, &mut Transform), (Without<TowCable>, Without<DrivenCar>, Without<RemoteCar>)>,
    mut cables: Query<(&TowCable, &mut Transform), (Without<TowCrate>, Without<DrivenCar>, Without<RemoteCar>)>,
    mut cars: Query<
        (Entity, &mut Transform, &mut VehicleBody, &CarModel, &mut Health, &mut Lives, &mut ActiveEffects, &mut CarAudioState),
        (With<DrivenCar>, Without<TowCrate>, Without<TowCable>),
    >,
    remotes: Query<(&Transform, &RemoteMotion, &RemoteCar), (Without<TowCrate>, Without<TowCable>, Without<DrivenCar>)>,
    mut impacts: EventWriter<VehicleImpact>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok((mut c, mut tf)) = crates.get_single_mut() else { return };
    let Some(obs) = ground.obstacles.first().cloned() else { return };
    let h = hitch(&obs);
    let half = CRATE_SIZE.get() * 0.5;
    let r = CRATE_SIZE.get() * 0.6; // rayon de choc
    if dt > 0.0 {
        let substeps = 2;
        let sdt = dt / substeps as f32;
        for _ in 0..substeps {
            let prev = tf.translation;
            c.vel.y -= 9.8 * sdt;
            tf.translation += c.vel * sdt;
            // câble : jamais plus loin que sa longueur
            let d = tf.translation - h;
            if d.length() > CRATE_CABLE_LEN.get() {
                tf.translation = h + d.normalize() * CRATE_CABLE_LEN.get();
            }
            // sol : la caisse touche par son coin (ou sa face) le plus bas
            let ext = support_half_height(tf.rotation, half);
            let p = tf.translation;
            let floor = ground.terrain.height(p.x, p.z) + ext;
            let grounded = p.y <= floor + 0.02;
            if p.y < floor {
                tf.translation.y = floor;
            }
            // murs de la piste
            if let Some((at, _)) = layout().wall_clamp(tf.translation.xz(), half + 0.1) {
                tf.translation.x = at.x;
                tf.translation.z = at.y;
            }
            let before = c.vel;
            c.vel = (tf.translation - prev) / sdt;
            if grounded {
                // frottement : glisse sur le béton, freinée par la boue
                let soft = soil_softness_at(p.xz());
                let drag = CRATE_GROUND_DRAG.get() * (0.5 + 0.6 * soft);
                let k = (-drag * sdt).exp();
                let slide = Vec3::new(c.vel.x, 0.0, c.vel.z);
                c.vel.x *= k;
                c.vel.z *= k;
                c.vel.y = c.vel.y.max(0.0);
                // le frottement au ras du sol la fait basculer vers l'avant
                // (et le choc d'une retombée la fait rebondir de travers)
                let fall = (before.y.min(0.0)).abs();
                c.spin += Vec3::Y.cross(slide) * (1.0 - k) / half * CRATE_TUMBLE.get();
                if fall > 2.0 {
                    let wobble = Vec3::new(slide.z, 0.0, -slide.x).normalize_or(Vec3::X);
                    c.spin += wobble * fall * 0.15;
                }
                // posée : elle retombe à plat sur la face la plus proche du sol
                let (axis, _) = flattest_face(tf.rotation);
                let err = axis.cross(Vec3::Y);
                c.spin += err * CRATE_SETTLE.get() * sdt;
                c.spin *= (-CRATE_SPIN_DAMP_GROUND.get() * sdt).exp();
            } else {
                c.spin *= (-0.3 * sdt).exp();
            }
            let turn = c.spin * sdt;
            if turn.length_squared() > 1e-10 {
                tf.rotation = (Quat::from_scaled_axis(turn) * tf.rotation).normalize();
            }
        }
        // sillon dans la boue (seulement quand elle avance vraiment : traîner
        // sur place ne creuse pas indéfiniment)
        let here = tf.translation.xz();
        let ext = support_half_height(tf.rotation, half);
        let on_ground = tf.translation.y <= ground.terrain.height(here.x, here.y) + ext + 0.05;
        match c.last_groove {
            None => c.last_groove = Some(here),
            Some(last) => {
                let moved = here.distance(last);
                if moved >= 0.25 {
                    c.last_groove = Some(here);
                    if on_ground && moved < 3.0 {
                        ground.terrain.dig(here.x, here.y, half * 1.1, moved * CRATE_GROOVE_PER_METER.get(), 0.18, moved * 0.8, 0.01);
                    }
                }
            }
        }
        for v in c.hit_cd.values_mut() {
            *v -= dt;
        }
    }
    // Chocs avec les voitures simulées ici (dégâts) et celles des autres
    // joueurs (elles poussent la caisse)
    let cp = tf.translation;
    for (e, mut ctf, mut body, model, mut health, mut lives, mut effects, mut snd) in &mut cars {
        let dims = car_dims(model.0);
        let Some((n, depth)) = crate_contact(&ctf, &dims, cp, r) else { continue };
        // la caisse (moins lourde) recule davantage que la voiture
        let w_crate = 1.0 / (1.0 + CRATE_MASS.get());
        tf.translation += n * depth * w_crate;
        ctf.translation -= n * depth * (1.0 - w_crate);
        let rel = (c.vel - body.vel).dot(n); // < 0 : elles se rapprochent
        if rel < 0.0 {
            let j = -(1.0 + 0.3) * rel / (1.0 / CRATE_MASS.get() + 1.0);
            c.vel += n * (j / CRATE_MASS.get());
            body.vel -= n * j;
            // le coup la fait tourner : il porte rarement pile au centre
            let arm = Vec3::new(-n.x * half, (ctf.translation.y + 0.3 - cp.y).clamp(-half, half), -n.z * half);
            c.spin += arm.cross(n * j) / (CRATE_MASS.get() * half * half) * 0.6;
        }
        let closing = -rel;
        let cd = c.hit_cd.entry(e).or_insert(0.0);
        if closing >= 2.5 && *cd <= 0.0 {
            *cd = CRATE_HIT_COOLDOWN.get();
            let g = settings.sfx_gain() * listener.gain_at(cp);
            play_at(&mut commands, &sounds.crate_hit, (0.3 + 0.08 * closing).min(1.0) * g, 0.9 + 0.2 * (closing * 0.1).fract());
            let point = cp - n * r;
            impacts.send(VehicleImpact { entity: e, position: point, normal: -n, speed: closing, kind: ImpactKind::Truck });
            // un coup franc de caisse : gros dégâts
            if closing >= CRATE_HIT_SPEED.get() && health.immune <= 0.0 {
                snd.impact = snd.impact.max(BIG_IMPACT_SPEED.get());
                health.hit_by(KILLER_TRUCK);
                if health.damage(CRATE_HIT_DAMAGE.get()) {
                    knock_out(&mut lives, &mut effects);
                }
            }
        }
    }
    for (rtf, motion, remote) in &remotes {
        let dims = car_dims(remote.model);
        let Some((n, depth)) = crate_contact(rtf, &dims, cp, r) else { continue };
        tf.translation += n * depth;
        let rel = (c.vel - Vec3::new(motion.vel.x, 0.0, motion.vel.y)).dot(n);
        if rel < 0.0 {
            c.vel -= n * rel * 1.3;
            let arm = Vec3::new(-n.x * half, (rtf.translation.y + 0.3 - cp.y).clamp(-half, half), -n.z * half);
            c.spin += arm.cross(-n * rel) / (half * half) * 0.4;
        }
    }
    // le câble : une corde en plusieurs morceaux qui pend sous son poids et
    // se pose sur le sol (sans jamais passer dessous)
    let a = h;
    let b = tf.translation + (h - tf.translation).normalize_or_zero() * half;
    let n = CRATE_CABLE_SEGMENTS.get().max(1);
    let seg = CRATE_CABLE_LEN.get() / n as f32;
    let rad = CRATE_CABLE_RADIUS.get() + 0.04;
    let floor_at = |ground: &Ground, p: Vec3| ground.terrain.height(p.x, p.z) + rad;
    if c.rope.len() != n + 1 {
        c.rope = (0..=n).map(|k| a.lerp(b, k as f32 / n as f32)).collect();
        c.rope_prev = c.rope.clone();
    }
    if dt > 0.0 {
        // inertie + pesanteur (un peu amortie : un câble d'acier ne fouette pas)
        for k in 1..n {
            let p = c.rope[k];
            let v = (p - c.rope_prev[k]) * 0.96;
            c.rope_prev[k] = p;
            c.rope[k] = p + v - Vec3::Y * 9.8 * dt * dt;
        }
    }
    c.rope[0] = a;
    c.rope[n] = b;
    for _ in 0..24 {
        // chaque morceau ne peut pas s'allonger (mais le câble peut se
        // détendre : le mou retombe alors au sol au lieu de se plier en l'air)
        for k in 0..n {
            let (p, q) = (c.rope[k], c.rope[k + 1]);
            let d = q - p;
            let l = d.length();
            if l <= seg || l < 1e-5 {
                continue;
            }
            let corr = d * ((l - seg) / l);
            match (k == 0, k + 1 == n) {
                (true, true) => {}
                (true, false) => c.rope[k + 1] -= corr,
                (false, true) => c.rope[k] += corr,
                (false, false) => {
                    c.rope[k] += corr * 0.5;
                    c.rope[k + 1] -= corr * 0.5;
                }
            }
        }
        // le sol : aucun point dessous, ni le milieu d'un morceau
        for k in 1..n {
            let f = floor_at(&ground, c.rope[k]);
            if c.rope[k].y < f {
                c.rope[k].y = f;
            }
        }
        for k in 0..n {
            for t in [0.125_f32, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875] {
                let m = c.rope[k].lerp(c.rope[k + 1], t);
                let below = floor_at(&ground, m) - m.y;
                if below > 0.0 {
                    if k > 0 {
                        c.rope[k].y += below;
                    }
                    if k + 1 < n {
                        c.rope[k + 1].y += below;
                    }
                }
            }
        }
    }
    // posé au sol : il frotte et ne glisse pas tout seul
    for k in 1..n {
        if c.rope[k].y <= floor_at(&ground, c.rope[k]) + 0.01 {
            let p = c.rope[k];
            let prev = c.rope_prev[k];
            c.rope_prev[k] = Vec3::new(p.x + (prev.x - p.x) * 0.5, prev.y, p.z + (prev.z - p.z) * 0.5);
        }
    }
    for (cable, mut ctf) in &mut cables {
        let k = cable.0.min(n - 1);
        let (p, q) = (c.rope[k], c.rope[k + 1]);
        let d = q - p;
        let l = d.length().max(0.01);
        ctf.translation = (p + q) * 0.5;
        ctf.rotation = Quat::from_rotation_arc(Vec3::Y, d / l);
        // (un poil plus long : pas de jour aux jointures)
        ctf.scale = Vec3::new(1.0, l + CRATE_CABLE_RADIUS.get() * 2.0, 1.0);
    }
}

/// Demi-hauteur de la caisse tournée : distance du centre à son point le
/// plus bas (coin, arête ou face)
fn support_half_height(rot: Quat, half: f32) -> f32 {
    half * ((rot * Vec3::X).y.abs() + (rot * Vec3::Y).y.abs() + (rot * Vec3::Z).y.abs())
}

/// La face de la caisse la plus tournée vers le ciel : son axe (monde, du
/// côté du ciel) et à quel point elle l'est (1 = pile à plat)
fn flattest_face(rot: Quat) -> (Vec3, f32) {
    let mut best = (Vec3::Y, -1.0);
    for a in [Vec3::X, Vec3::Y, Vec3::Z] {
        let w = rot * a;
        let w = if w.y < 0.0 { -w } else { w };
        if w.y > best.1 {
            best = (w, w.y);
        }
    }
    best
}

/// Contact entre la caisse (boule de rayon `r` en `p`) et la caisse d'une
/// voiture : direction (de la voiture vers la caisse) et enfoncement
fn crate_contact(car: &Transform, dims: &CarDims, p: Vec3, r: f32) -> Option<(Vec3, f32)> {
    let local = car.compute_affine().inverse().transform_point3(p);
    let (hw, bottom, top, front, rear) = dims.body;
    let top = top.max(dims.roof.1);
    let closest = Vec3::new(local.x.clamp(-hw, hw), local.y.clamp(bottom, top), local.z.clamp(front, rear));
    let d = local - closest;
    let dist = d.length();
    if dist >= r {
        return None;
    }
    let n_local = if dist > 1e-4 {
        d / dist
    } else {
        // centre dedans : on sort par le côté le plus proche
        if hw - local.x.abs() < (rear - local.z).min(local.z - front) {
            Vec3::X * local.x.signum()
        } else if rear - local.z < local.z - front {
            Vec3::Z
        } else {
            Vec3::NEG_Z
        }
    };
    let mut n = car.rotation * n_local;
    n.y = n.y.max(0.0) * 0.3;
    Some((n.normalize_or(Vec3::X), r - dist))
}

/// Fumée lourde larguée derrière le plateau, et flaques d'huile lâchées
/// régulièrement, selon l'événement en cours
pub(crate) fn truck_event_emitters(
    time: Res<Time>,
    mut commands: Commands,
    mut ev: ResMut<TruckEvent>,
    mut net: ResMut<Net>,
    ground: Res<Ground>,
    fx: Res<FxAssets>,
    mut smoke_mat: Local<Option<Handle<StandardMaterial>>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs();
    let Some(kind) = ev.active else { return };
    if dt <= 0.0 {
        return;
    }
    let Some(obs) = ground.obstacles.first() else { return };
    let fwd = Vec3::new(obs.forward().x, 0.0, obs.forward().y);
    let right = Vec3::new(obs.right().x, 0.0, obs.right().y);
    match kind {
        TruckEventKind::Fumee => {
            let mat = smoke_mat
                .get_or_insert_with(|| {
                    materials.add(StandardMaterial {
                        base_color: Color::srgba(0.32, 0.32, 0.34, 0.88),
                        alpha_mode: AlphaMode::Blend,
                        perceptual_roughness: 1.0,
                        ..default()
                    })
                })
                .clone();
            ev.smoke_timer -= dt;
            while ev.smoke_timer <= 0.0 {
                ev.smoke_timer += TRUCK_SMOKE_EVERY.get();
                // derrière le plateau, au-dessus des rampes
                let u = rand01(&mut seed) * TRUCK_RAMP_LEN;
                let p2 = obs.anchor + obs.forward() * u;
                let y = obs.base_y + obs.slope * u + 0.4;
                let p = Vec3::new(p2.x, y, p2.y) + right * ((rand01(&mut seed) - 0.5) * 2.0 * TRUCK_HALF_WIDTH);
                // lourde : elle part vers l'arrière et s'étale au ras du sol
                let vel = -fwd * (1.0 + rand01(&mut seed) * 2.0)
                    + right * ((rand01(&mut seed) - 0.5) * 3.0)
                    - Vec3::Y * (0.3 + rand01(&mut seed) * 0.5);
                commands.spawn((
                    Mesh3d(fx.smoke_mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_translation(p).with_scale(Vec3::splat(1.0)),
                    HeavySmoke { age: 0.0, vel, size: TRUCK_SMOKE_SIZE.get() * (0.8 + rand01(&mut seed) * 0.5) },
                    bevy::pbr::NotShadowCaster,
                ));
            }
        }
        TruckEventKind::Huile => {
            ev.oil_timer -= dt;
            if ev.oil_timer <= 0.0 {
                ev.oil_timer = TRUCK_EVENT_OIL_EVERY.get();
                // (seul l'hôte crée les flaques : elles sont envoyées aux autres)
                if matches!(net.role, Role::Host) {
                    let p = obs.anchor - obs.forward() * 1.5;
                    spawn_oil_lasting(&mut net, p, Duration::from_secs_f32(TRUCK_EVENT_OIL_LIFE.get()));
                }
            }
        }
        TruckEventKind::Caisse => {}
    }
}

/// La fumée lourde s'étale, retombe au sol et se dissipe vite
pub(crate) fn animate_heavy_smoke(
    time: Res<Time>,
    mut commands: Commands,
    ground: Res<Ground>,
    mut q: Query<(Entity, &mut HeavySmoke, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (e, mut s, mut tf) in &mut q {
        s.age += dt;
        let k = s.age / TRUCK_SMOKE_LIFE.get();
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let v = s.vel;
        tf.translation += v * dt;
        s.vel *= (-1.5 * dt).exp();
        let floor = ground.terrain.height(tf.translation.x, tf.translation.z) + 0.3;
        if tf.translation.y < floor {
            tf.translation.y = floor;
        }
        // gonfle vite, puis fond (elle se dissipe rapidement)
        let grow = (k / 0.25).min(1.0);
        let fade = if k > 0.6 { 1.0 - (k - 0.6) / 0.4 } else { 1.0 };
        let sz = s.size * (0.4 + 0.6 * grow) * fade;
        tf.scale = Vec3::new(sz, sz * 0.6, sz);
    }
}

/// « Évènement Camion : Caisse (23 s) » sous la barre de vie
pub(crate) fn update_truck_event_text(ev: Res<TruckEvent>, mut q: Query<&mut Text, With<TruckEventText>>) {
    let Ok(mut t) = q.get_single_mut() else { return };
    let want = match ev.active {
        Some(k) => format!("Évènement Camion : {}  ({:.0} s)", k.label(), ev.time_left.max(0.0).ceil()),
        None => String::new(),
    };
    if t.0 != want {
        t.0 = want;
    }
}
