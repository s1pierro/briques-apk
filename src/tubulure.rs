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
/// avec leur rang dans le réseau), et sa longueur. `rmax` : le rayon englobant
/// du profil, pour refuser un coude qui se replierait sur lui-même.
fn anneaux(r: &Reseau, pts: &[(P3, Option<usize>)], cyclique: bool, rmax: f64, seg: usize) -> Result<(Vec<Anneau>, f64), String> {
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
    let total = l[l.len() - 1].s;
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
    Ok((l, total))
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
        let (l, _) = anneaux(r, &pts, ch.cyclique, rmax, seg)?;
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

// ── Balayage à sections (6.50) ──────────────────────────────────────────────

/// Le chemin unique d'un réseau sans nœud, densifié : ses places (les sommets
/// avec leur rang ; une boucle part du milieu de sa première arête) et s'il
/// boucle.
fn chaine(r: &Reseau) -> Result<(Vec<(P3, Option<usize>)>, bool), String> {
    if let Some(d) = r.defauts().first() {
        return Err(format!("réseau « {} » : {d}", r.nom));
    }
    if let Some(d) = r.defaut_chaine() {
        return Err(format!("réseau « {} » : {d}", r.nom));
    }
    let pass = passages(r);
    let ch = chemins(r, &pass);
    let [ch] = &ch[..] else { return Err(format!("réseau « {} » : {} chemins, une seule chaîne attendue", r.nom, ch.len())) };
    let place = |v: usize| r.sommets[v].p;
    let s = &ch.sommets;
    let pts = if ch.cyclique {
        let m = mul(add(place(s[0]), place(s[1])), 0.5);
        let mut l = vec![(m, None)];
        l.extend(s[1..].iter().map(|&v| (place(v), Some(v))));
        l.push((m, None));
        l
    } else {
        s.iter().map(|&v| (place(v), Some(v))).collect()
    };
    Ok((pts, ch.cyclique))
}

/// Le contour `l` (sens direct) décalé de `d` vers l'extérieur (vers
/// l'intérieur si `d` est négatif) : chaque point poussé le long de la
/// bissectrice de ses deux côtés, à la distance `d` de chacun.
fn decaler(l: &[[f64; 2]], d: f64) -> Vec<[f64; 2]> {
    let n = l.len();
    (0..n)
        .map(|i| {
            let (a, p, b) = (l[(i + n - 1) % n], l[i], l[(i + 1) % n]);
            let normale = |x: [f64; 2], y: [f64; 2]| {
                let (dx, dy) = (y[0] - x[0], y[1] - x[1]);
                let h = dx.hypot(dy).max(1e-12);
                [dy / h, -dx / h]
            };
            let (n1, n2) = (normale(a, p), normale(p, b));
            let s = [n1[0] + n2[0], n1[1] + n2[1]];
            let h = s[0].hypot(s[1]);
            let m = if h < 1e-9 { n1 } else { [s[0] / h, s[1] / h] };
            let k = (d / (m[0] * n1[0] + m[1] * n1[1]).max(0.25)).clamp(-4.0 * d.abs(), 4.0 * d.abs());
            [p[0] + m[0] * k, p[1] + m[1] * k]
        })
        .collect()
}

/// Le raccord des sections d'un balayage (6.50.1) : lisse, une courbe par
/// toutes les sections, à pente continue et sans dépasser ses voisines
/// (interpolation monotone de Fritsch et Carlson) ; droit, des cônes d'une
/// section à la suivante.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Raccord {
    Lisse,
    Droit,
}

/// Les pentes (d/ds) de chaque coordonnée de chaque point aux stations
/// (abscisse, profil) rangées : nulles en raccord droit (inutiles), monotones
/// en raccord lisse.
fn pentes(stations: &[(f64, Vec<[f64; 2]>)], raccord: Raccord) -> Vec<Vec<[f64; 2]>> {
    let n = stations.len();
    let m = stations.first().map_or(0, |x| x.1.len());
    let mut r = vec![vec![[0.0; 2]; m]; n];
    if raccord == Raccord::Droit || n < 2 {
        return r;
    }
    let h: Vec<f64> = (0..n - 1).map(|k| stations[k + 1].0 - stations[k].0).collect();
    for i in 0..m {
        for c in 0..2 {
            let y = |k: usize| stations[k].1[i][c];
            let d: Vec<f64> = (0..n - 1).map(|k| if h[k] > 1e-9 { (y(k + 1) - y(k)) / h[k] } else { 0.0 }).collect();
            r[0][i][c] = d[0];
            r[n - 1][i][c] = d[n - 2];
            for k in 1..n - 1 {
                let (a, b) = (d[k - 1], d[k]);
                r[k][i][c] = if a * b <= 0.0 || h[k - 1] <= 1e-9 || h[k] <= 1e-9 {
                    0.0
                } else {
                    let (w1, w2) = (2.0 * h[k] + h[k - 1], h[k] + 2.0 * h[k - 1]);
                    (w1 + w2) / (w1 / a + w2 / b)
                };
            }
        }
    }
    r
}

