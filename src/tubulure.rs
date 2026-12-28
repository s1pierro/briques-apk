//! La tubulure : un profil balayé le long des arêtes d'un réseau
//! (`crate::reseau`).
//!
//! Le réseau est découpé en **chemins** continus : d'un bout libre ou d'un nœud
//! au suivant, à travers les coudes (sommets de degré 2). À un nœud (degré 3 ou
//! plus), la paire d'arêtes la plus alignée, si elles font au moins 135°, forme
//! le **passage** : son chemin continue à travers le nœud, comme un coude. Les
//! autres arêtes sont des **piquages**, qui s'arrêtent sur l'axe du passage ; un
//! piquage du même profil y reste caché dans le tube du passage. Sans passage,
//! toutes s'arrêtent au centre et une **rotule** (une sphère du rayon qui
//! englobe le profil) comble le nœud.
//!
//! Un coude est cintré au rayon `cintrage` de son sommet (un arc tangent aux
//! deux arêtes), ou vif en onglet à 0. Un coude lisse (6.30) suit la courbe du
//! réseau : ses arêtes courbes sont d'abord découpées en petites arêtes droites
//! (`Reseau::densifier`), raccordées en onglets presque plats. Le profil suit le chemin sans vriller
//! (repère transporté) ; au départ de chaque chemin, son axe y suit la verticale
//! (Y), ou Z pour un chemin qui part à la verticale. Une tubulure creuse est
//! l'union des tubes extérieurs moins l'union des tubes intérieurs ; ceux-ci
//! dépassent aux bouts libres pour les ouvrir.

use crate::reseau::{Reseau, P3};
use std::f64::consts::PI;

/// Un solide de polygones, à orienter et à fermer par l'appelant.
pub struct Maille {
    pub sommets: Vec<P3>,
    pub faces: Vec<Vec<u32>>,
}

/// Les mailles d'une tubulure : celles à réunir, et celles à creuser ensuite.
pub struct Plan {
    pub exterieur: Vec<Maille>,
    pub interieur: Vec<Maille>,
}

/// L'angle minimal du passage d'un nœud.
const PASSAGE: f64 = 135.0;

fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norme(a: P3) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: P3) -> P3 {
    let n = norme(a);
    if n > 1e-12 {
        mul(a, 1.0 / n)
    } else {
        [0.0; 3]
    }
}

/// `x` tourné autour de l'axe unitaire `k` de l'angle `a` (Rodrigues).
fn tourner(x: P3, k: P3, a: f64) -> P3 {
    let (s, c) = a.sin_cos();
    add(add(mul(x, c), mul(cross(k, x), s)), mul(k, dot(k, x) * (1.0 - c)))
}

/// Le repère (u, v) transporté de la tangente `t` à la tangente `t2`, par la
/// plus petite rotation : sans vriller.
fn transporter(u: P3, v: P3, t: P3, t2: P3) -> (P3, P3) {
    let ax = cross(t, t2);
    let s = norme(ax);
    if s < 1e-12 {
        return (u, v);
    }
    let a = s.atan2(dot(t, t2));
    let k = mul(ax, 1.0 / s);
    (tourner(u, k, a), tourner(v, k, a))
}

/// L'angle entre deux directions unitaires.
fn angle(a: P3, b: P3) -> f64 {
    dot(a, b).clamp(-1.0, 1.0).acos()
}

/// La plus grande distance d'un point du profil à son origine (l'axe du tube).
fn rayon_englobant(l: &[[f64; 2]]) -> f64 {
    l.iter().map(|p| p[0].hypot(p[1])).fold(0.0, f64::max)
}

/// `q` est-il à l'intérieur du contour `l` ?
fn dedans(q: [f64; 2], l: &[[f64; 2]]) -> bool {
    let mut c = false;
    for i in 0..l.len() {
        let (a, b) = (l[i], l[(i + 1) % l.len()]);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            c = !c;
        }
    }
    c
}

