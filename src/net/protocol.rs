//! Réseau : sockets, format des paquets, traitement des messages.

use crate::*;

#[derive(Clone, Copy)]
pub(crate) enum Role {
    Host,
    Client(SocketAddr),
}

pub(crate) struct Peer {
    pub(crate) index: u8,
    pub(crate) last_seen: Instant,
}

#[derive(Resource)]
pub(crate) struct Net {
    /// Port réseau : ouvert seulement quand on crée ou rejoint une partie
    /// (`open_host` / `open_client`), fermé en revenant aux menus
    pub(crate) socket: Option<UdpSocket>,
    pub(crate) role: Role,
    pub(crate) my_index: Option<u8>,
    pub(crate) my_state: CarState,
    /// Hôte uniquement : les clients connectés
    pub(crate) peers: HashMap<SocketAddr, Peer>,
    pub(crate) next_index: u8,
    /// Les autres joueurs (index -> dernier état reçu)
    pub(crate) remote: HashMap<u8, (CarState, Instant)>,
    pub(crate) send_timer: Timer,
    /// Objets en jeu sur la piste : simulés par l'hôte, répliqués aux clients
    pub(crate) oil: Vec<OilSlick>,
    pub(crate) rockets: Vec<RocketObj>,
    pub(crate) next_item_id: u32,
    /// Explosions à traiter localement (cratère, effet, dégâts éventuels)
    /// Explosions à traiter (position, numéro de la voiture qui a tiré)
    pub(crate) booms: Vec<Boom>,
    /// Mines posées (elles restent jusqu'à ce qu'on roule dessus)
    pub(crate) mines: Vec<MineObj>,
    /// Passes demandées depuis la dernière image (mode Foot, chez l'hôte)
    pub(crate) throws: Vec<crate::teams::ball::Throw>,
    /// Voitures qui viennent de subir une attaque au boost sans bouclier :
    /// elles lâchent la balle (mode Foot, chez l'hôte)
    pub(crate) knocks: Vec<u8>,
    /// Coups portés à compter (chez l'hôte), et l'or qu'ils ont rapporté à
    /// chacun depuis le début (Survie 2 ; voir `shop/prizes.rs`)
    pub(crate) strikes: Vec<crate::shop::prizes::Strike>,
    pub(crate) prizes: HashMap<u8, u32>,
    /// Boules des fléaux des autres joueurs, reçues depuis la dernière image
    pub(crate) flails: Vec<crate::items::flail::FlailNews>,
    /// Modificateurs des autres joueurs (Survie 2 ; voir `shop`)
    pub(crate) perks: HashMap<u8, u64>,
    /// ... leurs voxels perdus, par joueur et par part de liste, et ceux des
    /// nôtres qu'on nous demande (numéro, voiture)
    pub(crate) loot: HashMap<(u8, u8), crate::shop::loot::LootList>,
    pub(crate) claims: Vec<(u16, u8)>,
    /// Joueur : dernières nouvelles de l'hôte (camion, équipes ; voir `teams/sync.rs`)
    pub(crate) news: Option<(Vec<f32>, Instant)>,
    /// Réseau actif : en partie multijoueur, et dans le bac à sable d'un salon
    pub(crate) enabled: bool,
    /// Où l'on est : bac à sable, ou telle partie (voir `sandbox/online.rs`)
    pub(crate) world: u8,
    /// Adresse donnée au lancement avec `join <ip>` (préremplie dans l'écran
    /// « Rejoindre une partie »)
    pub(crate) launch_join: Option<String>,
    /// Nos tours bouclés (envoyés avec notre état : mode Course)
    pub(crate) my_laps: u8,
    /// Hôte : état des PNJ qu'il simule (envoyés avec les positions des joueurs)
    pub(crate) bot_states: HashMap<u8, CarState>,
}

