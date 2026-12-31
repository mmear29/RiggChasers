//! Rapports de plantage : si le jeu s'arrête tout seul, un texte dit pourquoi
//! dans `saves/plantages`. Au lancement suivant, l'accueil le propose au joueur,
//! qui l'envoie s'il veut : rien ne part tout seul.
//!
//! Trois sortes d'arrêt :
//! - une erreur du jeu (« panic ») : écrite sur le moment, avec l'endroit du code ;
//! - une erreur de Windows (mémoire, pilote de la carte graphique) : écrite par
//!   un fil à part, avec le programme fautif ;
//! - un arrêt sans un mot (jeu figé puis fermé, mémoire pleine...) : un témoin,
//!   refait toutes les 5 secondes, est encore là au lancement suivant. Quitter
//!   normalement l'efface.
//!
//! Le nom du compte Windows et les adresses réseau sont retirés des textes.

use crate::*;
use bevy::log::{tracing_subscriber::layer::Context, tracing_subscriber::Layer, BoxedLayer, LogPlugin};
use bevy::utils::tracing::{field::Visit, Event as LogEvent, Subscriber};
use std::collections::VecDeque;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

const FOLDER: &str = saves!("plantages");
/// Rapports gardés : les plus vieux s'effacent
const MOST: usize = 20;
/// Lignes du journal gardées : les premières (matériel, contenu) et les dernières
const FIRST_LINES: usize = 40;
const LAST_LINES: usize = 120;
/// Temps (s) entre deux témoins
const WITNESS: u64 = 5;
/// Mot de la première ligne quand le jeu n'a rien pu dire
const SILENT: &str = "Le jeu s'est arrêté sans prévenir";

struct Notes {
    first: Vec<String>,
    last: VecDeque<String>,
    /// La même ligne à la suite : comptée, pas répétée
    again: u32,
    /// Ce que le jeu était en train de faire
    state: String,
}

static NOTES: Mutex<Notes> = Mutex::new(Notes { first: Vec::new(), last: VecDeque::new(), again: 0, state: String::new() });
/// Le témoin ouvert (personne d'autre ne peut le déplacer tant que l'on vit)
static OPEN: Mutex<Option<(PathBuf, std::fs::File)>> = Mutex::new(None);
/// Rapport déjà écrit par ce lancement (une erreur en entraîne d'autres)
static WRITTEN: Mutex<Option<PathBuf>> = Mutex::new(None);
static BIRTH: OnceLock<Instant> = OnceLock::new();
/// Dernière image dessinée (ms depuis le lancement)
static LAST_FRAME: AtomicU64 = AtomicU64::new(0);
/// Le menu s'est affiché ; l'app est cachée (téléphone) ; le jeu est fini
static SHOWN: AtomicBool = AtomicBool::new(false);
static HIDDEN: AtomicBool = AtomicBool::new(false);
static OVER: AtomicBool = AtomicBool::new(false);

fn age() -> Duration {
    BIRTH.get_or_init(Instant::now).elapsed()
}

/// Un verrou, même si celui qui le tenait a planté ; None s'il est tenu
fn grab<T>(m: &Mutex<T>) -> Option<std::sync::MutexGuard<'_, T>> {
    for _ in 0..20 {
        match m.try_lock() {
            Ok(g) => return Some(g),
            Err(std::sync::TryLockError::Poisoned(p)) => return Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    None
}

// ───────────────────────────── Textes ─────────────────────────────

/// Retire ce qui ne regarde personne : le nom du compte dans les chemins, et
/// les adresses des joueurs
fn cleaned(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // « C:\Users\Nom\... », « /home/nom/... »
    while let Some((at, mark)) = ["\\Users\\", "\\\\Users\\\\", "/Users/", "/home/"].iter().filter_map(|m| rest.find(m).map(|i| (i, *m))).min_by_key(|m| m.0) {
        let after = at + mark.len();
        out.push_str(&rest[..after]);
        out.push('*');
        rest = &rest[after..];
        rest = &rest[rest.find(['\\', '/', '"', '\n']).unwrap_or(rest.len())..];
    }
    out.push_str(rest);
    // adresses : quatre nombres de 0 à 255 séparés par des points
    let mut clean = String::with_capacity(out.len());
    let mut word = String::new();
    let flush = |word: &mut String, clean: &mut String| {
        let core = word.trim_end_matches('.');
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok()) {
            clean.push_str("(adresse)");
            clean.push_str(&word[core.len()..]);
        } else {
            clean.push_str(word);
        }
        word.clear();
    };
    for c in out.chars() {
        if c.is_ascii_digit() || c == '.' {
            word.push(c);
        } else {
            flush(&mut word, &mut clean);
            clean.push(c);
        }
    }
    flush(&mut word, &mut clean);
    clean
}

