//! Le chanfrein (ou le congé) des arêtes creuses qu'une union crée : le pied d'un
//! tenon sur une plaque, d'un axe sur un flanc.
//!
//! Chaque triangle d'un volume porte le numéro de sa face d'origine. Après l'union de
//! `a` et `b` (les faces de `b` renumérotées pour ne rien partager avec `a`), les
//! arêtes nouvelles sont celles qui séparent une face de `a` d'une face de `b`. On
//! garde les creuses (l'angle vide fait moins de 180°), on les enchaîne en boucles ou
//! en chaînes, et le long de chacune on balaie un cordon : en chaque point, le coin
//! entre la face de `a` et la face de `b`, fermé par un biseau (`segs` = 1) ou un
//! arc tangent aux deux faces (`segs` > 1) entre les points atteints en marchant
//! la distance `d` sur chaque face (moins là où la face s'arrête de front). Un coin
//! où une seule face tourne est contourné par un onglet ; là où les deux tournent à
//! la fois, deux sections au même sommet le tournent sans interrompre le cordon,
//! qui est enfoncé d'un rien dans la matière et réuni au résultat.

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
    /// Les normales des deux faces.
    na: V,
    nb: V,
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

    /// Une marche sur la surface depuis le point `x0` de la demi-arête `h0`, dans la
    /// direction `w` (dans le plan de son triangle) : elle passe d'un triangle à
    /// l'autre tant que la surface continue sans pli de plus de 40° (les facettes
    /// d'un cylindre, d'un arrondi), et s'arrête à la première vraie arête qu'elle
    /// aborde de face (une arête qu'elle longe ne l'arrête pas : elle continue tout
    /// droit), ou au bout de `max`. Rend la distance faite, le point atteint et la normale du
    /// triangle où il est.
    fn marcher(&self, h0: usize, x0: V, w: V, max: f64) -> (f64, V, V) {
        let hs = &self.r.hs;
        let (mut x, mut w, mut entree, mut t, mut fait) = (x0, w, h0, h0 / 3, 0.0);
        let mut n = [0.0; 3];
        for _ in 0..256 {
            let Some(p) = self.coins(t) else { return (fait, x, n) };
            let Some(nt) = unit(cross(sub(p[1], p[0]), sub(p[2], p[0]))) else { return (fait, x, n) };
            n = nt;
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
            let Some((s, h)) = sortie else { return (fait, x, n) };
            if fait + s >= max {
                return (max, add(x, mul(w, max - fait)), n);
            }
            fait += s;
            x = add(x, mul(w, s));
            let Some(u) = hs[h].pair().map(|x| x / 3) else { return (fait, x, n) };
            if u >= self.faces.len() {
                return (fait, x, n);
            }
            if self.faces[u] != self.faces[t] {
                match (self.normale(self.faces[t]), self.normale(self.faces[u])) {
                    (Some(n1), Some(n2)) if dot(n1, n2) >= 0.766 => {}
                    _ => {
                        // Un vrai bord : longé (la marche le rencontre à moins de 40°
                        // de sa direction), la marche continue tout droit dans le plan
                        // de la face ; abordé de face, elle s'y arrête
                        let longe = unit(sub(self.ps[hs[h].head], self.ps[hs[h].tail])).is_some_and(|e| dot(w, e).abs() > 0.766);
                        if longe {
                            return (max, add(x, mul(w, max - fait)), n);
                        }
                        return (fait, x, n);
                    }
                }
            }
            // La direction passe dans le plan du triangle voisin, tournée autour du bord
            let Some(q) = self.coins(u) else { return (fait, x, n) };
            let (Some(nu), Some(e)) = (unit(cross(sub(q[1], q[0]), sub(q[2], q[0]))), unit(sub(self.ps[hs[h].head], self.ps[hs[h].tail]))) else { return (fait, x, n) };
            let Some(w2) = unit(add(mul(e, dot(w, e)), mul(cross(nu, e), dot(w, cross(n, e))))) else { return (fait, x, n) };
            (w, entree, t) = (w2, hs[h].pair, u);
        }
        (fait, x, n)
    }
}

