//! Salle d'attente en réseau (en attendant Steam : adresse IP et port UDP).
//!
//! Déroulé :
//! 1. L'hôte crée la partie (port UDP ouvert) et choisit le circuit et le mode.
//! 2. Un joueur rejoint avec l'adresse de l'hôte. Il envoie sa version du jeu :
//!    une version différente est refusée, avec un message clair des deux côtés.
//! 3. L'hôte envoie régulièrement l'état du salon (joueurs, circuit, mode,
//!    empreintes du contenu). Le joueur demande ce qui lui manque : le
//!    circuit, le mode et la liste des voitures de l'hôte arrivent en
//!    morceaux, vérifiés par leur empreinte. Ils ne servent que le temps de la
//!    partie en réseau : rien n'est écrit sur son disque.
//! 4. Chacun choisit sa voiture et se dit prêt ; l'hôte lance la partie pour tous.
//! 5. Après la partie, l'hôte ramène tout le monde au salon.
//!
//! Intégrité : ce qui vient du réseau passe par les mêmes contrôles que les
//! fichiers (mode sans réglage de conduite, gabarits de voitures bornés,
//! tailles limitées). Seul l'hôte choisit le circuit et le mode, et tous les
//! joueurs ont le profil Joueur.
//!
//! Pour Steam, seul le transport changera (salons et connexions Steam) : les
//! messages resteront les mêmes.

use crate::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub(crate) const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");
/// À augmenter à chaque changement des messages réseau ou des règles de jeu
/// partagées : deux versions différentes ne jouent pas ensemble.
pub(crate) const NET_PROTOCOL: u32 = 36;
/// Joueurs au plus dans une partie (hôte compris)
pub(crate) const MAX_PLAYERS: usize = 8;
/// PNJ au plus dans une partie en réseau (pour l'instant)
pub(crate) const MAX_NET_BOTS: u8 = 2;
/// Envois du salon par seconde
const LOBBY_HZ: f32 = 4.0;
/// Taille d'un morceau de contenu (octets)
const CHUNK: usize = 1000;
/// Morceaux envoyés à chaque demande : à l'aise dans la mémoire de réception
/// d'un PC (64 Ko sous Windows, au-delà les paquets sont perdus)
const BURST: usize = 48;
/// Contenus envoyés par l'hôte, et leur taille maximale : circuit, mode,
/// voitures, config de jeu, bac à sable
pub(crate) const BLOB_KINDS: usize = 5;
pub(crate) const BLOB_NAMES: [&str; BLOB_KINDS] = ["circuit", "mode", "voitures", "config", "bac à sable"];
const BLOB_LIMITS: [usize; BLOB_KINDS] = [1 << 20, 64 << 10, 256 << 10, CONFIG_MAX_BYTES, 1 << 20];
/// Sans réponse de l'hôte après ce délai : on abandonne
const JOIN_TIMEOUT: Duration = Duration::from_secs(6);
// (longs : un PC lent peut rester muet plusieurs secondes en chargeant le circuit)
const HOST_TIMEOUT: Duration = Duration::from_secs(15);
const PEER_TIMEOUT: Duration = Duration::from_secs(15);
/// Départ commun : un joueur qui n'est même pas entré dans la partie après ce
/// délai n'est plus attendu
const ENTER_TIMEOUT: Duration = Duration::from_secs(15);
/// Fichier où l'on retient la dernière adresse rejointe
const NET_FILE: &str = saves!("reseau.json");

/// Un joueur du salon
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct LobbyPlayer {
    pub(crate) index: u8,
    pub(crate) pseudo: String,
    /// Identifiant de sa voiture (dans la liste de l'hôte)
    pub(crate) car: String,
    /// Son allure (Garage), serrée : voir `CarLook::pack`
    #[serde(default)]
    pub(crate) look: PackedLook,
    /// Son emote de victoire (sa place dans `EMOTES` + 1)
    #[serde(default)]
    pub(crate) cheer: u8,
    /// Équipe voulue (0 : au choix du jeu, 1 : bleue, 2 : rouge)
    #[serde(default)]
    pub(crate) team: u8,
    pub(crate) ready: bool,
    /// Il a bien reçu le contenu de l'hôte
    pub(crate) content: bool,
    /// On l'attend encore : il charge la partie (écran de chargement)
    #[serde(default)]
    pub(crate) loading: bool,
}

