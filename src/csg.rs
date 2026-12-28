//! L'évaluation des arbres CSG de rBang, comme `evalStep` de `csg-utils.js`, par les
//! booléens de boolmesh (réécriture de Manifold, que rBang utilise).
//!
//! Ce que rBang fait, et qu'on reproduit :
//! - les étapes sont calculées dans l'ordre de la liste : un renvoi vers une étape
//!   absente, ou plus loin dans la liste, ne trouve rien ;
//! - une union dont un côté manque vaut l'autre côté ; une soustraction sans `b` vaut
//!   `a` ; une intersection incomplète est vide ;
//! - les primitives sont centrées sur l'origine ; cylindre et cône sont le long de Z ;
//!   le pavé arrondi est l'enveloppe de 8 sphères aux coins ;
//! - chaque étape est ensuite déplacée, puis tournée (degrés, autour de X, puis Y,
//!   puis Z), puis mise à l'échelle.

use crate::booleens::{self, Op, Volume};
use crate::modele::{Arbre, Etape};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

/// cos et sin de `n / d` quarts de tour, exacts aux multiples d'un quart de tour (les
/// faces restent ainsi exactement coplanaires d'une primitive à l'autre).
fn quart(n: usize, d: usize) -> (f64, f64) {
    if n % d == 0 {
        match (n / d) % 4 {
            0 => (1.0, 0.0),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        }
    } else {
        let a = n as f64 / d as f64 * std::f64::consts::FRAC_PI_2;
        (a.cos(), a.sin())
    }
}

/// cos et sin d'un angle en degrés, exacts aux multiples de 90° (comme Manifold).
fn degres(a: f64) -> (f64, f64) {
    let r = a.rem_euclid(360.0);
    if r % 90.0 == 0.0 {
        quart((r / 90.0) as usize, 1)
    } else {
        let t = r.to_radians();
        (t.cos(), t.sin())
    }
}

/// Un solide en f64 : sommets, et faces (polygones convexes dans le sens direct vu de
/// dehors). Les primitives restent en f64 jusqu'aux booléens : arrondies en f32, des
/// faces qui doivent être coplanaires (le bout d'une charnière et le fond d'une
/// défonce) s'écartent d'un milliardième et laissent une feuille de matière.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solide {
    pub sommets: Vec<[f64; 3]>,
    pub faces: Vec<Vec<u32>>,
}

impl Solide {
    /// Le volume (positif pour un solide fermé bien orienté).
    pub fn volume(&self) -> f64 {
        let mut v = 0.0;
        for p in &self.faces {
            for i in 1..p.len().saturating_sub(1) {
                let [a, b, c] = [p[0], p[i], p[i + 1]].map(|k| self.sommets[k as usize]);
                v += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
            }
        }
        v / 6.0
    }
}

/// La normale (non normée, méthode de Newell) et le centre d'un polygone.
fn normale_centre(s: &[[f64; 3]], p: &[u32]) -> ([f64; 3], [f64; 3]) {
    let (mut n, mut c) = ([0.0; 3], [0.0; 3]);
    for k in 0..p.len() {
        let a = s[p[k] as usize];
        let b = s[p[(k + 1) % p.len()] as usize];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        for i in 0..3 {
            c[i] += a[i] / p.len() as f64;
        }
    }
    (n, c)
}

/// Tourne chaque face vers l'extérieur d'une forme convexe centrée sur l'origine.
fn orienter(mut f: Solide) -> Solide {
    for k in 0..f.faces.len() {
        let (n, c) = normale_centre(&f.sommets, &f.faces[k]);
        if n[0] * c[0] + n[1] * c[1] + n[2] * c[2] < 0.0 {
            f.faces[k].reverse();
        }
    }
    f
}

/// La transition d'une ellipse (rayons `rx`, `rz`) à un rectangle (`x` × `z`) le
/// long de Y, centrée : `hc` d'ellipse pure en bas, `ht` de transition (`sections`
/// sections, le mélange suivant 3t² − 2t³ : parois parallèles à l'axe aux deux
/// jonctions, sans pli), `hp` de rectangle pur en haut. Chaque point de l'ellipse
/// va au point du rectangle dans la même direction ; les coins du rectangle sont
/// des sommets.
#[allow(clippy::too_many_arguments)]
pub fn transition(rx: f64, rz: f64, x: f64, z: f64, hc: f64, ht: f64, hp: f64, cotes: usize, sections: usize) -> Solide {
    let (a, b) = (x / 2.0, z / 2.0);
    // Les directions : `cotes` régulières, plus les quatre coins
    let n = cotes.max(4);
    let mut angles: Vec<f64> = (0..n).map(|i| (i as f64 / n as f64) * std::f64::consts::TAU).collect();
    let c = b.atan2(a);
    for k in [c, std::f64::consts::PI - c, std::f64::consts::PI + c, std::f64::consts::TAU - c] {
        angles.retain(|t| (t - k).abs() > 1e-9);
        angles.push(k);
    }
    angles.sort_by(|p, q| p.total_cmp(q));
    let dirs: Vec<(f64, f64, f64, f64)> = angles
        .iter()
        .map(|t| {
            let (co, si) = (t.cos(), t.sin());
            let ellipse = 1.0 / ((co / rx).powi(2) + (si / rz).powi(2)).sqrt();
            let rect = (if co.abs() > 1e-12 { a / co.abs() } else { f64::INFINITY }).min(if si.abs() > 1e-12 { b / si.abs() } else { f64::INFINITY });
            (co, si, ellipse, rect)
        })
        .collect();
    // Les anneaux : (y, mélange)
    let total = hc + ht + hp;
    let y0 = -total / 2.0;
    let mut anneaux: Vec<(f64, f64)> = vec![(y0, 0.0)];
    if hc > 0.0 {
        anneaux.push((y0 + hc, 0.0));
    }
    let k = sections.max(1);
    for i in 1..=k {
        let t = i as f64 / k as f64;
        anneaux.push((y0 + hc + ht * t, t * t * (3.0 - 2.0 * t)));
    }
    if hp > 0.0 {
        anneaux.push((y0 + total, 1.0));
    }
    let m = dirs.len();
    let mut sommets = Vec::with_capacity(anneaux.len() * m + 2);
    for (y, s) in &anneaux {
        for (co, si, e, r) in &dirs {
            let rho = (1.0 - s) * e + s * r;
            sommets.push([rho * co, *y, rho * si]);
        }
    }
    let p = |anneau: usize, i: usize| (anneau * m + i % m) as u32;
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for j in 0..anneaux.len() - 1 {
        let plan = anneaux[j].1 == anneaux[j + 1].1;
        for i in 0..m {
            let (a0, a1, b0, b1) = (p(j, i), p(j, i + 1), p(j + 1, i), p(j + 1, i + 1));
            if plan {
                faces.push(vec![a0, b0, b1, a1]);
            } else {
                faces.push(vec![a0, b0, b1]);
                faces.push(vec![a0, b1, a1]);
            }
        }
    }
    // Les fonds, en éventail depuis leur centre (le rectangle a des sommets alignés)
    let bas = sommets.len() as u32;
    sommets.push([0.0, y0, 0.0]);
    let haut = sommets.len() as u32;
    sommets.push([0.0, y0 + total, 0.0]);
    let der = anneaux.len() - 1;
    for i in 0..m {
        faces.push(vec![bas, p(0, i), p(0, i + 1)]);
        faces.push(vec![haut, p(der, i + 1), p(der, i)]);
    }
    let mut f = Solide { sommets, faces };
    if f.volume() < 0.0 {
        for x in &mut f.faces {
            x.reverse();
        }
    }
    f
}

/// Un pavé centré (`Manifold.cube(…, true)`).
pub fn pave(x: f64, y: f64, z: f64) -> Solide {
    let sommets = (0..8).map(|i| [if i & 1 == 0 { -x / 2.0 } else { x / 2.0 }, if i & 2 == 0 { -y / 2.0 } else { y / 2.0 }, if i & 4 == 0 { -z / 2.0 } else { z / 2.0 }]).collect();
    let faces = vec![vec![0, 2, 3, 1], vec![4, 5, 7, 6], vec![0, 1, 5, 4], vec![2, 6, 7, 3], vec![0, 4, 6, 2], vec![1, 3, 7, 5]];
    orienter(Solide { sommets, faces })
}