/// Ce qu'a fait un chanfrein d'union.
pub struct Bilan {
    /// Les cordons posés.
    pub cordons: usize,
    /// Les jonctions plus courtes que le chanfrein, laissées.
    pub courts: usize,
    /// La plus petite distance à laquelle un cordon a dû être ramené pour tenir sur
    /// ses faces.
    pub ramene: Option<f64>,
}

/// `a` ∪ `b`, les arêtes creuses nées de l'union chanfreinées à la distance `d`
/// (`segs` > 1 : arrondies), tout au long de chaque jonction ; une jonction plus
/// courte que `d` est laissée.
pub fn unir(a: &Volume, b: &Volume, d: f64, segs: usize) -> Result<(Option<Volume>, Bilan), String> {
    chanfreiner(a, b, d, segs, None)
}

/// Pour le pilote : ce que fait le chanfrein de l'union de `a` et `b`, morceau par
/// morceau (longueur, bouts, faces, place, rognages, issue).
pub fn decrire(a: &Volume, b: &Volume, d: f64, segs: usize) -> Result<Vec<String>, String> {
    let mut j = Vec::new();
    chanfreiner(a, b, d, segs, Some(&mut j))?;
    Ok(j)
}

fn txt(v: V) -> String {
    format!("({:.4} ; {:.4} ; {:.4})", v[0], v[1], v[2])
}

fn chanfreiner(a: &Volume, b: &Volume, d: f64, segs: usize, mut journal: Option<&mut Vec<String>>) -> Result<(Option<Volume>, Bilan), String> {
    let detail = journal.is_some();
    let mut dire = |s: String| {
        if let Some(j) = journal.as_deref_mut() {
            j.push(s);
        }
    };
    let b = booleens::renumeroter(b);
    // Le côté d'un triangle se lit à son numéro de face : tous viennent d'un même
    // compteur croissant, et b vient d'être renuméroté, donc tous ses numéros
    // dépassent ceux de a. Un coin qui porte le numéro d'une facette voisine (le
    // découpage de l'union en donne) ne fait pas sortir le triangle de son côté.
    let seuil = booleens::faces_de(&b).into_iter().filter(|&f| f != usize::MAX).min().unwrap_or(usize::MAX);
    let cotes = Cotes { seuil };
    let mut bilan = Bilan { cordons: 0, courts: 0, ramene: None };
    let Some(r0) = booleens::combiner(a, &b, Op::Union)? else {
        dire("union vide".into());
        return Ok((None, bilan));
    };
    let s = Surface::lire(&r0);
    let aretes = aretes_creuses(&s, &cotes);
    let chaines = chainer(&aretes);
    dire(format!("chanfrein {d} en {segs} segment(s) : {} arêtes creuses, {} chaînes", aretes.len(), chaines.len()));
    let mut r = r0.clone();
    for (k, (c, fermee)) in chaines.into_iter().enumerate() {
        let long = |i: usize| dot(sub(s.ps[aretes[i].q], s.ps[aretes[i].p]), sub(s.ps[aretes[i].q], s.ps[aretes[i].p])).sqrt();
        let longueur: f64 = c.iter().map(|&i| long(i)).sum();
        let (premiere, derniere) = (&aretes[c[0]], &aretes[c[c.len() - 1]]);
        dire(format!(
            "chaîne {} : {} arêtes, longueur {longueur:.4}, {}, de {} à {} ; faces a {} b {} au départ, a {} b {} à la fin ; plus courte arête {:.5}",
            k + 1,
            c.len(),
            if fermee { "fait le tour" } else { "ouverte" },
            txt(s.ps[premiere.p]),
            txt(s.ps[derniere.q]),
            txt(premiere.na),
            txt(premiere.nb),
            txt(derniere.na),
            txt(derniere.nb),
            c.iter().map(|&i| long(i)).fold(f64::INFINITY, f64::min),
        ));
        if detail && !fermee {
            for (bout, x) in [("début", s.ps[premiere.p]), ("fin", s.ps[derniere.q])] {
                let lignes = ecartees(&s, &cotes, &aretes, x, d);
                if !lignes.is_empty() {
                    dire(format!("  près du {bout} :"));
                    for t in lignes {
                        dire(t);
                    }
                }
            }
        }
        if longueur < d {
            bilan.courts += 1;
            dire("  laissée : plus courte que le chanfrein".into());
            continue;
        }
        // Le cordon est posé sur la surface ; il s'amincit là où la place manque,
        // et tourne les coins (changements de cap brutaux) sans s'interrompre
        let (mut court, mut coins) = (f64::INFINITY, 0);
        let Some(co) = cordon(&s, &aretes, &c, fermee, d, segs.max(1), &mut court, &mut coins) else {
            dire("  laissée : cordon impossible".into());
            continue;
        };
        if coins > 0 {
            dire(format!("  {coins} coin(s) tourné(s)"));
        }
        if court < d * 0.995 {
            bilan.ramene = Some(bilan.ramene.map_or(court, |x| x.min(court)));
            dire(format!("  aminci jusqu'à {court:.5} là où la place manque"));
        }
        let t = booleens::volume_f64(&co.sommets, &co.faces)?;
        match booleens::combiner(&r, &t, Op::Union)? {
            Some(x) => {
                r = x;
                bilan.cordons += 1;
                dire(format!("  posé ({} triangles de cordon)", t.hs.len() / 3));
            }
            None => dire("  union vide".into()),
        }
    }
    Ok((Some(r), bilan))
}