/// Le profil à l'abscisse `s` entre des stations (abscisse, profil) rangées,
/// de pentes `m` (voir `pentes`).
fn profil_en(stations: &[(f64, Vec<[f64; 2]>)], m: &[Vec<[f64; 2]>], raccord: Raccord, s: f64) -> Vec<[f64; 2]> {
    let k = stations.iter().rposition(|x| x.0 <= s + 1e-9).unwrap_or(0);
    let Some(b) = stations.get(k + 1).filter(|b| b.0 - stations[k].0 > 1e-9) else { return stations[k].1.clone() };
    let a = &stations[k];
    let h = b.0 - a.0;
    let t = ((s - a.0) / h).clamp(0.0, 1.0);
    match raccord {
        Raccord::Droit => a.1.iter().zip(&b.1).map(|(p, q)| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]).collect(),
        Raccord::Lisse => {
            let (t2, t3) = (t * t, t * t * t);
            let (h00, h10, h01, h11) = (2.0 * t3 - 3.0 * t2 + 1.0, t3 - 2.0 * t2 + t, 3.0 * t2 - 2.0 * t3, t3 - t2);
            (0..a.1.len()).map(|i| std::array::from_fn(|c| h00 * a.1[i][c] + h10 * h * m[k][i][c] + h01 * b.1[i][c] + h11 * h * m[k + 1][i][c])).collect()
        }
    }
}