/// Un cylindre (ou un cône si `haut` est nul) le long de Z, centré, à `cotes` côtés
/// (`Manifold.cylinder(h, bas, haut, cotes, true)`).
pub fn cylindre(bas: f64, haut: f64, h: f64, cotes: usize) -> Solide {
    let n = cotes.max(3);
    let mut sommets = Vec::with_capacity(2 * n);
    let anneau = |r: f64, z: f64, s: &mut Vec<[f64; 3]>| {
        for i in 0..n {
            let (c, si) = quart(4 * i, n);
            s.push([r * c, r * si, z]);
        }
    };
    anneau(bas, -h / 2.0, &mut sommets);
    let mut faces: Vec<Vec<u32>> = vec![(0..n as u32).collect()];
    if haut > 0.0 {
        anneau(haut, h / 2.0, &mut sommets);
        faces.push((n as u32..2 * n as u32).collect());
        for i in 0..n as u32 {
            let j = (i + 1) % n as u32;
            faces.push(vec![i, j, j + n as u32, i + n as u32]);
        }
    } else {
        sommets.push([0.0, 0.0, h / 2.0]);
        for i in 0..n as u32 {
            faces.push(vec![i, (i + 1) % n as u32, n as u32]);
        }
    }
    orienter(Solide { sommets, faces })
}

/// Un cylindre le long de Z, centré, dont les bords du bas et du haut sont
/// chanfreinés : un quart de cercle de rayon `bas` (`haut`) en `segs` segments
/// (1 : chanfrein droit à 45°). Un rayon nul laisse l'arête vive ; un rayon égal
/// à `r` ferme le bout en dôme. Les rayons doivent tenir dans `r` et dans `h`.
pub fn cylindre_chanfreine(r: f64, h: f64, cotes: usize, bas: f64, haut: f64, segs: usize) -> Solide {
    let (n, k) = (cotes.max(3), segs.max(1));
    // Le profil (rayon, z) du bas vers le haut
    let mut profil: Vec<(f64, f64)> = Vec::with_capacity(2 * k + 2);
    if bas > 0.0 {
        for i in 0..=k {
            let (c, s) = quart(3 * k + i, k);
            profil.push((r - bas + bas * c, -h / 2.0 + bas + bas * s));
        }
    } else {
        profil.push((r, -h / 2.0));
    }
    if haut > 0.0 {
        for i in 0..=k {
            let (c, s) = quart(i, k);
            profil.push((r - haut + haut * c, h / 2.0 - haut + haut * s));
        }
    } else {
        profil.push((r, h / 2.0));
    }
    profil.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-12);
    // Un anneau de `n` points par point du profil, un seul point sur l'axe
    let mut sommets: Vec<[f64; 3]> = Vec::new();
    let mut anneaux: Vec<Vec<u32>> = Vec::new();
    for &(rr, z) in &profil {
        let debut = sommets.len() as u32;
        if rr <= 1e-9 {
            sommets.push([0.0, 0.0, z]);
            anneaux.push(vec![debut]);
        } else {
            for i in 0..n {
                let (c, s) = quart(4 * i, n);
                sommets.push([rr * c, rr * s, z]);
            }
            anneaux.push((debut..debut + n as u32).collect());
        }
    }
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for w in anneaux.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        for i in 0..n {
            let j = (i + 1) % n;
            match (a.len(), b.len()) {
                (1, 1) => {}
                (1, _) => faces.push(vec![a[0], b[i], b[j]]),
                (_, 1) => faces.push(vec![a[i], a[j], b[0]]),
                _ => faces.push(vec![a[i], a[j], b[j], b[i]]),
            }
        }
    }
    for a in [anneaux.first(), anneaux.last()].into_iter().flatten() {
        if a.len() > 1 {
            faces.push(a.clone());
        }
    }
    orienter(Solide { sommets, faces })
}

/// Un pavé arrondi centré : l'enveloppe de 8 sphères de rayon `r` placées aux coins
/// (ce que fait rBang avec `Manifold.hull`). Faces planes, arêtes en quarts de
/// cylindre, coins en huitièmes de sphère. Avec des côtés de `2 r`, c'est une sphère.
pub fn pave_arrondi(x: f64, y: f64, z: f64, r: f64, segs: usize) -> Solide {
    let k = ((segs as f64 / 4.0).round() as usize).max(1);
    let (hx, hy, hz) = ((x / 2.0 - r).max(0.0), (y / 2.0 - r).max(0.0), (z / 2.0 - r).max(0.0));
    // Les colonnes (longitude, dans le plan XZ) et les rangées (latitude), chaque quart
    // avec son coin ; les bords de quart sont doublés, la bande entre eux est plate
    let mut cols = Vec::with_capacity(4 * (k + 1));
    for (q, (sx, sz)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
        for i in 0..=k {
            let (c, s) = quart(q * k + i, k);
            cols.push((c, s, sx, sz));
        }
    }
    let mut rangs = Vec::with_capacity(2 * (k + 1));
    for j in 0..=k {
        let (c, s) = quart(k - j, k);
        rangs.push((c, s, 1.0));
    }
    for j in 0..=k {
        let (c, s) = quart(j, k);
        rangs.push((c, -s, -1.0));
    }
    // Les points, les doublons exacts réunis (+ 0.0 : -0 et 0 se confondent)
    let mut sommets: Vec<[f64; 3]> = Vec::new();
    let mut index: HashMap<[u64; 3], u32> = HashMap::new();
    let mut grille = vec![vec![0u32; cols.len()]; rangs.len()];
    for (j, &(ct, st, sy)) in rangs.iter().enumerate() {
        for (i, &(cp, sp, sx, sz)) in cols.iter().enumerate() {
            let p = [sx * hx + r * ct * cp + 0.0, sy * hy + r * st + 0.0, sz * hz + r * ct * sp + 0.0];
            grille[j][i] = *index.entry(p.map(f64::to_bits)).or_insert_with(|| {
                sommets.push(p);
                sommets.len() as u32 - 1
            });
        }
    }
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for j in 0..rangs.len() - 1 {
        for i in 0..cols.len() {
            let i2 = (i + 1) % cols.len();
            let (a, b, c, d) = (grille[j][i], grille[j][i2], grille[j + 1][i2], grille[j + 1][i]);
            for t in [[a, b, c], [a, c, d]] {
                if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                    faces.push(t.to_vec());
                }
            }
        }
    }
    // Le dessus et le dessous : le rectangle des quatre pôles
    for j in [0, rangs.len() - 1] {
        let mut p: Vec<u32> = Vec::new();
        for q in 0..4 {
            let s = grille[j][q * (k + 1)];
            if !p.contains(&s) {
                p.push(s);
            }
        }
        if p.len() >= 3 {
            faces.push(p);
        }
    }
    orienter(Solide { sommets, faces })
}

/// Une surface ouverte (5.40) : des triangles qui ne ferment pas de volume, tels
/// qu'un maillage ouvert les donne. Elle est portée à côté du volume : déplacée,
/// tournée, répétée comme lui ; à l'union et à l'exclusion, les surfaces des deux
/// opérandes sont juxtaposées ; à la soustraction et à l'intersection, `b` est un
/// outil : celles de `a` restent entières, celles de `b` disparaissent. Rendue des
/// deux côtés, sans volume ni diagnostic.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub sommets: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub aspect: u16,
}

pub type Surfaces = Arc<Vec<Surface>>;

/// Les triangles ferment-ils un volume (chaque arête bordée par deux faces) ?
pub fn ferme(triangles: &[[u32; 3]]) -> bool {
    let mut n: HashMap<(u32, u32), u32> = HashMap::with_capacity(triangles.len() * 2);
    for t in triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *n.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    !triangles.is_empty() && n.values().all(|x| *x == 2)
}