/// État du salon, envoyé par l'hôte
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub(crate) struct LobbyInfo {
    pub(crate) circuit: String,
    pub(crate) mode: String,
    pub(crate) mode_summary: String,
    /// Empreinte et taille de chaque contenu (circuit, mode, voitures, config)
    pub(crate) hashes: [u64; BLOB_KINDS],
    pub(crate) sizes: [u32; BLOB_KINDS],
    pub(crate) players: Vec<LobbyPlayer>,
    /// PNJ ajoutés par l'hôte (0 : aucun)
    pub(crate) bots: u8,
    /// Leurs noms (bac à sable : au-dessus de leur voiture)
    #[serde(default)]
    pub(crate) bot_names: Vec<String>,
    /// Le mode se joue en équipes
    #[serde(default)]
    pub(crate) teams: bool,
    /// Config de jeu de l'hôte (nom affiché)
    #[serde(default)]
    pub(crate) config: String,
    /// Une partie est en cours
    pub(crate) playing: bool,
    /// Numéro de la partie (augmente à chaque lancement)
    pub(crate) epoch: u32,
    /// Tous les joueurs ont fini de charger cette partie : elle commence
    #[serde(default)]
    pub(crate) go: Option<u32>,
}

#[derive(Serialize, Deserialize)]
struct JoinRequest {
    version: String,
    protocol: u32,
    id: String,
    pseudo: String,
}

#[derive(Serialize, Deserialize)]
struct MeUpdate {
    pseudo: String,
    car: String,
    #[serde(default)]
    look: PackedLook,
    #[serde(default)]
    cheer: u8,
    #[serde(default)]
    team: u8,
    ready: bool,
    content: bool,
    /// Partie jouée (numéro de lancement), avec nos vies et nos tours
    #[serde(default)]
    epoch: Option<u32>,
    /// Dernière partie que nous avons fini de charger
    #[serde(default)]
    loaded: Option<u32>,
    #[serde(default)]
    lives: u8,
    #[serde(default)]
    hp: u8,
    #[serde(default)]
    laps: u32,
    /// Nos dernières morts (numéro, auteur), jusqu'à ce que l'hôte les ait comptées
    #[serde(default)]
    deaths: Vec<(u32, u8)>,
    /// Nos messages de chat pas encore affichés (numéro, texte)
    #[serde(default)]
    says: Vec<(u32, String)>,
}

/// Ce qu'un joueur a signalé à l'hôte pendant la partie (voir `take_reports`)
pub(crate) struct ClientReport {
    pub(crate) index: u8,
    pub(crate) pseudo: String,
    pub(crate) lives: u8,
    pub(crate) hp: u8,
    pub(crate) laps: u32,
    pub(crate) new_deaths: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum LobbyRole {
    /// Pas de partie en réseau
    #[default]
    None,
    /// On héberge la partie
    Host,
    /// On attend la réponse de l'hôte
    Joining,
    /// On est dans le salon d'un hôte
    Client,
}

/// Contenu en cours de réception (client)
struct Assembly {
    hash: u64,
    data: Vec<u8>,
    got: Vec<bool>,
    asked: Instant,
    /// Morceaux demandés qui doivent encore arriver
    left: usize,
}

impl Assembly {
    fn new(hash: u64, total: usize) -> Self {
        let count = total.div_ceil(CHUNK);
        Assembly { hash, data: vec![0; total], got: vec![false; count], asked: Instant::now(), left: count.min(BURST) }
    }

