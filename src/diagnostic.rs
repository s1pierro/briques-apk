//! Le diagnostic d'un volume : ce qui ne va pas dans ses triangles (arêtes de bord ou
//! partagées par plus de deux faces, triangles doublés, dégénérés) et les surfaces qui
//! se recouvrent (faces superposées, feuilles d'épaisseur nulle, parois très fines),
//! ce qui fait scintiller l'affichage.

use crate::booleens::{self, Volume};
use std::collections::HashMap;

/// Deux plans plus proches que cela sont confondus.
const CONFONDUS: f64 = 1e-6;
/// Une paroi plus fine que cela est signalée.
const FINE: f64 = 1e-3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagnostic {
    pub sommets: usize,
    pub triangles: usize,
    /// Arêtes d'une seule face (un trou), et de plus de deux faces.
    pub bords: usize,
    pub aretes_multiples: usize,
    /// Arêtes orientées présentes deux fois dans le même sens.
    pub mal_orientees: usize,
    /// Triangles d'aire nulle.
    pub degeneres: usize,
    /// Sommets distincts à la même position (à 1e-7 près).
    pub sommets_confondus: usize,
    /// Triangles qui ont les mêmes trois sommets qu'un autre.
    pub doubles: usize,
    /// Paires de triangles coplanaires de même sens qui se recouvrent.
    pub superposes: usize,
    /// Paires de triangles opposés dans le même plan qui se recouvrent : une feuille
    /// d'épaisseur nulle.
    pub feuilles: usize,
    /// Paires de triangles opposés, parallèles, à moins de `FINE`, qui se recouvrent.
    pub parois_fines: usize,
    pub epaisseur_min: Option<f64>,
    /// Le centre d'un triangle en défaut, pour aller voir.
    pub exemple: Option<[f64; 3]>,
    pub volume: f64,
}

impl Diagnostic {
    /// Le nombre d'anomalies relevées.
    pub fn anomalies(&self) -> usize {
        self.bords + self.aretes_multiples + self.mal_orientees + self.degeneres + self.sommets_confondus + self.doubles + self.superposes + self.feuilles + self.parois_fines
    }

    /// Les anomalies en clair, une par ligne ; vide si tout va bien.
    pub fn lignes(&self) -> Vec<String> {
        let mut l = Vec::new();
        let mut dire = |n: usize, s: &str| {
            if n > 0 {
                l.push(format!("{n} {s}"));
            }
        };
        dire(self.bords, "arêtes de bord (une seule face)");
        dire(self.aretes_multiples, "arêtes à plus de deux faces");
        dire(self.mal_orientees, "arêtes orientées deux fois dans le même sens");
        dire(self.degeneres, "triangles dégénérés");
        dire(self.sommets_confondus, "sommets confondus avec un autre");
        dire(self.doubles, "triangles doublés");
        dire(self.superposes, "paires de faces superposées de même sens");
        dire(self.feuilles, "paires de faces opposées confondues (feuille d'épaisseur nulle)");
        dire(self.parois_fines, "paires de faces opposées très proches (paroi fine)");
        if let Some(e) = self.epaisseur_min.filter(|_| self.parois_fines > 0) {
            l.push(format!("paroi la plus fine : {e:.2e}"));
        }
        if let Some(p) = self.exemple {
            l.push(format!("par exemple vers ({:.3}, {:.3}, {:.3})", p[0], p[1], p[2]));
        }
        l
    }

    /// En une ligne.
    pub fn resume(&self) -> String {
        let l = self.lignes();
        if l.is_empty() {
            format!("rien à signaler ({} sommets, {} triangles, volume {:.4})", self.sommets, self.triangles, self.volume)
        } else {
            l.join(" ; ")
        }
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Deux triangles du plan se recouvrent-ils sur une aire non nulle ? (axes séparateurs)
fn recouvrement(a: &[[f64; 2]; 3], b: &[[f64; 2]; 3]) -> bool {
    for t in [a, b] {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            let axe = [q[1] - p[1], p[0] - q[0]];
            let l = (axe[0] * axe[0] + axe[1] * axe[1]).sqrt();
            if l < 1e-15 {
                continue;
            }
            let proj = |s: &[[f64; 2]; 3]| {
                let v = s.map(|x| (x[0] * axe[0] + x[1] * axe[1]) / l);
                (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]))
            };
            let ((a0, a1), (b0, b1)) = (proj(a), proj(b));
            if a1 <= b0 + 1e-9 || b1 <= a0 + 1e-9 {
                return false;
            }
        }
    }
    true
}