/// Les surfaces `s` transformées par `f` (`miroir` : l'orientation s'inverse).
fn transformer_surfaces(s: &[Surface], f: impl Fn([f64; 3]) -> [f64; 3], miroir: bool) -> Vec<Surface> {
    s.iter()
        .map(|x| Surface { sommets: x.sommets.iter().map(|p| f(*p)).collect(), triangles: if miroir { x.triangles.iter().map(|t| [t[0], t[2], t[1]]).collect() } else { x.triangles.clone() }, aspect: x.aspect })
        .collect()
}

/// Les surfaces `s` placées par l'étape `e`, comme `placer` le fait d'un volume
/// (une échelle nulle les efface).
pub fn placer_surfaces(e: &Etape, s: Vec<Surface>) -> Vec<Surface> {
    let (t, ro, sc) = (e.translation, e.rotation, e.echelle);
    if s.is_empty() || (t == [0.0; 3] && ro == [0.0; 3] && sc == [1.0; 3]) {
        return s;
    }
    if sc.contains(&0.0) {
        return Vec::new();
    }
    let (cx, sx) = degres(ro[0]);
    let (cy, sy) = degres(ro[1]);
    let (cz, sz) = degres(ro[2]);
    let f = |p: [f64; 3]| {
        let p = [p[0] + t[0], p[1] + t[1], p[2] + t[2]];
        let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
        let p = [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy];
        let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
        [p[0] * sc[0], p[1] * sc[1], p[2] * sc[2]]
    };
    transformer_surfaces(&s, f, sc[0] * sc[1] * sc[2] < 0.0)
}

/// Les triangles d'un rendu (5.40) : ceux du volume, puis ceux des surfaces
/// ouvertes, des deux côtés (le revers à peine en retrait, pour ne pas se battre
/// avec l'endroit).
pub fn triangles_rendu(v: Option<&Volume>, s: &[Surface]) -> (Vec<[f64; 3]>, Vec<[usize; 3]>, Vec<u16>) {
    let (mut ps, mut tris, mut asp) = v.map(booleens::triangles_aspects).unwrap_or_default();
    if s.is_empty() {
        return (ps, tris, asp);
    }
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in s.iter().flat_map(|x| &x.sommets) {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let diag = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt();
    let retrait = if diag.is_finite() { diag * 4e-4 } else { 0.0 };
    for x in s {
        let base = ps.len();
        ps.extend_from_slice(&x.sommets);
        for t in &x.triangles {
            tris.push(t.map(|i| base + i as usize));
            asp.push(x.aspect);
        }
        for t in &x.triangles {
            let [a, b, c] = t.map(|i| x.sommets[i as usize]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if l == 0.0 {
                continue;
            }
            let k = ps.len();
            for p in [a, c, b] {
                ps.push(std::array::from_fn(|i| p[i] - n[i] / l * retrait));
            }
            tris.push([k, k + 1, k + 2]);
            asp.push(x.aspect);
        }
    }
    (ps, tris, asp)
}

/// Le rendu d'un volume et de surfaces ouvertes (5.40), recentré comme `maillage_centre`.
pub fn maillage_rendu(v: Option<&Volume>, s: &[Surface], palette: &Palette, centre: Option<[f32; 3]>) -> Maillage {
    let (ps, tris, asp) = triangles_rendu(v, s);
    maillage_de(&ps, &tris, &asp, palette, centre)
}

/// La boîte d'un volume et de surfaces ouvertes.
pub fn boite_rendu(v: Option<&Volume>, s: &[Surface]) -> Option<([f64; 3], [f64; 3])> {
    let mut b = v.and_then(crate::diagnostic::boite);
    for p in s.iter().flat_map(|x| &x.sommets) {
        b = Some(match b {
            None => (*p, *p),
            Some((lo, hi)) => (std::array::from_fn(|k| lo[k].min(p[k])), std::array::from_fn(|k| hi[k].max(p[k]))),
        });
    }
    b
}

/// Le résultat de l'évaluation d'un arbre : le volume (`None` : vide) et ce qui a été
/// rencontré en chemin.
pub struct Evaluation {
    pub volume: Option<Volume>,
    /// Les surfaces ouvertes de la racine (5.40).
    pub surfaces: Surfaces,
    pub remarques: Vec<String>,
    /// Le volume de chaque étape calculée, dans l'ordre de la liste : (id, nom,
    /// genre, volume).
    pub etapes: Vec<(String, String, String, Volume)>,
    /// L'empreinte de chaque étape calculée (voir `empreintes`), par id.
    pub empreintes: HashMap<String, u64>,
    /// Les étapes calculées qui portent des surfaces ouvertes : leurs triangles,
    /// par id (5.40.1).
    pub ouvertes: HashMap<String, usize>,
}

struct Eval<'a> {
    arbre: &'a Arbre,
    /// Les aspects de l'arbre (`modele::aspects_de`).
    aspects: Vec<String>,
    faits: HashMap<usize, Option<Volume>>,
    /// Les surfaces ouvertes de chaque étape calculée (5.40).
    ouvertes: HashMap<usize, Surfaces>,
    remarques: Vec<String>,
    /// Les remarques sans le nom de leur étape, dans le même ordre : celles d'une
    /// étape sont gardées avec son volume, et reprises sous son nom du moment.
    brutes: Vec<String>,
    suivi: Option<&'a Suivi>,
    finesse: Finesse,
    /// L'empreinte de chaque étape, dans l'ordre de la liste, et la mémoire où les
    /// volumes déjà calculés sont repris.
    cles: Vec<u64>,
    memoire: Option<&'a Mutex<Memoire>>,
}

/// Des résultats rangés par empreinte, gardés d'un calcul à l'autre : au plus deux
/// par étape (le précédent sert après une annulation), quelques centaines en tout.
pub struct Rangement<T> {
    m: HashMap<u64, (T, String, u64)>,
}

impl<T> Default for Rangement<T> {
    fn default() -> Self {
        Rangement { m: HashMap::new() }
    }
}

impl<T: Clone> Rangement<T> {
    /// Le résultat d'empreinte `k`, marqué servi à ce `tour`.
    pub fn prendre(&mut self, k: u64, tour: u64) -> Option<T> {
        let x = self.m.get_mut(&k)?;
        x.2 = tour;
        Some(x.0.clone())
    }

    /// Range le résultat d'empreinte `k` de l'étape `id` ; de ceux d'avant de la
    /// même étape, seul le plus récent reste.
    pub fn ranger(&mut self, k: u64, id: &str, v: T, tour: u64) {
        self.m.insert(k, (v, id.to_string(), tour));
        let mut memes: Vec<(u64, u64)> = self.m.iter().filter(|(c, x)| x.1 == id && **c != k).map(|(c, x)| (x.2, *c)).collect();
        if memes.len() > 1 {
            memes.sort_unstable();
            for (_, c) in &memes[..memes.len() - 1] {
                self.m.remove(c);
            }
        }
        if self.m.len() > 400 {
            let mut t: Vec<u64> = self.m.values().map(|x| x.2).collect();
            t.sort_unstable();
            let seuil = t[t.len() - 300];
            self.m.retain(|_, x| x.2 >= seuil);
        }
    }
}

/// Ce que les calculs d'une copie de travail gardent d'une fois sur l'autre, par
/// empreinte d'étape : son volume et ses remarques, ses diagnostics. Une
/// modification ne recalcule ainsi que l'étape touchée et ses ancêtres ; celle
/// d'une chose libre, rien de la brique.
#[derive(Default)]
pub struct Memoire {
    /// Augmenté à chaque évaluation : ce qui a servi le plus récemment reste.
    pub tour: u64,
    volumes: Rangement<(Option<Volume>, Vec<String>, Surfaces)>,
    pub diagnostics: Rangement<crate::diagnostic::Diagnostic>,
    /// Les faces confondues des deux opérandes, et s'ils sont identiques.
    pub communes: Rangement<(Vec<crate::diagnostic::Commune>, bool)>,
    /// L'étendue d'une étape à sa place dans la brique.
    pub boites: Rangement<Option<([f64; 3], [f64; 3])>>,
}

impl Memoire {
    /// Le volume de l'étape d'empreinte `k`, s'il a été calculé.
    pub fn volume(&mut self, k: u64) -> Option<Option<Volume>> {
        let t = self.tour;
        self.volumes.prendre(k, t).map(|x| x.0)
    }

    /// Les surfaces ouvertes de l'étape d'empreinte `k`, si elle a été calculée.
    pub fn surfaces(&mut self, k: u64) -> Option<Surfaces> {
        let t = self.tour;
        self.volumes.prendre(k, t).map(|x| x.2)
    }
}

/// L'empreinte de chaque étape, dans l'ordre de la liste : tout ce qui décide de son
/// volume (genre, paramètres, placement, rang de son aspect, maillage), ses
/// renvois par leur propre empreinte, et la finesse. Même empreinte, même volume,
/// d'une révision à l'autre ; elle ne dépend pas de la racine.
pub fn empreintes(a: &Arbre, finesse: Finesse) -> Vec<u64> {
    let aspects = crate::modele::aspects_de(a);
    let mut cles: Vec<u64> = Vec::with_capacity(a.etapes.len());
    for (i, e) in a.etapes.iter().enumerate() {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        e.genre.hash(&mut h);
        for (k, v) in &e.nombres {
            k.hash(&mut h);
            v.to_bits().hash(&mut h);
        }
        for x in e.translation.iter().chain(&e.rotation).chain(&e.echelle) {
            x.to_bits().hash(&mut h);
        }
        let rang = if e.aspect.is_empty() { 0 } else { aspects.iter().position(|x| *x == e.aspect).map_or(0, |k| k + 1) };
        rang.hash(&mut h);
        if e.genre == "maillage" {
            match a.maillage(&e.maillage) {
                Some(m) => {
                    for p in &m.sommets {
                        for x in p {
                            x.to_bits().hash(&mut h);
                        }
                    }
                    m.triangles.hash(&mut h);
                }
                None => ("absent", &e.maillage).hash(&mut h),
            }
        }
        if e.genre == "procedure" {
            a.procedure(&e.procedure).map(|p| &p.texte).hash(&mut h);
            e.valeurs.hash(&mut h);
            if let Some(p) = a.procedure(&e.procedure) {
                for id in crate::procedure::profils_de(p, &crate::procedure::valeurs(p, &e.valeurs.iter().cloned().collect())) {
                    a.profil(&id).map(crate::profil::ecrire).hash(&mut h);
                }
                for id in crate::procedure::reseaux_de(p, &crate::procedure::valeurs(p, &e.valeurs.iter().cloned().collect())) {
                    a.reseau(&id).map(crate::reseau::ecrire).hash(&mut h);
                    // Et les profils de ses sections (6.50)
                    for s in a.reseau(&id).map_or(&[][..], |r| r.sections.as_slice()) {
                        a.profil(&s.profil).map(crate::profil::ecrire).hash(&mut h);
                    }
                }
            }
        }
        for (k, r) in &e.renvois {
            k.hash(&mut h);
            match a.etapes.iter().position(|x| &x.id == r) {
                Some(j) if j < i => cles[j].hash(&mut h),
                Some(_) => "plus loin".hash(&mut h),
                None => ("absente", r).hash(&mut h),
            }
        }
        (finesse.facteur.to_bits(), finesse.min_tour, finesse.min_arrondi, finesse.jonctions, finesse.max_jonction).hash(&mut h);
        cles.push(h.finish());
    }
    cles
}

/// La finesse d'une évaluation, pour les niveaux de détail : les nombres de
/// segments des primitives réduits (jamais au-dessus de ceux de la recette), les
/// jonctions chanfreinées gardées ou non.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finesse {
    /// Le facteur appliqué aux segments, et les planchers : autour d'un cylindre,
    /// d'un cône ou d'une sphère ; dans un arrondi ou un chanfrein.
    pub facteur: f64,
    pub min_tour: usize,
    pub min_arrondi: usize,
    /// Les jonctions chanfreinées des unions, et leurs segments au plus.
    pub jonctions: bool,
    pub max_jonction: usize,
}