impl Net {
    pub(crate) fn new() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let launch_join = match args.get(1).map(String::as_str) {
            Some("join") => args.get(2).cloned(),
            _ => None,
        };
        Net {
            socket: None,
            role: Role::Host,
            my_index: Some(0),
            my_state: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            peers: HashMap::new(),
            next_index: 1,
            remote: HashMap::new(),
            send_timer: Timer::from_seconds(1.0 / SEND_HZ, TimerMode::Repeating),
            oil: Vec::new(),
            rockets: Vec::new(),
            next_item_id: 0,
            booms: Vec::new(),
            strikes: Vec::new(),
            prizes: HashMap::new(),
            flails: Vec::new(),
            perks: HashMap::new(),
            loot: HashMap::new(),
            claims: Vec::new(),
            mines: Vec::new(),
            throws: Vec::new(),
            knocks: Vec::new(),
            news: None,
            enabled: false,
            world: 0,
            launch_join,
            my_laps: 0,
            bot_states: HashMap::new(),
        }
    }

    /// Ouvre le port pour héberger une partie
    pub(crate) fn open_host(&mut self) -> Result<(), String> {
        self.close();
        let socket = UdpSocket::bind(format!("0.0.0.0:{PORT}"))
            .map_err(|e| format!("Impossible d'ouvrir le port UDP {PORT} ({e}). Une autre partie est peut-être déjà ouverte sur ce PC."))?;
        socket.set_nonblocking(true).map_err(|e| e.to_string())?;
        self.socket = Some(socket);
        self.role = Role::Host;
        self.my_index = Some(0);
        self.next_index = 1;
        Ok(())
    }

    /// Ouvre un port (numéro libre) pour rejoindre l'hôte à cette adresse
    pub(crate) fn open_client(&mut self, host: SocketAddr) -> Result<(), String> {
        self.close();
        let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("Impossible d'ouvrir un port UDP ({e})"))?;
        socket.set_nonblocking(true).map_err(|e| e.to_string())?;
        self.socket = Some(socket);
        self.role = Role::Client(host);
        self.my_index = None;
        Ok(())
    }

    /// Ferme le port et oublie tout ce qui concerne la partie en réseau
    pub(crate) fn close(&mut self) {
        self.socket = None;
        (self.enabled, self.world) = (false, 0);
        self.role = Role::Host;
        self.my_index = Some(0);
        self.peers.clear();
        self.remote.clear();
        self.oil.clear();
        self.rockets.clear();
        self.booms.clear();
        self.mines.clear();
        self.bot_states.clear();
        self.throws.clear();
        self.knocks.clear();
        self.strikes.clear();
        self.prizes.clear();
        self.perks.clear();
        self.loot.clear();
        self.claims.clear();
        self.news = None;
    }

    /// Envoie un paquet (rien si le port est fermé)
    pub(crate) fn send(&self, msg: &[u8], to: SocketAddr) {
        if let Some(s) = &self.socket {
            let _ = s.send_to(msg, to);
        }
    }
}

/// Taille d'un état de voiture sur le réseau (10 nombres de 4 octets)
pub(crate) const STATE_BYTES: usize = 40;

