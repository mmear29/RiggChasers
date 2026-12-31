//! Boîte à outils des décors en voxels : on empile des boîtes, des boules et
//! des halos, on en tire quelques gros maillages (un par part de tarte autour
//! du circuit : ceux qu'on ne voit pas ne sont pas dessinés).

use super::*;

const SECTORS: usize = 12;

/// Tirage 0..1, toujours le même pour les mêmes nombres
pub(crate) fn dice(a: i32, b: i32, c: i32) -> f32 {
    let mut h = (a.wrapping_mul(374_761_393) ^ b.wrapping_mul(668_265_263) ^ c.wrapping_mul(1_440_662_683)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65_535.0
}

/// Relief doux et irrégulier (0..1), une bosse tous les `size` mètres environ
pub(crate) fn noise(p: Vec2, size: f32, salt: i32) -> f32 {
    let q = p / size;
    let (i, f) = (q.floor(), q - q.floor());
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let at = |x: i32, y: i32| dice(i.x as i32 + x, i.y as i32 + y, salt);
    at(0, 0).lerp(at(1, 0), f.x).lerp(at(0, 1).lerp(at(1, 1), f.x), f.y)
}

/// Couleur d'écran (sRGB) en couleur de sommet (linéaire)
pub(crate) fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    let l = Color::srgb(r, g, b).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

#[derive(Default)]
pub(crate) struct Shape {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    pub(crate) index: Vec<u32>,
}

impl Shape {
    /// Une face, sa normale et ses coins dans l'ordre du tour
    pub(crate) fn face(&mut self, q: [Vec3; 4], normal: Vec3, c: [Vec4; 4], uv: [[f32; 2]; 4]) {
        // (vue du côté de sa normale)
        let flip = (q[1] - q[0]).cross(q[3] - q[0]).dot(normal) < 0.0;
        let b = self.pos.len() as u32;
        for k in 0..4 {
            self.pos.push(q[k].to_array());
            self.normal.push(normal.to_array());
            self.color.push(c[k].to_array());
            self.uv.push(uv[k]);
        }
        self.index.extend(if flip { [b, b + 2, b + 1, b, b + 3, b + 2] } else { [b, b + 1, b + 2, b, b + 2, b + 3] });
    }
    pub(crate) fn quad(&mut self, q: [Vec3; 4], c: [Vec4; 4]) {
        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
        self.face(q, n, c, [[0.0; 2]; 4]);
    }
    /// Boîte orientée (demi-axes u, v, w), d'une seule couleur
    pub(crate) fn beam(&mut self, c: Vec3, u: Vec3, v: Vec3, w: Vec3, color: Vec3) {
        for (n, a, b) in [(u, v, w), (-u, w, v), (v, w, u), (-v, u, w), (w, u, v), (-w, v, u)] {
            self.face([c + n - a - b, c + n + a - b, c + n + a + b, c + n - a + b], n.normalize_or_zero(), [color.extend(1.0); 4], [[0.0; 2]; 4]);
        }
    }
    pub(crate) fn cube(&mut self, lo: Vec3, hi: Vec3, color: Vec3) {
        let h = (hi - lo) * 0.5;
        self.beam((lo + hi) * 0.5, Vec3::X * h.x, Vec3::Y * h.y, Vec3::Z * h.z, color);
    }
    /// Halo rond (à dessiner en lumière ajoutée), à plat dans le plan (u, v)
    pub(crate) fn halo(&mut self, c: Vec3, u: Vec3, v: Vec3, color: Vec3, power: f32) {
        const N: usize = 14;
        // (deux anneaux : la lumière tombe vite puis traîne)
        let at = |k: usize, r: f32| c + (u * (k as f32 / N as f32 * TAU).cos() + v * (k as f32 / N as f32 * TAU).sin()) * r;
        for k in 0..N {
            let (m, z) = (color.extend(power), color.extend(0.0));
            let half = color.extend(power * 0.28);
            self.quad([c, at(k, 0.4), at(k + 1, 0.4), c], [m, half, half, m]);
            self.quad([at(k, 0.4), at(k, 1.0), at(k + 1, 1.0), at(k + 1, 0.4)], [half, z, z, half]);
        }
    }
    pub(crate) fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

/// Une vraie lumière du décor : elle éclaire la piste et les voitures
pub(crate) struct Lamp {
    pub(crate) at: Vec3,
    pub(crate) color: Vec3,
    /// En milliers de lumens
    pub(crate) power: f32,
    pub(crate) range: f32,
}

/// Objets posés autour du circuit. `lit` : éclairés par le soleil et les
/// phares ; `bright` : lumineux ; `glow` : lumière ajoutée (halos, rayons)
pub(crate) struct Kit {
    pub(crate) center: Vec2,
    lit: Vec<Shape>,
    pub(crate) bright: Shape,
    pub(crate) glow: Shape,
    pub(crate) lamps: Vec<Lamp>,
    /// Ne projette pas d'ombre (tours lointaines qui assombriraient la piste)
    pub(crate) shadeless: bool,
}

/// Repère d'un objet : sa place, tournée autour de la verticale
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub(crate) at: Vec3,
    pub(crate) rot: Quat,
}

impl Spot {
    pub(crate) fn new(at: Vec3, yaw: f32) -> Self {
        Spot { at, rot: Quat::from_rotation_y(yaw) }
    }
    pub(crate) fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.at + self.rot * Vec3::new(x, y, z)
    }
    /// Même place, penché en plus
    pub(crate) fn tilted(self, by: Quat) -> Self {
        Spot { rot: self.rot * by, ..self }
    }
    pub(crate) fn moved(self, x: f32, y: f32, z: f32) -> Self {
        Spot { at: self.p(x, y, z), ..self }
    }
}