/// (année, mois, jour, heure, minute, seconde), à l'heure de ce PC
fn clock() -> [u32; 6] {
    #[cfg(windows)]
    {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond].map(u32::from)
    }
    // (ailleurs : heure de Paris approchée, comme la version du jeu)
    #[cfg(not(windows))]
    {
        let secs = std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() as i64) + 3600;
        let (y, m, d) = crate::civil_date(secs.div_euclid(86_400));
        let rem = secs.rem_euclid(86_400) as u32;
        [y as u32, m as u32, d as u32, rem / 3600, rem % 3600 / 60, rem % 60]
    }
}

/// Mémoire du jeu (Mo)
fn memory() -> Option<u64> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
        let mut m = PROCESS_MEMORY_COUNTERS::default();
        GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32).ok()?;
        Some(m.PagefileUsage as u64 >> 20)
    }
    #[cfg(not(windows))]
    {
        let text = std::fs::read_to_string("/proc/self/statm").ok()?;
        Some(text.split(' ').nth(1)?.parse::<u64>().ok()? * 4096 >> 20)
    }
}

/// Le rapport entier ; `what` : ce qui s'est passé, sur la première ligne
fn report(what: &str, detail: &str) -> String {
    let [y, m, d, h, min, s] = clock();
    let since = age().as_secs();
    let frame = age().as_millis() as u64 - LAST_FRAME.load(Ordering::Relaxed).min(age().as_millis() as u64);
    let mut out = format!(
        "RING RACERS : RAPPORT DE PLANTAGE\n\n{what}\n\nVersion   : {}\nDate      : {d:02}/{m:02}/{y} à {h:02}:{min:02}:{s:02}\nLancé depuis {} min {:02} s\n",
        crate::build_stamp(),
        since / 60,
        since % 60,
    );
    if let Some(mb) = memory() {
        out += &format!("Mémoire   : {mb} Mo\n");
    }
    if frame > 3000 && SHOWN.load(Ordering::Relaxed) {
        out += &format!("Figé      : aucune image depuis {} s\n", frame / 1000);
    }
    match grab(&NOTES) {
        Some(n) => {
            out += &format!("\n── En cours ──\n{}\n", if n.state.is_empty() { "lancement" } else { &n.state });
            if !detail.is_empty() {
                out += &format!("\n── Détail ──\n{detail}\n");
            }
            out += &format!("\n── Au lancement ──\n{}\n\n── Dernières lignes ──\n", n.first.join("\n"));
            for l in &n.last {
                out += l;
                out.push('\n');
            }
            if n.again > 0 {
                out += &format!("(cette dernière ligne : {} fois de plus)\n", n.again);
            }
        }
        None => out += &format!("\n{detail}\n"),
    }
    cleaned(&out)
}

/// Nom d'un nouveau rapport : l'ordre des noms est celui des dates
fn new_name() -> PathBuf {
    let [y, m, d, h, min, s] = clock();
    Path::new(FOLDER).join(format!("rapport_{y}-{m:02}-{d:02}_{h:02}h{min:02}m{s:02}.txt"))
}