/// Un profil prêt à balayer : au moins trois points, sens direct, contour simple.
fn preparer(l: &[[f64; 2]], quoi: &str) -> Result<(Vec<[f64; 2]>, Vec<[usize; 3]>), String> {
    let mut l = l.to_vec();
    l.dedup();
    if l.len() > 1 && l.first() == l.last() {
        l.pop();
    }
    if l.len() < 3 {
        return Err(format!("{quoi} : un profil fermé d'au moins trois points"));
    }
    if crate::profil::aire(&l) < 0.0 {
        l.reverse();
    }
    let tris = crate::profil::trianguler(&l);
    if tris.len() != l.len() - 2 {
        return Err(format!("{quoi} : le profil n'est pas un contour simple (il se croise ?)"));
    }
    Ok((l, tris))
}

/// L'autre bout de l'arête `j`, vu du sommet `v`.
fn autre(r: &Reseau, j: usize, v: usize) -> usize {
    let e = &r.aretes[j];
    if e.a == v {
        e.b
    } else {
        e.a
    }
}

/// Pour chaque sommet, la paire d'arêtes qui y continuent : les deux d'un coude,
/// le passage d'un nœud (s'il en a un).
fn passages(r: &Reseau) -> Vec<Option<(usize, usize)>> {
    (0..r.sommets.len())
        .map(|v| {
            let vs = r.voisins(v);
            if vs.len() == 2 {
                return Some((vs[0].0, vs[1].0));
            }
            if vs.len() < 3 {
                return None;
            }
            let p = r.sommets[v].p;
            let d: Vec<P3> = vs.iter().map(|&(_, w)| unit(sub(r.sommets[w].p, p))).collect();
            let mut mieux: Option<(f64, usize, usize)> = None;
            for a in 0..vs.len() {
                for b in a + 1..vs.len() {
                    let x = angle(d[a], d[b]);
                    if mieux.is_none_or(|m| x > m.0 + 1e-12) {
                        mieux = Some((x, vs[a].0, vs[b].0));
                    }
                }
            }
            mieux.filter(|m| m.0 >= PASSAGE.to_radians() - 1e-9).map(|m| (m.1, m.2))
        })
        .collect()
}

/// L'arête qui continue l'arête `j` au sommet `v`.
fn suite(pass: &[Option<(usize, usize)>], v: usize, j: usize) -> Option<usize> {
    match pass[v] {
        Some((a, b)) if a == j => Some(b),
        Some((a, b)) if b == j => Some(a),
        _ => None,
    }
}

/// Un chemin : ses sommets dans l'ordre ; cyclique, il revient à son premier.
struct Chemin {
    sommets: Vec<usize>,
    cyclique: bool,
}

fn chemins(r: &Reseau, pass: &[Option<(usize, usize)>]) -> Vec<Chemin> {
    let mut vu = vec![false; r.aretes.len()];
    let marcher = |v0: usize, j0: usize, vu: &mut Vec<bool>| -> Vec<usize> {
        let (mut v, mut j) = (v0, j0);
        let mut s = vec![v0];
        loop {
            vu[j] = true;
            let w = autre(r, j, v);
            s.push(w);
            match suite(pass, w, j) {
                Some(j2) if !vu[j2] => {
                    v = w;
                    j = j2;
                }
                _ => break,
            }
        }
        s
    };
    let mut l = Vec::new();
    // Les chemins ouverts partent d'un bout : un sommet où l'arête s'arrête
    for v in 0..r.sommets.len() {
        for (j, _) in r.voisins(v) {
            if !vu[j] && suite(pass, v, j).is_none() {
                l.push(Chemin { sommets: marcher(v, j, &mut vu), cyclique: false });
            }
        }
    }
    // Ce qui reste fait des boucles
    for j in 0..r.aretes.len() {
        if !vu[j] {
            let s = marcher(r.aretes[j].a, j, &mut vu);
            let cyclique = s.len() > 2 && s.first() == s.last();
            l.push(Chemin { sommets: s, cyclique });
        }
    }
    l
}

/// Un coude : de combien il tourne, la longueur prise sur chaque arête, son
/// rayon (réduit si les arêtes sont trop courtes).
struct Coude {
    din: P3,
    dout: P3,
    theta: f64,
    t: f64,
    rayon: f64,
}