/// Le nombre de niveaux de détail : 0 (la recette telle quelle) à 3.
pub const NIVEAUX: usize = 4;

impl Finesse {
    pub fn niveau(k: usize) -> Finesse {
        match k {
            0 => Finesse { facteur: 1.0, min_tour: 3, min_arrondi: 1, jonctions: true, max_jonction: usize::MAX },
            1 => Finesse { facteur: 0.5, min_tour: 12, min_arrondi: 3, jonctions: true, max_jonction: 2 },
            2 => Finesse { facteur: 0.25, min_tour: 8, min_arrondi: 2, jonctions: false, max_jonction: 1 },
            _ => Finesse { facteur: 0.125, min_tour: 6, min_arrondi: 1, jonctions: false, max_jonction: 1 },
        }
    }

    /// Le niveau de détail de cette finesse (0 à 3), que reçoit une procédure.
    pub fn rang(&self) -> usize {
        (0..NIVEAUX).find(|&k| Finesse::niveau(k).facteur <= self.facteur).unwrap_or(NIVEAUX - 1)
    }

    /// `segs` de la recette ramenés à ce niveau : jamais plus, jamais sous le
    /// plancher (sauf si la recette elle-même en demande moins).
    fn reduire(&self, segs: usize, plancher: usize) -> usize {
        ((segs as f64 * self.facteur).round() as usize).max(plancher).min(segs)
    }
}

/// L'avancement d'un calcul, lu par un autre fil (la barre de l'application).
#[derive(Clone, Debug, Default)]
pub struct Avancement {
    /// Ce qui se fait : « étape » pendant l'évaluation de l'arbre, puis le maillage
    /// et les diagnostics.
    pub phase: String,
    /// Les étapes faites, sur combien (pour la phase en cours).
    pub faites: usize,
    pub total: usize,
    /// L'étape en cours (son nom, sinon son genre).
    pub etape: String,
    /// Demandé par l'autre fil : l'évaluation s'arrête avant l'étape suivante (son
    /// résultat est alors incomplet, à jeter).
    pub arret: bool,
}

/// L'arrêt a été demandé.
pub fn arrete(suivi: Option<&Suivi>) -> bool {
    suivi.is_some_and(|s| s.lock().is_ok_and(|a| a.arret))
}

pub type Suivi = std::sync::Mutex<Avancement>;

/// Met à jour l'avancement, si quelqu'un le suit.
pub fn avancer(suivi: Option<&Suivi>, f: impl FnOnce(&mut Avancement)) {
    if let Some(mut a) = suivi.and_then(|s| s.lock().ok()) {
        f(&mut a);
    }
}