/// Écrit un rapport, ou complète celui de ce lancement
fn write_report(what: &str, detail: &str) -> Option<PathBuf> {
    let mut written = grab(&WRITTEN)?;
    if let Some(path) = written.as_ref() {
        // (la suite de la première erreur : juste ce qu'elle dit)
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(path) {
            if f.metadata().is_ok_and(|m| m.len() < 200_000) {
                let _ = f.write_all(cleaned(&format!("\n── Ensuite ──\n{what}\n{detail}\n")).as_bytes());
            }
        }
        return Some(path.clone());
    }
    let path = new_name();
    let _ = std::fs::create_dir_all(FOLDER);
    std::fs::write(&path, report(what, detail)).ok()?;
    *written = Some(path.clone());
    drop(written);
    // (le témoin sait qu'il n'a plus rien à dire)
    witness();
    Some(path)
}

// ───────────────────────────── Journal ─────────────────────────────

struct Words(String);

impl Visit for Words {
    fn record_debug(&mut self, field: &bevy::utils::tracing::field::Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write;
        let _ = if field.name() == "message" { write!(self.0, "{value:?}") } else { write!(self.0, " {}={value:?}", field.name()) };
    }
}

/// Écoute tout ce que le jeu et ses bibliothèques écrivent dans la console
struct Listener;

impl<S: Subscriber> Layer<S> for Listener {
    fn on_event(&self, event: &LogEvent<'_>, _: Context<'_, S>) {
        let mut words = Words(String::new());
        event.record(&mut words);
        let meta = event.metadata();
        note(&format!("{} {}: {}", meta.level(), meta.target(), words.0));
    }
}

/// Ajoute une ligne au journal du rapport (elle n'est pas affichée)
fn note(line: &str) {
    let line: String = line.chars().take(600).collect();
    let Some(mut n) = grab(&NOTES) else { return };
    let text = |l: &String| l.split_once("] ").map(|p| p.1.to_string());
    if n.last.back().and_then(text).as_deref() == Some(line.as_str()) {
        n.again += 1;
        return;
    }
    if n.again > 0 {
        let more = format!("      (la même : {} fois de plus)", std::mem::take(&mut n.again));
        n.last.push_back(more);
    }
    let line = format!("[{:7.1}] {line}", age().as_secs_f32());
    if n.first.len() < FIRST_LINES {
        n.first.push(line);
        return;
    }
    n.last.push_back(line);
    while n.last.len() > LAST_LINES {
        n.last.pop_front();
    }
}

/// Le journal de Bevy, écouté
pub(crate) fn log_plugin() -> LogPlugin {
    fn layer(_: &mut App) -> Option<BoxedLayer> {
        Some(Box::new(Listener))
    }
    LogPlugin { custom_layer: layer, ..default() }
}

// ───────────────────────────── Surveillance ─────────────────────────────

/// À appeler en tout premier, une fois le dossier du jeu trouvé
pub(crate) fn watch() {
    age();
    let _ = std::fs::create_dir_all(FOLDER);
    gather();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "raison inconnue".into());
        let place = info.location().map_or("?".into(), |l| format!("{}:{}", l.file(), l.line()));
        let thread = std::thread::current().name().unwrap_or("sans nom").to_string();
        let trace = std::backtrace::Backtrace::force_capture();
        let path = write_report(&format!("Erreur du jeu : {what}"), &format!("Endroit : {place}\nFil : {thread}\n{}", short_trace(&trace.to_string())));
        // (planté avant le menu : personne ne verrait le message de l'accueil)
        if !SHOWN.swap(true, Ordering::Relaxed) {
            tell(&what, path.as_deref());
        }
    }));
    #[cfg(windows)]
    native::watch();
    std::thread::Builder::new()
        .name("temoin".into())
        .spawn(|| {
            let mut last = None::<Instant>;
            loop {
                std::thread::sleep(Duration::from_millis(100));
                #[cfg(windows)]
                native::write();
                if OVER.load(Ordering::Relaxed) || HIDDEN.load(Ordering::Relaxed) {
                    last = None;
                } else if last.is_none_or(|l| l.elapsed().as_secs() >= WITNESS) {
                    last = Some(Instant::now());
                    witness();
                }
            }
        })
        .ok();
}