/// Le coude en `p` entre `a` et `b`, cintré au rayon `r` ; `pa` et `pb` : la
/// part de chaque arête qu'il peut prendre (la moitié si l'autre bout tourne
/// aussi).
fn coude(a: P3, p: P3, b: P3, r: f64, pa: f64, pb: f64) -> Coude {
    let (din, dout) = (unit(sub(p, a)), unit(sub(b, p)));
    let theta = angle(din, dout);
    if r <= 0.0 || theta < 1e-6 {
        return Coude { din, dout, theta, t: 0.0, rayon: 0.0 };
    }
    let tan = (theta / 2.0).tan();
    let t = (r * tan).min(norme(sub(p, a)) * pa).min(norme(sub(b, p)) * pb);
    Coude { din, dout, theta, t, rayon: t / tan }
}

/// La part d'une arête qu'un coude peut prendre, selon que son voisin est un
/// bout de chemin (il ne tourne pas) ou non.
fn part(bout: bool) -> f64 {
    if bout {
        0.999
    } else {
        0.5
    }
}

/// Une section le long d'un chemin : sa place, son repère (u : x du profil,
/// v : y du profil, t : la tangente), l'abscisse le long du chemin, et pour un
/// onglet, la normale du plan où le profil est projeté.
#[derive(Clone, Copy)]
struct Anneau {
    p: P3,
    u: P3,
    v: P3,
    t: P3,
    s: f64,
    onglet: Option<P3>,
}

/// Les sections d'un chemin, dont les places `pts` (les sommets intérieurs
/// avec leur rang dans le réseau). `rmax` : le rayon englobant du profil, pour
/// refuser un coude qui se replierait sur lui-même.
fn anneaux(r: &Reseau, pts: &[(P3, Option<usize>)], cyclique: bool, rmax: f64, seg: usize) -> Result<Vec<Anneau>, String> {
    let der = pts.len() - 1;
    let t0 = unit(sub(pts[1].0, pts[0].0));
    let haut = if t0[1].abs() > 0.99 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let mut v = unit(sub(haut, mul(t0, dot(haut, t0))));
    let mut u = cross(v, t0);
    let mut t = t0;
    let mut l = vec![Anneau { p: pts[0].0, u, v, t, s: 0.0, onglet: None }];
    let pousser = |l: &mut Vec<Anneau>, p: P3, u: P3, v: P3, t: P3, onglet: Option<P3>| {
        let prec = l[l.len() - 1];
        let d = norme(sub(p, prec.p));
        if d < 1e-9 && onglet.is_none() && prec.onglet.is_none() {
            // Même place : la section précédente prend le nouveau repère
            let k = l.len() - 1;
            l[k] = Anneau { p, u, v, t, s: prec.s, onglet };
            return;
        }
        l.push(Anneau { p, u, v, t, s: prec.s + d, onglet });
    };
    for i in 1..der {
        let (a, p, b) = (pts[i - 1].0, pts[i].0, pts[i + 1].0);
        let som = pts[i].1.map(|k| &r.sommets[k]);
        let nom = som.map_or("?", |s| s.nom.as_str());
        let cintrage = som.map_or(0.0, |s| s.cintrage);
        let c = coude(a, p, b, cintrage, part(i == 1), part(i + 1 == der));
        if c.theta < 1e-6 {
            continue;
        }
        if c.rayon > 0.0 {
            if c.rayon < rmax - 1e-9 {
                return Err(if c.rayon < cintrage - 1e-9 {
                    format!("coude à {nom} : les arêtes sont trop courtes pour un cintrage de {cintrage} mm (au plus {:.1} mm ici), et le profil demande au moins {:.1} mm ; allonger les arêtes, ou cintrage 0 pour un onglet vif", c.rayon, rmax)
                } else {
                    format!("coude à {nom} : cintrage de {cintrage} mm plus petit que le profil ({:.1} mm) ; l'agrandir, ou 0 pour un onglet vif", rmax)
                });
            }
            let cos = dot(c.din, c.dout).clamp(-1.0, 1.0);
            let nrm = unit(sub(c.dout, mul(c.din, cos)));
            let centre = add(sub(p, mul(c.din, c.t)), mul(nrm, c.rayon));
            let pas = ((c.theta / (PI / 2.0) * seg as f64).ceil() as usize).max(1);
            for k in 0..=pas {
                let phi = c.theta * k as f64 / pas as f64;
                let (sp, cp) = phi.sin_cos();
                let q = add(centre, add(mul(nrm, -c.rayon * cp), mul(c.din, c.rayon * sp)));
                let tan = unit(add(mul(c.din, cp), mul(nrm, sp)));
                (u, v) = transporter(u, v, t, tan);
                t = tan;
                pousser(&mut l, q, u, v, t, None);
            }
        } else {
            if c.theta > 175f64.to_radians() {
                return Err(format!("{nom} : demi-tour ; il lui faut un cintrage"));
            }
            let m = unit(add(c.din, c.dout));
            (u, v) = transporter(u, v, t, c.din);
            t = c.din;
            pousser(&mut l, p, u, v, t, Some(m));
            (u, v) = transporter(u, v, t, c.dout);
            t = c.dout;
        }
    }
    let tl = unit(sub(pts[der].0, pts[der - 1].0));
    (u, v) = transporter(u, v, t, tl);
    t = tl;
    pousser(&mut l, pts[der].0, u, v, t, None);
    if cyclique {
        // Le repère revenu au départ a tourné autour de la tangente : l'écart
        // est réparti le long du chemin, puis la dernière section (le départ)
        // est retirée
        let (a, z) = (l[0], l[l.len() - 1]);
        let ecart = dot(cross(z.u, a.u), z.t).atan2(dot(z.u, a.u));
        let total = z.s.max(1e-12);
        for x in &mut l {
            let b = ecart * x.s / total;
            let (sb, cb) = b.sin_cos();
            let (u2, v2) = (add(mul(x.u, cb), mul(x.v, sb)), sub(mul(x.v, cb), mul(x.u, sb)));
            x.u = u2;
            x.v = v2;
        }
        l.pop();
    }
    Ok(l)
}

