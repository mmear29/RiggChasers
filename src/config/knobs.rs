//! Variables de réglage modifiables en direct (menu de debug F1, fichiers de
//! config).
//!
//! Chaque réglage est une variable globale (`MAX_SPEED`, `GRAVITY`...) dont on
//! lit la valeur avec `.get()`. La lecture ne coûte presque rien (une simple
//! lecture mémoire, sans verrou) : on peut la faire partout, même dans la
//! physique, à chaque petit pas de calcul.
//!
//! Les réglages sont déclarés dans `config/tuning.rs` avec la macro `knobs!` :
//! nom, valeur par défaut, plage, moment où le changement s'applique, famille
//! et groupe du menu, nom affiché et info-bulle. Une nouvelle variable
//! déclarée là apparaît toute seule dans le menu de debug et dans les configs.

use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

/// Change à chaque modification d'un réglage (les systèmes qui ont besoin de
/// réagir à un changement, comme la lumière, le comparent à leur copie)
static GENERATION: AtomicU64 = AtomicU64::new(0);

pub(crate) fn knobs_generation() -> u64 {
    GENERATION.load(Relaxed)
}

fn bump() {
    GENERATION.fetch_add(1, Relaxed);
}

/// Famille de réglages (un onglet du menu de debug)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Family {
    /// Conduite et voitures
    Driving,
    /// Gameplay, règles, modes, événements
    Gameplay,
    /// Graphismes et éclairage
    Graphics,
}

impl Family {
    pub(crate) const ALL: [Family; 3] = [Family::Driving, Family::Gameplay, Family::Graphics];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Family::Driving => "Conduite et voitures",
            Family::Gameplay => "Gameplay, règles, modes, événements",
            Family::Graphics => "Graphismes et éclairage",
        }
    }
}

/// Quand un changement prend effet
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Apply {
    /// Tout de suite
    Live,
    /// Pour ce qui apparaît ensuite (voitures, décor, objets...) : au plus
    /// tard à la prochaine partie, ou en relançant l'essai
    Next,
    /// Au prochain lancement du jeu
    Launch,
}

impl Apply {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Apply::Live => "immédiat",
            Apply::Next => "à la prochaine partie (ou en relançant l'essai)",
            Apply::Launch => "au prochain lancement du jeu",
        }
    }
}

/// Sorte de valeur (choisit le bon élément d'interface)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Float,
    Int,
    Count,
    Bool,
    /// Couleur sRGB (r, v, b entre 0 et 1)
    Color,
    Vec3,
    /// Durée, en secondes
    Seconds,
    /// Deux nombres (min, max)
    Pair,
    /// Trois nombres (zones verte, grise, rouge)
    Triple,
}

/// Valeur d'un réglage, quelle que soit sa sorte (nombres en f64 pour le JSON)
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum KnobVal {
    Num(f64),
    Bool(bool),
    List(Vec<f32>),
}

impl KnobVal {
    pub(crate) fn to_json(&self) -> serde_json::Value {
        match self {
            KnobVal::Num(n) => serde_json::json!(*n),
            KnobVal::Bool(b) => serde_json::json!(*b),
            KnobVal::List(l) => serde_json::json!(l),
        }
    }

    pub(crate) fn from_json(v: &serde_json::Value) -> Option<KnobVal> {
        match v {
            serde_json::Value::Bool(b) => Some(KnobVal::Bool(*b)),
            serde_json::Value::Number(n) => n.as_f64().filter(|x| x.is_finite()).map(KnobVal::Num),
            serde_json::Value::Array(a) => {
                let l: Option<Vec<f32>> = a.iter().map(|x| x.as_f64().filter(|x| x.is_finite()).map(|x| x as f32)).collect();
                l.map(KnobVal::List)
            }
            _ => None,
        }
    }

    /// Valeur lisible (info-bulles, menu)
    pub(crate) fn show(&self) -> String {
        match self {
            KnobVal::Num(n) => {
                let s = format!("{:.4}", n);
                let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
                s.replace('.', ",")
            }
            KnobVal::Bool(b) => if *b { "oui" } else { "non" }.into(),
            KnobVal::List(l) => l.iter().map(|x| KnobVal::Num(*x as f64).show()).collect::<Vec<_>>().join(" ; "),
        }
    }
}