/// La pile d'appels, sans les lignes qui ne disent rien
fn short_trace(trace: &str) -> String {
    let noise = ["std::panicking", "core::panicking", "std::backtrace", "std::sys::backtrace", "core::ops::function", "rust_begin_unwind", "BaseThreadInitThunk", "RtlUserThreadStart"];
    let mut out = String::new();
    let mut skipped = false;
    for l in trace.lines() {
        // (« 12: nom », puis « at fichier:ligne »)
        let name = !l.trim_start().starts_with("at ");
        if name {
            skipped = noise.iter().any(|n| l.contains(n));
        }
        if !skipped && out.len() < 12_000 {
            out.extend(l.trim_end().chars().take(200));
            out.push('\n');
        }
    }
    out
}

/// Refait le témoin : ce qu'on saura si le jeu disparaît maintenant
fn witness() {
    let Some(mut open) = grab(&OPEN) else { return };
    if OVER.load(Ordering::Relaxed) || HIDDEN.load(Ordering::Relaxed) {
        return;
    }
    if open.is_none() {
        let path = Path::new(FOLDER).join(format!("en_cours_{}.txt", std::process::id()));
        let mut how = std::fs::OpenOptions::new();
        how.write(true).create(true).truncate(false);
        // (tant qu'il est ouvert, un autre jeu lancé à côté ne peut pas y toucher)
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut how, 1);
        *open = how.open(&path).ok().map(|f| (path, f));
    }
    let known = grab(&WRITTEN).is_some_and(|w| w.is_some());
    let text = report(if known { REPORTED } else { SILENT }, "Ni message, ni erreur de Windows : jeu figé puis fermé, mémoire pleine, PC éteint, ou arrêt par le gestionnaire des tâches.");
    if let Some((_, f)) = open.as_mut() {
        let done = f.seek(SeekFrom::Start(0)).and_then(|_| f.write_all(text.as_bytes()));
        let _ = done.and_then(|_| f.set_len(text.len() as u64));
    }
}

fn drop_witness() {
    if let Some((path, file)) = grab(&OPEN).and_then(|mut o| o.take()) {
        drop(file);
        let _ = std::fs::remove_file(path);
    }
}

/// Le jeu se ferme normalement : rien à signaler, même après une erreur sans suite
pub(crate) fn closed() {
    OVER.store(true, Ordering::Relaxed);
    drop_witness();
    if let Some(path) = grab(&WRITTEN).and_then(|w| w.clone()) {
        seen(&path);
    }
}

/// Téléphone : app cachée, Android peut l'arrêter sans que ce soit un plantage
#[cfg(target_os = "android")]
pub(crate) fn hidden(yes: bool) {
    HIDDEN.store(yes, Ordering::Relaxed);
    if yes {
        drop_witness();
    }
}

/// Les témoins des jeux morts deviennent des rapports ; les vieux s'effacent
fn gather() {
    let names = |start: &str| -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = std::fs::read_dir(FOLDER).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.retain(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(start) && n.ends_with(".txt")));
        all.sort();
        all
    };
    for path in names("en_cours_") {
        let pid: u32 = path.file_stem().and_then(|n| n.to_str()).and_then(|n| n[9..].parse().ok()).unwrap_or(0);
        #[cfg(not(windows))]
        if pid != std::process::id() && Path::new(&format!("/proc/{pid}")).exists() {
            continue;
        }
        let _ = pid;
        // (nom : la date de sa dernière écriture n'est pas connue ici sans
        // calcul ; celle de maintenant suffit à le ranger, la vraie est dedans)
        let mut to = new_name();
        let mut n = 1;
        while to.exists() {
            n += 1;
            to.set_file_name(format!("{}_{n}.txt", new_name().file_stem().and_then(|n| n.to_str()).unwrap_or("rapport")));
        }
        // (Windows refuse si ce jeu tourne encore)
        if std::fs::rename(&path, &to).is_ok() {
            // une erreur a déjà son rapport : ce témoin ne dirait rien de plus
            let text = std::fs::read_to_string(&to).unwrap_or_default();
            if text.contains(REPORTED) || text.is_empty() {
                let _ = std::fs::remove_file(&to);
            }
        }
    }
    let all = names("rapport_");
    for old in &all[..all.len().saturating_sub(MOST)] {
        let _ = std::fs::remove_file(old);
    }
}

