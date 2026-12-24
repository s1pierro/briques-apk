//! La métrologie (3.00) : viser un point d'une pièce, explorer la face plane
//! qui le porte (un disque, un anneau, une autre face plane) ou reconnaître une
//! surface courbe, et calculer de quoi poser une étape sur un repère mesuré
//! (sa rotation et sa translation, dans l'ordre de `csg::placer`).
//!
//! Tout se fait sur le maillage dessiné (`csg::Maillage`, des triangles à plat) :
//! ses sommets communs sont soudés pour retrouver les voisins de chaque
//! triangle.

use crate::csg::Maillage;
use std::collections::HashMap;

pub type V = [f64; 3];

pub fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn moins(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn fois(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn scal(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vect(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norme(a: V) -> f64 {
    scal(a, a).sqrt()
}
pub fn unitaire(a: V) -> V {
    let n = norme(a);
    if n > 1e-300 { fois(a, 1.0 / n) } else { [0.0; 3] }
}

const AUCUN: u32 = u32::MAX;

/// Les triangles d'un maillage, sommets soudés, avec le voisin de chaque côté.
pub struct Adjacence {
    pub points: Vec<V>,
    pub tris: Vec<[u32; 3]>,
    pub normales: Vec<V>,
    /// Le triangle de l'autre côté de chaque côté (a→b, b→c, c→a).
    pub voisins: Vec<[u32; 3]>,
    pub min: V,
    pub max: V,
}

/// Soude les sommets du maillage (positions identiques au bit près) et relie
/// les triangles par leurs côtés.
pub fn adjacence(m: &Maillage) -> Adjacence {
    let s = &m.sommets;
    let n = m.triangles.min(s.len() / 33);
    let mut index: HashMap<[u32; 3], u32> = HashMap::new();
    let mut points: Vec<V> = Vec::new();
    let mut tris = Vec::with_capacity(n);
    for t in 0..n {
        let mut tri = [0u32; 3];
        for (k, x) in tri.iter_mut().enumerate() {
            let o = (t * 3 + k) * 11;
            let p = [s[o], s[o + 1], s[o + 2]];
            *x = *index.entry(p.map(f32::to_bits)).or_insert_with(|| {
                points.push(p.map(|c| c as f64));
                (points.len() - 1) as u32
            });
        }
        tris.push(tri);
    }
    let normales: Vec<V> = tris.iter().map(|t| unitaire(vect(moins(points[t[1] as usize], points[t[0] as usize]), moins(points[t[2] as usize], points[t[0] as usize])))).collect();
    let mut cotes: HashMap<(u32, u32), u32> = HashMap::with_capacity(3 * n);
    let mut voisins = vec![[AUCUN; 3]; n];
    for (t, tri) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            if let Some(&o) = cotes.get(&(b, a)) {
                let (u, j) = ((o / 3) as usize, (o % 3) as usize);
                if voisins[u][j] == AUCUN {
                    voisins[u][j] = t as u32;
                    voisins[t][k] = u as u32;
                    continue;
                }
            }
            cotes.insert((a, b), (t * 3 + k) as u32);
        }
    }
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for p in &points {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    Adjacence { points, tris, normales, voisins, min, max }
}

impl Adjacence {
    fn sommet(&self, t: usize, k: usize) -> V {
        self.points[self.tris[t][k] as usize]
    }
    fn diagonale(&self) -> f64 {
        norme(moins(self.max, self.min)).max(1e-12)
    }
}

/// Le premier triangle que touche le rayon (origine `o`, direction `d`), et la
/// distance le long du rayon.
pub fn viser(a: &Adjacence, o: V, d: V) -> Option<(usize, f64)> {
    if a.tris.is_empty() {
        return None;
    }
    // D'abord la boîte
    let (mut t0, mut t1) = (0.0f64, f64::MAX);
    let marge = 1e-6 * a.diagonale();
    for k in 0..3 {
        let (lo, hi) = (a.min[k] - marge, a.max[k] + marge);
        if d[k].abs() < 1e-15 {
            if o[k] < lo || o[k] > hi {
                return None;
            }
            continue;
        }
        let (mut u, mut v) = ((lo - o[k]) / d[k], (hi - o[k]) / d[k]);
        if u > v {
            std::mem::swap(&mut u, &mut v);
        }
        t0 = t0.max(u);
        t1 = t1.min(v);
    }
    if t0 > t1 {
        return None;
    }
    // Puis chaque triangle (Möller–Trumbore), des deux côtés
    let mut mieux: Option<(usize, f64)> = None;
    for t in 0..a.tris.len() {
        let (p0, p1, p2) = (a.sommet(t, 0), a.sommet(t, 1), a.sommet(t, 2));
        let (e1, e2) = (moins(p1, p0), moins(p2, p0));
        let h = vect(d, e2);
        let det = scal(e1, h);
        if det.abs() < 1e-18 {
            continue;
        }
        let inv = 1.0 / det;
        let s = moins(o, p0);
        let u = inv * scal(s, h);
        if !(-1e-9..=1.0 + 1e-9).contains(&u) {
            continue;
        }
        let q = vect(s, e1);
        let v = inv * scal(d, q);
        if v < -1e-9 || u + v > 1.0 + 1e-9 {
            continue;
        }
        let x = inv * scal(e2, q);
        if x > 1e-12 && mieux.is_none_or(|m| x < m.1) {
            mieux = Some((t, x));
        }
    }
    mieux
}

/// Ce que porte le point visé.
#[derive(Clone, Debug, PartialEq)]
pub enum Genre {
    /// Une surface courbe (la paroi d'un tube, une sphère…) : le point seul.
    Point,
    /// Une face plane bordée d'un cercle, de ce diamètre.
    Disque { d: f64 },
    /// Une face plane entre deux cercles concentriques.
    Anneau { ext: f64, int: f64 },
    /// Une autre face plane, de tant de bords.
    Plane { bords: usize },
}

/// Une face explorée depuis un point visé ; coordonnées du maillage.
#[derive(Clone, Debug)]
pub struct Face {
    pub genre: Genre,
    pub point: V,
    /// Le centre du cercle (extérieur pour un anneau), sinon le centre de
    /// gravité de la face plane, sinon le point visé.
    pub centre: V,
    /// La normale sortante de la face (du triangle visé pour une surface courbe).
    pub normale: V,
    pub aire: f64,
    /// Les bords de la face plane (vides pour une surface courbe).
    pub bords: Vec<Vec<V>>,
}

/// La face plane qui porte le triangle `t0` (visé en `point`) : les triangles
/// voisins de même plan, ses bords, et ce qu'ils dessinent.
pub fn face(a: &Adjacence, t0: usize, point: V) -> Face {
    let n0 = a.normales[t0];
    let p0 = a.sommet(t0, 0);
    let (cos_max, ecart_max) = ((0.5f64).to_radians().cos(), 1e-5 * a.diagonale());
    let mut dedans = vec![false; a.tris.len()];
    let mut region = vec![t0];
    dedans[t0] = true;
    let mut i = 0;
    while i < region.len() {
        let t = region[i];
        i += 1;
        for &v in &a.voisins[t] {
            if v == AUCUN || dedans[v as usize] {
                continue;
            }
            let v = v as usize;
            let plan = (0..3).all(|k| scal(moins(a.sommet(v, k), p0), n0).abs() <= ecart_max);
            if scal(a.normales[v], n0) >= cos_max && plan {
                dedans[v] = true;
                region.push(v);
            }
        }
    }
    // Les côtés du bord, et ce qu'il y a de l'autre côté : une face qui se
    // prolonge presque à plat est une facette d'une surface courbe
    let mut suivant: HashMap<u32, Vec<u32>> = HashMap::new();
    // (comptés à leur longueur : une facette de tube est une longue bande dont
    // seuls les deux petits bouts touchent une face en angle)
    let (mut bords_n, mut lisses) = (0.0f64, 0.0f64);
    let cos_lisse = (25.0f64).to_radians().cos();
    for &t in &region {
        for k in 0..3 {
            let v = a.voisins[t][k];
            if v != AUCUN && dedans[v as usize] {
                continue;
            }
            let l = norme(moins(a.sommet(t, (k + 1) % 3), a.sommet(t, k)));
            bords_n += l;
            if v != AUCUN && scal(a.normales[v as usize], n0) >= cos_lisse {
                lisses += l;
            }
            suivant.entry(a.tris[t][k]).or_default().push(a.tris[t][(k + 1) % 3]);
        }
    }
    let aire: f64 = region.iter().map(|&t| norme(vect(moins(a.sommet(t, 1), a.sommet(t, 0)), moins(a.sommet(t, 2), a.sommet(t, 0)))) / 2.0).sum();
    if bords_n <= 0.0 || 2.0 * lisses > bords_n {
        return Face { genre: Genre::Point, point, centre: point, normale: n0, aire, bords: Vec::new() };
    }
    // La normale de la face : la moyenne de celles de ses triangles, à leur aire
    // (le produit vectoriel en tient compte) ; celle d'un seul triangle minuscule
    // peut s'écarter de quelques centièmes de degré
    let somme = region.iter().fold([0.0; 3], |s, &t| plus(s, vect(moins(a.sommet(t, 1), a.sommet(t, 0)), moins(a.sommet(t, 2), a.sommet(t, 0)))));
    let n0 = if scal(somme, n0) > 0.0 { unitaire(somme) } else { n0 };
    // Les bords, boucle par boucle
    let mut bords: Vec<Vec<V>> = Vec::new();
    loop {
        let Some(&debut) = suivant.iter().find(|(_, l)| !l.is_empty()).map(|(k, _)| k) else { break };
        let mut boucle = Vec::new();
        let mut x = debut;
        while let Some(y) = suivant.get_mut(&x).and_then(|l| l.pop()) {
            boucle.push(a.points[x as usize]);
            x = y;
            if x == debut || boucle.len() > a.points.len() {
                break;
            }
        }
        if boucle.len() >= 3 {
            bords.push(boucle);
        }
    }
    // Le centre de gravité de la face
    let mut g = [0.0; 3];
    for &t in &region {
        let (x, y, z) = (a.sommet(t, 0), a.sommet(t, 1), a.sommet(t, 2));
        let w = norme(vect(moins(y, x), moins(z, x))) / 2.0;
        g = plus(g, fois(plus(plus(x, y), z), w / 3.0));
    }
    let gravite = if aire > 0.0 { fois(g, 1.0 / aire) } else { point };
    let cercles: Vec<Option<(V, f64)>> = bords.iter().map(|b| cercle(b, n0)).collect();
    let (genre, centre) = match cercles.as_slice() {
        [Some((c, r))] => (Genre::Disque { d: 2.0 * r }, *c),
        [Some((c1, r1)), Some((c2, r2))] if norme(moins(*c1, *c2)) <= 0.02 * r1.max(*r2) => {
            let (ce, re, ri) = if r1 >= r2 { (*c1, *r1, *r2) } else { (*c2, *r2, *r1) };
            (Genre::Anneau { ext: 2.0 * re, int: 2.0 * ri }, ce)
        }
        _ => (Genre::Plane { bords: bords.len() }, gravite),
    };
    Face { genre, point, centre, normale: n0, aire, bords }
}

/// Le cercle qui passe au mieux par les points d'un bord plan de normale `n`
/// (Kåsa), s'il en est un : au moins 8 points, aucun à plus de 1 % du rayon.
pub fn cercle(l: &[V], n: V) -> Option<(V, f64)> {
    if l.len() < 8 {
        return None;
    }
    let o = fois(l.iter().fold([0.0; 3], |s, p| plus(s, *p)), 1.0 / l.len() as f64);
    let u = unitaire(if n[0].abs() < 0.9 { vect(n, [1.0, 0.0, 0.0]) } else { vect(n, [0.0, 1.0, 0.0]) });
    let v = vect(n, u);
    let pts: Vec<(f64, f64)> = l.iter().map(|p| (scal(moins(*p, o), u), scal(moins(*p, o), v))).collect();
    let (mut sxx, mut sxy, mut syy, mut sx, mut sy, mut sxz, mut syz, mut sz) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for &(x, y) in &pts {
        let z = x * x + y * y;
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        sx += x;
        sy += y;
        sxz += x * z;
        syz += y * z;
        sz += z;
    }
    let nn = pts.len() as f64;
    // [sxx sxy sx; sxy syy sy; sx sy n] (D E F) = -(sxz syz sz)
    let m = [[sxx, sxy, sx], [sxy, syy, sy], [sx, sy, nn]];
    let b = [-sxz, -syz, -sz];
    let [d, e, f] = resoudre(m, b)?;
    let (cx, cy) = (-d / 2.0, -e / 2.0);
    let r2 = cx * cx + cy * cy - f;
    if r2 <= 0.0 {
        return None;
    }
    let r = r2.sqrt();
    let ecart = pts.iter().map(|&(x, y)| (((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r).abs()).fold(0.0, f64::max);
    (ecart <= 0.01 * r).then(|| (plus(o, plus(fois(u, cx), fois(v, cy))), r))
}

/// Un système 3 × 3 (Cramer).
fn resoudre(m: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: [[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let d = det(m);
    if d.abs() < 1e-300 {
        return None;
    }
    let mut r = [0.0; 3];
    for (j, x) in r.iter_mut().enumerate() {
        let mut c = m;
        for i in 0..3 {
            c[i][j] = b[i];
        }
        *x = det(c) / d;
    }
    Some(r)
}

/// Une transformation affine p ↦ m·p + t.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub m: [[f64; 3]; 3],
    pub t: V,
}

impl Affine {
    pub const IDENTITE: Affine = Affine { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    pub fn lineaire(&self, v: V) -> V {
        let m = &self.m;
        [scal(m[0], v), scal(m[1], v), scal(m[2], v)]
    }
    pub fn appliquer(&self, p: V) -> V {
        plus(self.lineaire(p), self.t)
    }
    /// `self ∘ b` : b d'abord.
    pub fn apres(&self, b: &Affine) -> Affine {
        let mut m = [[0.0; 3]; 3];
        for (i, l) in m.iter_mut().enumerate() {
            for (j, x) in l.iter_mut().enumerate() {
                *x = (0..3).map(|k| self.m[i][k] * b.m[k][j]).sum();
            }
        }
        Affine { m, t: self.appliquer(b.t) }
    }
    pub fn inverse(&self) -> Option<Affine> {
        let a = &self.m;
        let c = |i: usize, j: usize| a[(i + 1) % 3][(j + 1) % 3] * a[(i + 2) % 3][(j + 2) % 3] - a[(i + 1) % 3][(j + 2) % 3] * a[(i + 2) % 3][(j + 1) % 3];
        let det = a[0][0] * c(0, 0) + a[0][1] * c(0, 1) + a[0][2] * c(0, 2);
        if det.abs() < 1e-300 {
            return None;
        }
        let mut m = [[0.0; 3]; 3];
        for (i, l) in m.iter_mut().enumerate() {
            for (j, x) in l.iter_mut().enumerate() {
                *x = c(j, i) / det;
            }
        }
        let inv = Affine { m, t: [0.0; 3] };
        let t = fois(inv.lineaire(self.t), -1.0);
        Some(Affine { m, t })
    }
}

/// Cosinus et sinus d'un angle en degrés, exacts aux quarts de tour (comme
/// `csg::placer`).
fn cs(deg: f64) -> (f64, f64) {
    let r = deg.rem_euclid(360.0);
    if r % 90.0 == 0.0 {
        match (r / 90.0) as usize {
            0 => (1.0, 0.0),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        }
    } else {
        let x = deg.to_radians();
        (x.cos(), x.sin())
    }
}

/// La rotation d'une étape (degrés : X, puis Y, puis Z).
pub fn rotation(r: V) -> [[f64; 3]; 3] {
    let (cx, sx) = cs(r[0]);
    let (cy, sy) = cs(r[1]);
    let (cz, sz) = cs(r[2]);
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let (x, y, z) = (Affine { m: rx, t: [0.0; 3] }, Affine { m: ry, t: [0.0; 3] }, Affine { m: rz, t: [0.0; 3] });
    z.apres(&y).apres(&x).m
}

/// La transformation d'une étape, dans l'ordre de `csg::placer` : déplacer,
/// tourner, mettre à l'échelle.
pub fn transformation(t: V, r: V, s: V) -> Affine {
    let rot = Affine { m: rotation(r), t: [0.0; 3] };
    let ech = Affine { m: [[s[0], 0.0, 0.0], [0.0, s[1], 0.0], [0.0, 0.0, s[2]]], t: [0.0; 3] };
    ech.apres(&rot).apres(&Affine { m: Affine::IDENTITE.m, t })
}

fn arrondi(x: f64, pas: f64) -> f64 {
    let y = (x / pas).round() * pas;
    if y == 0.0 { 0.0 } else { y }
}

/// La rotation (degrés) qui amène l'axe Z de l'étape sur la direction `n`.
pub fn orienter_z(n: V) -> Option<V> {
    let n = unitaire(n);
    if norme(n) < 0.5 {
        return None;
    }
    // R = Rz(0)·Ry(b)·Rx(a) : R·z = (cos a sin b, −sin a, cos a cos b)
    let a = (-n[1]).clamp(-1.0, 1.0).asin().to_degrees();
    let b = if (n[0].abs() + n[2].abs()) < 1e-12 { 0.0 } else { n[0].atan2(n[2]).to_degrees() };
    Some([arrondi(a, 1e-6), arrondi(b, 1e-6), 0.0])
}

/// La translation de l'étape qui amène son origine en `c` (repère de son
/// parent), sa rotation et son échelle gardées.
pub fn centrer(c: V, r: V, s: V) -> Option<V> {
    let sr = transformation([0.0; 3], r, s).inverse()?;
    Some(sr.lineaire(c).map(|x| arrondi(x, 1e-9)))
}