    /// Demande à l'hôte les prochains morceaux qui manquent (taille encore
    /// inconnue : les premiers)
    fn ask(&mut self, kind: usize) -> Vec<u8> {
        let missing: Vec<u16> = (0..self.got.len()).filter(|k| !self.got[*k]).take(BURST).map(|k| k as u16).collect();
        (self.asked, self.left) = (Instant::now(), missing.len());
        let mut m = vec![TAG_BLOB_REQ, kind as u8];
        missing.iter().for_each(|k| m.extend_from_slice(&k.to_le_bytes()));
        m
    }
}

/// Ce que l'hôte sait d'un joueur
struct ClientInfo {
    index: u8,
    pseudo: String,
    car: String,
    look: PackedLook,
    cheer: u8,
    team: u8,
    ready: bool,
    content: bool,
    epoch: Option<u32>,
    loaded: Option<u32>,
    /// Il était prêt au départ : la partie l'attend
    racing: bool,
    lives: u8,
    hp: u8,
    laps: u32,
    /// Morts déjà comptées (dernier numéro), et nouvelles morts (auteurs)
    last_death: u32,
    new_deaths: Vec<u8>,
    /// Messages déjà affichés (dernier numéro)
    last_say: u32,
}

#[derive(Resource, Default)]
pub(crate) struct Lobby {
    pub(crate) role: LobbyRole,
    /// État du salon (construit par l'hôte, reçu par les joueurs)
    pub(crate) info: LobbyInfo,
    /// Notre voiture (identifiant) et si l'on est prêt
    pub(crate) my_car: String,
    pub(crate) my_look: CarLook,
    pub(crate) my_cheer: u8,
    pub(crate) my_team: u8,
    pub(crate) my_ready: bool,
    /// Dernier problème à afficher (refus, hôte parti...)
    pub(crate) error: Option<String>,
    /// Hôte : circuit et mode choisis (identifiants locaux)
    pub(crate) host_circuit: String,
    pub(crate) host_mode: String,
    /// Hôte : jouer avec des PNJ, et combien
    pub(crate) host_npc: bool,
    pub(crate) host_bot_count: u8,
    /// Hôte : annonces à mettre dans le chat (arrivées, départs)
    notices: Vec<String>,
    /// Partie en réseau toute neuve : chat et tableau à vider
    fresh: bool,
    /// Hôte : contenu partagé
    blobs: [Arc<Vec<u8>>; BLOB_KINDS],
    clients: HashMap<SocketAddr, ClientInfo>,
    /// Joueur : contenu reçu, et contenu appliqué à la partie
    asm: [Option<Assembly>; BLOB_KINDS],
    have: [Option<(u64, Arc<Vec<u8>>)>; BLOB_KINDS],
    pub(crate) applied: Option<[u64; BLOB_KINDS]>,
    /// Joueur : partie en cours à notre arrivée (on attend la suivante), et
    /// dernière partie lancée
    pub(crate) skip_epoch: Option<u32>,
    pub(crate) started_epoch: Option<u32>,
    /// Dernière partie chargée ici, et (hôte) heure du départ
    loaded: Option<u32>,
    launched: Option<Instant>,
    timer: f32,
    last_heard: Option<Instant>,
    join_started: Option<Instant>,
}

impl Lobby {
    pub(crate) fn active(&self) -> bool {
        self.role != LobbyRole::None
    }

    /// Avancement de la réception d'un contenu (0 à 1), pour l'affichage
    pub(crate) fn progress(&self, kind: usize) -> f32 {
        if self.have[kind].as_ref().is_some_and(|(h, _)| *h == self.info.hashes[kind]) {
            return 1.0;
        }
        match &self.asm[kind] {
            Some(a) if a.hash == self.info.hashes[kind] && !a.got.is_empty() => a.got.iter().filter(|g| **g).count() as f32 / a.got.len() as f32,
            _ => 0.0,
        }
    }

    /// Notre partie est chargée : on le dit tout de suite aux autres
    pub(crate) fn set_loaded(&mut self) {
        if self.loaded != self.started_epoch {
            self.loaded = self.started_epoch;
            self.timer = f32::INFINITY;
        }
    }

    pub(crate) fn is_loaded(&self) -> bool {
        self.loaded == self.started_epoch
    }

    /// Tous les joueurs ont fini de charger : la partie peut commencer
    pub(crate) fn everyone_loaded(&self) -> bool {
        self.started_epoch.is_some() && self.info.go == self.started_epoch
    }

    /// Hôte : ce joueur nous fait-il encore attendre ?
    fn waits_for(&self, c: &ClientInfo) -> bool {
        let epoch = Some(self.info.epoch);
        let absent = c.epoch != epoch && self.launched.is_none_or(|t| t.elapsed() > ENTER_TIMEOUT);
        self.info.playing && self.info.go != epoch && c.racing && c.loaded != epoch && !absent
    }

    /// Hôte : donne le départ dès que tout le monde a chargé
    fn give_start(&mut self) {
        let epoch = Some(self.info.epoch);
        if self.info.playing && self.info.go != epoch && self.loaded == epoch && !self.clients.values().any(|c| self.waits_for(c)) {
            self.info.go = epoch;
            self.timer = f32::INFINITY;
            info!("Tous les joueurs ont chargé la partie n°{} : départ", self.info.epoch);
        }
    }

    /// Hôte : ce que les joueurs de la partie en cours ont signalé depuis la
    /// dernière fois (vies, tours, nouvelles morts)
    pub(crate) fn take_reports(&mut self) -> Vec<ClientReport> {
        let epoch = self.info.epoch;
        if self.role != LobbyRole::Host || !self.info.playing {
            return Vec::new();
        }
        self.clients
            .values_mut()
            .filter(|c| c.epoch == Some(epoch))
            .map(|c| ClientReport { index: c.index, pseudo: c.pseudo.clone(), lives: c.lives, hp: c.hp, laps: c.laps, new_deaths: std::mem::take(&mut c.new_deaths) })
            .collect()
    }

    /// Hôte : « Le joueur X a rejoint le lobby / la partie » (ou quitté)
    fn notice(&mut self, pseudo: &str, joined: bool) {
        let place = if self.info.playing { "la partie" } else { "le lobby" };
        self.notices.push(format!("Le joueur {pseudo} a {} {place}.", if joined { "rejoint" } else { "quitté" }));
    }