/// Le partage des numéros de face entre a et b : ceux de b, renumérotés après
/// coup, commencent à `seuil`.
struct Cotes {
    seuil: usize,
}

impl Cotes {
    fn de_a(&self, f: usize) -> bool {
        f < self.seuil
    }
    fn de_b(&self, f: usize) -> bool {
        f >= self.seuil && f != usize::MAX
    }
}

/// Pour le journal : ce qui, à moins de `rayon` du point `x`, aurait pu prolonger
/// la couture et ne l'a pas fait. Les arêtes entre deux faces différentes dont l'une
/// au moins n'est pas du même côté que l'autre (a, b, ou ni l'une ni l'autre : « ? »),
/// non gardées, avec la raison ; et les triangles dont la normale propre s'écarte de
/// celle de leur face, ou dont les coins ne portent pas le même numéro de face (un
/// triangle peut-être mal étiqueté).
fn ecartees(s: &Surface, cotes: &Cotes, l: &[Arete], x: V, rayon: f64) -> Vec<String> {
    let gardees: HashSet<usize> = l.iter().flat_map(|a| [a.ha, a.hb]).collect();
    let hs = &s.r.hs;
    let coins = booleens::faces_des_coins(s.r);
    let cote = |f: usize| if cotes.de_a(f) { "a" } else if cotes.de_b(f) { "b" } else { "?" };
    let pres = |p: V| dot(sub(x, p), sub(x, p)).sqrt() <= rayon;
    let mut sortie = Vec::new();
    for h in 0..hs.len() {
        let Some(hp) = hs[h].pair() else { continue };
        if hp < h || gardees.contains(&h) || gardees.contains(&hp) {
            continue;
        }
        let (t, u) = (h / 3, hp / 3);
        if t >= s.faces.len() || u >= s.faces.len() || s.faces[t] == s.faces[u] {
            continue;
        }
        let (Some(&p), Some(&q)) = (s.ps.get(hs[h].tail), s.ps.get(hs[h].head)) else { continue };
        let e = sub(q, p);
        let l2 = dot(e, e);
        let k = if l2 > 0.0 { (dot(sub(x, p), e) / l2).clamp(0.0, 1.0) } else { 0.0 };
        if !pres(add(p, mul(e, k))) {
            continue;
        }
        let (ft, fu) = (s.faces[t], s.faces[u]);
        let (ct, cu) = (cote(ft), cote(fu));
        if ct == cu && ct != "?" {
            continue;
        }
        let raison = match (s.normale(ft), s.normale(fu), unit(e)) {
            _ if ct == "?" || cu == "?" => "une face n'est ni de a ni de b".to_string(),
            (Some(n1), Some(n2), Some(ev)) => {
                let (na, nb, ev) = if cu == "a" { (n2, n1, mul(ev, -1.0)) } else { (n1, n2, ev) };
                if dot(na, nb) > 0.985 {
                    format!("presque plane (cos {:.4})", dot(na, nb))
                } else if dot(cross(na, nb), ev) >= 0.0 {
                    "saillante".into()
                } else {
                    "creuse, pourtant écartée".into()
                }
            }
            _ => "normale introuvable".into(),
        };
        sortie.push(format!(
            "    arête écartée de {} à {} (longueur {:.5}), face {ft} ({ct}, normale {}) | face {fu} ({cu}, normale {}) : {raison}",
            txt(p),
            txt(q),
            l2.sqrt(),
            s.normale(ft).map_or("?".into(), txt),
            s.normale(fu).map_or("?".into(), txt),
        ));
    }
    for t in 0..s.faces.len() {
        let Some(tri) = s.coins(t) else { continue };
        if !tri.iter().any(|&p| pres(p)) {
            continue;
        }
        let f = s.faces[t];
        let propres: Vec<f64> = (0..3).filter_map(|k| coins.get(3 * t + k).copied()).collect();
        let meles = propres.first().is_some_and(|&c0| propres.iter().any(|&c| (c - c0).abs() > 1e-6));
        let ecart = match (unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]))), s.normale(f)) {
            (Some(n), Some(nf)) => dot(n, nf) < 0.95,
            _ => false,
        };
        if meles || ecart {
            let n = unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
            sortie.push(format!(
                "    triangle {t} ({} {} {}) de la face {f} ({}) : normale propre {}, celle de la face {}{}",
                txt(tri[0]),
                txt(tri[1]),
                txt(tri[2]),
                cote(f),
                n.map_or("?".into(), txt),
                s.normale(f).map_or("?".into(), txt),
                if meles { format!(" ; coins étiquetés {propres:?}") } else { String::new() },
            ));
        }
    }
    sortie.truncate(30);
    sortie
}