/// La maille d'un chemin de sections : le profil posé sur chacune, les côtés,
/// et ses deux bouts fermés s'il n'est pas cyclique. `allonge` : de combien
/// prolonger chaque bout le long de sa tangente.
fn maille(l: &[Anneau], profil: &[[f64; 2]], tris: &[[usize; 3]], cyclique: bool, allonge: (f64, f64)) -> Maille {
    let n = profil.len();
    let mut sommets: Vec<P3> = Vec::with_capacity(l.len() * n);
    let der = l.len() - 1;
    for (i, a) in l.iter().enumerate() {
        let mut p = a.p;
        if !cyclique && i == 0 {
            p = sub(p, mul(a.t, allonge.0));
        }
        if !cyclique && i == der {
            p = add(p, mul(a.t, allonge.1));
        }
        for q in profil {
            let x = add(p, add(mul(a.u, q[0]), mul(a.v, q[1])));
            sommets.push(match a.onglet {
                // Projeté le long de la tangente d'arrivée sur le plan de l'onglet
                Some(m) => add(x, mul(a.t, -dot(sub(x, p), m) / dot(a.t, m))),
                None => x,
            });
        }
    }
    let s = |anneau: usize, k: usize| (anneau * n + k % n) as u32;
    let mut faces: Vec<Vec<u32>> = Vec::new();
    let tours = if cyclique { l.len() } else { l.len() - 1 };
    for i in 0..tours {
        let j = (i + 1) % l.len();
        for k in 0..n {
            let (a0, a1, b0, b1) = (s(i, k), s(i, k + 1), s(j, k), s(j, k + 1));
            faces.push(vec![a0, a1, b1]);
            faces.push(vec![a0, b1, b0]);
        }
    }
    if !cyclique {
        for t in tris {
            faces.push(vec![s(der, t[0]), s(der, t[1]), s(der, t[2])]);
            faces.push(vec![s(0, t[2]), s(0, t[1]), s(0, t[0])]);
        }
    }
    Maille { sommets, faces }
}