    pub(crate) fn content_ready(&self) -> bool {
        match self.role {
            LobbyRole::Host => true,
            LobbyRole::Client => self.info.hashes != [0; BLOB_KINDS] && self.applied == Some(self.info.hashes),
            _ => false,
        }
    }
}

/// Empreinte d'un contenu (FNV-1a 64 bits : la même sur toutes les machines)
pub(crate) fn content_hash(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in data {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h.max(1)
}

/// Adresse de ce PC sur le réseau local (à donner aux amis)
pub(crate) fn local_ip() -> Option<std::net::IpAddr> {
    // (aucun paquet n'est envoyé : on demande seulement au système quelle
    // interface servirait à joindre Internet)
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    s.local_addr().ok().map(|a| a.ip())
}

/// Adresse de ce PC sur Tailscale, s'il est installé et connecté : c'est celle
/// à donner aux amis par Internet, sans rien ouvrir sur la box
pub(crate) fn vpn_ip() -> Option<std::net::IpAddr> {
    // (même principe : quelle interface mène à l'adresse interne de Tailscale ?)
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("100.100.100.100:53").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|ip| is_vpn(*ip))
}

/// Plage d'adresses de Tailscale : 100.64.0.0 à 100.127.255.255
fn is_vpn(ip: std::net::IpAddr) -> bool {
    matches!(ip, std::net::IpAddr::V4(v) if v.octets()[0] == 100 && v.octets()[1] & 0b1100_0000 == 64)
}

/// Dernière adresse rejointe (ou celle donnée au lancement avec `join <ip>`)
pub(crate) fn last_join_address(net: &Net) -> String {
    if let Some(a) = &net.launch_join {
        return a.clone();
    }
    std::fs::read_to_string(NET_FILE)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("derniere_adresse").and_then(|a| a.as_str()).map(String::from))
        .unwrap_or_default()
}

fn remember_join_address(addr: &str) {
    let _ = std::fs::create_dir_all(saves!(""));
    let _ = std::fs::write(NET_FILE, serde_json::json!({ "derniere_adresse": addr }).to_string());
}

// ───────────────────────────── Hôte ─────────────────────────────

/// Crée une partie en réseau (on héberge)
pub(crate) fn host_create(net: &mut Net, lobby: &mut Lobby, circuit: &str, mode: &str) -> Result<(), String> {
    net.open_host()?;
    *lobby = Lobby { role: LobbyRole::Host, fresh: true, host_bot_count: 1, ..default() };
    lobby.my_car = cars().first().map(|c| c.id.clone()).unwrap_or_default();
    lobby.my_ready = true;
    host_set_content(lobby, circuit, mode);
    info!("Partie en réseau créée (port UDP {PORT})");
    Ok(())
}

/// L'hôte choisit le circuit et le mode : le contenu partagé est refait (les
/// joueurs verront de nouvelles empreintes et redemanderont le contenu)
pub(crate) fn host_set_content(lobby: &mut Lobby, circuit: &str, mode: &str) {
    lobby.host_circuit = circuit.to_string();
    lobby.host_mode = mode.to_string();
    let data = load_circuit(circuit).unwrap_or_else(|_| CircuitData::base());
    let m = mode_to_play(mode).unwrap_or_else(|| (*active_mode()).clone());
    lobby.info.circuit = data.name.clone();
    lobby.info.mode = m.name.clone();
    lobby.info.teams = m.rules.teams();
    lobby.info.mode_summary = format!("{} — {}", m.description, m.summary());
    let car_list: Vec<CarDef> = cars().iter().cloned().collect();
    // (la config de jeu de l'hôte : tous les joueurs jouent avec les mêmes lois)
    let config = selected_config_file();
    lobby.info.config = config.name.clone();
    let blobs = [
        data.to_json().into_bytes(),
        m.to_json().into_bytes(),
        serde_json::to_string(&car_list).unwrap_or_default().into_bytes(),
        serde_json::to_string(&config).unwrap_or_default().into_bytes(),
        crate::sandbox::sandbox_of_the_day().1.to_json().into_bytes(),
    ];
    for (k, b) in blobs.into_iter().enumerate() {
        lobby.info.hashes[k] = content_hash(&b);
        lobby.info.sizes[k] = b.len() as u32;
        lobby.blobs[k] = Arc::new(b);
    }
}

/// L'hôte lance la partie pour tous
pub(crate) fn host_start(lobby: &mut Lobby) {
    lobby.info.playing = true;
    lobby.info.epoch = lobby.info.epoch.wrapping_add(1);
    lobby.launched = Some(Instant::now());
    for c in lobby.clients.values_mut() {
        c.racing = c.ready && c.content;
    }
}

