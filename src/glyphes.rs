//! Les glyphes 3D du mode Slots (d'après le croquis de l'utilisateur) : un cube
//! centré sur le point du slot, ses faces +X, +Y, +Z aux couleurs des axes
//! (rouge, vert, bleu) dans un cadre gris, les autres grises ; et les degrés de
//! liberté le long de l'axe Z du glyphe : jaune en simulation, violet à
//! l'assemblage. Une rotation est une paire de flèches courbes autour de l'axe,
//! une translation une tige fléchée aux deux bouts, une rotule trois cercles.
//! Construits une fois ; chaque slot les place par sa matrice.

use crate::csg::Maillage;
use std::sync::{Arc, OnceLock};

/// Le côté du cube d'un slot, en unités de la brique.
pub const COTE: f32 = 0.2;

pub struct Glyphes {
    /// Le cube du slot choisi, puis celui des autres (couleurs ternes).
    pub cube: [Arc<Maillage>; 2],
    /// Simulation (0) et assemblage (1) : rotation autour de Z.
    pub rotation: [Arc<Maillage>; 2],
    /// Translation le long de Z.
    pub translation: [Arc<Maillage>; 2],
    /// Rotule : trois cercles.
    pub rotule: [Arc<Maillage>; 2],
    /// Le curseur d'un cadran (mode Assembleur).
    pub curseur: Arc<Maillage>,
}

/// Les glyphes, construits au premier appel.
pub fn glyphes() -> &'static Glyphes {
    static G: OnceLock<Glyphes> = OnceLock::new();
    G.get_or_init(|| {
        let (jaune, violet) = ([1.0, 0.8, 0.27], [0.6, 0.3, 0.95]);
        Glyphes {
            cube: [Arc::new(cube(false)), Arc::new(cube(true))],
            rotation: [Arc::new(rotation(jaune, 0.17, 0.16)), Arc::new(rotation(violet, 0.25, 0.16))],
            translation: [Arc::new(translation(jaune, 0.4, 0.02)), Arc::new(translation(violet, 0.52, 0.014))],
            rotule: [Arc::new(rotule(jaune, 0.19)), Arc::new(rotule(violet, 0.26))],
            curseur: Arc::new(boite(0.08, [1.0, 0.55, 0.2])),
        }
    })
}