/// Une sphère de centre `c` qui englobe celle de rayon `r`.
fn sphere(c: P3, r: f64, seg: usize) -> Maille {
    let (lat, lon) = (2 * seg.max(2), 4 * seg.max(2));
    let r = r / (PI / lon as f64).cos() / (PI / (2 * lat) as f64).cos();
    let mut sommets = vec![add(c, [0.0, r, 0.0])];
    for j in 1..lat {
        let th = PI * j as f64 / lat as f64;
        for k in 0..lon {
            let ph = 2.0 * PI * k as f64 / lon as f64;
            sommets.push(add(c, [r * th.sin() * ph.cos(), r * th.cos(), r * th.sin() * ph.sin()]));
        }
    }
    sommets.push(add(c, [0.0, -r, 0.0]));
    let sud = (sommets.len() - 1) as u32;
    let p = |j: usize, k: usize| (1 + (j - 1) * lon + k % lon) as u32;
    let mut faces = Vec::new();
    for k in 0..lon {
        faces.push(vec![0, p(1, k + 1), p(1, k)]);
        for j in 1..lat - 1 {
            faces.push(vec![p(j, k), p(j, k + 1), p(j + 1, k + 1), p(j + 1, k)]);
        }
        faces.push(vec![sud, p(lat - 1, k), p(lat - 1, k + 1)]);
    }
    Maille { sommets, faces }
}

/// La tubulure du réseau `r` : le profil `ext` balayé le long de chaque chemin,
/// et, s'il est donné, le profil `int` à creuser. `seg` : segments d'un quart
/// de tour (coudes, rotules).
pub fn tubulure(r: &Reseau, ext: &[[f64; 2]], int: Option<&[[f64; 2]]>, seg: usize) -> Result<Plan, String> {
    if let Some(d) = r.defauts().first() {
        return Err(format!("réseau « {} » : {d}", r.nom));
    }
    let seg = seg.clamp(1, 64);
    // Les courbes lisses, en petites arêtes droites
    let dense = r.densifier(seg);
    let r = &dense;
    let (ext, tris_e) = preparer(ext, "profil extérieur")?;
    let int = match int {
        Some(l) => {
            let (l, t) = preparer(l, "profil intérieur")?;
            if l.iter().any(|q| !dedans(*q, &ext)) {
                return Err("le profil intérieur doit tenir dans l'extérieur".into());
            }
            Some((l, t))
        }
        None => None,
    };
    let rmax = rayon_englobant(&ext);
    let pass = passages(r);
    let place = |v: usize| r.sommets[v].p;
    // Le centre de chaque nœud à passage cintré : le milieu de l'arc, où les
    // piquages s'arrêtent (sinon : le sommet)
    let centres: Vec<P3> = (0..r.sommets.len())
        .map(|v| {
            let Some((j1, j2)) = pass[v].filter(|_| r.degre(v) >= 3) else { return place(v) };
            let (w1, w2) = (autre(r, j1, v), autre(r, j2, v));
            let c = coude(place(w1), place(v), place(w2), r.sommets[v].cintrage, part(suite(&pass, w1, j1).is_none()), part(suite(&pass, w2, j2).is_none()));
            if c.rayon <= 0.0 {
                return place(v);
            }
            let bis = unit(sub(c.dout, c.din));
            add(place(v), mul(bis, c.rayon / (c.theta / 2.0).cos() - c.rayon))
        })
        .collect();
    let allonge = rmax * 0.25 + 0.5;
    let mut plan = Plan { exterieur: Vec::new(), interieur: Vec::new() };
    for ch in chemins(r, &pass) {
        let s = &ch.sommets;
        let pts: Vec<(P3, Option<usize>)> = if ch.cyclique {
            // Une boucle part du milieu de sa première arête : tous ses sommets
            // sont des coudes
            let m = mul(add(place(s[0]), place(s[1])), 0.5);
            let mut l = vec![(m, None)];
            l.extend(s[1..].iter().map(|&v| (place(v), Some(v))));
            l.push((m, None));
            l
        } else {
            let der = s.len() - 1;
            s.iter().enumerate().map(|(i, &v)| (if i == 0 || i == der { centres[v] } else { place(v) }, Some(v))).collect()
        };
        let l = anneaux(r, &pts, ch.cyclique, rmax, seg)?;
        if l.len() < 2 {
            continue;
        }
        plan.exterieur.push(maille(&l, &ext, &tris_e, ch.cyclique, (0.0, 0.0)));
        if let Some((pi, ti)) = &int {
            // L'intérieur dépasse aux bouts libres pour les ouvrir
            let libre = |v: usize| if r.degre(v) == 1 { allonge } else { 0.0 };
            let a = if ch.cyclique { (0.0, 0.0) } else { (libre(s[0]), libre(s[s.len() - 1])) };
            plan.interieur.push(maille(&l, pi, ti, ch.cyclique, a));
        }
    }
    // Les rotules des nœuds sans passage
    for v in 0..r.sommets.len() {
        if r.degre(v) >= 3 && pass[v].is_none() {
            plan.exterieur.push(sphere(place(v), rmax, seg));
            if let Some((pi, _)) = &int {
                plan.interieur.push(sphere(place(v), rayon_englobant(pi), seg));
            }
        }
    }
    Ok(plan)
}