impl Kit {
    pub(crate) fn new(center: Vec2) -> Self {
        Kit { center, lit: (0..SECTORS).map(|_| Shape::default()).collect(), bright: default(), glow: default(), lamps: Vec::new(), shadeless: false }
    }
    pub(crate) fn at(&mut self, p: Vec3) -> &mut Shape {
        let a = (p.x - self.center.x).atan2(p.z - self.center.y) / TAU + 0.5;
        &mut self.lit[((a * SECTORS as f32) as usize).min(SECTORS - 1)]
    }
    /// Boîte posée dans le repère d'un objet (coins opposés)
    pub(crate) fn cube(&mut self, s: Spot, lo: [f32; 3], hi: [f32; 3], color: Vec3) {
        let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
        let (c, h) = (s.at + s.rot * ((lo + hi) * 0.5), (hi - lo) * 0.5);
        self.at(s.at).beam(c, s.rot * (Vec3::X * h.x), s.rot * (Vec3::Y * h.y), s.rot * (Vec3::Z * h.z), color);
    }
    /// Pareil, mais lumineuse
    pub(crate) fn light(&mut self, s: Spot, lo: [f32; 3], hi: [f32; 3], color: Vec3) {
        let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
        let (c, h) = (s.at + s.rot * ((lo + hi) * 0.5), (hi - lo) * 0.5);
        self.bright.beam(c, s.rot * (Vec3::X * h.x), s.rot * (Vec3::Y * h.y), s.rot * (Vec3::Z * h.z), color);
    }
    /// Forme en voxels de `size` mètres : `color` donne la couleur de chaque
    /// case de la boîte (None : vide) ; seules les faces visibles existent
    pub(crate) fn voxels(&mut self, s: Spot, size: f32, lo: IVec3, hi: IVec3, color: impl Fn(IVec3) -> Option<Vec3>) {
        let shape = self.at(s.at);
        // (les cases pleines d'abord : pour les faces cachées et les creux)
        let mut full: HashMap<IVec3, Vec3> = HashMap::new();
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let cell = IVec3::new(x, y, z);
                    if let Some(paint) = color(cell) {
                        full.insert(cell, paint);
                    }
                }
            }
        }
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let cell = IVec3::new(x, y, z);
                    let Some(&paint) = full.get(&cell) else { continue };
                    for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
                        let next = cell + d;
                        if full.contains_key(&next) {
                            continue;
                        }
                        let n = d.as_vec3();
                        let u = if d.x != 0 { Vec3::Y } else if d.y != 0 { Vec3::Z } else { Vec3::X };
                        let (v, h) = (n.cross(u), size * 0.5);
                        let c = cell.as_vec3() * size + n * h;
                        let q = [c - u * h - v * h, c + u * h - v * h, c + u * h + v * h, c - u * h + v * h].map(|p| s.at + s.rot * p);
                        // ombres des creux (content/hollows.rs) : les trois voisins de chaque coin
                        let (iu, iv) = (u.as_ivec3(), v.round().as_ivec3());
                        let open = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(a, b)| {
                            let near = [iu * a, iv * b, iu * a + iv * b].iter().filter(|d| full.contains_key(&(next + **d))).count();
                            paint.extend(1.0 - 0.2 * near as f32)
                        });
                        shape.face(q, s.rot * n, open, [[0.0; 2]; 4]);
                    }
                }
            }
        }
    }
    /// Boule (ou œuf) en voxels
    pub(crate) fn ball(&mut self, s: Spot, r: Vec3, size: f32, color: impl Fn(Vec3) -> Vec3) {
        let n = (r / size).ceil().as_ivec3();
        self.voxels(s, size, -n, n, |c| {
            let p = c.as_vec3() * size;
            ((p / r).length_squared() <= 1.0).then(|| color(p))
        });
    }
    /// Halo tourné vers le milieu du circuit
    pub(crate) fn aura(&mut self, c: Vec3, r: f32, color: Vec3, power: f32) {
        let to = (self.center - c.xz()).normalize_or(Vec2::Y);
        let side = Vec3::new(-to.y, 0.0, to.x);
        self.glow.halo(c, side * r, Vec3::Y * r, color, power);
    }

    /// Les objets éclairés, pour en faire une pièce qui bouge
    pub(crate) fn into_lit(self) -> impl Iterator<Item = Shape> {
        self.lit.into_iter().filter(|s| !s.index.is_empty())
    }

    /// Tout, séparément : objets éclairés, lumineux, lueurs
    pub(crate) fn into_parts(self) -> (Vec<Shape>, Shape, Shape) {
        (self.lit.into_iter().filter(|s| !s.index.is_empty()).collect(), self.bright, self.glow)
    }

    /// Retire les objets éclairés, prêts pour la matière de la foule : des
    /// « tissus » qui ne bougent pas (`foule.wgsl`)
    pub(crate) fn take_still(&mut self) -> Vec<Shape> {
        self.lit
            .iter_mut()
            .map(|s| {
                s.color.iter_mut().for_each(|c| c[3] = 0.0);
                s.uv.iter_mut().for_each(|uv| *uv = [0.0; 2]);
                std::mem::take(s)
            })
            .filter(|s| !s.index.is_empty())
            .collect()
    }

    pub(crate) fn spawn(self, w: &mut Maker) {
        for lamp in &self.lamps {
            w.lamp(lamp);
        }
        let mats = w.mats.clone();
        let simple = theme().simple();
        for (k, shape) in self.lit.into_iter().chain([self.bright, self.glow]).enumerate() {
            if shape.index.is_empty() {
                continue;
            }
            let mesh = Mesh3d(w.meshes.add(shape.mesh()));
            let mut e = w.commands.spawn((mesh, Transform::default(), SceneryEntity, CircuitEntity));
            if self.shadeless {
                e.insert(bevy::pbr::NotShadowCaster);
            }
            match k {
                0..SECTORS if simple => e.insert(MeshMaterial3d(mats.simple.clone())),
                0..SECTORS => e.insert(MeshMaterial3d(mats.lit.clone())),
                SECTORS => e.insert((MeshMaterial3d(mats.bright.clone()), bevy::pbr::NotShadowCaster)),
                _ => e.insert((MeshMaterial3d(mats.glow.clone()), bevy::pbr::NotShadowCaster)),
            };
        }
    }
}