pub(crate) fn write_state(out: &mut Vec<u8>, s: &CarState) {
    for v in s {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

pub(crate) fn read_state(b: &[u8]) -> CarState {
    let f = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    [f(0), f(4), f(8), f(12), f(16), f(20), f(24), f(28), f(32), f(36)]
}

/// Un état abîmé (nombre infini, rotation vide) ferait disparaître la voiture,
/// et tout ce qu'elle touche
fn sound(s: &CarState) -> bool {
    s.iter().all(|v| v.is_finite()) && s[3..7].iter().any(|v| v.abs() > 0.01)
}

pub(crate) fn handle_packet(net: &mut Net, data: &[u8], from: SocketAddr) {
    let Some(&tag) = data.first() else { return };
    let body = &data[1..];
    let is_host = matches!(net.role, Role::Host);
    // (dans le bac à sable, il n'y a que des voitures)
    if net.world == WORLD_SANDBOX && !matches!(tag, TAG_STATE | TAG_SNAPSHOT) {
        return;
    }

    match (is_host, tag) {
        // (les joueurs arrivent par la salle d'attente : voir net/lobby.rs)
        // ── Hôte : un client envoie sa position ──
        (true, TAG_STATE) if body.len() > STATE_BYTES => {
            if let Some(peer) = net.peers.get_mut(&from) {
                peer.last_seen = Instant::now();
                let index = peer.index;
                // (lui au bac, nous en course : on ne se voit pas)
                let state = read_state(&body[1..]);
                if body[0] == net.world && sound(&state) {
                    net.remote.insert(index, (state, Instant::now()));
                }
            }
        }
        // ── Client : positions de tous les joueurs ──
        (false, TAG_SNAPSHOT) if body.first() == Some(&net.world) => {
            let body = &body[1..];
            // (bac : un PNJ retiré par l'hôte disparaît aussitôt)
            if net.world == WORLD_SANDBOX {
                net.remote.retain(|n, _| body.chunks_exact(STATE_BYTES + 1).any(|c| c[0] == *n));
            }
            for chunk in body.chunks_exact(STATE_BYTES + 1) {
                let index = chunk[0];
                let state = read_state(&chunk[1..]);
                if Some(index) != net.my_index && sound(&state) {
                    net.remote.insert(index, (state, Instant::now()));
                }
            }
        }
        // ── Joueur : le camion et la partie en équipes, vus par l'hôte ──
        (false, TAG_NEWS) => {
            let numbers = body.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            net.news = Some((numbers, Instant::now()));
        }
        // ── Les boules des fléaux (un joueur ne parle que de la sienne) ──
        (host, TAG_FLAIL) => {
            let from = net.peers.get(&from).map(|p| p.index);
            let me = net.my_index;
            let mut news = crate::items::flail::read_flails(body);
            for n in &mut news {
                (n.3, n.4) = crate::sphere::wired(crate::sphere::from_wire, n.3, n.4);
            }
            net.flails.extend(news.into_iter().filter(|n| if host { Some(n.0) == from } else { Some(n.0) != me }));
        }
        // ── Les modificateurs de chacun (un joueur ne parle que des siens) ──
        (host, TAG_PERKS) => {
            let from = net.peers.get(&from).map(|p| p.index);
            for (slot, taken) in crate::shop::read_perks(body) {
                if if host { Some(slot) == from } else { Some(slot) != net.my_index } {
                    net.perks.insert(slot, taken);
                }
            }
        }
        (_, TAG_PRIZES) => crate::shop::prizes::receive(net, body, from),
        (_, TAG_LOOT) => crate::shop::loot::receive(net, data, from),
        // ── Hôte : un joueur utilise un objet (huile ou roquette) ──
        (true, TAG_USE_ITEM) if body.len() >= 17 => {
            let subtype = body[0];
            let f = |i: usize| f32::from_le_bytes(body[i..i + 4].try_into().unwrap());
            let pos = Vec2::new(f(1), f(5));
            let (pos, dir) = crate::sphere::from_wire_dir(pos, Vec2::new(f(9), f(13)));
            let style = body.get(17).copied().unwrap_or(0);
            // (le tireur : le joueur qui a envoyé la demande)
            let owner = net.peers.get(&from).map_or(KILLER_NONE, |p| p.index);
            spawn_item(net, subtype, pos, dir, style, owner);
        }
        // ── Hôte : un joueur signale qu'il vient d'être touché par une roquette ──
        (true, TAG_HIT) if body.len() >= 4 => {
            let id = u32::from_le_bytes(body[0..4].try_into().unwrap());
            net.rockets.retain(|r| r.id != id);
        }
        // ── Hôte : un joueur a roulé sur une mine ──
        (true, TAG_MINE) if body.len() >= 5 => {
            let id = u32::from_le_bytes(body[0..4].try_into().unwrap());
            // (seulement pour sa propre voiture)
            let victim = net.peers.get(&from).map_or(KILLER_NONE, |p| p.index);
            if victim != KILLER_NONE {
                host_trigger_mine(net, id, victim);
            }
        }
        // ── Client : une roquette a explosé ──
        (false, TAG_BOOM) if body.len() >= 8 => {
            let f = |i: usize| f32::from_le_bytes(body[i..i + 4].try_into().unwrap());
            let owner = body.get(8).copied().unwrap_or(KILLER_NONE);
            let mine = (body.get(9) == Some(&1)).then(|| body.get(10).copied().unwrap_or(KILLER_NONE));
            net.booms.push(Boom { pos: crate::sphere::from_wire(Vec2::new(f(0), f(4))).0, owner, mine, id: body.get(11..15).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap())) });
        }
        // ── Client : liste à jour des flaques d'huile et des roquettes ──
        (false, TAG_ITEMS) => {
            let mut i = 0usize;
            let f = |b: &[u8], i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());

            let Some(&oil_count) = body.get(i) else { return };
            i += 1;
            let mut oil = Vec::new();
            for _ in 0..oil_count {
                if body.len() < i + 22 {
                    break;
                }
                let id = u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
                let (pos, dir) = crate::sphere::from_wire_dir(Vec2::new(f(body, i + 4), f(body, i + 8)), Vec2::new(f(body, i + 12), f(body, i + 16)));
                oil.push(OilSlick { id, pos, dir, kind: OilKind::from_number(body[i + 20]), spawned: Instant::now(), life: OIL_LIFETIME.get(), size: body[i + 21] as f32 / 50.0, owner: KILLER_NONE, wear: default() });
                i += 22;
            }
            net.oil = oil;

            let Some(&rocket_count) = body.get(i) else { return };
            i += 1;
            let mut rockets = Vec::new();
            for _ in 0..rocket_count {
                if body.len() < i + 21 {
                    break;
                }
                let id = u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
                let pos = Vec2::new(f(body, i + 4), f(body, i + 8));
                let (pos, dir) = crate::sphere::from_wire_dir(pos, Vec2::new(f(body, i + 12), f(body, i + 16)));
                let (style, tier) = unpack_rocket(body[i + 20]);
                rockets.push(RocketObj { id, pos, dir, spawned: Instant::now(), style, owner: KILLER_NONE, tier, target: None, blind: None });
                i += 21;
            }
            net.rockets = rockets;

            // mines (absentes : rien de neuf)
            let Some(&mine_count) = body.get(i) else { return };
            i += 1;
            let mut mines = Vec::new();
            for _ in 0..mine_count {
                if body.len() < i + 13 {
                    break;
                }
                let id = u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
                let pos = crate::sphere::from_wire(Vec2::new(f(body, i + 4), f(body, i + 8))).0;
                mines.push(MineObj { id, pos, owner: body[i + 12] });
                i += 13;
            }
            net.mines = mines;
        }
        _ => {}
    }
}