/// Un réglage, vu par le menu et les configs
pub(crate) trait Knob: Sync {
    fn kind(&self) -> Kind;
    fn value(&self) -> KnobVal;
    fn default_value(&self) -> KnobVal;
    /// Applique une valeur (ramenée dans [min, max]) ; faux si la sorte ne va pas
    fn set_value(&self, v: &KnobVal, min: f32, max: f32) -> bool;
}

fn clampf(x: f64, min: f32, max: f32) -> f32 {
    (x as f32).clamp(min.min(max), max.max(min))
}

// ───────────── Les sortes de réglages ─────────────

macro_rules! scalar_knob {
    ($name:ident, $atomic:ty, $t:ty, $kind:expr, $to:expr, $from:expr) => {
        pub(crate) struct $name {
            cur: $atomic,
            def: $t,
        }
        impl $name {
            #[allow(clippy::new_ret_no_self)]
            pub(crate) const fn new(v: $t) -> Self {
                $name { cur: <$atomic>::new($to(v)), def: v }
            }
            #[inline]
            pub(crate) fn get(&self) -> $t {
                $from(self.cur.load(Relaxed))
            }
            pub(crate) fn set(&self, v: $t) {
                if self.get() != v {
                    self.cur.store($to(v), Relaxed);
                    bump();
                }
            }
            #[allow(dead_code)]
            pub(crate) fn default(&self) -> $t {
                self.def
            }
        }
    };
}

const fn f2u(v: f32) -> u32 {
    v.to_bits()
}
const fn u2f(v: u32) -> f32 {
    f32::from_bits(v)
}
const fn same_i(v: i32) -> i32 {
    v
}
const fn same_u(v: usize) -> usize {
    v
}

scalar_knob!(KF, AtomicU32, f32, Kind::Float, f2u, u2f);
scalar_knob!(KI, AtomicI32, i32, Kind::Int, same_i, same_i);
scalar_knob!(KU, AtomicUsize, usize, Kind::Count, same_u, same_u);

impl Knob for KF {
    fn kind(&self) -> Kind {
        Kind::Float
    }
    fn value(&self) -> KnobVal {
        KnobVal::Num(self.get() as f64)
    }
    fn default_value(&self) -> KnobVal {
        KnobVal::Num(self.def as f64)
    }
    fn set_value(&self, v: &KnobVal, min: f32, max: f32) -> bool {
        let KnobVal::Num(n) = v else { return false };
        self.set(clampf(*n, min, max));
        true
    }
}

impl Knob for KI {
    fn kind(&self) -> Kind {
        Kind::Int
    }
    fn value(&self) -> KnobVal {
        KnobVal::Num(self.get() as f64)
    }
    fn default_value(&self) -> KnobVal {
        KnobVal::Num(self.def as f64)
    }
    fn set_value(&self, v: &KnobVal, min: f32, max: f32) -> bool {
        let KnobVal::Num(n) = v else { return false };
        self.set(clampf(n.round(), min, max) as i32);
        true
    }
}

impl Knob for KU {
    fn kind(&self) -> Kind {
        Kind::Count
    }
    fn value(&self) -> KnobVal {
        KnobVal::Num(self.get() as f64)
    }
    fn default_value(&self) -> KnobVal {
        KnobVal::Num(self.def as f64)
    }
    fn set_value(&self, v: &KnobVal, min: f32, max: f32) -> bool {
        let KnobVal::Num(n) = v else { return false };
        self.set(clampf(n.round(), min.max(0.0), max) as usize);
        true
    }
}

/// Oui / non
pub(crate) struct KB {
    cur: AtomicBool,
    def: bool,
}

impl KB {
    pub(crate) const fn new(v: bool) -> Self {
        KB { cur: AtomicBool::new(v), def: v }
    }
    #[inline]
    pub(crate) fn get(&self) -> bool {
        self.cur.load(Relaxed)
    }
    pub(crate) fn set(&self, v: bool) {
        if self.get() != v {
            self.cur.store(v, Relaxed);
            bump();
        }
    }
}