/// Les arêtes entre une face de `a` et une face de `b` dont l'angle vide fait moins
/// de 180° (à 10° près : les jonctions presque planes sont laissées).
fn aretes_creuses(s: &Surface, cotes: &Cotes) -> Vec<Arete> {
    let (r, ps) = (s.r, &s.ps);
    let mut l = Vec::new();
    for t in 0..s.faces.len() {
        if !cotes.de_a(s.faces[t]) {
            continue;
        }
        for k in 0..3 {
            let h = &r.hs[3 * t + k];
            let Some(hb) = h.pair() else { continue };
            let u = hb / 3;
            if u >= s.faces.len() || !cotes.de_b(s.faces[u]) || h.tail >= ps.len() || h.head >= ps.len() {
                continue;
            }
            let (Some(na), Some(nb), Some(e)) = (s.normale(s.faces[t]), s.normale(s.faces[u]), unit(sub(ps[h.head], ps[h.tail]))) else { continue };
            // Presque plane, ou saillante
            if dot(na, nb) > 0.985 || dot(cross(na, nb), e) >= 0.0 {
                continue;
            }
            let (Some(ua), Some(ub)) = (unit(cross(na, e)), unit(cross(nb, mul(e, -1.0)))) else { continue };
            l.push(Arete { p: h.tail, q: h.head, ha: 3 * t + k, hb, ua, ub, na, nb });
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
/// point atteint sur la face de `a`, l'arc ou rien, le point atteint sur la face de
/// `b`), reliées en triangles ; bouchée aux deux bouts d'une chaîne ouverte. Les
/// deux points sont trouvés en marchant sur la surface, à la distance `d` (allongée
/// par l'onglet) ou moins là où la face s'arrête : le cordon suit les faces
/// courbes et ne déborde pas d'un bord. `court` : la plus petite distance tenue.
fn cordon(s: &Surface, l: &[Arete], c: &[usize], fermee: bool, d: f64, segs: usize, court: &mut f64, coins: &mut usize) -> Option<Solide> {
    let ps = &s.ps;
    let hs = &s.r.hs;
    let n = c.len();
    // Les sommets et les arêtes qui y arrivent et en partent ; une arête trop courte
    // (moins d'un millième de d) a une direction peu sûre et ne compte pas pour
    // l'onglet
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
    // Un changement de cap brutal sur les deux faces à la fois (la direction qui
    // s'éloigne de la jonction tourne de plus de 40° sur la face de a et sur celle de
    // b, comme sous un tenon en porte-à-faux) : deux sections au même sommet, l'une
    // dans le sens de l'arête qui arrive, l'autre dans celui de l'arête qui part,
    // reliées par le coin du cordon. Quand une seule face tourne (le coin d'un tenon
    // carré, le passage d'un gougeon au bord d'un cylindre), l'onglet contourne le
    // coin comme celui d'un cadre
    let sommets: Vec<(V, Option<usize>, Option<usize>)> = sommets
        .into_iter()
        .flat_map(|(v, avant, apres)| match (avant, apres) {
            (Some(i), Some(j)) if dot(l[i].ua, l[j].ua) < 0.766 && dot(l[i].ub, l[j].ub) < 0.766 => {
                *coins += 1;
                vec![(v, Some(i), None), (v, None, Some(j))]
            }
            _ => vec![(v, avant, apres)],
        })
        .collect();
    if sommets.len() < 2 {
        return None;
    }
    let eps = d * 0.02;
    let m = segs + 2;
    let mut pts: Vec<V> = Vec::with_capacity(sommets.len() * m);
    for &(v, avant, apres) in &sommets {
        // Un côté du cordon : la marche sur la face de a (de b) depuis le sommet, dans
        // la direction de l'onglet
        let cote = |h_de: fn(&Arete) -> usize, u_de: fn(&Arete) -> V| -> Option<(V, V, f64)> {
            let dir = |i: Option<usize>| i.filter(|&i| longue(i)).map(|i| u_de(&l[i]));
            let mo = onglet(dir(avant), dir(apres)).or_else(|| onglet(avant.map(|i| u_de(&l[i])), apres.map(|i| u_de(&l[i]))))?;
            let (du, allonge) = (unit(mo)?, dot(mo, mo).sqrt());
            let i = apres.or(avant)?;
            let h = h_de(&l[i]);
            let (t0, t1) = (ps.get(hs[h].tail).copied()?, ps.get(hs[h].head).copied()?);
            let pres = |a: V, b: V| add(a, mul(sub(b, a), 1e-3));
            let x0 = if dot(sub(t0, v), sub(t0, v)) <= dot(sub(t1, v), sub(t1, v)) { pres(t0, t1) } else { pres(t1, t0) };
            // La direction, dans le plan du triangle de départ et vers son intérieur
            let tri = s.coins(h / 3)?;
            let nt = unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])))?;
            let w = unit(sub(du, mul(nt, dot(du, nt)))).filter(|w| dot(*w, u_de(&l[i])) > 0.0).unwrap_or(u_de(&l[i]));
            let voulu = d * allonge;
            let (fait, _, _) = s.marcher(h, x0, w, voulu);
            let tenu = (if fait < voulu { 0.98 * fait } else { voulu }).max(0.05 * d);
            let (_, p, np) = s.marcher(h, x0, w, tenu);
            Some((sub(p, mul(np, eps)), du, tenu / allonge))
        };
        let (pa, da, ta) = cote(|x| x.ha, |x| x.ua)?;
        let (pb, db, tb) = cote(|x| x.hb, |x| x.ub)?;
        *court = court.min(ta).min(tb);
        pts.push(sub(v, mul(add(da, db), eps)));
        pts.push(pa);
        // L'arc tangent aux deux faces : une courbe de Bézier rationnelle de sommet v,
        // un arc de cercle quand les deux côtés sont égaux
        let (ea, eb) = (unit(sub(pa, v))?, unit(sub(pb, v))?);
        let w = ((1.0 - dot(ea, eb).clamp(-1.0, 1.0)) / 2.0).sqrt();
        for k in 1..segs {
            let t = k as f64 / segs as f64;
            let (k0, k1, k2) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * w, t * t);
            pts.push(mul(add(add(mul(pa, k0), mul(v, k1)), mul(pb, k2)), 1.0 / (k0 + k1 + k2)));
        }
        pts.push(pb);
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
    let mut so = Solide { sommets: pts, faces };
    let v = so.volume();
    if !v.is_finite() || v.abs() < 1e-15 {
        return None;
    }
    if v < 0.0 {
        for f in &mut so.faces {
            f.reverse();
        }
    }
    Some(so)
}