/// État réseau d'une voiture : position, rotation complète, état
pub(crate) fn make_state(tf: &Transform, status: f32, model: u8, lights: bool) -> CarState {
    make_state_boost(tf, status, model, lights, false)
}

/// Même chose, en disant si la voiture est sous booster (les autres doivent
/// le savoir : un choc au boost projette la voiture percutée). Codé dans la
/// valeur du modèle, avec les autres options (`STATE_..._FLAG`, un bit chacune).
pub(crate) fn make_state_boost(tf: &Transform, status: f32, model: u8, lights: bool, boosting: bool) -> CarState {
    // (planète : dans le repère commun à tous)
    let tf = crate::sphere::wired_place(crate::sphere::to_wire, tf);
    let p = tf.translation;
    let q = tf.rotation;
    let m = model as f32 + if boosting { STATE_BOOST_FLAG } else { 0.0 } + if lights { STATE_LIGHTS_FLAG } else { 0.0 };
    // (le 10e nombre, les tours bouclés, est ajouté à l'envoi : `net_send`)
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, status, m, 0.0]
}

/// Place d'une voiture d'après son état réseau
pub(crate) fn state_place(s: &CarState) -> Transform {
    let tf = Transform::from_xyz(s[0], s[1], s[2]).with_rotation(Quat::from_xyzw(s[3], s[4], s[5], s[6]).normalize());
    crate::sphere::wired_place(crate::sphere::from_wire, &tf)
}

fn state_flag(s: &CarState, flag: f32) -> bool {
    (s[8].max(0.0) as u32) & (flag as u32) != 0
}

/// Modèle de voiture et booster, d'après l'état réseau
pub(crate) fn model_and_boost(s: &CarState) -> (u8, bool) {
    let m = (s[8].max(0.0) as u32) % STATE_BOOST_FLAG as u32;
    ((m as u8).min(car_count().saturating_sub(1)), state_flag(s, STATE_BOOST_FLAG))
}

/// La voiture est-elle sous bouclier ?
pub(crate) fn state_shielded(s: &CarState) -> bool {
    state_flag(s, STATE_SHIELD_FLAG)
}

/// Lâche-t-elle de la fumée ?
pub(crate) fn state_smoking(s: &CarState) -> bool {
    state_flag(s, STATE_SMOKE_FLAG)
}

/// Accélère-t-elle ?
pub(crate) fn state_gas(s: &CarState) -> bool {
    state_flag(s, STATE_GAS_FLAG)
}

/// Ses roues arrière patinent-elles ?
pub(crate) fn state_spinning(s: &CarState) -> bool {
    state_flag(s, STATE_SPIN_FLAG)
}

/// Garée à la boutique (Survie 2) : on passe à travers
pub(crate) fn state_parked(s: &CarState) -> bool {
    state_flag(s, STATE_PARKED_FLAG)
}

/// L'emote qu'elle joue (0 : aucune)
pub(crate) fn state_emote(s: &CarState) -> u8 {
    (s[8].max(0.0) as u32 / STATE_EMOTE_STEP as u32 & 7) as u8
}

/// Ses phares sont-ils allumés ?
pub(crate) fn state_lights(s: &CarState) -> bool {
    state_flag(s, STATE_LIGHTS_FLAG)
}

/// L'état réseau d'une voiture code aussi l'état de ses pièces :
/// statut + 10 × pièces (voir `CarDamage`). Statut seul :
pub(crate) fn status_base(s: f32) -> f32 {
    s.rem_euclid(10.0)
}

/// État des pièces codé dans le statut réseau d'une voiture
pub(crate) fn damage_mask_of(s: f32) -> u16 {
    ((s / 10.0).floor().max(0.0) as u16) & DMG_ALL
}
