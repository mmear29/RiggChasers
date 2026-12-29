//! Événements du camion : toutes les `TRUCK_EVENT_INTERVAL` secondes, le
//! camion klaxonne, accélère un peu et lance pendant `TRUCK_EVENT_DURATION`
//! secondes un événement tiré au sort (sac mélangé : voir `draw`) :
//! - Caisse : il traîne une caisse métallique au bout d'un câble ; elle
//!   laboure la boue, et un coup franc de caisse fait `CRATE_HIT_DAMAGE` PV ;
//! - Fumée : une fumée épaisse et lourde, larguée derrière le plateau, qui
//!   masque les rampes (et se dissipe vite) ;
//! - Huile : il lâche une flaque d'huile toutes les `TRUCK_EVENT_OIL_EVERY`
//!   secondes (elles sèchent en `TRUCK_EVENT_OIL_LIFE` secondes) ;
//! - Invisible : on ne voit plus le camion, seulement ses fumées, la boue et
//!   les étincelles de ses rampes ; on l'entend toujours (truck/splash.rs) ;
//! - ×2, l'événement spécial : une minute à double vitesse, récompenses
//!   doublées (`TruckEvent::reward`), lame de chasse-neige (truck/plough.rs) ;
//! - Essence : il s'arrête faire le plein à une borne (truck/pump.rs).
//! Pendant l'événement, les soins du plateau sont multipliés par
//! `TRUCK_EVENT_HEAL_MULT`. Tout est réglable dans `config/tuning.rs`.

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TruckEventKind {
    Caisse,
    Fumee,
    Huile,
    Invisible,
    Double,
    Essence,
}

impl TruckEventKind {
    /// Tous, dans l'ordre des raccourcis d'essai (1, 2, 3...) et du réseau
    pub(crate) const ALL: [TruckEventKind; 6] =
        [TruckEventKind::Caisse, TruckEventKind::Fumee, TruckEventKind::Huile, TruckEventKind::Invisible, TruckEventKind::Double, TruckEventKind::Essence];

    /// Peut-il être tiré au sort ? (réglages du menu F1)
    fn enabled(self) -> bool {
        match self {
            TruckEventKind::Caisse => TRUCK_EVENT_CRATE_ON.get(),
            TruckEventKind::Fumee => TRUCK_EVENT_SMOKE_ON.get(),
            TruckEventKind::Huile => TRUCK_EVENT_OIL_ON.get(),
            TruckEventKind::Invisible => TRUCK_EVENT_GHOST_ON.get(),
            TruckEventKind::Double => TRUCK_EVENT_DOUBLE_ON.get(),
            TruckEventKind::Essence => TRUCK_EVENT_FUEL_ON.get(),
        }
    }