/// Première ligne du témoin quand ce lancement a déjà écrit son rapport
const REPORTED: &str = "(rapport déjà écrit)";

const SEEN: &str = "dernier_vu.txt";

fn seen(path: &Path) {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let _ = std::fs::write(Path::new(FOLDER).join(SEEN), name);
    }
}

/// Le dernier rapport que le joueur n'a pas encore vu
pub(crate) fn unseen() -> Option<PathBuf> {
    let known = std::fs::read_to_string(Path::new(FOLDER).join(SEEN)).unwrap_or_default();
    let mine = grab(&WRITTEN).and_then(|w| w.clone());
    let all = std::fs::read_dir(FOLDER).ok()?.flatten().map(|e| e.path());
    all.filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rapport_") && n > known.as_str()) && Some(p) != mine.as_ref()).max()
}

/// Le dernier rapport écrit, vu ou non
pub(crate) fn latest() -> Option<PathBuf> {
    let all = std::fs::read_dir(FOLDER).ok()?.flatten().map(|e| e.path());
    all.filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rapport_"))).max()
}

/// Ce que l'accueil en dit : sa troisième ligne, et sa date
#[derive(Clone, Default)]
pub(crate) struct Told {
    pub(crate) path: PathBuf,
    pub(crate) what: String,
    pub(crate) date: String,
    pub(crate) text: String,
}

pub(crate) fn told(path: PathBuf) -> Told {
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let what = text.lines().nth(2).unwrap_or("Raison inconnue").chars().take(180).collect();
    let date = text.lines().find_map(|l| l.strip_prefix("Date      : ")).unwrap_or("").to_string();
    Told { path, what, date, text }
}

impl Told {
    pub(crate) fn dismiss(&self) {
        seen(&self.path);
    }

    /// Montre le fichier dans l'Explorateur (PC)
    #[cfg(windows)]
    pub(crate) fn show(&self) {
        use std::os::windows::process::CommandExt;
        let Ok(path) = std::env::current_dir().map(|d| d.join(&self.path)) else { return };
        let path = path.display().to_string().replace('/', "\\");
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{path}\"")).spawn();
    }

    /// Ouvre la feuille de partage du téléphone (`MainActivity.java`)
    #[cfg(target_os = "android")]
    pub(crate) fn show(&self) {
        if std::fs::write(Path::new(FOLDER).join("partage.txt"), &self.text).is_ok() {
            SHARE.store(true, Ordering::Relaxed);
        }
    }

    #[cfg(not(any(windows, target_os = "android")))]
    pub(crate) fn show(&self) {}
}

#[cfg(target_os = "android")]
static SHARE: AtomicBool = AtomicBool::new(false);

/// Demandé deux fois par seconde par `MainActivity.java` : le joueur vient-il
/// de toucher « Partager » ? (le texte est dans `partage.txt`)
#[cfg(target_os = "android")]
#[no_mangle]
extern "C" fn Java_fr_ringracers_MainActivity_partage(_env: *mut std::ffi::c_void, _class: *mut std::ffi::c_void) -> u8 {
    SHARE.swap(false, Ordering::Relaxed) as u8
}