impl Knob for KB {
    fn kind(&self) -> Kind {
        Kind::Bool
    }
    fn value(&self) -> KnobVal {
        KnobVal::Bool(self.get())
    }
    fn default_value(&self) -> KnobVal {
        KnobVal::Bool(self.def)
    }
    fn set_value(&self, v: &KnobVal, _: f32, _: f32) -> bool {
        let KnobVal::Bool(b) = v else { return false };
        self.set(*b);
        true
    }
}

/// Plusieurs nombres (couleur, vecteur, paire, trio)
pub(crate) struct KN<const N: usize> {
    cur: [AtomicU32; N],
    def: [f32; N],
    kind: Kind,
}

impl<const N: usize> KN<N> {
    const fn make(v: [f32; N], kind: Kind) -> Self {
        // (boucle à la main : les itérateurs ne sont pas permis dans une fonction const)
        let mut cur = [const { AtomicU32::new(0) }; N];
        let mut i = 0;
        while i < N {
            cur[i] = AtomicU32::new(v[i].to_bits());
            i += 1;
        }
        KN { cur, def: v, kind }
    }
    pub(crate) fn get_arr(&self) -> [f32; N] {
        std::array::from_fn(|i| f32::from_bits(self.cur[i].load(Relaxed)))
    }
    pub(crate) fn set_arr(&self, v: [f32; N]) {
        if self.get_arr() != v {
            for (c, x) in self.cur.iter().zip(v) {
                c.store(x.to_bits(), Relaxed);
            }
            bump();
        }
    }
}

impl<const N: usize> Knob for KN<N> {
    fn kind(&self) -> Kind {
        self.kind
    }
    fn value(&self) -> KnobVal {
        KnobVal::List(self.get_arr().to_vec())
    }
    fn default_value(&self) -> KnobVal {
        KnobVal::List(self.def.to_vec())
    }
    fn set_value(&self, v: &KnobVal, min: f32, max: f32) -> bool {
        let KnobVal::List(l) = v else { return false };
        if l.len() != N {
            return false;
        }
        let mut a = [0.0; N];
        for (i, x) in l.iter().enumerate() {
            a[i] = clampf(*x as f64, min, max);
        }
        self.set_arr(a);
        true
    }
}

/// Couleur (sRGB, comme dans un logiciel de dessin)
pub(crate) type KC = KN<3>;
/// Vecteur (x, y, z)
pub(crate) type KV3 = KN<3>;
/// Deux nombres (min, max)
pub(crate) type KP2 = KN<2>;
/// Trois nombres (zones verte, grise, rouge)
pub(crate) type KA3 = KN<3>;

impl KN<3> {
    pub(crate) const fn color(r: f32, g: f32, b: f32) -> Self {
        KN::make([r, g, b], Kind::Color)
    }
    pub(crate) const fn vec3(x: f32, y: f32, z: f32) -> Self {
        KN::make([x, y, z], Kind::Vec3)
    }
    pub(crate) const fn triple(a: f32, b: f32, c: f32) -> Self {
        KN::make([a, b, c], Kind::Triple)
    }
    /// Couleur Bevy (sRGB)
    pub(crate) fn col(&self) -> Color {
        let [r, g, b] = self.get_arr();
        Color::srgb(r, g, b)
    }
    pub(crate) fn v3(&self) -> Vec3 {
        Vec3::from(self.get_arr())
    }
}

impl KN<2> {
    pub(crate) const fn pair(a: f32, b: f32) -> Self {
        KN::make([a, b], Kind::Pair)
    }
    pub(crate) fn get(&self) -> (f32, f32) {
        let [a, b] = self.get_arr();
        (a, b)
    }
}

/// Durée (réglée en secondes)
pub(crate) struct KD(KF);

impl KD {
    pub(crate) const fn new(secs: f32) -> Self {
        KD(KF::new(secs))
    }
    #[inline]
    pub(crate) fn get(&self) -> Duration {
        Duration::from_secs_f32(self.0.get().max(0.0))
    }
}

