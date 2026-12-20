//! Le chanfrein (ou le congé) des arêtes creuses qu'une union crée : le pied d'un
//! tenon sur une plaque, d'un axe sur un flanc.
//!
//! Chaque triangle d'un volume porte le numéro de sa face d'origine. Après l'union de
//! `a` et `b` (les faces de `b` renumérotées pour ne rien partager avec `a`), les
//! arêtes nouvelles sont celles qui séparent une face de `a` d'une face de `b`. On
//! garde les creuses (l'angle vide fait moins de 180°), on les enchaîne en boucles ou
//! en chaînes, et le long de chacune on balaie un cordon : en chaque point, le coin
//! entre la face de `a` et la face de `b`, fermé par un biseau à la distance `d` sur
//! chaque face (`segs` = 1), ou par un arc tangent aux deux faces (`segs` > 1). Le
//! cordon est enfoncé d'un rien dans la matière et réuni au résultat.

use crate::booleens::{self, Op, Volume};
use crate::csg::Solide;
use std::collections::{HashMap, HashSet};

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V) -> Option<V> {
    let n = dot(a, a).sqrt();
    (n > 1e-12 && n.is_finite()).then(|| mul(a, 1.0 / n))
}

/// Une arête creuse, dans le sens de son triangle de `a` : de `p` à `q`, la
/// demi-arête de ce triangle (`ha`) et celle d'en face (`hb`), et les directions qui
/// s'en éloignent sur la face de `a` (`ua`) et sur celle de `b` (`ub`).
struct Arete {
    p: usize,
    q: usize,
    ha: usize,
    hb: usize,
    ua: V,
    ub: V,
}

/// Le résultat de l'union, lu une fois : positions, face d'origine de chaque
/// triangle, normale de chaque face d'origine.
struct Surface<'a> {
    r: &'a Volume,
    ps: Vec<V>,
    faces: Vec<usize>,
    normales: HashMap<usize, V>,
}