impl Eval<'_> {
    fn remarque(&mut self, e: &Etape, s: String) {
        let nom = if e.nom.is_empty() { &e.id } else { &e.nom };
        self.remarques.push(format!("{nom} : {s}"));
        self.brutes.push(s);
    }

    /// L'aspect de la chose : son rang dans les aspects de l'arbre, plus 1.
    fn rang_aspect(&self, e: &Etape) -> u16 {
        if e.aspect.is_empty() { 0 } else { self.aspects.iter().position(|a| *a == e.aspect).map_or(0, |k| k as u16 + 1) }
    }

    /// Les surfaces ouvertes de l'étape `i`, avant son placement (5.40) : ses
    /// renvois sont déjà calculés.
    fn surfaces_de(&self, i: usize) -> Vec<Surface> {
        let arbre = self.arbre;
        let e = &arbre.etapes[i];
        let de = |cle: &str| -> Vec<Surface> {
            e.renvois
                .iter()
                .find(|(k, _)| k == cle)
                .and_then(|(_, id)| arbre.etapes.iter().position(|x| &x.id == id))
                .filter(|&j| j < i)
                .and_then(|j| self.ouvertes.get(&j))
                .map(|s| Vec::clone(s))
                .unwrap_or_default()
        };
        let n = |k: &str, d: f64| e.nombre(k).unwrap_or(d);
        match e.genre.as_str() {
            "maillage" => match arbre.maillage(&e.maillage) {
                Some(m) if !ferme(&m.triangles) => vec![Surface { sommets: m.sommets.clone(), triangles: m.triangles.clone(), aspect: self.rang_aspect(e) }],
                _ => Vec::new(),
            },
            "union" | "xor" => {
                let mut s = de("a");
                s.extend(de("b"));
                s
            }
            "subtract" | "intersect" => de("a"),
            "repeat" => {
                let base = de("src");
                if base.is_empty() {
                    return base;
                }
                let fois = n("n", 2.0).round().max(1.0) as usize;
                let d = [n("dx", 0.0), n("dy", 0.0), n("dz", 0.0)];
                let ro = [n("rx", 0.0), n("ry", 0.0), n("rz", 0.0)];
                let un_axe = ro.iter().filter(|x| **x != 0.0).count() <= 1;
                let pas = rotation_xyz(ro);
                let mut m = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                let mut r = base.clone();
                for k in 1..fois {
                    let k = k as f64;
                    m = if un_axe { rotation_xyz(ro.map(|x| k * x)) } else { produit(&pas, &m) };
                    let f = |p: [f64; 3]| {
                        let q: [f64; 3] = std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2]);
                        [q[0] + k * d[0], q[1] + k * d[1], q[2] + k * d[2]]
                    };
                    r.extend(transformer_surfaces(&base, f, false));
                }
                r
            }
            _ => Vec::new(),
        }
    }

    fn primitive(&mut self, e: &Etape, f: Solide) -> Option<Volume> {
        let aspect = self.rang_aspect(e);
        match booleens::volume_f64_en(&f.sommets, &f.faces, aspect) {
            Ok(v) => Some(v),
            Err(x) => {
                self.remarque(e, format!("{} non construit ({x})", e.genre));
                None
            }
        }
    }

    /// L'étape nommée par le paramètre `cle` de l'étape `i` : `None` si elle n'est pas
    /// trouvée (rBang n'a encore calculé que les étapes qui précèdent), sinon son volume.
    fn renvoi(&mut self, i: usize, cle: &str) -> Option<Option<Volume>> {
        let arbre = self.arbre;
        let e = &arbre.etapes[i];
        let id = e.renvois.iter().find(|(k, _)| k == cle).map(|(_, v)| v.as_str())?;
        match arbre.etapes.iter().position(|x| x.id == id) {
            Some(j) if j < i => Some(self.calculer(j)),
            Some(_) => {
                self.remarque(e, format!("{cle} renvoie à une étape plus loin dans la liste, ignorée"));
                None
            }
            None => {
                self.remarque(e, format!("{cle} renvoie à {id}, absente"));
                None
            }
        }
    }

    /// `a` op `b`, deux volumes ; une opération qui échoue est sautée (`a` reste).
    fn operer(&mut self, e: &Etape, a: Volume, b: &Volume, op: Op) -> Option<Volume> {
        match booleens::combiner(&a, b, op) {
            Ok(v) => v,
            Err(x) => {
                self.remarque(e, format!("{} sautée ({x})", op.nom().to_lowercase()));
                Some(a)
            }
        }
    }

    /// Le volume de l'étape `i` : ses renvois d'abord, puis elle, l'avancement
    /// tenu à jour.
    fn calculer(&mut self, i: usize) -> Option<Volume> {
        if let Some(v) = self.faits.get(&i) {
            return v.clone();
        }
        if arrete(self.suivi) {
            return None;
        }
        if self.suivi.is_some() {
            let arbre = self.arbre;
            let e = &arbre.etapes[i];
            // Les renvois d'abord (sans remarque : l'étape les relira), pour que
            // l'étape en cours soit bien celle-ci pendant son calcul
            for (_, id) in &e.renvois {
                if let Some(j) = arbre.etapes.iter().position(|x| &x.id == id).filter(|&j| j < i) {
                    self.calculer(j);
                }
            }
            let nom = if e.nom.is_empty() { e.genre.clone() } else { e.nom.clone() };
            avancer(self.suivi, |a| a.etape = nom);
        }
        let v = self.calculer_seule(i);
        avancer(self.suivi, |a| a.faites += 1);
        v
    }

    /// Le volume de l'étape `i`, repris de la mémoire s'il y est, sinon calculé (et
    /// rangé, si le calcul n'a pas été arrêté en route).
    fn calculer_seule(&mut self, i: usize) -> Option<Volume> {
        if let Some(v) = self.faits.get(&i) {
            return v.clone();
        }
        let arbre = self.arbre;
        let e = &arbre.etapes[i];
        // Ses renvois d'abord : les remarques qui suivent sont alors les siennes
        // seules, et une étape reprise a aussi les leurs parmi les calculées
        for (_, id) in &e.renvois {
            if let Some(j) = arbre.etapes.iter().position(|x| &x.id == id).filter(|&j| j < i) {
                self.calculer(j);
            }
        }
        let cle = self.cles.get(i).copied();
        if let (Some(m), Some(k)) = (self.memoire, cle) {
            let repris = m.lock().ok().and_then(|mut m| {
                let t = m.tour;
                m.volumes.prendre(k, t)
            });
            if let Some((v, brutes, s)) = repris {
                for x in brutes {
                    self.remarque(e, x);
                }
                self.faits.insert(i, v.clone());
                self.ouvertes.insert(i, s);
                return v;
            }
        }
        let debut = self.brutes.len();
        let v = self.calculer_neuve(i);
        if let (Some(m), Some(k)) = (self.memoire, cle) {
            if !arrete(self.suivi) {
                let brutes = self.brutes[debut..].to_vec();
                if let Ok(mut m) = m.lock() {
                    let t = m.tour;
                    let s = self.ouvertes.get(&i).cloned().unwrap_or_default();
                    m.volumes.ranger(k, &e.id, (v.clone(), brutes, s), t);
                }
            }
        }
        v
    }

    fn calculer_neuve(&mut self, i: usize) -> Option<Volume> {
        if let Some(v) = self.faits.get(&i) {
            return v.clone();
        }
        let arbre = self.arbre;
        let e = &arbre.etapes[i];
        let n = |k: &str, d: f64| e.nombre(k).unwrap_or(d);
        let fi = self.finesse;
        let cotes = |d: f64| fi.reduire(n("segs", d).round().max(3.0) as usize, fi.min_tour);
        let arrondi = |d: f64| fi.reduire(n("segs", d).round().max(1.0) as usize, fi.min_arrondi);
        let v = match e.genre.as_str() {
            "cube" => self.primitive(e, pave(n("x", 1.0), n("y", 1.0), n("z", 1.0))),
            "sphere" => {
                let r = n("r", 0.5);
                self.primitive(e, pave_arrondi(2.0 * r, 2.0 * r, 2.0 * r, r, cotes(24.0)))
            }
            "cylinder" => {
                let (r, h) = (n("r", 0.5), n("h", 1.0));
                let (mut bas, mut haut) = (n("chanfrein_bas", 0.0).clamp(0.0, r.max(0.0)), n("chanfrein_haut", 0.0).clamp(0.0, r.max(0.0)));
                if bas + haut > h && h > 0.0 {
                    let f = h / (bas + haut);
                    (bas, haut) = (bas * f, haut * f);
                }
                if (bas, haut) != (n("chanfrein_bas", 0.0), n("chanfrein_haut", 0.0)) {
                    self.remarque(e, format!("chanfreins ramenés à {bas:.3} / {haut:.3} (rayon {r}, hauteur {h})"));
                }
                let f = if bas > 0.0 || haut > 0.0 {
                    cylindre_chanfreine(r, h, cotes(24.0), bas, haut, fi.reduire(n("segs_chanfrein", 1.0).round().max(1.0) as usize, fi.min_arrondi))
                } else {
                    cylindre(r, r, h, cotes(24.0))
                };
                self.primitive(e, f)
            }
            "cone" => self.primitive(e, cylindre(n("r", 0.5), 0.0, n("h", 1.0), cotes(24.0))),
            "transition" => {
                let (rx, rz, x, z) = (n("rx", 0.5), n("rz", 0.5), n("x", 1.0), n("z", 1.0));
                let (hc, mut ht, hp) = (n("h_cylindre", 0.5).max(0.0), n("h_transition", 1.0), n("h_prisme", 0.5).max(0.0));
                if [rx, rz, x, z].iter().any(|v| *v <= 0.0) {
                    self.remarque(e, "rayons et côtés doivent être positifs".into());
                    None
                } else {
                    if ht <= 0.0 {
                        ht = 0.001;
                        self.remarque(e, "transition ramenée à 0,001 : il faut une longueur pour passer de l'ellipse au rectangle".into());
                    }
                    let sections = fi.reduire(n("segs_transition", 8.0).round().max(1.0) as usize, 2);
                    self.primitive(e, transition(rx, rz, x, z, hc, ht, hp, cotes(24.0), sections))
                }
            }
            "maillage" => match arbre.maillage(&e.maillage) {
                // Ouvert : une surface, sans volume (5.40)
                Some(m) if !ferme(&m.triangles) => None,
                Some(m) => self.primitive(e, Solide { sommets: m.sommets.clone(), faces: m.triangles.iter().map(|t| t.to_vec()).collect() }),
                None => {
                    self.remarque(e, format!("maillage {} absent de la brique", e.maillage));
                    None
                }
            },
            "roundedBox" => {
                let (x, y, z) = (n("x", 2.0), n("y", 2.0), n("z", 2.0));
                let r = n("r", 0.2).min(x / 2.0 - 0.001).min(y / 2.0 - 0.001).min(z / 2.0 - 0.001);
                self.primitive(e, pave_arrondi(x, y, z, r, arrondi(8.0)))
            }
            "procedure" => match arbre.procedure(&e.procedure) {
                Some(p) => {
                    let valeurs: HashMap<String, String> = e.valeurs.iter().cloned().collect();
                    match crate::procedure::executer(p, &valeurs, n("unite", p.echelle), fi.rang(), &arbre.profils, &arbre.reseaux, None) {
                        Ok(r) => {
                            // Ses faces, neutres, prennent l'aspect de l'étape
                            let aspect = if e.aspect.is_empty() { 0 } else { self.aspects.iter().position(|a| *a == e.aspect).map_or(0, |k| k as u16 + 1) };
                            Some(booleens::sans_neutre(&r.volume, aspect))
                        }
                        Err(x) => {
                            self.remarque(e, format!("procédure {} : {x}", p.nom));
                            None
                        }
                    }
                }
                None => {
                    self.remarque(e, format!("procédure {} absente de la brique", e.procedure));
                    None
                }
            },
            "union" => match assortir(self.renvoi(i, "a"), self.renvoi(i, "b")) {
                (Some(Some(a)), Some(Some(b))) if n("chanfrein", 0.0) > 0.0 && fi.jonctions => {
                    let segs = (n("segs_chanfrein", 1.0).round().max(1.0) as usize).min(fi.max_jonction);
                    match crate::chanfrein::unir(&a, &b, n("chanfrein", 0.0), segs) {
                        Ok((v, bilan)) => {
                            // Les congés et chanfreins de jonction : l'aspect de a
                            let v = v.map(|v| booleens::sans_neutre(&v, booleens::aspect_principal(&a)));
                            if bilan.cordons == 0 && bilan.courts == 0 && bilan.ramene.is_none() {
                                self.remarque(e, "chanfrein : aucune arête creuse entre a et b".into());
                            }
                            if let Some(x) = bilan.ramene {
                                self.remarque(e, format!("chanfrein ramené à {} pour tenir sur les faces voisines", format!("{x:.3}").replace('.', ",")));
                            }
                            v
                        }
                        Err(x) => {
                            self.remarque(e, format!("chanfrein sauté ({x})"));
                            self.operer(e, a, &b, Op::Union)
                        }
                    }
                }
                (Some(Some(a)), Some(Some(b))) => self.operer(e, a, &b, Op::Union),
                (Some(a), Some(b)) => a.or(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => None,
            },
            "subtract" => match outiller(self.renvoi(i, "a"), self.renvoi(i, "b")) {
                (Some(Some(a)), Some(Some(b))) => self.operer(e, a, &b, Op::Difference),
                (Some(a), _) => a,
                (None, _) => None,
            },
            "intersect" => match assortir(self.renvoi(i, "a"), self.renvoi(i, "b")) {
                (Some(Some(a)), Some(Some(b))) => match booleens::combiner(&a, &b, Op::Intersection) {
                    Ok(v) => v,
                    Err(x) => {
                        self.remarque(e, format!("intersection impossible ({x})"));
                        None
                    }
                },
                _ => None,
            },
            // Le OU exclusif : (a − b) ∪ (b − a), ce qui est dans l'une ou l'autre
            // mais pas dans les deux
            "xor" => match assortir(self.renvoi(i, "a"), self.renvoi(i, "b")) {
                (Some(Some(a)), Some(Some(b))) => {
                    let ab = self.operer(e, a.clone(), &b, Op::Difference);
                    let ba = self.operer(e, b, &a, Op::Difference);
                    match (ab, ba) {
                        (Some(x), Some(y)) => self.operer(e, x, &y, Op::Union),
                        (x, y) => x.or(y),
                    }
                }
                (Some(a), Some(b)) => a.or(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => None,
            },
            "repeat" => match self.renvoi(i, "src") {
                Some(Some(base)) => {
                    let fois = n("n", 2.0).round().max(1.0) as usize;
                    let d = [n("dx", 0.0), n("dy", 0.0), n("dz", 0.0)];
                    // Le pas de rotation, lu comme `tourner` (X, puis Y, puis Z)
                    // (autour d'un seul axe : l'angle k fois le pas, exact aux quarts de tour)
                    let ro = [n("rx", 0.0), n("ry", 0.0), n("rz", 0.0)];
                    let un_axe = ro.iter().filter(|x| **x != 0.0).count() <= 1;
                    let pas = rotation_xyz(ro);
                    let mut m = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                    let mut r = Some(base.clone());
                    for k in 1..fois {
                        let k = k as f64;
                        m = if un_axe { rotation_xyz(ro.map(|x| k * x)) } else { produit(&pas, &m) };
                        let f = |p: [f64; 3]| {
                            let q: [f64; 3] = std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2]);
                            [q[0] + k * d[0], q[1] + k * d[1], q[2] + k * d[2]]
                        };
                        match booleens::transformer(&base, f, false) {
                            Ok(copie) => {
                                r = match r {
                                    Some(a) => self.operer(e, a, &copie, Op::Union),
                                    None => Some(copie),
                                }
                            }
                            Err(x) => self.remarque(e, format!("copie {k} impossible ({x})")),
                        }
                    }
                    r
                }
                Some(None) => None,
                None => {
                    self.remarque(e, "rien à répéter".into());
                    None
                }
            },
            g => {
                self.remarque(e, format!("genre inconnu « {g} », ignoré"));
                None
            }
        };
        let s = placer_surfaces(e, self.surfaces_de(i));
        let v = v.and_then(|v| self.placer(e, v));
        self.ouvertes.insert(i, Arc::new(s));
        self.faits.insert(i, v.clone());
        v
    }

    /// Déplacer, puis tourner (degrés : X, puis Y, puis Z), puis mettre à l'échelle.
    fn placer(&mut self, e: &Etape, v: Volume) -> Option<Volume> {
        match placer(e, &v) {
            Ok(None) => {
                self.remarque(e, "échelle nulle : volume aplati, ignoré".into());
                None
            }
            Ok(x) => x,
            Err(x) => {
                self.remarque(e, format!("placement impossible ({x})"));
                Some(v)
            }
        }
    }
}