impl Knob for KD {
    fn kind(&self) -> Kind {
        Kind::Seconds
    }
    fn value(&self) -> KnobVal {
        self.0.value()
    }
    fn default_value(&self) -> KnobVal {
        self.0.default_value()
    }
    fn set_value(&self, v: &KnobVal, min: f32, max: f32) -> bool {
        self.0.set_value(v, min, max)
    }
}

// ───────────── Le registre ─────────────

/// Un réglage du menu de debug
pub(crate) struct Entry {
    /// Nom dans le code (et clé dans les fichiers de config)
    pub(crate) key: &'static str,
    pub(crate) knob: &'static dyn Knob,
    pub(crate) family: Family,
    /// Sous-onglet du menu
    pub(crate) group: &'static str,
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) apply: Apply,
    /// Nom affiché
    pub(crate) label: &'static str,
    /// Ce que fait concrètement la variable
    pub(crate) tip: &'static str,
}

impl Entry {
    pub(crate) fn modified(&self) -> bool {
        self.knob.value() != self.knob.default_value()
    }

    pub(crate) fn reset(&self) {
        self.knob.set_value(&self.knob.default_value(), f32::MIN, f32::MAX);
    }
}

/// Une valeur fixée dans le code, montrée dans le menu sans pouvoir la
/// changer (avec la raison dans l'info-bulle)
pub(crate) struct FixedEntry {
    pub(crate) key: &'static str,
    pub(crate) family: Family,
    pub(crate) group: &'static str,
    pub(crate) value: String,
    pub(crate) label: &'static str,
    pub(crate) tip: &'static str,
}

/// Déclare les réglages (voir `config/tuning.rs`) :
///
/// ```ignore
/// knobs! {
///     [Driving, "Moteur et freins"]
///     MAX_SPEED: KF = KF::new(38.0), [10.0, 80.0], Live, "Vitesse de pointe", "Ce qu'elle fait...";
/// }
/// ```
#[macro_export]
macro_rules! knobs {
    ($( [$fam:ident, $grp:literal] $( $name:ident : $ty:ty = $init:expr, [$min:expr, $max:expr], $ap:ident, $label:literal, $tip:literal; )* )*) => {
        $($(
            #[doc = $tip]
            pub(crate) static $name: $ty = $init;
        )*)*

        /// Tous les réglages, dans l'ordre de leur déclaration
        pub(crate) fn knob_list() -> &'static [$crate::config::knobs::Entry] {
            use $crate::config::knobs::*;
            static LIST: std::sync::LazyLock<Vec<Entry>> = std::sync::LazyLock::new(|| vec![
                $($(
                    Entry {
                        key: stringify!($name),
                        knob: &$name,
                        family: Family::$fam,
                        group: $grp,
                        min: $min as f32,
                        max: $max as f32,
                        apply: Apply::$ap,
                        label: $label,
                        tip: $tip,
                    },
                )*)*
            ]);
            &LIST
        }
    };
}

/// Déclare les valeurs fixées montrées dans le menu (voir `config/tuning.rs`)
#[macro_export]
macro_rules! fixed_knobs {
    ($( [$fam:ident, $grp:literal] $( $name:ident, $label:literal, $tip:literal; )* )*) => {
        pub(crate) fn fixed_list() -> &'static [$crate::config::knobs::FixedEntry] {
            use $crate::config::knobs::*;
            static LIST: std::sync::LazyLock<Vec<FixedEntry>> = std::sync::LazyLock::new(|| vec![
                $($(
                    FixedEntry {
                        key: stringify!($name),
                        family: Family::$fam,
                        group: $grp,
                        value: KnobVal::Num($name as f64).show(),
                        label: $label,
                        tip: $tip,
                    },
                )*)*
            ]);
            &LIST
        }
    };
}

/// Trouve un réglage par son nom dans le code
pub(crate) fn find_knob(key: &str) -> Option<&'static Entry> {
    crate::config::tuning::knob_list().iter().find(|e| e.key == key)
}