    fn duration(self) -> f32 {
        match self {
            TruckEventKind::Double => DOUBLE_DURATION.get(),
            // (le décompte ne part qu'une fois le camion arrêté)
            TruckEventKind::Essence => PUMP_FILL_TIME.get() + PUMP_RISE_TIME.get(),
            _ => TRUCK_EVENT_DURATION.get(),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            TruckEventKind::Caisse => "Caisse",
            TruckEventKind::Fumee => "Fumée",
            TruckEventKind::Huile => "Huile",
            TruckEventKind::Invisible => "Invisible",
            TruckEventKind::Double => "×2",
            TruckEventKind::Essence => "Essence",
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
    /// Le klaxon sonne : temps depuis qu'il a commencé (s). Les cheminées
    /// crachent en rythme (fx/smoke.rs), qui l'efface à la fin du son.
    pub(crate) horn: Option<f32>,
    /// Temps depuis le début de l'événement en cours (s)
    pub(crate) age: f32,
    /// Événement à lancer tout de suite (banc d'essai)
    pub(crate) forced: Option<TruckEventKind>,
    /// Essence : où le camion s'arrête (place le long du circuit), et de quel
    /// côté est la borne (1 : droite, -1 : gauche)
    pub(crate) pump: Option<(f32, f32)>,
    /// Essence : il est arrêté à la borne
    pub(crate) parked: bool,
    /// Les événements qui restent dans le sac, le dernier sorti, le hasard
    bag: Vec<TruckEventKind>,
    last: Option<TruckEventKind>,
    seed: u32,
    epoch: Option<u32>,
    oil_timer: f32,
    smoke_timer: f32,
}

impl TruckEvent {
    /// Le camion est invisible
    pub(crate) fn ghost(&self) -> bool {
        self.active == Some(TruckEventKind::Invisible)
    }

    /// Multiplicateur des effets du camion pendant un événement (soins...)
    pub(crate) fn mult(&self, base: f32) -> f32 {
        if self.active.is_some() { base } else { 1.0 }
    }

    /// Multiplicateur de TOUT ce qu'on gagne en tenant sur le camion : soins,
    /// secondes, buts... Une nouvelle récompense doit être multipliée par ça.
    pub(crate) fn reward(&self) -> f32 {
        if self.active == Some(TruckEventKind::Double) { DOUBLE_REWARD.get() } else { 1.0 }
    }

    /// Multiplicateur de la vitesse du camion
    pub(crate) fn speed(&self) -> f32 {
        match self.active {
            Some(TruckEventKind::Double) => DOUBLE_SPEED.get(),
            Some(TruckEventKind::Essence) => 1.0,
            _ => self.mult(TRUCK_EVENT_SPEED_MULT.get()),
        }
    }

    /// Temps restant à afficher (s)
    pub(crate) fn countdown(&self) -> f32 {
        let after = if self.active == Some(TruckEventKind::Essence) { PUMP_RISE_TIME.get() } else { 0.0 };
        (self.time_left - after).max(0.0)
    }

    /// Tire un événement au hasard parmi `kinds`, comme dans un sac : chacun
    /// sort une fois avant que le sac soit rempli de nouveau, dans un autre
    /// ordre, et jamais deux fois de suite le même.
    fn draw(&mut self, kinds: &[TruckEventKind]) -> Option<TruckEventKind> {
        self.bag.retain(|k| kinds.contains(k));
        if self.bag.is_empty() {
            self.bag = kinds.to_vec();
            for k in (1..self.bag.len()).rev() {
                let other = (crate::ai::steering::bot_rand(&mut self.seed) * (k + 1) as f32) as usize;
                self.bag.swap(k, other.min(k));
            }
            // (on tire par la fin : le dernier sorti va au début)
            if self.bag.len() > 1 && self.bag.last().copied() == self.last {
                self.bag.rotate_right(1);
            }
        }
        self.last = self.bag.pop();
        self.last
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

impl TowCrate {
    /// Sphère : le repère à plat a bougé, le câble avec lui
    pub(crate) fn carry(&mut self, at: impl Fn(Vec3) -> Vec3) {
        for p in self.rope.iter_mut().chain(&mut self.rope_prev) {
            *p = at(*p);
        }
        self.last_groove = None;
    }
}

/// Le câble (deux morceaux, il pend un peu quand il n'est pas tendu)
#[derive(Component)]
pub(crate) struct TowCable(usize);

/// Ce qui appartient à l'événement en cours (retiré à la fin)
#[derive(Component)]
pub(crate) struct TruckEventThing;

/// Point d'attache du câble : sous l'arrière du plateau, entre les rampes
fn hitch(obs: &Obstacle) -> Vec3 {
    let u = TRUCK_RAMP_LEN;
    let p = obs.anchor + obs.forward() * u;
    Vec3::new(p.x, obs.base_y + obs.slope * u + TRUCK_BED_BOTTOM + 0.15, p.y)
}

fn interval(settings: &Settings) -> f32 {
    if settings.fast_truck_events && testing() { TRUCK_EVENT_TEST_INTERVAL.get() } else { TRUCK_EVENT_INTERVAL.get() }
}

/// Décompte, tirage au sort, début et fin des événements
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_truck_events(
    time: Res<Time>,
    mut commands: Commands,
    mut ev: ResMut<TruckEvent>,
    mut heal: ResMut<HealSlot>,
    (setup, news): (Res<MatchSetup>, Res<crate::teams::sync::HostNews>),
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    settings: Res<Settings>,
    sounds: Res<TruckSounds>,
    ground: Res<Ground>,
    truck: Query<(Entity, &Truck)>,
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
        // (le sac continue d'une manche à l'autre ; vrai hasard, sauf graine
        // imposée par le banc d'essai)
        let old = std::mem::take(&mut *ev);
        let (bag, last, seed) = match (setup.seed, old.seed) {
            (Some(s), _) => (Vec::new(), None, s.wrapping_mul(2_654_435_761) | 1),
            (None, 0) => (Vec::new(), None, crate::ai::seed_from_clock().wrapping_mul(2_654_435_761) | 1),
            (None, s) => (old.bag, old.last, s),
        };
        *ev = TruckEvent { epoch: Some(setup.epoch), next_in: interval(&settings), forced: old.forced, bag, last, seed, ..default() };
    }
    let dt = time.delta_secs();
    // (en réseau, la partie continue pendant qu'on est dans les paramètres)
    let on = in_match(screen.get(), &ret);
    if *screen.get() == AppState::GameOver || !on || dt <= 0.0 {
        return;
    }
    // chez un joueur en réseau, c'est l'hôte qui décide de tout
    let news = news.truck;
    if let Some(t) = ev.horn.as_mut() {
        *t += dt;
    }
    // l'option de test raccourcit l'attente en cours
    ev.next_in = ev.next_in.min(interval(&settings));
    match ev.active {
        Some(kind) => {
            ev.age += dt;
            // (en route vers la borne, le temps ne compte pas encore ; s'il
            // n'arrive jamais, il compte quand même)
            let waits = kind == TruckEventKind::Essence && !ev.parked && ev.age < 12.0;
            ev.time_left = news.map_or(ev.time_left - if waits { 0.0 } else { dt }, |n| n.time_left);
            if news.map_or(ev.time_left <= 0.0, |n| n.event != ev.active) {
                ev.active = None;
                (ev.pump, ev.parked) = (None, false);
                ev.next_in = interval(&settings);
                for e in &things {
                    commands.entity(e).despawn_recursive();
                }
            }
        }
        None => {
            // raccourcis de debug, pendant un essai de circuit seulement (éditeur) :
            // pavé numérique 1 à 6 (ordre de `ALL`), ou 1 à 6 du haut
            // du clavier quand l'option « Événements camion rapides » est cochée
            // (sauf si le profil du joueur s'en sert pour changer de voiture).
            // Ils ne marchent que si aucun événement n'est en cours (on est dans `None`).
            // (ni sur la planète, où 1 à 5 posent la voiture ailleurs)
            let top_row = settings.fast_truck_events && !layout().open && !layout().data.lab && !local_profile.get_single().is_ok_and(|p| p.powers().car_swap);
            let pressed = |(pad, top): &(KeyCode, KeyCode)| testing() && !layout().data.lab && (keys.just_pressed(*pad) || (top_row && keys.just_pressed(*top)));
            const KEYS: [(KeyCode, KeyCode); 6] = [
                (KeyCode::Numpad1, KeyCode::Digit1),
                (KeyCode::Numpad2, KeyCode::Digit2),
                (KeyCode::Numpad3, KeyCode::Digit3),
                (KeyCode::Numpad4, KeyCode::Digit4),
                (KeyCode::Numpad5, KeyCode::Digit5),
                (KeyCode::Numpad6, KeyCode::Digit6),
            ];
            let bench = ev.forced.take();
            let forced = match news {
                Some(n) => n.event,
                None => bench.or_else(|| KEYS.iter().position(pressed).map(|k| TruckEventKind::ALL[k])),
            };
            ev.next_in = news.map_or(ev.next_in - dt, |n| n.next_in);
            if news.is_some() && forced.is_none() {
                return;
            }
            // (le mode en cours peut couper les événements, sauf raccourci de debug)
            if (!active_mode().rules.truck_events || layout().data.lab) && forced.is_none() {
                ev.next_in = ev.next_in.max(1.0);
            } else if ev.next_in <= 0.0 || forced.is_some() {
                // tirage au sort, chez l'hôte seulement
                let kinds: Vec<TruckEventKind> = TruckEventKind::ALL.into_iter().filter(|k| k.enabled()).collect();
                let Some(kind) = forced.or_else(|| ev.draw(&kinds)) else {
                    ev.next_in = interval(&settings);
                    return;
                };
                let Ok((truck_e, truck)) = truck.get_single() else { return };
                ev.count = news.map_or(ev.count + 1, |n| n.count);
                ev.active = Some(kind);
                ev.time_left = news.map_or(kind.duration(), |n| n.time_left);
                ev.age = 0.0;
                ev.parked = false;
                ev.oil_timer = 0.0;
                ev.smoke_timer = 0.0;
                // klaxon pour annoncer l'événement (on l'entend de partout)
                play_at(&mut commands, &sounds.horn, TRUCK_HORN_VOLUME.get() * settings.sfx_gain(), 1.0);
                ev.horn = Some(0.0);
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
                                LoopVoice { base: 0.45 * TRUCK_EVENT_VOLUME.get() },
                                TruckEventThing,
                            ))
                            .id();
                        commands.entity(truck_e).add_child(v);
                    }
                    TruckEventKind::Double => {
                        play_at(&mut commands, &sounds.special, SPECIAL_VOLUME.get() * settings.sfx_gain(), 1.0);
                        spawn_plough(&mut commands, truck_e, &mut meshes, &mut materials);
                    }
                    TruckEventKind::Essence => {
                        // (en réseau, l'hôte dit où)
                        let stop = news.map_or_else(|| Some(choose_stop(truck.angle, &ground)), |n| n.pump);
                        ev.pump = stop;
                        if let Some(stop) = stop {
                            spawn_pump(&mut commands, stop, &ground, &mut meshes, &mut materials);
                        }
                    }
                    TruckEventKind::Huile | TruckEventKind::Invisible => {}
                }
            }
        }
    }
    // soins du plateau renforcés pendant l'événement
    heal.1 = if ev.reward() > 1.0 { ev.reward() } else { ev.mult(TRUCK_EVENT_HEAL_MULT.get()) };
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
                LoopVoice { base: 0.5 * TRUCK_EVENT_VOLUME.get() },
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
            play_at(&mut commands, &sounds.crate_hit, (0.3 + 0.08 * closing).min(1.0) * TRUCK_EVENT_VOLUME.get() * g, 0.9 + 0.2 * (closing * 0.1).fract());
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
pub(crate) fn crate_contact(car: &Transform, dims: &CarDims, p: Vec3, r: f32) -> Option<(Vec3, f32)> {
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
    mut ev: ResMut<TruckEvent>,
    mut net: ResMut<Net>,
    ground: Res<Ground>,
    mut smoke: SmokeMaker,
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
                smoke.puff(SmokeKind::TruckCloud, p, vel + fwd * 3.0, 0.8 + rand01(&mut seed) * 0.4);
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
        TruckEventKind::Caisse | TruckEventKind::Invisible | TruckEventKind::Double | TruckEventKind::Essence => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_sac_melange_les_evenements() {
        let mut orders = std::collections::HashSet::new();
        for seed in 1..40_u32 {
            let mut ev = TruckEvent { seed: seed.wrapping_mul(2_654_435_761) | 1, ..default() };
            let out: Vec<TruckEventKind> = (0..18).filter_map(|_| ev.draw(&TruckEventKind::ALL)).collect();
            assert!(out.windows(2).all(|w| w[0] != w[1]), "deux fois de suite");
            for round in out.chunks(6) {
                assert!(TruckEventKind::ALL.iter().all(|k| round.contains(k)), "un événement manque");
            }
            orders.insert(format!("{:?}", &out[..6]));
        }
        // d'une partie à l'autre, l'ordre change vraiment
        assert!(orders.len() > 30, "{} ordres", orders.len());
        // un seul événement permis : il revient ; aucun : rien
        let mut ev = TruckEvent { seed: 5, ..default() };
        assert!((0..4).all(|_| ev.draw(&[TruckEventKind::Huile]) == Some(TruckEventKind::Huile)));
        assert_eq!(ev.draw(&[]), None);
    }
}