type V = [f32; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn croix(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norme(a: V) -> V {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-12);
    a.map(|x| x / l)
}
fn plus(a: V, b: V, k: f32) -> V {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

/// Deux directions unitaires perpendiculaires à `d` (et entre elles).
fn repere(d: V) -> (V, V) {
    let a = if d[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = norme(croix(d, a));
    (u, croix(d, u))
}

struct M(Maillage);

impl M {
    fn new() -> M {
        M(Maillage { sommets: Vec::new(), triangles: 0, min: [f32::MAX; 3], max: [f32::MIN; 3], decalage: [0.0; 3], aspects: Vec::new() })
    }

    fn sommet(&mut self, p: V, n: V, c: V) {
        for i in 0..3 {
            self.0.min[i] = self.0.min[i].min(p[i]);
            self.0.max[i] = self.0.max[i].max(p[i]);
        }
        self.0.sommets.extend_from_slice(&p);
        self.0.sommets.extend_from_slice(&n);
        self.0.sommets.extend_from_slice(&c);
        self.0.sommets.extend_from_slice(&[0.5, 0.5]);
    }

    /// Un triangle à facette.
    fn tri(&mut self, a: V, b: V, c: V, col: V) {
        let n = norme(croix(sub(b, a), sub(c, a)));
        for p in [a, b, c] {
            self.sommet(p, n, col);
        }
        self.0.triangles += 1;
    }

    /// Un triangle aux normales lissées.
    fn tri_n(&mut self, s: [(V, V); 3], col: V) {
        for (p, n) in s {
            self.sommet(p, n, col);
        }
        self.0.triangles += 1;
    }

    fn quad(&mut self, a: V, b: V, c: V, d: V, col: V) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }

    /// Un tube de rayon `r` le long des points `chemin` (sans bouts).
    fn tube(&mut self, chemin: &[V], r: f32, col: V) {
        const N: usize = 10;
        let anneaux: Vec<Vec<(V, V)>> = chemin
            .iter()
            .enumerate()
            .map(|(i, &p)| {
                let d = norme(sub(chemin[(i + 1).min(chemin.len() - 1)], chemin[i.saturating_sub(1)]));
                let (u, w) = repere(d);
                (0..N)
                    .map(|k| {
                        let t = k as f32 / N as f32 * std::f32::consts::TAU;
                        let n = plus(u.map(|x| x * t.cos()), w, t.sin());
                        (plus(p, n, r), n)
                    })
                    .collect()
            })
            .collect();
        for a in anneaux.windows(2) {
            for k in 0..N {
                let k2 = (k + 1) % N;
                self.tri_n([a[0][k], a[1][k], a[1][k2]], col);
                self.tri_n([a[0][k], a[1][k2], a[0][k2]], col);
            }
        }
    }

    /// Un cône de base `base` (rayon `r`) pointé vers `d` sur la hauteur `h`, fermé.
    fn cone(&mut self, base: V, d: V, r: f32, h: f32, col: V) {
        const N: usize = 14;
        let d = norme(d);
        let (u, w) = repere(d);
        let pointe = plus(base, d, h);
        let bord = |k: usize| {
            let t = k as f32 / N as f32 * std::f32::consts::TAU;
            plus(base, plus(u.map(|x| x * t.cos()), w, t.sin()), r)
        };
        for k in 0..N {
            let (a, b) = (bord(k), bord(k + 1));
            self.tri(a, b, pointe, col);
            self.tri(b, a, base, col);
        }
    }

    fn fin(self) -> Maillage {
        self.0
    }
}

/// Le cube centré : chaque face pleine grise, et sur +X, +Y, +Z un carré aux
/// couleurs de l'axe, en retrait du bord (le cadre gris), à peine soulevé.
fn cube(terne: bool) -> Maillage {
    let mut m = M::new();
    let h = COTE / 2.0;
    let gris = if terne { [0.5, 0.5, 0.52] } else { [0.42, 0.43, 0.46] };
    let couleurs: [V; 3] = [[0.87, 0.2, 0.2], [0.2, 0.73, 0.27], [0.2, 0.47, 0.87]];
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        for s in [1.0f32, -1.0] {
            // Les coins de la face, tournés vers l'extérieur
            let coin = |a: f32, b: f32, e: f32| {
                let mut p = [0.0; 3];
                p[k] = s * (h + e);
                p[i] = a;
                p[j] = b;
                p
            };
            let face = |m: &mut M, t: f32, e: f32, col: V| {
                let (a, b, c, d) = (coin(-t, -t, e), coin(t, -t, e), coin(t, t, e), coin(-t, t, e));
                if s > 0.0 {
                    m.quad(a, b, c, d, col);
                } else {
                    m.quad(a, d, c, b, col);
                }
            };
            face(&mut m, h, 0.0, gris);
            if s > 0.0 {
                let c = couleurs[k];
                let c = if terne { c.map(|x| x * 0.45 + 0.5 * 0.55) } else { c };
                face(&mut m, h * 0.78, COTE * 0.01, c);
            }
        }
    }
    m.fin()
}

/// Deux flèches courbes autour de Z, de rayon `r`, à la hauteur `z`.
fn rotation(col: V, r: f32, z: f32) -> Maillage {
    let mut m = M::new();
    let point = |t: f32| [r * t.cos(), r * t.sin(), z];
    for debut in [20.0f32, 200.0] {
        let (a, b) = (debut.to_radians(), (debut + 130.0).to_radians());
        let chemin: Vec<V> = (0..=20).map(|i| point(a + (b - a) * i as f32 / 20.0)).collect();
        m.tube(&chemin, 0.013, col);
        let fin = point(b);
        let tangente = [-b.sin(), b.cos(), 0.0];
        m.cone(fin, tangente, 0.035, 0.075, col);
    }
    m.fin()
}

/// Une tige le long de Z, de -`l` à `l`, fléchée aux deux bouts.
fn translation(col: V, l: f32, r: f32) -> Maillage {
    let mut m = M::new();
    let pointe = 0.09;
    m.tube(&[[0.0, 0.0, -(l - pointe)], [0.0, 0.0, l - pointe]], r, col);
    for s in [1.0f32, -1.0] {
        m.cone([0.0, 0.0, s * (l - pointe)], [0.0, 0.0, s], r * 2.4, pointe, col);
    }
    m.fin()
}

/// Le rayon du cadran d'une rotation.
pub const RAYON_CADRAN: f32 = 0.68;
/// L'écart de la règle d'une translation à son axe.
pub const ECART_REGLE: f32 = 0.32;
const VIOLET: V = [0.6, 0.3, 0.95];

/// Le cadran d'une rotation autour de Z (mode Assembleur) : un anneau et `n`
/// graduations, celle du zéro (vers +X) plus longue.
pub fn cadran_rotation(n: u32) -> Maillage {
    let mut m = M::new();
    let r = RAYON_CADRAN;
    let chemin: Vec<V> = (0..=64).map(|i| {
        let t = i as f32 / 64.0 * std::f32::consts::TAU;
        [r * t.cos(), r * t.sin(), 0.0]
    }).collect();
    m.tube(&chemin, 0.016, VIOLET);
    for k in 0..n.max(1) {
        let t = k as f32 / n.max(1) as f32 * std::f32::consts::TAU;
        let l = if k == 0 { 0.2 } else { 0.1 };
        let (c, s) = (t.cos(), t.sin());
        m.tube(&[[r * c, r * s, 0.0], [(r + l) * c, (r + l) * s, 0.0]], 0.012, VIOLET);
    }
    m.fin()
}

/// La règle d'une translation le long de Z, de `a` à `b`, parallèle à l'axe à
/// l'écart ECART_REGLE, graduée tous les `pas` depuis zéro (graduation du zéro
/// plus longue).
pub fn cadran_translation(a: f32, b: f32, pas: f32) -> Maillage {
    let mut m = M::new();
    let x = ECART_REGLE;
    m.tube(&[[x, 0.0, a], [x, 0.0, b]], 0.014, VIOLET);
    if pas > 0.0 {
        let (k0, k1) = ((a / pas).ceil() as i32, (b / pas).floor() as i32);
        for k in k0.max(-200)..=k1.min(200) {
            let z = k as f32 * pas;
            let l = if k == 0 { 0.16 } else { 0.09 };
            m.tube(&[[x, 0.0, z], [x + l, 0.0, z]], 0.01, VIOLET);
        }
    }
    m.fin()
}

/// Un petit cube plein, de demi-côté `h`.
fn boite(h: f32, col: V) -> Maillage {
    let mut m = M::new();
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        for s in [1.0f32, -1.0] {
            let coin = |a: f32, b: f32| {
                let mut p = [0.0; 3];
                p[k] = s * h;
                p[i] = a;
                p[j] = b;
                p
            };
            let (a, b, c, d) = (coin(-h, -h), coin(h, -h), coin(h, h), coin(-h, h));
            if s > 0.0 {
                m.quad(a, b, c, d, col);
            } else {
                m.quad(a, d, c, b, col);
            }
        }
    }
    m.fin()
}

/// Trois cercles de rayon `r` autour de X, Y et Z.
fn rotule(col: V, r: f32) -> Maillage {
    let mut m = M::new();
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let chemin: Vec<V> = (0..=40)
            .map(|n| {
                let t = n as f32 / 40.0 * std::f32::consts::TAU;
                let mut p = [0.0; 3];
                p[i] = r * t.cos();
                p[j] = r * t.sin();
                p
            })
            .collect();
        m.tube(&chemin, 0.011, col);
    }
    m.fin()
}