/// Union et intersection : les faces neutres de chaque opérande prennent l'aspect
/// principal de l'autre (une chose sans aspect prend celui de la chose à laquelle
/// elle s'unit).
fn assortir(a: Option<Option<Volume>>, b: Option<Option<Volume>>) -> (Option<Option<Volume>>, Option<Option<Volume>>) {
    match (a, b) {
        (Some(Some(a)), Some(Some(b))) => {
            let (pa, pb) = (booleens::aspect_principal(&a), booleens::aspect_principal(&b));
            (Some(Some(booleens::sans_neutre(&a, pb))), Some(Some(booleens::sans_neutre(&b, pa))))
        }
        x => x,
    }
}

/// Soustraction : un outil qui a un aspect l'imprime sur les parois qu'il creuse ;
/// ses faces neutres prennent l'aspect principal de la pièce.
fn outiller(a: Option<Option<Volume>>, b: Option<Option<Volume>>) -> (Option<Option<Volume>>, Option<Option<Volume>>) {
    match (a, b) {
        (Some(Some(a)), Some(Some(b))) => {
            let pa = booleens::aspect_principal(&a);
            (Some(Some(a)), Some(Some(booleens::sans_neutre(&b, pa))))
        }
        x => x,
    }
}

/// Le volume `v` transformé par une étape : déplacer, puis tourner (degrés : X, puis
/// Y, puis Z), puis mettre à l'échelle. `Ok(None)` : une échelle nulle l'aplatit.
/// La matrice d'une rotation en degrés, dans l'ordre de `placer` : X, puis Y, puis Z.
fn rotation_xyz(ro: [f64; 3]) -> [[f64; 3]; 3] {
    let (cx, sx) = degres(ro[0]);
    let (cy, sy) = degres(ro[1]);
    let (cz, sz) = degres(ro[2]);
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    produit(&rz, &produit(&ry, &rx))
}