/// L'hôte ramène tout le monde au salon
pub(crate) fn host_back_to_lobby(lobby: &mut Lobby) {
    lobby.info.playing = false;
}

/// Tous les joueurs sont prêts (l'hôte peut lancer)
pub(crate) fn all_ready(lobby: &Lobby) -> bool {
    lobby.clients.values().all(|c| c.ready && c.content)
}

// ───────────────────────────── Joueur ─────────────────────────────

/// Rejoint l'hôte à cette adresse (« 192.168.1.20 » ou « 192.168.1.20:34254 »)
pub(crate) fn client_join(net: &mut Net, lobby: &mut Lobby, address: &str) -> Result<(), String> {
    let address = address.trim();
    if address.is_empty() {
        return Err("Entre l'adresse de l'hôte".into());
    }
    let target = if address.contains(':') { address.to_string() } else { format!("{address}:{PORT}") };
    let host: SocketAddr = match target.parse() {
        Ok(a) => a,
        Err(_) => std::net::ToSocketAddrs::to_socket_addrs(&target)
            .ok()
            .and_then(|mut it| it.find(|a| a.is_ipv4()))
            .ok_or_else(|| format!("Adresse invalide : « {address} »"))?,
    };
    net.open_client(host)?;
    *lobby = Lobby { role: LobbyRole::Joining, join_started: Some(Instant::now()), fresh: true, ..default() };
    remember_join_address(address);
    info!("Connexion à l'hôte {host}...");
    Ok(())
}

/// Quitte la partie en réseau (on prévient les autres)
pub(crate) fn leave(net: &mut Net, lobby: &mut Lobby, error: Option<String>) {
    match net.role {
        Role::Host => {
            for addr in net.peers.keys() {
                net.send(&[TAG_LEAVE], *addr);
            }
        }
        Role::Client(host) => net.send(&[TAG_LEAVE], host),
    }
    net.close();
    *lobby = Lobby { error, ..default() };
}

// ───────────────────────────── Paquets ─────────────────────────────