impl<'a> Surface<'a> {
    fn lire(r: &'a Volume) -> Surface<'a> {
        let ps: Vec<V> = r.ps.iter().map(|p| [p.x, p.y, p.z]).collect();
        let faces = booleens::faces_de(r);
        // La normale de chaque face d'origine, pondérée par l'aire : plus sûre que
        // celle d'un triangle effilé du découpage
        let mut normales: HashMap<usize, V> = HashMap::new();
        let mut s = Surface { r, ps, faces, normales: HashMap::new() };
        for t in 0..s.faces.len() {
            let Some([a, b, c]) = s.coins(t) else { continue };
            let e = normales.entry(s.faces[t]).or_insert([0.0; 3]);
            *e = add(*e, cross(sub(b, a), sub(c, a)));
        }
        s.normales = normales;
        s
    }

    fn coins(&self, t: usize) -> Option<[V; 3]> {
        let h = self.r.hs.get(3 * t..3 * t + 3)?;
        let [i, j, k] = [h[0].tail, h[1].tail, h[2].tail];
        (i < self.ps.len() && j < self.ps.len() && k < self.ps.len()).then(|| [self.ps[i], self.ps[j], self.ps[k]])
    }

    fn normale(&self, f: usize) -> Option<V> {
        self.normales.get(&f).copied().and_then(unit)
    }

    /// La place, sur la surface, depuis le milieu de la demi-arête `h0` dans la
    /// direction `w` (dans le plan de son triangle) : la marche passe d'un triangle à
    /// l'autre tant que la surface continue sans pli de plus de 40° (les facettes d'un
    /// cylindre, d'un arrondi), et s'arrête à la première vraie arête. Au plus `max`.
    fn etendue(&self, h0: usize, w: V, max: f64) -> f64 {
        let hs = &self.r.hs;
        let (Some(&a), Some(&b)) = (self.ps.get(hs[h0].tail), self.ps.get(hs[h0].head)) else { return 0.0 };
        let mut x = mul(add(a, b), 0.5);
        let (mut w, mut entree, mut t, mut fait) = (w, h0, h0 / 3, 0.0);
        for _ in 0..256 {
            let Some(p) = self.coins(t) else { return fait };
            let Some(n) = unit(cross(sub(p[1], p[0]), sub(p[2], p[0]))) else { return fait };
            // La sortie : le bord (autre que l'entrée) que le rayon atteint le premier
            let mut sortie: Option<(f64, usize)> = None;
            for i in 0..3 {
                if 3 * t + i == entree {
                    continue;
                }
                let e = sub(p[(i + 1) % 3], p[i]);
                let den = dot(cross(w, e), n);
                if den.abs() < 1e-15 {
                    continue;
                }
                let s = dot(cross(sub(p[i], x), e), n) / den;
                let l = dot(cross(sub(p[i], x), w), n) / den;
                if s > 1e-12 && (-1e-9..=1.0 + 1e-9).contains(&l) && sortie.is_none_or(|(s0, _)| s < s0) {
                    sortie = Some((s, 3 * t + i));
                }
            }
            let Some((s, h)) = sortie else { return fait };
            if fait + s >= max {
                return max;
            }
            fait += s;
            x = add(x, mul(w, s));
            let Some(u) = hs[h].pair().map(|x| x / 3) else { return fait };
            if u >= self.faces.len() {
                return fait;
            }
            if self.faces[u] != self.faces[t] {
                match (self.normale(self.faces[t]), self.normale(self.faces[u])) {
                    (Some(n1), Some(n2)) if dot(n1, n2) >= 0.766 => {}
                    _ => return fait,
                }
            }
            // La direction passe dans le plan du triangle voisin, tournée autour du bord
            let Some(q) = self.coins(u) else { return fait };
            let (Some(nu), Some(e)) = (unit(cross(sub(q[1], q[0]), sub(q[2], q[0]))), unit(sub(self.ps[hs[h].head], self.ps[hs[h].tail]))) else { return fait };
            let Some(w2) = unit(add(mul(e, dot(w, e)), mul(cross(nu, e), dot(w, cross(n, e))))) else { return fait };
            (w, entree, t) = (w2, hs[h].pair, u);
        }
        fait
    }
}

/// `a` ∪ `b`, les arêtes creuses nées de l'union chanfreinées à la distance `d`
/// (`segs` > 1 : arrondies). Rend aussi le nombre de cordons posés, et la plus petite
/// distance à laquelle un cordon a dû être ramené pour tenir sur ses faces.
pub fn unir(a: &Volume, b: &Volume, d: f64, segs: usize) -> Result<(Option<Volume>, usize, Option<f64>), String> {
    let b = booleens::renumeroter(b);
    let de_a: HashSet<usize> = booleens::faces_de(a).into_iter().collect();
    let de_b: HashSet<usize> = booleens::faces_de(&b).into_iter().collect();
    let Some(r0) = booleens::combiner(a, &b, Op::Union)? else { return Ok((None, 0, None)) };
    let s = Surface::lire(&r0);
    let aretes = aretes_creuses(&s, &de_a, &de_b);
    let mut r = r0.clone();
    let (mut n, mut ramene) = (0, None::<f64>);
    for (c, fermee) in chainer(&aretes) {
        // Le cordon tient sur ses deux faces : ramené à 98 % de la plus courte place
        let place = c.iter().map(|&i| s.etendue(aretes[i].ha, aretes[i].ua, d / 0.98).min(s.etendue(aretes[i].hb, aretes[i].ub, d / 0.98))).fold(f64::INFINITY, f64::min);
        let dc = d.min(0.98 * place);
        if dc < d {
            ramene = Some(ramene.map_or(dc, |x| x.min(dc)));
        }
        if dc < 1e-4 {
            continue;
        }
        let Some(t) = cordon(&s.ps, &aretes, &c, fermee, dc, segs.max(1)) else { continue };
        let t = booleens::volume_f64(&t.sommets, &t.faces)?;
        if let Some(x) = booleens::combiner(&r, &t, Op::Union)? {
            r = x;
            n += 1;
        }
    }
    Ok((Some(r), n, ramene))
}

/// Les arêtes entre une face de `a` et une face de `b` dont l'angle vide fait moins
/// de 180° (à 10° près : les jonctions presque planes sont laissées).
fn aretes_creuses(s: &Surface, de_a: &HashSet<usize>, de_b: &HashSet<usize>) -> Vec<Arete> {
    let (r, ps) = (s.r, &s.ps);
    let mut l = Vec::new();
    for t in 0..s.faces.len() {
        if !de_a.contains(&s.faces[t]) {
            continue;
        }
        for k in 0..3 {
            let h = &r.hs[3 * t + k];
            let Some(hb) = h.pair() else { continue };
            let u = hb / 3;
            if u >= s.faces.len() || !de_b.contains(&s.faces[u]) || h.tail >= ps.len() || h.head >= ps.len() {
                continue;
            }
            let (Some(na), Some(nb), Some(e)) = (s.normale(s.faces[t]), s.normale(s.faces[u]), unit(sub(ps[h.head], ps[h.tail]))) else { continue };
            // Presque plane, ou saillante
            if dot(na, nb) > 0.985 || dot(cross(na, nb), e) >= 0.0 {
                continue;
            }
            let (Some(ua), Some(ub)) = (unit(cross(na, e)), unit(cross(nb, mul(e, -1.0)))) else { continue };
            l.push(Arete { p: h.tail, q: h.head, ha: 3 * t + k, hb, ua, ub });
        }
    }
    l
}

/// Les arêtes mises bout à bout : (indices, boucle fermée). Les chaînes ouvertes
/// partent d'un sommet où rien n'arrive.
fn chainer(l: &[Arete]) -> Vec<(Vec<usize>, bool)> {
    let mut sortantes: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut arrivees: HashSet<usize> = HashSet::new();
    for (i, x) in l.iter().enumerate() {
        sortantes.entry(x.p).or_default().push(i);
        arrivees.insert(x.q);
    }
    let mut pris = vec![false; l.len()];
    let mut chaines = Vec::new();
    let departs: Vec<usize> = (0..l.len()).filter(|&i| !arrivees.contains(&l[i].p)).chain(0..l.len()).collect();
    for i0 in departs {
        if pris[i0] {
            continue;
        }
        let mut c = Vec::new();
        let mut i = i0;
        loop {
            pris[i] = true;
            c.push(i);
            match sortantes.get(&l[i].q).and_then(|v| v.iter().copied().find(|&j| !pris[j])) {
                Some(j) => i = j,
                None => break,
            }
        }
        let fermee = l[c[c.len() - 1]].q == l[c[0]].p;
        chaines.push((c, fermee));
    }
    chaines
}

/// La direction d'un bord du cordon en un sommet : l'onglet des directions des deux
/// arêtes qui s'y joignent (exact sur une face plane), allongé au plus 4 fois.
fn onglet(u1: Option<V>, u2: Option<V>) -> Option<V> {
    match (u1, u2) {
        (Some(a), Some(b)) => {
            let m = unit(add(a, b)).unwrap_or(b);
            Some(mul(m, 1.0 / dot(m, a).max(0.25)))
        }
        (a, b) => a.or(b),
    }
}

/// Le cordon d'une chaîne d'arêtes : une section par sommet (le coin enfoncé, le
/// bord sur la face de `a`, l'arc ou rien, le bord sur la face de `b`), reliées en
/// triangles ; bouchée aux deux bouts d'une chaîne ouverte.
fn cordon(ps: &[V], l: &[Arete], c: &[usize], fermee: bool, d: f64, segs: usize) -> Option<Solide> {
    let n = c.len();
    // Les sommets et les arêtes qui y arrivent et en partent ; une arête trop courte
    // (moins d'un millième de d) a une direction peu sûre et ne compte pas
    let longue = |i: usize| dot(sub(ps[l[i].q], ps[l[i].p]), sub(ps[l[i].q], ps[l[i].p])).sqrt() > d * 1e-3;
    let mut sommets: Vec<(V, Option<usize>, Option<usize>)> = Vec::new();
    if fermee {
        for k in 0..n {
            sommets.push((ps[l[c[k]].p], Some(c[(k + n - 1) % n]), Some(c[k])));
        }
    } else {
        for k in 0..=n {
            let p = if k < n { ps[l[c[k]].p] } else { ps[l[c[n - 1]].q] };
            sommets.push((p, k.checked_sub(1).map(|j| c[j]), (k < n).then(|| c[k])));
        }
    }
    if sommets.len() < 2 {
        return None;
    }
    let eps = d * 0.02;
    let m = segs + 2;
    let mut pts: Vec<V> = Vec::with_capacity(sommets.len() * m);
    for &(v, avant, apres) in &sommets {
        let dir = |i: Option<usize>, f: fn(&Arete) -> V| i.filter(|&i| longue(i)).map(|i| f(&l[i]));
        let ma = onglet(dir(avant, |x| x.ua), dir(apres, |x| x.ua)).or_else(|| onglet(avant.map(|i| l[i].ua), apres.map(|i| l[i].ua)))?;
        let mb = onglet(dir(avant, |x| x.ub), dir(apres, |x| x.ub)).or_else(|| onglet(avant.map(|i| l[i].ub), apres.map(|i| l[i].ub)))?;
        let (da, db) = (unit(ma)?, unit(mb)?);
        let (pa, pb) = (add(v, mul(ma, d)), add(v, mul(mb, d)));
        pts.push(sub(v, mul(add(da, db), eps)));
        pts.push(sub(pa, mul(db, eps)));
        // L'arc tangent aux deux faces : une courbe de Bézier rationnelle de sommet v,
        // un arc de cercle quand les deux bords sont à même distance
        let w = ((1.0 - dot(da, db).clamp(-1.0, 1.0)) / 2.0).sqrt();
        for s in 1..segs {
            let t = s as f64 / segs as f64;
            let (k0, k1, k2) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * w, t * t);
            pts.push(mul(add(add(mul(pa, k0), mul(v, k1)), mul(pb, k2)), 1.0 / (k0 + k1 + k2)));
        }
        pts.push(sub(pb, mul(da, eps)));
    }
    let ns = sommets.len();
    let id = |s: usize, j: usize| ((s % ns) * m + j % m) as u32;
    let mut faces: Vec<Vec<u32>> = Vec::new();
    let tours = if fermee { ns } else { ns - 1 };
    for s in 0..tours {
        for j in 0..m {
            let (a, b, c2, d2) = (id(s, j), id(s, j + 1), id(s + 1, j + 1), id(s + 1, j));
            faces.push(vec![a, b, c2]);
            faces.push(vec![a, c2, d2]);
        }
    }
    if !fermee {
        // Les bouts : éventails depuis le coin (la section est étoilée autour de lui)
        for j in 1..m - 1 {
            faces.push(vec![id(0, 0), id(0, j + 1), id(0, j)]);
            faces.push(vec![id(ns - 1, 0), id(ns - 1, j), id(ns - 1, j + 1)]);
        }
    }
    let mut s = Solide { sommets: pts, faces };
    let v = s.volume();
    if !v.is_finite() || v.abs() < 1e-15 {
        return None;
    }
    if v < 0.0 {
        for f in &mut s.faces {
            f.reverse();
        }
    }
    Some(s)
}