pub fn diagnostiquer(v: &Volume) -> Diagnostic {
    let (ps, tris) = booleens::triangles(v);
    let mut d = Diagnostic { sommets: ps.len(), triangles: tris.len(), ..Default::default() };
    // Les arêtes
    let mut aretes: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
    for t in &tris {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let e = aretes.entry((a.min(b), a.max(b))).or_default();
            if a < b {
                e.0 += 1;
            } else {
                e.1 += 1;
            }
        }
    }
    for &(av, ar) in aretes.values() {
        match av + ar {
            1 => d.bords += 1,
            2 => {}
            _ => d.aretes_multiples += 1,
        }
        if av > 1 || ar > 1 {
            d.mal_orientees += 1;
        }
    }
    // Les sommets confondus
    let mut cles: HashMap<[i64; 3], usize> = HashMap::new();
    for p in &ps {
        *cles.entry(p.map(|x| (x * 1e7).round() as i64)).or_default() += 1;
    }
    d.sommets_confondus = cles.values().map(|n| n - 1).sum();
    // Les triangles doublés
    let mut vus: HashMap<[usize; 3], usize> = HashMap::new();
    for t in &tris {
        let mut s = *t;
        s.sort();
        *vus.entry(s).or_default() += 1;
    }
    d.doubles = vus.values().map(|n| n - 1).sum();
    // Les plans : normale unitaire, distance à l'origine ; le volume
    let mut plans: Vec<Option<([f64; 3], f64)>> = Vec::with_capacity(tris.len());
    for t in &tris {
        let [a, b, c] = t.map(|i| ps[i]);
        let n = cross(sub(b, a), sub(c, a));
        d.volume += dot(a, cross(b, c)) / 6.0;
        let l = dot(n, n).sqrt();
        if l < 1e-12 {
            d.degeneres += 1;
            d.exemple.get_or_insert(a);
            plans.push(None);
        } else {
            let n = n.map(|x| x / l);
            plans.push(Some((n, dot(n, a))));
        }
    }
    // Les paires de faces parallèles proches qui se recouvrent : seuls les triangles
    // d'un même plan, ou d'un plan voisin, sont comparés
    let centre = |t: &[usize; 3]| -> [f64; 3] { std::array::from_fn(|i| (ps[t[0]][i] + ps[t[1]][i] + ps[t[2]][i]) / 3.0) };
    let index = ParPlan::nouveau(plans.iter().enumerate().filter_map(|(i, p)| p.map(|(n, d)| (i, n, d))));
    let mut voisins = Vec::new();
    for i in 0..tris.len() {
        let Some((ni, di)) = plans[i] else { continue };
        // Deux axes du plan de i
        let e = if ni[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = cross(ni, e);
        let u = u.map(|x| x / dot(u, u).sqrt());
        let w = cross(ni, u);
        let plat = |t: &[usize; 3]| t.map(|k| [dot(ps[k], u), dot(ps[k], w)]);
        index.voisins(ni, di, &mut voisins);
        for &j in voisins.iter().filter(|&&j| j > i) {
            let Some((nj, dj)) = plans[j] else { continue };
            let c = dot(ni, nj);
            let (meme, ecart) = if c > 0.999999 {
                (true, (di - dj).abs())
            } else if c < -0.999999 {
                (false, (di + dj).abs())
            } else {
                continue;
            };
            if (meme && ecart > CONFONDUS) || ecart > FINE {
                continue;
            }
            if !recouvrement(&plat(&tris[i]), &plat(&tris[j])) {
                continue;
            }
            if meme {
                d.superposes += 1;
            } else if ecart <= CONFONDUS {
                d.feuilles += 1;
            } else {
                d.parois_fines += 1;
                d.epaisseur_min = Some(d.epaisseur_min.map_or(ecart, |m: f64| m.min(ecart)));
            }
            d.exemple.get_or_insert_with(|| centre(&tris[i]));
        }
    }
    d
}

/// Les triangles rangés par plan (normale et distance à l'origine, en cases) :
/// deux triangles de plans parallèles, de même sens ou opposés, distants d'au plus
/// `FINE`, sont dans des cases voisines. Évite de comparer toutes les paires.
struct ParPlan {
    cases: HashMap<[i64; 4], Vec<usize>>,
}

/// La largeur d'une case de normale : deux normales parallèles au sens des tests
/// (cosinus > 0,999999, écart < 1,5e-3 par composante) sont dans des cases voisines.
const PAS_NORMALE: f64 = 2e-3;

impl ParPlan {
    fn cle(n: [f64; 3], d: f64) -> [i64; 4] {
        [(n[0] / PAS_NORMALE).floor() as i64, (n[1] / PAS_NORMALE).floor() as i64, (n[2] / PAS_NORMALE).floor() as i64, (d / FINE).floor() as i64]
    }

    fn nouveau(plans: impl Iterator<Item = (usize, [f64; 3], f64)>) -> ParPlan {
        let mut cases: HashMap<[i64; 4], Vec<usize>> = HashMap::new();
        for (i, n, d) in plans {
            cases.entry(ParPlan::cle(n, d)).or_default().push(i);
        }
        ParPlan { cases }
    }

    /// Les triangles des plans voisins de (n, d), de même sens ou opposés (n et d
    /// changés de signe), dans `out`.
    fn voisins(&self, n: [f64; 3], d: f64, out: &mut Vec<usize>) {
        out.clear();
        for (n, d) in [(n, d), (n.map(|x| -x), -d)] {
            let c = ParPlan::cle(n, d);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        for dd in -1..=1 {
                            if let Some(v) = self.cases.get(&[c[0] + dx, c[1] + dy, c[2] + dz, c[3] + dd]) {
                                out.extend_from_slice(v);
                            }
                        }
                    }
                }
            }
        }
        // Près d'une composante nulle, les cases du sens direct et celles du sens
        // opposé se recouvrent : chaque triangle une seule fois
        out.sort_unstable();
        out.dedup();
    }
}

