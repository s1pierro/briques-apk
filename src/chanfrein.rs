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

/// Une arête creuse, dans le sens de son triangle de `a` : de `p` à `q`, et les
/// directions qui s'en éloignent sur la face de `a` (`ua`) et sur celle de `b` (`ub`).
struct Arete {
    p: usize,
    q: usize,
    ua: V,
    ub: V,
}

/// `a` ∪ `b`, les arêtes creuses nées de l'union chanfreinées à la distance `d`
/// (`segs` > 1 : arrondies). Rend aussi le nombre de cordons posés.
pub fn unir(a: &Volume, b: &Volume, d: f64, segs: usize) -> Result<(Option<Volume>, usize), String> {
    let b = booleens::renumeroter(b);
    let de_a: HashSet<usize> = booleens::faces_de(a).into_iter().collect();
    let de_b: HashSet<usize> = booleens::faces_de(&b).into_iter().collect();
    let Some(mut r) = booleens::combiner(a, &b, Op::Union)? else { return Ok((None, 0)) };
    let ps: Vec<V> = r.ps.iter().map(|p| [p.x, p.y, p.z]).collect();
    let aretes = aretes_creuses(&r, &ps, &de_a, &de_b);
    let mut n = 0;
    for (c, fermee) in chainer(&aretes) {
        let Some(s) = cordon(&ps, &aretes, &c, fermee, d, segs.max(1)) else { continue };
        let t = booleens::volume_f64(&s.sommets, &s.faces)?;
        if let Some(x) = booleens::combiner(&r, &t, Op::Union)? {
            r = x;
            n += 1;
        }
    }
    Ok((Some(r), n))
}

/// Les arêtes entre une face de `a` et une face de `b` dont l'angle vide fait moins
/// de 180° (à 10° près : les jonctions presque planes sont laissées).
fn aretes_creuses(r: &Volume, ps: &[V], de_a: &HashSet<usize>, de_b: &HashSet<usize>) -> Vec<Arete> {
    let faces = booleens::faces_de(r);
    let coins = |t: usize| [r.hs[3 * t].tail, r.hs[3 * t + 1].tail, r.hs[3 * t + 2].tail];
    // La normale de chaque face d'origine, pondérée par l'aire : plus sûre que celle
    // d'un triangle effilé du découpage
    let mut normales: HashMap<usize, V> = HashMap::new();
    for t in 0..faces.len() {
        let [i, j, k] = coins(t);
        if i >= ps.len() || j >= ps.len() || k >= ps.len() {
            continue;
        }
        let c = cross(sub(ps[j], ps[i]), sub(ps[k], ps[i]));
        let e = normales.entry(faces[t]).or_insert([0.0; 3]);
        *e = add(*e, c);
    }
    let normale = |f: usize| normales.get(&f).copied().and_then(unit);
    let mut l = Vec::new();
    for t in 0..faces.len() {
        if !de_a.contains(&faces[t]) {
            continue;
        }
        for k in 0..3 {
            let h = &r.hs[3 * t + k];
            let Some(u) = h.pair().map(|x| x / 3) else { continue };
            if u >= faces.len() || !de_b.contains(&faces[u]) || h.tail >= ps.len() || h.head >= ps.len() {
                continue;
            }
            let (Some(na), Some(nb), Some(e)) = (normale(faces[t]), normale(faces[u]), unit(sub(ps[h.head], ps[h.tail]))) else { continue };
            // Presque plane, ou saillante
            if dot(na, nb) > 0.985 || dot(cross(na, nb), e) >= 0.0 {
                continue;
            }
            let (Some(ua), Some(ub)) = (unit(cross(na, e)), unit(cross(nb, mul(e, -1.0)))) else { continue };
            l.push(Arete { p: h.tail, q: h.head, ua, ub });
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