/// Traite un paquet de la salle d'attente. Renvoie false si ce n'en est pas un.
pub(crate) fn handle_lobby_packet(net: &mut Net, lobby: &mut Lobby, (chat, board): (&mut Chat, &mut Scoreboard), data: &[u8], from: SocketAddr) -> bool {
    let Some(&tag) = data.first() else { return true };
    let body = &data[1..];
    let host = lobby.role == LobbyRole::Host;
    let from_host = matches!(net.role, Role::Client(h) if h == from);
    // (hôte : tout paquet d'un joueur montre qu'il est toujours là)
    if host {
        if let Some(p) = net.peers.get_mut(&from) {
            p.last_seen = Instant::now();
        }
    }
    match tag {
        TAG_JOIN if host => {
            let Ok(req) = serde_json::from_slice::<JoinRequest>(body) else { return true };
            if req.version != GAME_VERSION || req.protocol != NET_PROTOCOL {
                let why = format!("Version différente : l'hôte a la version {GAME_VERSION} (réseau {NET_PROTOCOL}), toi la {} (réseau {}). Mettez le jeu à jour.", req.version, req.protocol);
                let mut m = vec![TAG_REFUSE];
                m.extend_from_slice(why.as_bytes());
                net.send(&m, from);
                info!("Joueur refusé ({from}) : version {} / réseau {}", req.version, req.protocol);
                return true;
            }
            if let Some(c) = lobby.clients.get(&from) {
                net.send(&[TAG_JOIN_OK, c.index], from);
                return true;
            }
            let used: Vec<u8> = lobby.clients.values().map(|c| c.index).collect();
            let Some(index) = (1..MAX_PLAYERS as u8).find(|i| !used.contains(i)) else {
                let mut m = vec![TAG_REFUSE];
                m.extend_from_slice(format!("La partie est complète ({MAX_PLAYERS} joueurs).").as_bytes());
                net.send(&m, from);
                return true;
            };
            let pseudo = clean_pseudo(&req.pseudo);
            info!("{pseudo} rejoint la partie (joueur {index}, {from})");
            lobby.notice(&pseudo, true);
            lobby.clients.insert(
                from,
                ClientInfo { index, pseudo, car: String::new(), look: default(), cheer: 0, team: 0, ready: false, content: false, epoch: None, loaded: None, racing: false, lives: 0, hp: 0, laps: 0, last_death: 0, new_deaths: Vec::new(), last_say: 0 },
            );
            net.peers.insert(from, Peer { index, last_seen: Instant::now() });
            net.send(&[TAG_JOIN_OK, index], from);
        }
        TAG_ME if host => {
            let Ok(me) = serde_json::from_slice::<MeUpdate>(body) else { return true };
            if let (Some(c), Some(p)) = (lobby.clients.get_mut(&from), net.peers.get_mut(&from)) {
                p.last_seen = Instant::now();
                c.pseudo = clean_pseudo(&me.pseudo);
                c.car = me.car.chars().take(40).collect();
                c.look = CarLook::unpack(me.look).pack();
                c.cheer = me.cheer.min(EMOTES.len() as u8);
                c.team = me.team.min(2);
                c.content = me.content;
                c.ready = me.ready && me.content;
                c.epoch = me.epoch;
                c.loaded = me.loaded;
                c.lives = me.lives;
                c.laps = me.laps;
                c.hp = me.hp;
                // nouvelles morts (une seule fois chacune) ; l'auteur ne peut
                // être qu'une voiture de la partie, le camion ou soi-même
                for (n, killer) in me.deaths.iter().take(16) {
                    if *n > c.last_death {
                        c.last_death = *n;
                        c.new_deaths.push(*killer);
                    }
                }
                // nouveaux messages de chat (une seule fois chacun)
                let pseudo = c.pseudo.clone();
                for (n, text) in me.says.iter().take(4) {
                    if *n > c.last_say {
                        c.last_say = *n;
                        chat.add(&pseudo, text);
                    }
                }
            }
        }
        TAG_BLOB_REQ if host => {
            let Some(&kind) = body.first() else { return true };
            if !lobby.clients.contains_key(&from) || kind as usize >= BLOB_KINDS {
                return true;
            }
            let blob = lobby.blobs[kind as usize].clone();
            let hash = lobby.info.hashes[kind as usize];
            // (il dit quels morceaux lui manquent ; au début, les premiers)
            let mut wanted: Vec<usize> = body[1..].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).collect();
            if wanted.is_empty() {
                wanted = (0..BURST).collect();
            }
            for k in wanted.into_iter().take(BURST) {
                let Some(chunk) = blob.chunks(CHUNK).nth(k) else { continue };
                let mut m = Vec::with_capacity(chunk.len() + 18);
                m.push(TAG_BLOB);
                m.push(kind);
                m.extend_from_slice(&hash.to_le_bytes());
                m.extend_from_slice(&(blob.len() as u32).to_le_bytes());
                m.extend_from_slice(&((k * CHUNK) as u32).to_le_bytes());
                m.extend_from_slice(chunk);
                net.send(&m, from);
            }
        }
        TAG_LEAVE if host => {
            if let Some(c) = lobby.clients.remove(&from) {
                info!("{} a quitté la partie", c.pseudo);
                lobby.notice(&c.pseudo, false);
            }
            if let Some(p) = net.peers.remove(&from) {
                net.remote.remove(&p.index);
            }
        }
        TAG_JOIN_OK if from_host && !body.is_empty() => {
            net.my_index = Some(body[0]);
            if lobby.role == LobbyRole::Joining {
                lobby.role = LobbyRole::Client;
                info!("Dans le salon de l'hôte (joueur {})", body[0]);
            }
            lobby.last_heard = Some(Instant::now());
        }
        TAG_REFUSE if from_host => {
            let why = String::from_utf8_lossy(body).chars().take(300).collect::<String>();
            warn!("Refusé par l'hôte : {why}");
            leave(net, lobby, Some(why));
        }
        TAG_LEAVE if from_host => {
            leave(net, lobby, Some("L'hôte a fermé la partie.".into()));
        }
        TAG_LOBBY if from_host && lobby.role == LobbyRole::Client => {
            let Ok(info) = serde_json::from_slice::<LobbyInfo>(body) else { return true };
            // (partie déjà en cours à notre arrivée : on jouera la suivante)
            if lobby.info.hashes == [0; BLOB_KINDS] && info.playing {
                lobby.skip_epoch = Some(info.epoch);
            }
            lobby.info = info;
            lobby.last_heard = Some(Instant::now());
        }
        TAG_SCORES if from_host && lobby.role == LobbyRole::Client => {
            if let Ok((rows, recent)) = serde_json::from_slice::<(Vec<ScoreEntry>, Vec<FeedEvent>)>(body) {
                board.receive(rows, recent);
            }
        }
        TAG_CHATLOG if from_host && lobby.role == LobbyRole::Client => {
            if let Ok(lines) = serde_json::from_slice::<Vec<ChatLine>>(body) {
                chat.receive(lines);
            }
        }
        TAG_BLOB if from_host && lobby.role == LobbyRole::Client => {
            if body.len() < 17 {
                return true;
            }
            let kind = body[0] as usize;
            let hash = u64::from_le_bytes(body[1..9].try_into().unwrap());
            let total = u32::from_le_bytes(body[9..13].try_into().unwrap()) as usize;
            let offset = u32::from_le_bytes(body[13..17].try_into().unwrap()) as usize;
            let chunk = &body[17..];
            if kind >= BLOB_KINDS || hash != lobby.info.hashes[kind] || total > BLOB_LIMITS[kind] || offset % CHUNK != 0 || chunk.is_empty() || offset + chunk.len() > total {
                return true;
            }
            // (déjà reçu en entier : un morceau redemandé pour rien)
            if lobby.have[kind].as_ref().is_some_and(|h| h.0 == hash) {
                return true;
            }
            let a = lobby.asm[kind].get_or_insert_with(|| Assembly::new(hash, total));
            if a.hash != hash || a.data.len() != total {
                *a = Assembly::new(hash, total);
            }
            a.data[offset..offset + chunk.len()].copy_from_slice(chunk);
            if !std::mem::replace(&mut a.got[offset / CHUNK], true) {
                a.left = a.left.saturating_sub(1);
            }
            if a.got.iter().all(|g| *g) {
                if content_hash(&a.data) == hash {
                    let data = std::mem::take(&mut a.data);
                    lobby.have[kind] = Some((hash, Arc::new(data)));
                    info!("Contenu reçu de l'hôte : {} ({} octets)", BLOB_NAMES[kind], total);
                }
                lobby.asm[kind] = None;
            } else if a.left == 0 {
                // (tout ce qu'on avait demandé est là : la suite)
                net.send(&a.ask(kind), from);
            }
        }
        TAG_JOIN | TAG_JOIN_OK | TAG_REFUSE | TAG_LOBBY | TAG_ME | TAG_BLOB_REQ | TAG_BLOB | TAG_LEAVE | TAG_SCORES | TAG_CHATLOG => {}
        _ => return false,
    }
    true
}