fn produit(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

pub fn placer(e: &Etape, v: &Volume) -> Result<Option<Volume>, String> {
    {
        let (t, ro, sc) = (e.translation, e.rotation, e.echelle);
        if t == [0.0; 3] && ro == [0.0; 3] && sc == [1.0; 3] {
            return Ok(Some(v.clone()));
        }
        if sc.contains(&0.0) {
            return Ok(None);
        }
        let (cx, sx) = degres(ro[0]);
        let (cy, sy) = degres(ro[1]);
        let (cz, sz) = degres(ro[2]);
        let f = |p: [f64; 3]| {
            let p = [p[0] + t[0], p[1] + t[1], p[2] + t[2]];
            let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
            let p = [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy];
            let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
            [p[0] * sc[0], p[1] * sc[1], p[2] * sc[2]]
        };
        booleens::transformer(v, f, sc[0] * sc[1] * sc[2] < 0.0).map(Some)
    }
}

/// Évalue l'arbre depuis sa racine.
pub fn evaluer(a: &Arbre) -> Evaluation {
    evaluer_suivi(a, None)
}

/// Comme `evaluer`, l'avancement tenu dans `suivi` (phase « étapes »).
pub fn evaluer_suivi(a: &Arbre, suivi: Option<&Suivi>) -> Evaluation {
    evaluer_finesse(a, suivi, Finesse::niveau(0))
}

/// Comme `evaluer_suivi`, à une finesse donnée (un niveau de détail).
pub fn evaluer_finesse(a: &Arbre, suivi: Option<&Suivi>, finesse: Finesse) -> Evaluation {
    evaluer_avec(a, suivi, finesse, None)
}

/// Comme `evaluer_suivi`, les volumes des étapes déjà calculées repris de
/// `memoire`, et ceux calculés rangés.
pub fn evaluer_memoire(a: &Arbre, suivi: Option<&Suivi>, memoire: &Mutex<Memoire>) -> Evaluation {
    evaluer_avec(a, suivi, Finesse::niveau(0), Some(memoire))
}

fn evaluer_avec(a: &Arbre, suivi: Option<&Suivi>, finesse: Finesse, memoire: Option<&Mutex<Memoire>>) -> Evaluation {
    avancer(suivi, |x| {
        *x = Avancement { phase: "étapes".into(), total: crate::structure::descendants(a, &a.racine).len(), arret: x.arret, ..Default::default() };
    });
    if let Some(mut m) = memoire.and_then(|m| m.lock().ok()) {
        m.tour += 1;
    }
    let cles = empreintes(a, finesse);
    let mut ev = Eval { arbre: a, aspects: crate::modele::aspects_de(a), faits: HashMap::new(), ouvertes: HashMap::new(), remarques: Vec::new(), brutes: Vec::new(), suivi, finesse, cles, memoire };
    let (volume, surfaces) = match a.etapes.iter().position(|e| e.id == a.racine) {
        Some(i) => {
            let v = ev.calculer(i);
            (v, ev.ouvertes.get(&i).cloned().unwrap_or_default())
        }
        None => {
            ev.remarques.push(format!("racine {} absente", a.racine));
            (None, Surfaces::default())
        }
    };
    if !surfaces.is_empty() {
        let n: usize = surfaces.iter().map(|s| s.triangles.len()).sum();
        ev.remarques.push(format!("surface ouverte ({n} triangles) : rendue des deux côtés, sans volume ni diagnostic"));
    }
    let mut faits: Vec<(usize, Volume)> = ev.faits.into_iter().filter_map(|(i, v)| Some((i, v?))).collect();
    faits.sort_by_key(|(i, _)| *i);
    let empreintes = faits.iter().filter_map(|(i, _)| Some((a.etapes[*i].id.clone(), *ev.cles.get(*i)?))).collect();
    let etapes = faits.into_iter().map(|(i, v)| (a.etapes[i].id.clone(), if a.etapes[i].nom.is_empty() { a.etapes[i].id.clone() } else { a.etapes[i].nom.clone() }, a.etapes[i].genre.clone(), v)).collect();
    let ouvertes = ev.ouvertes.iter().map(|(i, s)| (a.etapes[*i].id.clone(), s.iter().map(|x| x.triangles.len()).sum::<usize>())).filter(|x| x.1 > 0).collect();
    Evaluation { volume, surfaces, remarques: ev.remarques, etapes, empreintes, ouvertes }
}

/// Ce que la vue 3D dessine d'une brique : 11 nombres par sommet (position, normale,
/// teinte, uv), à facettes, et sa boîte.
#[derive(Clone, Debug, Default)]
pub struct Maillage {
    pub sommets: Vec<f32>,
    pub triangles: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Le point du repère de la brique (l'origine CSG) qui a été mis au centre :
    /// cette origine est en `-decalage` dans le maillage.
    pub decalage: [f32; 3],
    /// L'aspect de chaque triangle (0 : neutre), pour le reteindre sans refaire
    /// la forme ; vide hors d'un rendu de brique.
    pub aspects: Vec<u16>,
}

impl Maillage {
    /// Le même maillage teint d'une autre palette : seules les teintes et la
    /// brillance des sommets changent.
    pub fn reteint(&self, palette: &Palette) -> Maillage {
        let mut m = self.clone();
        for (k, t) in m.sommets.chunks_exact_mut(33).enumerate() {
            let (couleur, brillance) = palette.teinte(self.aspects.get(k).copied().unwrap_or(0));
            let uv = brillance.map_or([0.5, 0.5], |b| [2.0 + b.clamp(0.0, 1.0), 0.5]);
            for s in t.chunks_exact_mut(11) {
                s[6..9].copy_from_slice(&couleur);
                s[9..11].copy_from_slice(&uv);
            }
        }
        m
    }
}

/// Les triangles du volume, à facettes, teints de `couleur`, recentrés sur
/// le centre de leur boîte.
/// Les teintes d'un rendu, par aspect : 0 (neutre) la couleur de la brique, puis
/// les aspects de l'arbre (`modele::aspects_de`) ; chacun avec sa brillance (aucune
/// : l'éclairage ordinaire).
#[derive(Clone, Debug, Default)]
pub struct Palette {
    pub teintes: Vec<([f32; 3], Option<f32>)>,
}

impl Palette {
    pub fn teinte(&self, a: u16) -> ([f32; 3], Option<f32>) {
        self.teintes.get(a as usize).or(self.teintes.first()).copied().unwrap_or(([0.7; 3], None))
    }
}

pub fn maillage(v: &Volume, palette: &Palette) -> Maillage {
    maillage_centre(v, palette, None)
}

/// Comme `maillage`, recentré sur `centre` s'il est donné (le centre de la brique
/// entière, pour une étape du modeleur montrée à sa place) au lieu du sien.
pub fn maillage_centre(v: &Volume, palette: &Palette, centre: Option<[f32; 3]>) -> Maillage {
    let (ps, tris, aspects) = booleens::triangles_aspects(v);
    maillage_de(&ps, &tris, &aspects, palette, centre)
}

/// Comme `maillage_centre`, depuis des sommets et des triangles (un rendu relu du
/// cache).
pub fn maillage_de(ps: &[[f64; 3]], tris: &[[usize; 3]], aspects: &[u16], palette: &Palette, centre: Option<[f32; 3]>) -> Maillage {
    let mut m = Maillage { sommets: Vec::with_capacity(tris.len() * 33), triangles: tris.len(), min: [f32::MAX; 3], max: [f32::MIN; 3], decalage: [0.0; 3], aspects: (0..tris.len()).map(|k| aspects.get(k).copied().unwrap_or(0)).collect() };
    for (k, t) in tris.iter().enumerate() {
        let (couleur, brillance) = palette.teinte(aspects.get(k).copied().unwrap_or(0));
        // La brillance passe par l'uv (au-delà de 1,5 : le shader la lit)
        let uv = brillance.map_or([0.5, 0.5], |b| [2.0 + b.clamp(0.0, 1.0), 0.5]);
        let [a, b, c] = t.map(|i| ps[i]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-30);
        let n = n.map(|x| (x / l) as f32);
        for p in [a, b, c] {
            let p = p.map(|x| x as f32);
            for i in 0..3 {
                m.min[i] = m.min[i].min(p[i]);
                m.max[i] = m.max[i].max(p[i]);
            }
            m.sommets.extend_from_slice(&p);
            m.sommets.extend_from_slice(&n);
            m.sommets.extend_from_slice(&couleur);
            m.sommets.extend_from_slice(&uv);
        }
    }
    if tris.is_empty() {
        (m.min, m.max) = ([0.0; 3], [0.0; 3]);
    }
    // Comme rBang (AsmVerse.spawnBrick) : la géométrie est recentrée sur le
    // centre de sa boîte. C'est le repère des poses d'une construction et des
    // slots (repère centré de la Forge).
    let c: [f32; 3] = centre.unwrap_or_else(|| std::array::from_fn(|i| (m.min[i] + m.max[i]) / 2.0));
    for s in m.sommets.chunks_exact_mut(11) {
        for i in 0..3 {
            s[i] -= c[i];
        }
    }
    for i in 0..3 {
        m.min[i] -= c[i];
        m.max[i] -= c[i];
    }
    m.decalage = c;
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(f: &Solide) -> f64 {
        f.volume()
    }

    fn ferme(f: &Solide) -> bool {
        booleens::volume_f64(&f.sommets, &f.faces).is_ok()
    }

    #[test]
    fn les_primitives_sont_fermees_et_ont_le_bon_volume() {
        let c = pave(1.0, 2.0, 3.0);
        assert!(ferme(&c));
        assert!((volume(&c) - 6.0).abs() < 1e-5);
        let y = cylindre(0.5, 0.5, 2.0, 64);
        assert!(ferme(&y));
        assert!((volume(&y) - std::f64::consts::PI * 0.25 * 2.0).abs() < 0.01);
        let k = cylindre(0.5, 0.0, 3.0, 64);
        assert!(ferme(&k));
        assert!((volume(&k) - std::f64::consts::PI * 0.25).abs() < 0.01);
        let s = pave_arrondi(1.0, 1.0, 1.0, 0.5, 48);
        assert!(ferme(&s), "sphère");
        assert!((volume(&s) - 4.0 / 3.0 * std::f64::consts::PI * 0.125).abs() < 0.01);
        let b = pave_arrondi(1.0, 2.0, 3.0, 0.1, 16);
        assert!(ferme(&b), "pavé arrondi");
        assert!(volume(&b) < 6.0 && volume(&b) > 5.9);
    }

    fn etape(id: &str, genre: &str, nombres: &[(&str, f64)], renvois: &[(&str, &str)]) -> Etape {
        Etape {
            id: id.into(),
            genre: genre.into(),
            nom: id.into(),
            nombres: nombres.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            renvois: renvois.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            translation: [0.0; 3],
            rotation: [0.0; 3],
            echelle: [1.0; 3],
            visible: true,
            maillage: String::new(),
            aspect: String::new(),
            procedure: String::new(),
            valeurs: Vec::new(),
        }
    }

    fn mesure(a: &Arbre) -> (f64, Vec<String>) {
        let e = evaluer(a);
        (e.volume.map(|v| booleens::forme(&v).volume()).unwrap_or(0.0), e.remarques)
    }

    #[test]
    fn soustraction_union_et_renvoi_absent() {
        let mut trou = etape("b", "cylinder", &[("r", 0.25), ("h", 4.0), ("segs", 64.0)], &[]);
        trou.rotation = [90.0, 0.0, 0.0];
        let a = Arbre {
            racine: "d".into(),
            etapes: vec![
                etape("a", "cube", &[("x", 1.0), ("y", 1.0), ("z", 1.0)], &[]),
                trou,
                etape("c", "union", &[], &[("a", "a"), ("b", "absente")]),
                etape("d", "subtract", &[], &[("a", "c"), ("b", "b")]),
            ],
            maillages: Vec::new(),
            procedures: Vec::new(),
            profils: Vec::new(),
            reseaux: Vec::new(),
        };
        let (v, r) = mesure(&a);
        assert!((v - (1.0 - std::f64::consts::PI * 0.0625)).abs() < 0.01, "{v}");
        assert_eq!(r.len(), 1, "{r:?}");
    }

    #[test]
    fn repetition_et_placement() {
        let mut cube = etape("a", "cube", &[("x", 1.0), ("y", 1.0), ("z", 1.0)], &[]);
        cube.translation = [10.0, 0.0, 0.0];
        cube.echelle = [-1.0, 1.0, 1.0];
        let a = Arbre { racine: "r".into(), etapes: vec![cube, etape("r", "repeat", &[("n", 3.0), ("dx", 2.0)], &[("src", "a")])], maillages: Vec::new(), procedures: Vec::new(), profils: Vec::new(), reseaux: Vec::new() };
        let e = evaluer(&a);
        assert!(e.remarques.is_empty(), "{:?}", e.remarques);
        let f = booleens::forme(e.volume.as_ref().unwrap());
        assert!((f.volume() - 3.0).abs() < 1e-4, "{}", f.volume());
        let (lo, hi) = f.boite().unwrap();
        assert!((lo[0] + 10.5).abs() < 1e-4 && (hi[0] + 5.5).abs() < 1e-4, "{lo:?} {hi:?}");
    }

    #[test]
    fn rotation_dans_l_ordre_de_manifold() {
        // Un pavé long en X, tourné de 90° autour de Z, devient long en Y
        let mut p = etape("a", "cube", &[("x", 4.0), ("y", 1.0), ("z", 1.0)], &[]);
        p.rotation = [0.0, 0.0, 90.0];
        let e = evaluer(&Arbre { racine: "a".into(), etapes: vec![p], maillages: Vec::new(), procedures: Vec::new(), profils: Vec::new(), reseaux: Vec::new() });
        let (lo, hi) = booleens::forme(e.volume.as_ref().unwrap()).boite().unwrap();
        assert!((hi[1] - lo[1] - 4.0).abs() < 1e-5 && (hi[0] - lo[0] - 1.0).abs() < 1e-5);
    }
}