/// Planté avant le menu : une petite fenêtre de Windows
fn tell(what: &str, path: Option<&Path>) {
    #[cfg(all(windows, not(feature = "banc")))]
    unsafe {
        use windows::core::HSTRING;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let place = path.map_or(String::new(), |p| format!("\n\nUn rapport a été écrit ici, tu peux l'envoyer à l'auteur du jeu :\n{}", std::env::current_dir().unwrap_or_default().join(p).display()));
        let short: String = what.chars().take(400).collect();
        MessageBoxW(None, &HSTRING::from(format!("Le jeu n'a pas pu démarrer.\n\n{short}{place}")), &HSTRING::from("Ring Racers"), MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST);
    }
    #[cfg(not(all(windows, not(feature = "banc"))))]
    let _ = (what, path);
}

// ───────────────────────────── Ce que le jeu fait ─────────────────────────────

/// Tient à jour ce que dirait un rapport, une fois par seconde
#[allow(clippy::too_many_arguments)]
fn follow(
    time: Res<Time<Real>>,
    (screen, active, mode, setup): (Res<State<AppState>>, Res<ActiveCircuit>, Res<ActiveModeId>, Res<MatchSetup>),
    (net, lobby, play, graphics): (Res<Net>, Res<Lobby>, Res<LocalPlay>, Res<Graphics>),
    cars: Query<(&CarModel, Has<LocalCar>), With<DrivenCar>>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    entities: &bevy::ecs::entity::Entities,
    (mut left, mut frames): (Local<f32>, Local<u32>),
) {
    LAST_FRAME.store(age().as_millis() as u64, Ordering::Relaxed);
    *frames += 1;
    if screen.is_changed() {
        note(&format!("Écran : {:?}", screen.get()));
    }
    *left -= time.delta_secs();
    if *left > 0.0 && !screen.is_changed() {
        return;
    }
    let span = 1.0 - *left;
    let fps = std::mem::take(&mut *frames) as f32 / span.max(0.01);
    *left = 1.0;
    let mine = cars.iter().find(|c| c.1).map_or("?".to_string(), |c| car_def(c.0 .0).id.clone());
    let online = if net.enabled { format!("{}, {} joueur(s)", if matches!(net.role, Role::Host) { "hôte" } else { "invité" }, lobby.info.players.len()) } else { "non".into() };
    let size = window.get_single().map_or(String::new(), |w| format!("{} x {}, plein écran : {}", w.physical_width(), w.physical_height(), w.mode != bevy::window::WindowMode::Windowed));
    let state = format!(
        "Écran     : {:?}\nCircuit   : {} ({})\nMode      : {} ; PNJ : {} ; manche {}\nVoiture   : {mine} ; voitures en jeu : {}\nEn réseau : {online}\nSur un écran : {} joueur(s)\nQualité   : {}\nFenêtre   : {size}\nImages/s  : {fps:.0} ; entités : {}",
        screen.get(),
        active.data.name,
        active.id,
        mode.id,
        if setup.npc { setup.bots } else { 0 },
        setup.round,
        cars.iter().count(),
        play.seats.len().max(1),
        graphics.quality().map_or("perso", |q| q.label()),
        entities.len(),
    );
    if let Some(mut n) = grab(&NOTES) {
        n.state = state;
    }
    SHOWN.store(true, Ordering::Relaxed);
}

/// Après « Quitter » (ou la croix de la fenêtre)
fn leaving(exit: EventReader<AppExit>) {
    if !exit.is_empty() {
        closed();
    }
}

pub(crate) struct CrashPlugin;

impl Plugin for CrashPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Last, (follow, leaving).chain());
    }
}

/// Plantages exprès, pour vérifier les rapports (banc : `BANC_PLANTE`)
#[cfg(feature = "banc")]
pub(crate) fn fail(how: &str) {
    #[allow(unconditional_recursion)]
    fn deep(n: u64) -> u64 {
        std::hint::black_box([n; 64]);
        deep(n + 1) + 1
    }
    match how {
        "panique" => panic!("panne exprès dans C:\\Users\\Quelqu'un\\jeu, joueur 192.168.1.20:34254"),
        "memoire" => unsafe { std::ptr::null_mut::<u32>().add(4).write_volatile(1) },
        "pile" => drop(std::hint::black_box(deep(0))),
        "abandon" => std::process::abort(),
        "tache" => bevy::tasks::AsyncComputeTaskPool::get().spawn(async { panic!("panne d'une tâche") }).detach(),
        _ => std::thread::sleep(Duration::from_secs(3600)),
    }
}