/// Envois réguliers du salon, et délais
#[allow(clippy::too_many_arguments)]
pub(crate) fn lobby_tick(
    // (vraie heure : pendant le chargement, le jeu est en pause)
    time: Res<Time<Real>>,
    mut net: ResMut<Net>,
    mut lobby: ResMut<Lobby>,
    identity: Res<PlayerIdentity>,
    mut chat: ResMut<Chat>,
    mut board: ResMut<Scoreboard>,
    local: Query<(&Lives, &RaceProgress, &Health), With<LocalCar>>,
) {
    // (à tester avant le `&mut` : lui marque le salon comme modifié)
    if !lobby.active() {
        return;
    }
    let (net, lobby) = (&mut *net, &mut *lobby);
    if lobby.fresh {
        lobby.fresh = false;
        chat.clear();
        board.clear();
    }
    for n in std::mem::take(&mut lobby.notices) {
        chat.system(&n);
    }
    if lobby.role == LobbyRole::Host {
        lobby.give_start();
    }
    lobby.timer += time.delta_secs();
    if lobby.timer < 1.0 / LOBBY_HZ {
        return;
    }
    lobby.timer = 0.0;
    match lobby.role {
        LobbyRole::None => {}
        LobbyRole::Host => {
            // joueurs silencieux : partis
            let gone: Vec<SocketAddr> = net.peers.iter().filter(|(_, p)| p.last_seen.elapsed() > PEER_TIMEOUT).map(|(a, _)| *a).collect();
            for a in gone {
                if let Some(p) = net.peers.remove(&a) {
                    net.remote.remove(&p.index);
                }
                if let Some(c) = lobby.clients.remove(&a) {
                    info!("{} ne répond plus : retiré de la partie", c.pseudo);
                    lobby.notice(&c.pseudo, false);
                }
            }
            let mut players = vec![LobbyPlayer { index: 0, pseudo: identity.pseudo.clone(), car: lobby.my_car.clone(), look: lobby.my_look.pack(), cheer: lobby.my_cheer, team: lobby.my_team, ready: true, content: true, loading: lobby.info.playing && lobby.loaded != Some(lobby.info.epoch) }];
            let mut others: Vec<LobbyPlayer> = lobby
                .clients
                .values()
                .map(|c| LobbyPlayer { index: c.index, pseudo: c.pseudo.clone(), car: c.car.clone(), look: c.look, cheer: c.cheer, team: c.team, ready: c.ready, content: c.content, loading: lobby.waits_for(c) })
                .collect();
            others.sort_by_key(|p| p.index);
            players.extend(others);
            lobby.info.players = players;
            lobby.info.bots = if lobby.host_npc { lobby.host_bot_count } else { 0 };
            let mut m = vec![TAG_LOBBY];
            m.extend_from_slice(serde_json::to_string(&lobby.info).unwrap_or_default().as_bytes());
            // tableau des scores et dernières éliminations, dernières lignes du chat
            let mut scores = vec![TAG_SCORES];
            let rows: Vec<&ScoreEntry> = board.rows.values().collect();
            scores.extend_from_slice(serde_json::to_string(&(rows, &board.recent)).unwrap_or_default().as_bytes());
            let mut log = vec![TAG_CHATLOG];
            log.extend_from_slice(serde_json::to_string(&chat.recent()).unwrap_or_default().as_bytes());
            for addr in net.peers.keys() {
                net.send(&m, *addr);
                net.send(&scores, *addr);
                net.send(&log, *addr);
            }
        }
        LobbyRole::Joining => {
            if lobby.join_started.is_some_and(|t| t.elapsed() > JOIN_TIMEOUT) {
                leave(net, lobby, Some(format!("L'hôte ne répond pas. Vérifie l'adresse, et que Tailscale est connecté chez vous deux (ou le port UDP {PORT} de l'hôte ouvert).")));
                return;
            }
            let req = JoinRequest { version: GAME_VERSION.into(), protocol: NET_PROTOCOL, id: identity.id.clone(), pseudo: identity.pseudo.clone() };
            let mut m = vec![TAG_JOIN];
            m.extend_from_slice(serde_json::to_string(&req).unwrap_or_default().as_bytes());
            if let Role::Client(h) = net.role {
                net.send(&m, h);
            }
        }
        LobbyRole::Client => {
            let Role::Client(host) = net.role else { return };
            if lobby.last_heard.is_some_and(|t| t.elapsed() > HOST_TIMEOUT) {
                leave(net, lobby, Some("Plus de nouvelles de l'hôte : la connexion est perdue.".into()));
                return;
            }
            let content = lobby.content_ready();
            let (lives, laps, hp) = local.get_single().map_or((0, 0, 0), |(l, r, h)| (l.0, r.laps, h.hp.clamp(0, 255) as u8));
            // nos messages : renvoyés à chaque fois (au plus 8 fois) jusqu'à leur retour
            for m in chat.outbox.iter_mut() {
                m.2 += 1;
            }
            chat.outbox.retain(|m| m.2 <= 8);
            let me = MeUpdate {
                pseudo: identity.pseudo.clone(),
                car: lobby.my_car.clone(),
                look: lobby.my_look.pack(),
                cheer: lobby.my_cheer,
                team: lobby.my_team,
                ready: lobby.my_ready,
                content,
                epoch: lobby.started_epoch,
                loaded: lobby.loaded,
                lives,
                hp,
                laps,
                deaths: board.my_deaths.clone(),
                says: chat.outbox.iter().map(|(n, t, _)| (*n, t.clone())).collect(),
            };
            let mut m = vec![TAG_ME];
            m.extend_from_slice(serde_json::to_string(&me).unwrap_or_default().as_bytes());
            net.send(&m, host);
            // contenu manquant : on le demande (et on redemande s'il tarde)
            for k in 0..BLOB_KINDS {
                let want = lobby.info.hashes[k];
                if want == 0 || lobby.have[k].as_ref().is_some_and(|(h, _)| *h == want) {
                    continue;
                }
                let ask = match &lobby.asm[k] {
                    // (perdus en route : redemandés)
                    Some(a) => a.hash != want || a.asked.elapsed() > Duration::from_millis(400),
                    None => true,
                };
                if ask {
                    if lobby.asm[k].as_ref().is_none_or(|a| a.hash != want) {
                        lobby.asm[k] = Some(Assembly::new(want, 0));
                    }
                    if let Some(a) = &mut lobby.asm[k] {
                        net.send(&a.ask(k), host);
                    }
                }
            }
        }
    }
}

/// Joueur : contenu de l'hôte reçu en entier, prêt à être appliqué
/// (circuit, mode, voitures). None si quelque chose manque encore.
pub(crate) fn received_content(lobby: &Lobby) -> Option<[Arc<Vec<u8>>; BLOB_KINDS]> {
    let get = |k: usize| lobby.have[k].as_ref().filter(|(h, _)| *h == lobby.info.hashes[k]).map(|(_, d)| d.clone());
    Some([get(0)?, get(1)?, get(2)?, get(3)?, get(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses_tailscale_reconnues() {
        for (ip, vpn) in [("100.64.0.1", true), ("100.127.255.254", true), ("100.128.0.1", false), ("192.168.1.20", false), ("101.70.0.1", false)] {
            assert_eq!(is_vpn(ip.parse().unwrap()), vpn, "{ip}");
        }
    }
}