/// Un chemin de points (x, y, z) en réseau : chaque point intérieur cintré au
/// rayon `rayon` ; un chemin qui revient à son premier point fait une boucle.
pub fn chemin(points: &[P3], rayon: f64) -> Result<Reseau, String> {
    let mut l = points.to_vec();
    l.dedup();
    let boucle = l.len() > 3 && l.first() == l.last();
    if boucle {
        l.pop();
    }
    if l.len() < 2 {
        return Err("un chemin d'au moins deux points distincts".into());
    }
    let mut r = Reseau::vide("chemin", "chemin");
    for (k, p) in l.iter().enumerate() {
        let i = r.ajouter(*p);
        r.sommets[i].p = *p;
        r.sommets[i].cintrage = if boucle || (k > 0 && k + 1 < l.len()) { rayon.max(0.0) } else { 0.0 };
        if k > 0 {
            r.relier(i - 1, i)?;
        }
    }
    if boucle {
        let n = r.sommets.len();
        r.relier(n - 1, 0)?;
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cercle(r: f64, n: usize) -> Vec<[f64; 2]> {
        (0..n).map(|k| {
            let a = 2.0 * PI * k as f64 / n as f64;
            [r * a.cos(), r * a.sin()]
        })
        .collect()
    }

    #[test]
    fn coude_et_collecteur() {
        for r in crate::reseau::de_depart() {
            let p = tubulure(&r, &cercle(10.0, 24), Some(&cercle(8.0, 24)), 8).unwrap();
            assert!(!p.exterieur.is_empty());
            assert_eq!(p.exterieur.len(), p.interieur.len());
        }
    }

    #[test]
    fn passage_du_collecteur() {
        let r = &crate::reseau::de_depart()[1];
        let pass = passages(r);
        // s2 (rang 1) : s1 et s3 font environ 150°, le passage ; s4 piquage
        let (a, b) = pass[1].unwrap();
        let mut l = [autre(r, a, 1), autre(r, b, 1)];
        l.sort();
        assert_eq!(l, [0, 2]);
        assert_eq!(chemins(r, &pass).len(), 2);
    }

    #[test]
    fn boucle() {
        let r = chemin(&[[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [40.0, 0.0, 40.0], [0.0, 0.0, 40.0], [0.0, 0.0, 0.0]], 12.0).unwrap();
        let pass = passages(&r);
        let ch = chemins(&r, &pass);
        assert_eq!(ch.len(), 1);
        assert!(ch[0].cyclique);
        assert!(tubulure(&r, &cercle(5.0, 16), None, 4).is_ok());
    }
}