/// La boîte d'un volume : (min, max) sur chaque axe.
pub fn boite(v: &Volume) -> Option<([f64; 3], [f64; 3])> {
    let (ps, _) = booleens::triangles(v);
    let mut b: Option<([f64; 3], [f64; 3])> = None;
    for p in ps {
        let (lo, hi) = b.get_or_insert((p, p));
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    b
}

/// Un plan où une face de `a` et une face de `b` coïncident sur une aire non nulle :
/// sa normale (orientée vers les coordonnées positives), sa distance à l'origine, et
/// si les deux faces regardent du même côté.
#[derive(Clone, Debug, PartialEq)]
pub struct Commune {
    pub normale: [f64; 3],
    pub distance: f64,
    pub meme_sens: bool,
}

impl Commune {
    /// En clair : « z = 0.5 (même sens) », ou le plan par sa normale.
    pub fn texte(&self) -> String {
        let court = |x: f64| {
            let s = format!("{x:.3}");
            let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
            if s == "-0" { "0".to_string() } else { s }
        };
        let sens = if self.meme_sens { "même sens" } else { "face à face" };
        let n = self.normale;
        match (0..3).find(|&i| n[i].abs() > 0.999999) {
            Some(i) => format!("{} = {} ({sens})", ["x", "y", "z"][i], court(self.distance * n[i].signum())),
            None => format!("plan de normale {} {} {} à {} ({sens})", court(n[0]), court(n[1]), court(n[2]), court(self.distance)),
        }
    }
}

/// Les plans où les faces des deux opérandes d'une opération coïncident : là où le
/// calcul doit trancher entre deux surfaces confondues.
pub fn faces_communes(a: &Volume, b: &Volume) -> Vec<Commune> {
    let plans = |v: &Volume| -> (Vec<[f64; 3]>, Vec<([usize; 3], [f64; 3], f64)>) {
        let (ps, tris) = booleens::triangles(v);
        let mut out = Vec::new();
        for t in tris {
            let [p, q, r] = t.map(|i| ps[i]);
            let n = cross(sub(q, p), sub(r, p));
            let l = dot(n, n).sqrt();
            if l >= 1e-12 {
                let n = n.map(|x| x / l);
                out.push((t, n, dot(n, p)));
            }
        }
        (ps, out)
    };
    let ((pa, ta), (pb, tb)) = (plans(a), plans(b));
    let index = ParPlan::nouveau(tb.iter().enumerate().map(|(j, (_, n, d))| (j, *n, *d)));
    let mut voisins = Vec::new();
    let mut out: Vec<Commune> = Vec::new();
    for (ti, ni, di) in &ta {
        let e = if ni[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = cross(*ni, e);
        let u = u.map(|x| x / dot(u, u).sqrt());
        let w = cross(*ni, u);
        let plat = |ps: &[[f64; 3]], t: &[usize; 3]| t.map(|k| [dot(ps[k], u), dot(ps[k], w)]);
        index.voisins(*ni, *di, &mut voisins);
        for (tj, nj, dj) in voisins.iter().map(|&j| &tb[j]) {
            let c = dot(*ni, *nj);
            let (meme, ecart) = if c > 0.999999 {
                (true, (di - dj).abs())
            } else if c < -0.999999 {
                (false, (di + dj).abs())
            } else {
                continue;
            };
            if ecart > CONFONDUS || !recouvrement(&plat(&pa, ti), &plat(&pb, tj)) {
                continue;
            }
            // La normale orientée vers les coordonnées positives, pour regrouper
            let k = (0..3).max_by(|&x, &y| ni[x].abs().total_cmp(&ni[y].abs())).unwrap_or(0);
            let s = if ni[k] < 0.0 { -1.0 } else { 1.0 };
            let (n, d) = (ni.map(|x| x * s), di * s);
            let deja = out.iter().any(|c| c.meme_sens == meme && (c.distance - d).abs() <= CONFONDUS && dot(c.normale, n) > 0.999999);
            if !deja {
                out.push(Commune { normale: n, distance: d, meme_sens: meme });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csg::pave;

    #[test]
    fn un_pave_est_sain() {
        let p = pave(1.0, 2.0, 3.0);
        let v = booleens::volume_f64(&p.sommets, &p.faces).unwrap();
        let d = diagnostiquer(&v);
        assert_eq!(d.anomalies(), 0, "{:?}", d.lignes());
        assert!((d.volume - 6.0).abs() < 1e-9);
    }

    #[test]
    fn des_faces_opposees_proches_sont_vues() {
        let a = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        assert!(recouvrement(&a, &[[0.2, 0.2], [0.6, 0.2], [0.2, 0.6]]));
        assert!(!recouvrement(&a, &[[1.0, 0.0], [2.0, 0.0], [1.0, 1.0]]), "un sommet commun ne suffit pas");
    }
}