// ───────────────────────────── Erreurs de Windows ─────────────────────────────

/// Mémoire interdite, pile trop profonde, pilote graphique fautif... Le fil
/// qui plante note le strict minimum, notre fil à part écrit le rapport.
#[cfg(windows)]
mod native {
    use super::*;
    use std::sync::atomic::{AtomicU32, AtomicUsize};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::LibraryLoader::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, Sleep};

    const DEEP: usize = 40;
    static CODE: AtomicU32 = AtomicU32::new(0);
    static PLACE: AtomicUsize = AtomicUsize::new(0);
    /// L'état du fil planté (il attend, sa pile ne bouge plus)
    static CONTEXT_AT: AtomicUsize = AtomicUsize::new(0);
    static READY: AtomicBool = AtomicBool::new(false);
    static DONE: AtomicBool = AtomicBool::new(false);

    pub(super) fn watch() {
        unsafe {
            SetUnhandledExceptionFilter(Some(fault));
        }
    }

    unsafe extern "system" fn fault(info: *const EXCEPTION_POINTERS) -> i32 {
        const GO_ON: i32 = 0;
        let Some(record) = info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) else { return GO_ON };
        if CODE.swap(record.ExceptionCode.0 as u32, Ordering::SeqCst) != 0 {
            return GO_ON;
        }
        PLACE.store(record.ExceptionAddress as usize, Ordering::SeqCst);
        CONTEXT_AT.store((*info).ContextRecord as usize, Ordering::SeqCst);
        READY.store(true, Ordering::SeqCst);
        for _ in 0..500 {
            if DONE.load(Ordering::SeqCst) {
                break;
            }
            Sleep(10);
        }
        GO_ON
    }

    /// Qui a appelé qui, en partant de l'endroit du plantage
    #[cfg(target_arch = "x86_64")]
    fn stack() -> Vec<usize> {
        // (Windows veut cette fiche alignée sur 16 octets)
        #[repr(align(16))]
        struct Aligned(CONTEXT);
        let mut out = Vec::new();
        unsafe {
            let Some(copy) = (CONTEXT_AT.load(Ordering::SeqCst) as *const CONTEXT).as_ref() else { return out };
            let mut copy = Aligned(*copy);
            let at = &mut copy.0;
            while at.Rip != 0 && out.len() < DEEP {
                out.push(at.Rip as usize);
                let mut base = 0u64;
                let entry = RtlLookupFunctionEntry(at.Rip, &mut base, None);
                if entry.is_null() {
                    // (fonction sans fiche : l'adresse de retour est en haut de la pile)
                    if out.len() > 1 || at.Rsp == 0 {
                        break;
                    }
                    at.Rip = *(at.Rsp as *const u64);
                    at.Rsp += 8;
                    continue;
                }
                let (mut data, mut frame) = (std::ptr::null_mut(), 0u64);
                RtlVirtualUnwind(RTL_VIRTUAL_UNWIND_HANDLER_TYPE(0), base, at.Rip, entry, at, &mut data, &mut frame, None);
            }
        }
        out
    }

    #[cfg(not(target_arch = "x86_64"))]
    fn stack() -> Vec<usize> {
        Vec::new()
    }

    /// Une adresse en clair : « pilote.dll + 0x1a2b », et le nom si on le connaît
    fn named(at: usize) -> String {
        unsafe {
            let mut module = HMODULE::default();
            let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
            if GetModuleHandleExW(how, PCWSTR(at as *const u16), &mut module).is_err() {
                return format!("{at:#x} (hors de tout programme)");
            }
            let mut name = [0u16; 260];
            let n = GetModuleFileNameW(Some(module), &mut name) as usize;
            let name = String::from_utf16_lossy(&name[..n]);
            let name = name.rsplit('\\').next().unwrap_or("?").to_string();
            // (le nom s'écrit à la suite de la fiche)
            #[repr(C)]
            struct Symbol {
                si: SYMBOL_INFOW,
                name: [u16; 512],
            }
            let mut symbol = Box::new(Symbol { si: SYMBOL_INFOW::default(), name: [0; 512] });
            symbol.si.SizeOfStruct = size_of::<SYMBOL_INFOW>() as u32;
            symbol.si.MaxNameLen = 512;
            let mut off = 0u64;
            let known = SymFromAddrW(GetCurrentProcess(), at as u64, Some(&mut off), &mut *symbol as *mut Symbol as *mut SYMBOL_INFOW).is_ok();
            let text = if known {
                let p = (&*symbol as *const Symbol).byte_add(std::mem::offset_of!(SYMBOL_INFOW, Name)) as *const u16;
                let len = (symbol.si.NameLen as usize).min(512);
                format!("  {}", String::from_utf16_lossy(std::slice::from_raw_parts(p, len)).trim_end_matches('\0'))
            } else {
                String::new()
            };
            format!("{name} + {:#x}{text}", at - module.0 as usize)
        }
    }

    /// Appelé par notre fil à part : y a-t-il un plantage à écrire ?
    pub(super) fn write() {
        if !READY.swap(false, Ordering::SeqCst) {
            return;
        }
        let code = CODE.load(Ordering::SeqCst);
        let what = match code {
            0xC000_0005 => "accès interdit à la mémoire",
            0xC000_00FD => "pile d'appels trop profonde",
            0xC000_001D => "instruction inconnue du processeur",
            0xC000_0094 => "division par zéro",
            0xC000_0006 => "fichier illisible (disque ou clé retirés ?)",
            0xC000_0374 => "mémoire abîmée",
            0xE06D_7363 => "erreur d'une bibliothèque",
            _ => "erreur",
        };
        unsafe {
            SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS | SYMOPT_FAIL_CRITICAL_ERRORS);
            // (les noms sont dans ring_racers.pdb, à côté du jeu)
            let folder = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.display().to_string())).unwrap_or_default();
            let _ = SymInitializeW(GetCurrentProcess(), &windows::core::HSTRING::from(folder), true);
        }
        let place = named(PLACE.load(Ordering::SeqCst));
        let stack: Vec<String> = stack().into_iter().map(|a| named(a).chars().take(200).collect()).collect();
        write_report(&format!("Erreur de Windows {code:#010x} : {what}, dans {}", place.split(' ').next().unwrap_or("?")), &format!("Endroit : {place}\n{}", stack.join("\n")));
        DONE.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_hide_names_and_addresses() {
        let t = cleaned("ouvre C:\\Users\\Ma Rie\\jeu\\a.rs et /home/bob/x ; joueur 192.168.1.20:34254, pilote 32.0.15.6094, version 0.15.3.");
        assert_eq!(t, "ouvre C:\\Users\\*\\jeu\\a.rs et /home/*/x ; joueur (adresse):34254, pilote 32.0.15.6094, version 0.15.3.");
        assert_eq!(cleaned("\"C:\\\\Users\\\\Zoé\\\\a\" 10.0.0.1."), "\"C:\\\\Users\\\\*\\\\a\" (adresse).");
    }

    #[test]
    fn a_report_says_what_happened() {
        note("INFO test: bonjour");
        note("INFO test: bonjour");
        let r = report("Erreur du jeu : oups", "Endroit : src/a.rs:3");
        assert_eq!(r.lines().nth(2), Some("Erreur du jeu : oups"));
        assert!(r.contains("Endroit : src/a.rs:3") && r.contains("bonjour") && r.contains("Date      : "));
    }
}