/// La maille d'un chemin de sections dont chacune a son profil (tous au même
/// nombre de points) ; ses bouts fermés s'il n'est pas cyclique.
fn maille_variable(l: &[Anneau], profils: &[Vec<[f64; 2]>], cyclique: bool, allonge: (f64, f64)) -> Result<Maille, String> {
    let n = profils[0].len();
    let der = l.len() - 1;
    let mut sommets: Vec<P3> = Vec::with_capacity(l.len() * n);
    for (i, a) in l.iter().enumerate() {
        let mut p = a.p;
        if !cyclique && i == 0 {
            p = sub(p, mul(a.t, allonge.0));
        }
        if !cyclique && i == der {
            p = add(p, mul(a.t, allonge.1));
        }
        for q in &profils[i] {
            let x = add(p, add(mul(a.u, q[0]), mul(a.v, q[1])));
            sommets.push(match a.onglet {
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
            faces.push(vec![s(i, k), s(i, k + 1), s(j, k + 1)]);
            faces.push(vec![s(i, k), s(j, k + 1), s(j, k)]);
        }
    }
    if !cyclique {
        for (bout, rang) in [("de départ", 0), ("d'arrivée", der)] {
            let tris = crate::profil::trianguler(&profils[rang]);
            if tris.len() != n - 2 {
                return Err(format!("la section {bout} n'est pas un contour simple"));
            }
            for t in tris {
                faces.push(if rang == 0 { vec![s(0, t[2]), s(0, t[1]), s(0, t[0])] } else { vec![s(der, t[0]), s(der, t[1]), s(der, t[2])] });
            }
        }
    }
    Ok(Maille { sommets, faces })
}

/// Les sections d'un chemin redécoupées pour que deux voisines ne soient pas
/// plus loin que `pas` : sur un tronçon droit, la section change en route.
fn redecouper(l: &[Anneau], cyclique: bool, total: f64, pas: f64) -> Vec<Anneau> {
    let mut r: Vec<Anneau> = Vec::with_capacity(l.len());
    let tours = if cyclique { l.len() } else { l.len() - 1 };
    for i in 0..tours {
        let (a, b) = (l[i], l[(i + 1) % l.len()]);
        let sb = if i + 1 == l.len() { total } else { b.s };
        r.push(a);
        let k = ((sb - a.s) / pas).ceil().max(1.0) as usize;
        for j in 1..k {
            let t = j as f64 / k as f64;
            // Le repère du tronçon : celui de son arrivée
            r.push(Anneau { p: add(a.p, mul(sub(b.p, a.p), t)), u: b.u, v: b.v, t: b.t, s: a.s + (sb - a.s) * t, onglet: None });
        }
    }
    if !cyclique {
        r.push(l[l.len() - 1]);
    }
    r
}

/// Une section d'un balayage : sa place (de 0 à 1 le long du chemin), son
/// profil (déjà à l'échelle) et sa rotation autour du chemin, en degrés.
pub type Station = (f64, Vec<[f64; 2]>, f64);

/// Le balayage du réseau `r` (une seule chaîne) : la section `base`, tournée de
/// `rotation` degrés, aux deux bouts, et les `sections`, raccordées selon
/// `raccord` (la forme comme la rotation : le profil peut tourner en route).
/// `epaisseur` > 0 : creux, chaque section rétrécie d'autant, ouvert aux bouts.
/// `seg` : segments d'un quart de tour.
pub fn balayage(r: &Reseau, base: &[[f64; 2]], rotation: f64, sections: &[Station], epaisseur: f64, raccord: Raccord, seg: usize) -> Result<Plan, String> {
    let seg = seg.clamp(1, 64);
    if let Some(d) = r.defauts().first() {
        return Err(format!("réseau « {} » : {d}", r.nom));
    }
    let dense = r.densifier(seg);
    let (pts, cyclique) = chaine(&dense)?;
    // Les stations : la base aux bouts, sauf si une section y est posée
    let mut st: Vec<Station> = sections.to_vec();
    st.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !st.iter().any(|x| x.0 <= 1e-9) {
        st.insert(0, (0.0, base.to_vec(), rotation));
    }
    if !st.iter().any(|x| x.0 >= 1.0 - 1e-9) {
        st.push((1.0, base.to_vec(), rotation));
    }
    for (k, (f, p, _)) in st.iter().enumerate() {
        preparer(p, &format!("section à {:.0} %", f * 100.0)).map_err(|e| if k == 0 && sections.is_empty() { format!("section de base : {e}") } else { e })?;
    }
    let profils = crate::profil::accorder(&st.iter().map(|x| x.1.clone()).collect::<Vec<_>>())?;
    let rmax = profils.iter().map(|p| rayon_englobant(p)).fold(0.0, f64::max);
    let (l, total) = anneaux(&dense, &pts, cyclique, rmax, seg)?;
    if l.len() < 2 || total < 1e-9 {
        return Err("chemin trop court".into());
    }
    let ext: Vec<(f64, Vec<[f64; 2]>)> = st.iter().zip(&profils).map(|(x, p)| (x.0 * total, p.clone())).collect();
    // Sans section ajoutée, le profil ne change pas : pas besoin de redécouper
    let mut l = if sections.is_empty() { l } else { redecouper(&l, cyclique, total, total / (6 * seg) as f64) };
    // La rotation autour du chemin, raccordée comme la forme (6.60) : le repère
    // de chaque section tourne d'autant
    let angles: Vec<(f64, Vec<[f64; 2]>)> = st.iter().map(|x| (x.0 * total, vec![[x.2.to_radians(), 0.0]])).collect();
    let ma = pentes(&angles, raccord);
    for a in &mut l {
        let (s, c) = profil_en(&angles, &ma, raccord, a.s)[0][0].sin_cos();
        (a.u, a.v) = (add(mul(a.u, c), mul(a.v, s)), sub(mul(a.v, c), mul(a.u, s)));
    }
    let m = pentes(&ext, raccord);
    let par_anneau: Vec<Vec<[f64; 2]>> = l.iter().map(|a| profil_en(&ext, &m, raccord, a.s)).collect();
    let mut plan = Plan { exterieur: vec![maille_variable(&l, &par_anneau, cyclique, (0.0, 0.0))?], interieur: Vec::new() };
    if epaisseur > 0.0 {
        let int: Vec<(f64, Vec<[f64; 2]>)> = ext.iter().map(|(s, p)| (*s, decaler(p, -epaisseur))).collect();
        for (s, p) in &int {
            let simple = crate::profil::aire(p) > 0.0 && crate::profil::trianguler(p).len() == p.len() - 2;
            if !simple {
                return Err(format!("épaisseur de {epaisseur} mm trop grande pour la section à {:.0} %", s / total * 100.0));
            }
        }
        let m = pentes(&int, raccord);
        let par_anneau: Vec<Vec<[f64; 2]>> = l.iter().map(|a| profil_en(&int, &m, raccord, a.s)).collect();
        let allonge = if cyclique { 0.0 } else { rmax * 0.25 + 0.5 };
        plan.interieur.push(maille_variable(&l, &par_anneau, cyclique, (allonge, allonge))?);
    }
    Ok(plan)
}

/// Les repères (place, axe x et axe y du profil) aux places `fractions` (de 0 à
/// 1) le long du chemin du réseau `r`, tels que le balayage les prend : pour
/// dessiner ses sections.
pub fn reperes(r: &Reseau, fractions: &[f64], seg: usize) -> Result<Vec<(P3, P3, P3)>, String> {
    let dense = r.densifier(seg.clamp(1, 64));
    let (pts, cyclique) = chaine(&dense)?;
    let (l, total) = anneaux(&dense, &pts, cyclique, 0.0, seg.clamp(1, 64))?;
    Ok(fractions
        .iter()
        .map(|f| {
            let s = f.clamp(0.0, 1.0) * total;
            let i = l.iter().rposition(|a| a.s <= s + 1e-9).unwrap_or(0);
            let a = l[i];
            let (b, sb) = match l.get(i + 1) {
                Some(b) => (*b, b.s),
                None if cyclique => (l[0], total),
                None => return (a.p, a.u, a.v),
            };
            let t = if sb - a.s > 1e-9 { (s - a.s) / (sb - a.s) } else { 0.0 };
            (add(a.p, mul(sub(b.p, a.p), t)), b.u, b.v)
        })
        .collect())
}

/// Le réseau `r` densifié à `seg` (ce que suivent tubulure et balayage), et
/// pour chacun de ses sommets ce que son coude cintré change à chacune de ses
/// deux arêtes : la moitié de l'écart entre l'arc (en cordes, comme les
/// anneaux) et les deux bouts droits qu'il remplace (6.70).
fn suivre(r: &Reseau, seg: usize) -> (Reseau, Vec<f64>) {
    let dense = r.densifier(seg);
    let n = dense.sommets.len();
    let mut voisins = vec![Vec::new(); n];
    for e in &dense.aretes {
        if e.a < n && e.b < n {
            voisins[e.a].push(e.b);
            voisins[e.b].push(e.a);
        }
    }
    let mut demi = vec![0.0; n];
    for v in 0..n {
        let s = &dense.sommets[v];
        let &[a, b] = &voisins[v][..] else { continue };
        if s.cintrage <= 0.0 {
            continue;
        }
        let c = coude(dense.sommets[a].p, s.p, dense.sommets[b].p, s.cintrage, part(voisins[a].len() == 1), part(voisins[b].len() == 1));
        if c.rayon <= 0.0 || c.theta < 1e-6 {
            continue;
        }
        let pas = ((c.theta / (PI / 2.0) * seg as f64).ceil() as usize).max(1);
        let arc = 2.0 * c.rayon * (c.theta / (2.0 * pas as f64)).sin() * pas as f64;
        demi[v] = arc / 2.0 - c.t;
    }
    (dense, demi)
}

/// La longueur de chaque arête du réseau `r` telle que la suivent tubulure et
/// balayage (6.70) : le long de sa courbe, et par l'arc dans les coudes
/// cintrés, partagé entre les deux arêtes du coude. `seg` : segments d'un
/// quart de tour.
pub fn longueurs_suivies(r: &Reseau, seg: usize) -> Vec<f64> {
    let seg = seg.clamp(1, 64);
    let (dense, demi) = suivre(r, seg);
    let ns = r.sommets.len();
    let mut k = 0;
    (0..r.aretes.len())
        .map(|j| {
            let e = &r.aretes[j];
            let n = r.segments_arete(j, seg);
            let c = if n <= 1 || e.a >= ns || e.b >= ns { 1 } else { n };
            let l = dense.aretes[k..(k + c).min(dense.aretes.len())]
                .iter()
                .map(|x| match (dense.sommets.get(x.a), dense.sommets.get(x.b)) {
                    (Some(a), Some(b)) => crate::reseau::distance(a.p, b.p) + demi[x.a] + demi[x.b],
                    _ => 0.0,
                })
                .sum();
            k += c;
            l
        })
        .collect()
}

/// Pour un réseau en une seule chaîne : la place de chaque sommet le long du
/// chemin que suit le balayage, en mm depuis son départ (au milieu de l'arc
/// pour un coude cintré), et la longueur du chemin (6.70). Rien pour un réseau
/// qui n'est pas une chaîne.
pub fn abscisses(r: &Reseau, seg: usize) -> Option<(Vec<Option<f64>>, f64)> {
    if r.defaut_chaine().is_some() || !r.defauts().is_empty() {
        return None;
    }
    let seg = seg.clamp(1, 64);
    let (dense, demi) = suivre(r, seg);
    let (pts, _) = chaine(&dense).ok()?;
    let mut places = vec![None; r.sommets.len()];
    if let Some(a) = pts.first()?.1.filter(|&a| a < places.len()) {
        places[a] = Some(0.0);
    }
    let mut s = 0.0;
    for w in pts.windows(2) {
        s += crate::reseau::distance(w[0].0, w[1].0) + w[0].1.map_or(0.0, |a| demi[a]) + w[1].1.map_or(0.0, |b| demi[b]);
        if let Some(b) = w[1].1.filter(|&b| b < places.len() && places[b].is_none()) {
            places[b] = Some(s);
        }
    }
    Some((places, s))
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
