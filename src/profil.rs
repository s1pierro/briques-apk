//! Les profils : des contours 2D faits de segments droits et de courbes de Bézier
//! cubiques, rangés dans `Briques/profils` (un fichier par profil) et copiés dans
//! les briques qui s'en servent. Une procédure les reçoit par un paramètre de
//! genre `profil`, déjà découpés en points (voir `crate::procedure`).
//!
//! ```text
//! format = briques-profil 1
//! id = pf-bride
//! nom = Bride ovale
//! ferme = oui
//! depart = -20 0
//! ligne = 20 0
//! courbe = 30 0 30 15 20 15
//! ligne = -20 15
//! courbe = -30 15 -30 0 -20 0
//! ```
//!
//! `ligne = x y` va droit jusqu'au point ; `courbe = c1x c1y c2x c2y x y` y va
//! par une courbe de Bézier cubique de points de contrôle c1 et c2 (la commande
//! `C` du SVG). Les cotes sont en millimètres, comme celles des procédures. Un
//! profil fermé revient à son départ (par un segment droit si son dernier point
//! n'y est pas).
//!
//! `saut = x y` (2.70) lève le crayon : un nouveau tracé part de ce point (la
//! commande `M` du SVG). Un profil ouvert peut ainsi faire plusieurs lignes ;
//! fermé, chaque tracé est un contour, et ses trous viendront en 2.80.

pub use crate::calque::{angle_net, Calque, Recalage};
use crate::stock::{self, Document, Section};

pub const EXT: &str = "profil";

pub type P = [f64; 2];

#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    Ligne(P),
    /// Les deux points de contrôle, puis le point d'arrivée.
    Courbe(P, P, P),
    /// Le point d'où part un nouveau tracé, sans trait (2.70).
    Saut(P),
}

impl Segment {
    pub fn fin(&self) -> P {
        match self {
            Segment::Ligne(p) | Segment::Courbe(_, _, p) | Segment::Saut(p) => *p,
        }
    }

    pub fn fin_mut(&mut self) -> &mut P {
        match self {
            Segment::Ligne(p) | Segment::Courbe(_, _, p) | Segment::Saut(p) => p,
        }
    }
}

/// Le comportement des poignées d'un nœud (2.00) : une étiquette pour
/// l'édition, gardée dans le fichier du profil seulement (ni les briques ni les
/// empreintes de calcul ne la voient). Elle n'agit que sur un nœud qu'une
/// courbe touche.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Noeud {
    /// Les deux poignées indépendantes : les angles vifs.
    #[default]
    Libre,
    /// Les poignées alignées, de longueurs indépendantes ; contre une ligne,
    /// la poignée la prolonge (raccord tangent).
    Lisse,
    /// Alignées et de même longueur.
    Symetrique,
    /// Calculées d'après les nœuds voisins.
    Auto,
}

impl Noeud {
    pub const TOUS: [Noeud; 4] = [Noeud::Libre, Noeud::Lisse, Noeud::Symetrique, Noeud::Auto];

    pub fn code(self) -> &'static str {
        match self {
            Noeud::Libre => "libre",
            Noeud::Lisse => "lisse",
            Noeud::Symetrique => "sym",
            Noeud::Auto => "auto",
        }
    }

    pub fn nom(self) -> &'static str {
        match self {
            Noeud::Libre => "Libre",
            Noeud::Lisse => "Lisse",
            Noeud::Symetrique => "Symétrique",
            Noeud::Auto => "Auto",
        }
    }

    pub fn de_code(t: &str) -> Option<Noeud> {
        let t = t.trim().to_lowercase();
        Noeud::TOUS.into_iter().find(|n| t == n.code() || t == n.nom().to_lowercase() || (t == "symetrique" && *n == Noeud::Symetrique))
    }
}

/// Un côté d'un nœud : l'autre bout, et la poignée de ce côté (segment,
/// 0 | 1) quand c'est une courbe.
pub type Cote = (P, Option<(usize, usize)>);

fn moins(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

fn longueur(v: P) -> f64 {
    v[0].hypot(v[1])
}

fn unitaire(v: P) -> Option<P> {
    let l = longueur(v);
    (l > 1e-9).then(|| [v[0] / l, v[1] / l])
}

fn porter(q: P, d: P, l: f64) -> P {
    [net(q[0] + d[0] * l), net(q[1] + d[1] * l)]
}

/// Un tracé d'un profil, à part (2.70) : son départ, ses segments (sans
/// saut), le type de chacun de ses points.
#[derive(Clone, Debug)]
pub struct Trace {
    pub depart: P,
    pub segments: Vec<Segment>,
    pub noeuds: Vec<Noeud>,
}

impl Trace {
    pub fn boucle(&self) -> bool {
        self.segments.last().is_some_and(|s| s.fin() == self.depart)
    }
}

#[derive(Clone, Debug)]
pub struct Profil {
    pub id: String,
    pub nom: String,
    pub ferme: bool,
    pub depart: P,
    pub segments: Vec<Segment>,
    /// La photo posée sous le profil dans l'éditeur (1.70) : gardée dans le
    /// fichier du profil seulement, hors de sa géométrie (ni les briques ni les
    /// empreintes de calcul ne la voient).
    pub calque: Option<Calque>,
    /// Le type de chaque point (2.00), au rang des points ; vide quand tous
    /// sont libres. Comme le calque, hors de la géométrie.
    pub noeuds: Vec<Noeud>,
}

/// Deux profils sont égaux par leur géométrie et leur nom : le calque et les
/// types de nœuds n'en font pas partie.
impl PartialEq for Profil {
    fn eq(&self, o: &Profil) -> bool {
        self.id == o.id && self.nom == o.nom && self.ferme == o.ferme && self.depart == o.depart && self.segments == o.segments
    }
}

/// Un nombre au plus court, sans « -0 ».
fn nb(x: f64) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    format!("{x}")
}

/// Le découpage des courbes selon le niveau de détail (3.20) : l'écart permis
/// entre une courbe et ses cordes, en part de la diagonale du profil (pour un
/// profil de 250 mm : 0,05, 0,15, 0,5 et 1,25 mm)…
const TOLERANCES: [f64; 4] = [2e-4, 6e-4, 2e-3, 5e-3];
/// … et les pas d'une courbe au plus, ceux d'avant la 3.20.
const PAS_MAX: [usize; 4] = [24, 12, 6, 3];

/// Les pas d'une courbe de Bézier cubique pour que ses cordes ne s'en
/// écartent pas de plus de `tol` (formule de Wang : n ≥ √(¾ · M / tol), M le
/// plus grand écart second des points de contrôle) ; un pas pour une courbe
/// droite, sinon au moins 2 et au plus `max`.
fn pas_courbe(p0: P, a: P, b: P, p3: P, tol: f64, max: usize) -> usize {
    let m = (p0[0] - 2.0 * a[0] + b[0]).hypot(p0[1] - 2.0 * a[1] + b[1]).max((a[0] - 2.0 * b[0] + p3[0]).hypot(a[1] - 2.0 * b[1] + p3[1]));
    if m < 1e-12 {
        return 1;
    }
    ((0.75 * m / tol).sqrt().ceil() as usize).clamp(2, max.max(2))
}

fn nombres(v: &str) -> Result<Vec<f64>, String> {
    v.split_whitespace().map(|x| x.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).ok_or(format!("« {x} » n'est pas un nombre"))).collect()
}

impl Profil {
    /// Décale tout le contour de `v` (mm).
    pub fn decaler(&mut self, v: P) {
        let d = |q: &mut P| {
            q[0] = net(q[0] + v[0]);
            q[1] = net(q[1] + v[1]);
        };
        d(&mut self.depart);
        for g in &mut self.segments {
            match g {
                Segment::Ligne(p) | Segment::Saut(p) => d(p),
                Segment::Courbe(c1, c2, p) => {
                    d(c1);
                    d(c2);
                    d(p);
                }
            }
        }
    }

    /// Le point `k` du contour : 0 le départ, `i + 1` la fin du segment `i`.
    pub fn point(&self, k: usize) -> Option<P> {
        if k == 0 {
            Some(self.depart)
        } else {
            self.segments.get(k - 1).map(|s| s.fin())
        }
    }

    pub fn point_mut(&mut self, k: usize) -> Option<&mut P> {
        if k == 0 {
            Some(&mut self.depart)
        } else {
            self.segments.get_mut(k - 1).map(|s| s.fin_mut())
        }
    }

    /// Les tracés (2.70) : le premier et le dernier rang de leurs points. Un
    /// saut finit un tracé ; le point qu'il donne commence le suivant.
    pub fn traces(&self) -> Vec<(usize, usize)> {
        let mut l = Vec::new();
        let mut s = 0;
        for (i, g) in self.segments.iter().enumerate() {
            if matches!(g, Segment::Saut(_)) {
                l.push((s, i));
                s = i + 1;
            }
        }
        l.push((s, self.segments.len()));
        l
    }

    /// Le tracé du point `k`.
    pub fn trace_de(&self, k: usize) -> (usize, usize) {
        let t = self.traces();
        t.iter().copied().find(|&(s, e)| s <= k && k <= e).unwrap_or(t[t.len() - 1])
    }

    /// Le tracé de `s` à `e` revient-il exactement à son départ ?
    pub fn boucle_trace(&self, s: usize, e: usize) -> bool {
        e > s && self.point(e).is_some() && self.point(e) == self.point(s)
    }

    /// Le rang du point `k` : le dernier d'un tracé, quand il revient au départ
    /// du tracé, est ce départ.
    pub fn rang(&self, k: usize) -> usize {
        let (s, e) = self.trace_de(k);
        if k > s && k == e && self.boucle_trace(s, e) {
            s
        } else {
            k
        }
    }

    /// Les tracés, chacun à part (2.70).
    pub fn decouper(&self) -> Vec<Trace> {
        let mut nd = self.noeuds.clone();
        nd.resize(self.nombre_points(), Noeud::Libre);
        self.traces()
            .into_iter()
            .map(|(s, e)| Trace { depart: self.point(s).unwrap_or_default(), segments: self.segments[s..e].to_vec(), noeuds: nd[s..=e].to_vec() })
            .collect()
    }

    /// Recompose le profil de ses tracés ; ceux qui n'ont plus de segment (un
    /// point seul) tombent. Rien ne change s'il n'en reste aucun.
    pub fn recomposer(&mut self, t: Vec<Trace>) {
        let t: Vec<Trace> = t.into_iter().filter(|x| !x.segments.is_empty()).collect();
        let Some(depart) = t.first().map(|x| x.depart) else { return };
        self.depart = depart;
        self.segments.clear();
        self.noeuds.clear();
        for (i, x) in t.into_iter().enumerate() {
            if i > 0 {
                self.segments.push(Segment::Saut(x.depart));
            }
            self.segments.extend(x.segments);
            self.noeuds.extend(x.noeuds);
        }
        self.normaliser_noeuds();
    }

    /// Le rang, parmi les tracés, de celui qui commence au point `s`.
    fn rang_trace(&self, s: usize) -> usize {
        self.traces().iter().position(|x| x.0 == s).unwrap_or(0)
    }

    /// Supprime le segment `i` (2.70, en mode ouvert) : son tracé se coupe en
    /// deux, ou rétrécit d'un bout ; un tracé bouclé s'ouvre à sa place.
    pub fn couper_segment(&mut self, i: usize) -> Result<(), String> {
        if !matches!(self.segments.get(i), Some(Segment::Ligne(_) | Segment::Courbe(..))) {
            return Err("segment inconnu".into());
        }
        let (s, _) = self.trace_de(i);
        let r = self.rang_trace(s);
        let mut t = self.decouper();
        let x = t.remove(r);
        let (j, n) = (i - s, x.segments.len());
        let mut nouveaux = Vec::new();
        if x.boucle() {
            // Repris au bout du segment, il fait le tour jusqu'à son début
            let mut segs = x.segments[j + 1..].to_vec();
            segs.extend_from_slice(&x.segments[..j]);
            let mut nd = x.noeuds[j + 1..n].to_vec();
            nd.extend_from_slice(&x.noeuds[..=j]);
            nouveaux.push(Trace { depart: x.segments[j].fin(), segments: segs, noeuds: nd });
        } else {
            nouveaux.push(Trace { depart: x.depart, segments: x.segments[..j].to_vec(), noeuds: x.noeuds[..=j].to_vec() });
            nouveaux.push(Trace { depart: x.segments[j].fin(), segments: x.segments[j + 1..].to_vec(), noeuds: x.noeuds[j + 1..].to_vec() });
        }
        for (o, y) in nouveaux.into_iter().enumerate() {
            t.insert(r + o, y);
        }
        if t.iter().all(|y| y.segments.is_empty()) {
            return Err("le profil n'aurait plus aucun segment".into());
        }
        self.recomposer(t);
        Ok(())
    }

    /// Retire le point `k` avec ses deux segments (2.70, en mode ouvert) : son
    /// tracé se coupe en deux, ou rétrécit d'un bout ; un tracé bouclé s'ouvre
    /// à sa place.
    pub fn retirer_sommet(&mut self, k: usize) -> Result<(), String> {
        if k >= self.nombre_points() {
            return Err("point inconnu".into());
        }
        let k = self.rang(k);
        let (s, _) = self.trace_de(k);
        let r = self.rang_trace(s);
        let mut t = self.decouper();
        let x = t.remove(r);
        let (m, n) = (k - s, x.segments.len());
        let mut nouveaux = Vec::new();
        if x.boucle() {
            // Tourné pour partir de ce point, puis privé de ses deux côtés
            let mut segs = x.segments[m..].to_vec();
            segs.extend_from_slice(&x.segments[..m]);
            let mut nd = x.noeuds[m..n].to_vec();
            nd.extend_from_slice(&x.noeuds[..m]);
            nd.push(x.noeuds[m]);
            if n >= 2 {
                nouveaux.push(Trace { depart: segs[0].fin(), segments: segs[1..n - 1].to_vec(), noeuds: nd[1..n].to_vec() });
            }
        } else {
            if m >= 1 {
                nouveaux.push(Trace { depart: x.depart, segments: x.segments[..m - 1].to_vec(), noeuds: x.noeuds[..m].to_vec() });
            }
            if m < n {
                nouveaux.push(Trace { depart: x.segments[m].fin(), segments: x.segments[m + 1..].to_vec(), noeuds: x.noeuds[m + 1..].to_vec() });
            }
        }
        for (o, y) in nouveaux.into_iter().enumerate() {
            t.insert(r + o, y);
        }
        if t.iter().all(|y| y.segments.is_empty()) {
            return Err("le profil n'aurait plus aucun segment".into());
        }
        self.recomposer(t);
        Ok(())
    }

    /// Le type du point `k`.
    pub fn noeud(&self, k: usize) -> Noeud {
        self.noeuds.get(self.rang(k)).copied().unwrap_or_default()
    }

    /// Un type par point, tous écrits (libres compris).
    pub fn noeuds_pleins(&mut self) {
        self.noeuds.resize(self.nombre_points(), Noeud::Libre);
    }

    /// Un type par point, le dernier pareil au départ quand il y revient ; vide
    /// quand tous sont libres.
    pub fn normaliser_noeuds(&mut self) {
        self.noeuds_pleins();
        for (s, e) in self.traces() {
            if self.boucle_trace(s, e) {
                self.noeuds[e] = self.noeuds[s];
            }
        }
        if self.noeuds.iter().all(|x| *x == Noeud::Libre) {
            self.noeuds.clear();
        }
    }

    /// Donne le type `t` au point `k`, sans toucher aux poignées.
    pub fn poser_noeud(&mut self, k: usize, t: Noeud) {
        let k = self.rang(k);
        self.noeuds_pleins();
        if let Some(x) = self.noeuds.get_mut(k) {
            *x = t;
        }
        self.normaliser_noeuds();
    }

    /// La poignée `j` (0 : la première) de la courbe `i`.
    pub fn poignee(&self, i: usize, j: usize) -> Option<P> {
        match self.segments.get(i)? {
            Segment::Courbe(c1, c2, _) => Some(if j == 0 { *c1 } else { *c2 }),
            Segment::Ligne(_) | Segment::Saut(_) => None,
        }
    }

    fn poignee_mut(&mut self, i: usize, j: usize) -> Option<&mut P> {
        match self.segments.get_mut(i)? {
            Segment::Courbe(c1, c2, _) => Some(if j == 0 { c1 } else { c2 }),
            Segment::Ligne(_) | Segment::Saut(_) => None,
        }
    }

    /// Le point qui tient la poignée `j` de la courbe `i`.
    pub fn noeud_de_poignee(&self, i: usize, j: usize) -> usize {
        self.rang(if j == 0 { i } else { i + 1 })
    }

    /// Le côté qui arrive au point `k` (pour un profil fermé qui ne revient pas
    /// à son départ, le côté droit qui le referme arrive au départ).
    pub fn cote_avant(&self, k: usize) -> Option<Cote> {
        let k = self.rang(k);
        let (s, e) = self.trace_de(k);
        let i = if k > s {
            k - 1
        } else if self.boucle_trace(s, e) {
            e - 1
        } else if self.ferme && e > s {
            return Some((self.point(e)?, None));
        } else {
            return None;
        };
        let a = self.point(i)?;
        Some((a, matches!(self.segments.get(i)?, Segment::Courbe(..)).then_some((i, 1))))
    }

    /// Le côté qui part du point `k`.
    pub fn cote_apres(&self, k: usize) -> Option<Cote> {
        let k = self.rang(k);
        let (s, e) = self.trace_de(k);
        if k < e {
            let b = self.point(k + 1)?;
            return Some((b, matches!(self.segments[k], Segment::Courbe(..)).then_some((k, 0))));
        }
        (self.ferme && e > s && !self.boucle_trace(s, e)).then(|| (self.point(s).unwrap_or_default(), None))
    }

    /// Une courbe touche-t-elle le point `k` ?
    pub fn noeud_courbe(&self, k: usize) -> bool {
        self.cote_avant(k).is_some_and(|c| c.1.is_some()) || self.cote_apres(k).is_some_and(|c| c.1.is_some())
    }

    /// Les rangs des points, sans le dernier quand il est le départ.
    fn rangs(&self) -> Vec<usize> {
        (0..self.nombre_points()).filter(|&k| self.rang(k) == k).collect()
    }

    /// Rectifie les poignées du point `k` selon son type. `tenue` : la poignée
    /// qu'on vient de poser, qui reste (une poignée contre une ligne glisse
    /// seulement le long de son prolongement).
    pub fn ajuster_noeud(&mut self, k: usize, tenue: Option<(usize, usize)>) {
        let k = self.rang(k);
        let t = self.noeud(k);
        let Some(q) = self.point(k) else { return };
        let (av, ap) = (self.cote_avant(k), self.cote_apres(k));
        let (ha, hb) = (av.and_then(|c| c.1), ap.and_then(|c| c.1));
        if t == Noeud::Libre || (ha.is_none() && hb.is_none()) {
            return;
        }
        let poser = |p: &mut Profil, h: (usize, usize), v: P| {
            if let Some(x) = p.poignee_mut(h.0, h.1) {
                *x = v;
            }
        };
        if t == Noeud::Auto {
            // La direction du voisin d'avant au voisin d'après ; contre une
            // ligne, la sienne ; chaque poignée au tiers de son côté
            let d = match (av, ap) {
                (Some(a), Some(_)) if ha.is_none() => unitaire(moins(q, a.0)),
                (Some(_), Some(b)) if hb.is_none() => unitaire(moins(b.0, q)),
                (Some(a), Some(b)) => unitaire(moins(b.0, a.0)),
                (Some(a), None) => unitaire(moins(q, a.0)),
                (None, Some(b)) => unitaire(moins(b.0, q)),
                (None, None) => None,
            };
            let Some(d) = d else { return };
            if let (Some(a), Some(h)) = (av, ha) {
                poser(self, h, porter(q, d, -longueur(moins(q, a.0)) / 3.0));
            }
            if let (Some(b), Some(h)) = (ap, hb) {
                poser(self, h, porter(q, d, longueur(moins(b.0, q)) / 3.0));
            }
            return;
        }
        let sym = t == Noeud::Symetrique;
        match (ha, hb) {
            (Some(h1), Some(h2)) => {
                let (Some(p1), Some(p2)) = (self.poignee(h1.0, h1.1), self.poignee(h2.0, h2.1)) else { return };
                let (v1, v2) = (moins(p1, q), moins(p2, q));
                let (l1, l2) = (longueur(v1), longueur(v2));
                if tenue == Some(h1) {
                    let Some(d) = unitaire(v1) else { return };
                    poser(self, h2, porter(q, d, -(if sym { l1 } else { l2 })));
                } else if tenue == Some(h2) {
                    let Some(d) = unitaire(v2) else { return };
                    poser(self, h1, porter(q, d, -(if sym { l2 } else { l1 })));
                } else {
                    // La direction moyenne (vers l'après)
                    let d = match (unitaire(v1), unitaire(v2)) {
                        (Some(u1), Some(u2)) => unitaire(moins(u2, u1)).or(Some(u2)),
                        (Some(u1), None) => Some([-u1[0], -u1[1]]),
                        (None, Some(u2)) => Some(u2),
                        (None, None) => None,
                    };
                    let Some(d) = d else { return };
                    let (m1, m2) = if sym { ((l1 + l2) / 2.0, (l1 + l2) / 2.0) } else { (l1, l2) };
                    poser(self, h1, porter(q, d, -m1));
                    poser(self, h2, porter(q, d, m2));
                }
            }
            (Some(h), None) | (None, Some(h)) => {
                // Contre une ligne : la poignée la prolonge
                let avant = ha.is_some();
                let ligne = if avant { ap.map(|b| moins(q, b.0)) } else { av.map(|a| moins(q, a.0)) };
                let Some(d) = ligne.and_then(unitaire) else { return };
                let Some(ph) = self.poignee(h.0, h.1) else { return };
                let v = moins(ph, q);
                let l = if tenue == Some(h) { (v[0] * d[0] + v[1] * d[1]).max(0.0) } else { longueur(v) };
                let l = if l > 1e-9 { l } else { (if avant { av } else { ap }).map_or(0.0, |c| longueur(moins(c.0, q)) / 3.0) };
                poser(self, h, porter(q, d, l));
            }
            (None, None) => {}
        }
    }

    /// Rectifie les poignées de tous les points selon leur type.
    pub fn ajuster_noeuds(&mut self) {
        self.normaliser_noeuds();
        if self.noeuds.is_empty() {
            return;
        }
        for k in self.rangs() {
            self.ajuster_noeud(k, None);
        }
    }

    /// Les types que la géométrie montre : lisse quand le contour passe sans
    /// angle par le point (symétrique entre deux poignées égales), libre sinon.
    pub fn deviner_noeuds(&mut self) {
        self.noeuds = vec![Noeud::Libre; self.nombre_points()];
        for k in self.rangs() {
            let Some(q) = self.point(k) else { continue };
            let (Some(av), Some(ap)) = (self.cote_avant(k), self.cote_apres(k)) else { continue };
            if av.1.is_none() && ap.1.is_none() {
                continue;
            }
            let bout = |c: Cote| c.1.and_then(|h| self.poignee(h.0, h.1)).unwrap_or(c.0);
            let (v1, v2) = (moins(q, bout(av)), moins(bout(ap), q));
            let (l1, l2) = (longueur(v1), longueur(v2));
            let (Some(u1), Some(u2)) = (unitaire(v1), unitaire(v2)) else { continue };
            if (u1[0] * u2[1] - u1[1] * u2[0]).abs() < 1e-6 && u1[0] * u2[0] + u1[1] * u2[1] > 0.0 {
                let egales = av.1.is_some() && ap.1.is_some() && (l1 - l2).abs() < 1e-6 * l1.max(l2).max(1.0);
                self.noeuds[k] = if egales { Noeud::Symetrique } else { Noeud::Lisse };
            }
        }
        self.normaliser_noeuds();
    }

    /// Le nombre de points du contour (départ compris).
    pub fn nombre_points(&self) -> usize {
        self.segments.len() + 1
    }

    /// Le dernier point revient-il exactement au départ ? (le premier tracé
    /// seul, quand il y en a plusieurs : voir `boucle_trace`)
    pub fn boucle(&self) -> bool {
        if self.traces().len() > 1 {
            let (s, e) = self.traces()[0];
            return self.boucle_trace(s, e);
        }
        self.segments.last().is_some_and(|s| s.fin() == self.depart)
    }

    /// Les clés du profil (sans son id) dans une section.
    pub fn ecrire_cles(&self, s: &mut Section) {
        s.mettre("nom", &self.nom);
        s.mettre("ferme", if self.ferme { "oui" } else { "non" });
        s.mettre("depart", format!("{} {}", nb(self.depart[0]), nb(self.depart[1])));
        for g in &self.segments {
            match g {
                Segment::Ligne(p) => s.mettre("ligne", format!("{} {}", nb(p[0]), nb(p[1]))),
                Segment::Courbe(a, b, p) => s.mettre("courbe", format!("{} {} {} {} {} {}", nb(a[0]), nb(a[1]), nb(b[0]), nb(b[1]), nb(p[0]), nb(p[1]))),
                Segment::Saut(p) => s.mettre("saut", format!("{} {}", nb(p[0]), nb(p[1]))),
            }
        }
    }

    /// Relit un profil depuis ses clés.
    pub fn de_section(id: &str, s: &Section) -> Result<Profil, String> {
        let mut p = Profil { id: id.into(), nom: s.get("nom").unwrap_or(id).to_string(), ferme: s.get("ferme") != Some("non"), depart: [0.0; 2], segments: Vec::new(), calque: None, noeuds: Vec::new() };
        let mut vu_depart = false;
        for (k, v) in &s.cles {
            match k.as_str() {
                "depart" => match nombres(v)?.as_slice() {
                    [x, y] => {
                        p.depart = [*x, *y];
                        vu_depart = true;
                    }
                    _ => return Err("depart : deux nombres attendus".into()),
                },
                "ligne" => match nombres(v)?.as_slice() {
                    [x, y] => p.segments.push(Segment::Ligne([*x, *y])),
                    _ => return Err("ligne : deux nombres attendus".into()),
                },
                "courbe" => match nombres(v)?.as_slice() {
                    [a, b, c, d, x, y] => p.segments.push(Segment::Courbe([*a, *b], [*c, *d], [*x, *y])),
                    _ => return Err("courbe : six nombres attendus".into()),
                },
                "saut" => match nombres(v)?.as_slice() {
                    [x, y] => p.segments.push(Segment::Saut([*x, *y])),
                    _ => return Err("saut : deux nombres attendus".into()),
                },
                _ => {}
            }
        }
        if !vu_depart {
            return Err("profil sans depart".into());
        }
        Ok(p)
    }

    /// Les points du contour, les courbes découpées selon le niveau de détail (0 :
    /// le plus fin). Un profil fermé ne répète pas son départ à la fin, tourne dans
    /// le sens direct (aire positive) et commence toujours à son départ.
    /// Le premier tracé seul, quand il y en a plusieurs (2.70) : voir
    /// `traces_points`.
    pub fn points(&self, niveau: usize) -> Vec<P> {
        let (s, e) = self.traces()[0];
        self.points_trace(s, e, niveau)
    }

    /// Les points de chaque tracé (2.70).
    pub fn traces_points(&self, niveau: usize) -> Vec<Vec<P>> {
        self.traces().into_iter().map(|(s, e)| self.points_trace(s, e, niveau)).collect()
    }

    /// La tolérance du découpage des courbes au niveau de détail `niveau`
    /// (3.20) : l'écart permis entre une courbe et ses cordes, une part de la
    /// diagonale de la boîte du profil (points de contrôle compris).
    pub fn tolerance(&self, niveau: usize) -> f64 {
        let (a, b) = self.boite();
        let d = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        d * TOLERANCES[niveau.min(3)]
    }

    /// Les points du tracé de `s` à `e`.
    fn points_trace(&self, s: usize, e: usize, niveau: usize) -> Vec<P> {
        let max = PAS_MAX[niveau.min(3)];
        let tol = self.tolerance(niveau);
        let d = self.point(s).unwrap_or_default();
        let mut l = vec![d];
        let mut prec = d;
        for g in &self.segments[s..e] {
            match g {
                Segment::Ligne(p) | Segment::Saut(p) => l.push(*p),
                Segment::Courbe(a, b, p) => {
                    let pas = pas_courbe(prec, *a, *b, *p, tol, max);
                    for k in 1..=pas {
                        let t = k as f64 / pas as f64;
                        let u = 1.0 - t;
                        let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                        l.push([w0 * prec[0] + w1 * a[0] + w2 * b[0] + w3 * p[0], w0 * prec[1] + w1 * a[1] + w2 * b[1] + w3 * p[1]]);
                    }
                }
            }
            prec = g.fin();
        }
        // Les points confondus qui se suivent
        l.dedup_by(|b, a| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
        if self.ferme {
            while l.len() > 1 && {
                let (a, b) = (l[0], l[l.len() - 1]);
                (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9
            } {
                l.pop();
            }
            if aire(&l) < 0.0 {
                l[1..].reverse();
            }
        }
        l
    }

    /// La boîte du profil, points de contrôle compris : (min, max).
    pub fn boite(&self) -> (P, P) {
        let mut min = self.depart;
        let mut max = self.depart;
        let mut voir = |p: &P| {
            for i in 0..2 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        };
        for g in &self.segments {
            match g {
                Segment::Ligne(p) | Segment::Saut(p) => voir(p),
                Segment::Courbe(a, b, p) => {
                    voir(a);
                    voir(b);
                    voir(p);
                }
            }
        }
        (min, max)
    }

    /// Ce qui l'empêche de servir de section fermée, s'il y a lieu.
    /// Fermé, les contours de chaque tracé (2.80), orientés par la règle
    /// pair-impair : un contour entouré d'un nombre pair d'autres est de la
    /// matière (sens direct), d'un nombre impair un trou (sens inverse).
    pub fn contours(&self, niveau: usize) -> Vec<Vec<P>> {
        orienter(self.traces_points(niveau))
    }

    /// L'aire de la matière (2.80) : les contours de matière moins les trous.
    pub fn aire_matiere(&self) -> f64 {
        self.contours(0).iter().map(|c| aire(c)).sum()
    }

    pub fn defaut(&self) -> Option<String> {
        let n = self.traces().len();
        if self.ferme && n > 1 {
            // Chaque contour pour lui-même, puis deux à deux (2.80)
            let l = self.traces_points(0);
            for (i, c) in l.iter().enumerate() {
                if c.len() < 3 {
                    return Some(format!("le contour {} a moins de trois points", i + 1));
                }
                if aire(c).abs() < 1e-9 {
                    return Some(format!("le contour {} n'a pas d'aire", i + 1));
                }
                if croise(c) {
                    return Some(format!("le contour {} se croise", i + 1));
                }
            }
            for i in 0..n {
                for j in i + 1..n {
                    if se_coupent(&l[i], &l[j]) {
                        return Some(format!("les contours {} et {} se coupent", i + 1, j + 1));
                    }
                }
            }
            return None;
        }
        let l = self.points(0);
        if self.ferme && l.len() < 3 {
            return Some("moins de trois points".into());
        }
        if !self.ferme && l.len() < 2 {
            return Some("moins de deux points".into());
        }
        if self.ferme {
            if aire(&l).abs() < 1e-9 {
                return Some("aire nulle".into());
            }
            if croise(&l) {
                return Some("le contour se croise".into());
            }
        }
        None
    }
}

/// L'aire signée d'un contour fermé (positive dans le sens direct).
pub fn aire(l: &[P]) -> f64 {
    let n = l.len();
    (0..n).map(|i| l[i][0] * l[(i + 1) % n][1] - l[(i + 1) % n][0] * l[i][1]).sum::<f64>() / 2.0
}

/// Le point `q` est-il dans le contour fermé `l` ? (rayon vers +x)
fn dans(q: P, l: &[P]) -> bool {
    let n = l.len();
    let mut d = false;
    for i in 0..n {
        let (a, b) = (l[i], l[(i + 1) % n]);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            d = !d;
        }
    }
    d
}

/// Des contours fermés orientés par la règle pair-impair (2.80) : la matière
/// dans le sens direct, les trous dans le sens inverse. Chaque contour garde
/// son premier point.
pub fn orienter(mut l: Vec<Vec<P>>) -> Vec<Vec<P>> {
    let profondeurs = profondeurs(&l);
    for (c, d) in l.iter_mut().zip(profondeurs) {
        let direct = aire(c) >= 0.0;
        if direct != (d % 2 == 0) && c.len() > 1 {
            c[1..].reverse();
        }
    }
    l
}

/// Combien de contours entourent chacun (2.80) : pris au milieu de son
/// premier côté, pour ne pas tomber sur un sommet partagé.
fn profondeurs(l: &[Vec<P>]) -> Vec<usize> {
    l.iter()
        .enumerate()
        .map(|(i, c)| {
            let Some(&a) = c.first() else { return 0 };
            let b = c.get(1).copied().unwrap_or(a);
            let q = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            l.iter().enumerate().filter(|&(j, o)| j != i && o.len() >= 3 && dans(q, o)).count()
        })
        .collect()
}

/// Deux côtés se coupent-ils franchement ?
fn coupe(a: P, b: P, c: P, d: P) -> bool {
    let (d1, d2, d3, d4) = (vect(c, d, a), vect(c, d, b), vect(a, b, c), vect(a, b, d));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// Deux contours fermés se coupent-ils ? (2.80)
fn se_coupent(l: &[P], m: &[P]) -> bool {
    let (n, k) = (l.len(), m.len());
    (0..n).any(|i| (0..k).any(|j| coupe(l[i], l[(i + 1) % n], m[j], m[(j + 1) % k])))
}

/// Les contours d'un profil fermé (orientés par `Profil::contours`) en
/// triangles (2.80) : chaque trou est relié à la matière qui l'entoure par
/// une coupure, puis le tout est découpé en oreilles. Rend les points et les
/// triangles.
pub fn trianguler_avec_trous(contours: &[Vec<P>]) -> (Vec<P>, Vec<[usize; 3]>) {
    let prof = profondeurs(contours);
    let mut points = Vec::new();
    let mut tris = Vec::new();
    for (i, ext) in contours.iter().enumerate() {
        if prof[i] % 2 == 1 || ext.len() < 3 {
            continue;
        }
        // Ses trous : un cran plus profonds, et dedans
        let mut trous: Vec<&Vec<P>> = contours
            .iter()
            .enumerate()
            .filter(|&(j, c)| j != i && prof[j] == prof[i] + 1 && c.len() >= 3 && c.first().is_some_and(|q| dans(*q, ext)))
            .map(|(_, c)| c)
            .collect();
        // Les trous les plus à droite d'abord
        let xmax = |c: &Vec<P>| c.iter().map(|q| q[0]).fold(f64::MIN, f64::max);
        trous.sort_by(|a, b| xmax(b).total_cmp(&xmax(a)));
        let mut poly: Vec<P> = ext.clone();
        for (t, h) in trous.iter().enumerate() {
            let im = (0..h.len()).max_by(|&a, &b| h[a][0].total_cmp(&h[b][0])).unwrap_or(0);
            let m = h[im];
            // Le sommet du contour le plus proche que la coupure atteint sans
            // traverser de côté (ni du contour, ni des trous restants)
            let mut ordre: Vec<usize> = (0..poly.len()).collect();
            ordre.sort_by(|&a, &b| {
                let d = |q: P| (q[0] - m[0]).powi(2) + (q[1] - m[1]).powi(2);
                d(poly[a]).total_cmp(&d(poly[b]))
            });
            let libre = |v: P| {
                let n = poly.len();
                let bord = (0..n).any(|i| {
                    let (a, b) = (poly[i], poly[(i + 1) % n]);
                    a != v && b != v && coupe(m, v, a, b)
                });
                let autres = trous[t..].iter().any(|o| {
                    let k = o.len();
                    (0..k).any(|j| {
                        let (a, b) = (o[j], o[(j + 1) % k]);
                        a != m && b != m && coupe(m, v, a, b)
                    })
                });
                !bord && !autres
            };
            let Some(&iv) = ordre.iter().find(|&&iv| libre(poly[iv])) else { continue };
            let v = poly[iv];
            let mut nouveau: Vec<P> = poly[..=iv].to_vec();
            for k in 0..=h.len() {
                nouveau.push(h[(im + k) % h.len()]);
            }
            nouveau.push(v);
            nouveau.extend_from_slice(&poly[iv + 1..]);
            poly = nouveau;
        }
        let base = points.len();
        for [a, b, c] in oreilles(&poly) {
            tris.push([base + a, base + b, base + c]);
        }
        points.extend(poly);
    }
    (points, tris)
}

/// Les oreilles d'un contour qui peut repasser par les mêmes points (les
/// coupures vers les trous) : un point confondu avec un coin du triangle ne
/// l'empêche pas d'être une oreille.
fn oreilles(l: &[P]) -> Vec<[usize; 3]> {
    let mut reste: Vec<usize> = (0..l.len()).collect();
    let mut tris = Vec::new();
    let mut garde = 0;
    while reste.len() > 3 {
        let n = reste.len();
        let mut coupe_faite = false;
        for i in 0..n {
            let (ia, ib, ic) = (reste[(i + n - 1) % n], reste[i], reste[(i + 1) % n]);
            let (a, b, c) = (l[ia], l[ib], l[ic]);
            if vect(a, b, c) <= 1e-12 {
                continue;
            }
            let dedans = reste.iter().any(|&j| {
                let q = l[j];
                j != ia && j != ib && j != ic && q != a && q != b && q != c && vect(a, b, q) >= 0.0 && vect(b, c, q) >= 0.0 && vect(c, a, q) >= 0.0
            });
            if dedans {
                continue;
            }
            tris.push([ia, ib, ic]);
            reste.remove(i);
            coupe_faite = true;
            break;
        }
        if !coupe_faite {
            // Plus d'oreille franche : le sommet le plus plat part sans triangle
            garde += 1;
            if garde > l.len() {
                break;
            }
            let n = reste.len();
            let plat = (0..n).min_by(|&i, &j| {
                let f = |i: usize| vect(l[reste[(i + n - 1) % n]], l[reste[i]], l[reste[(i + 1) % n]]).abs();
                f(i).total_cmp(&f(j))
            });
            match plat {
                Some(i) => {
                    reste.remove(i);
                }
                None => break,
            }
        }
    }
    if reste.len() == 3 && vect(l[reste[0]], l[reste[1]], l[reste[2]]) > 1e-12 {
        tris.push([reste[0], reste[1], reste[2]]);
    }
    tris
}

fn vect(o: P, a: P, b: P) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Deux côtés non voisins d'un contour fermé se coupent-ils ?
fn croise(l: &[P]) -> bool {
    let n = l.len();
    let coupe = |a: P, b: P, c: P, d: P| {
        let (d1, d2, d3, d4) = (vect(c, d, a), vect(c, d, b), vect(a, b, c), vect(a, b, d));
        ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    };
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if coupe(l[i], l[(i + 1) % n], l[j], l[(j + 1) % n]) {
                return true;
            }
        }
    }
    false
}

/// `n` points répartis à égale distance le long du contour, en partant de son
/// premier point (le contour fermé revient à son départ ; ouvert, le dernier
/// point est sa fin).
pub fn reechantillonner(l: &[P], n: usize, ferme: bool) -> Vec<P> {
    if l.is_empty() || n == 0 {
        return Vec::new();
    }
    let mut cotes: Vec<(P, P)> = l.windows(2).map(|w| (w[0], w[1])).collect();
    if ferme && l.len() > 1 {
        cotes.push((l[l.len() - 1], l[0]));
    }
    let longueurs: Vec<f64> = cotes.iter().map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])).collect();
    let total: f64 = longueurs.iter().sum();
    if total <= 0.0 {
        return vec![l[0]; n];
    }
    let pas = if ferme { total / n as f64 } else { total / (n.max(2) - 1) as f64 };
    let mut r = Vec::with_capacity(n);
    let (mut k, mut avant) = (0, 0.0);
    for i in 0..n {
        let s = (i as f64 * pas).min(total);
        while k + 1 < cotes.len() && avant + longueurs[k] < s {
            avant += longueurs[k];
            k += 1;
        }
        let (a, b) = cotes[k];
        let t = if longueurs[k] > 0.0 { ((s - avant) / longueurs[k]).clamp(0.0, 1.0) } else { 0.0 };
        r.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
    r
}

/// Les triangles d'un contour fermé dans le sens direct, par oreilles ; rien si
/// le contour n'est pas un polygone simple.
pub fn trianguler(l: &[P]) -> Vec<[usize; 3]> {
    let mut reste: Vec<usize> = (0..l.len()).collect();
    let mut tris = Vec::new();
    let mut garde = 0;
    while reste.len() > 3 {
        let n = reste.len();
        let mut coupe = false;
        for i in 0..n {
            let (ia, ib, ic) = (reste[(i + n - 1) % n], reste[i], reste[(i + 1) % n]);
            let (a, b, c) = (l[ia], l[ib], l[ic]);
            if vect(a, b, c) <= 1e-12 {
                continue;
            }
            let dedans = reste.iter().any(|&j| j != ia && j != ib && j != ic && vect(a, b, l[j]) >= 0.0 && vect(b, c, l[j]) >= 0.0 && vect(c, a, l[j]) >= 0.0);
            if dedans {
                continue;
            }
            tris.push([ia, ib, ic]);
            reste.remove(i);
            coupe = true;
            break;
        }
        if !coupe {
            // Aucune oreille franche (des points presque alignés) : le sommet le plus
            // plat part dans un triangle plat, qui garde les côtés du contour
            // entiers (sans quoi un côté du fond ne rencontrerait plus ceux des
            // parois)
            garde += 1;
            if garde > l.len() {
                return Vec::new();
            }
            let n = reste.len();
            let plat = (0..n).min_by(|&i, &j| {
                let f = |i: usize| vect(l[reste[(i + n - 1) % n]], l[reste[i]], l[reste[(i + 1) % n]]).abs();
                f(i).total_cmp(&f(j))
            });
            match plat {
                Some(i) => {
                    tris.push([reste[(i + n - 1) % n], reste[i], reste[(i + 1) % n]]);
                    reste.remove(i);
                }
                None => return Vec::new(),
            }
        }
    }
    if reste.len() == 3 {
        tris.push([reste[0], reste[1], reste[2]]);
    }
    tris
}

/// Le contour fermé `l` porté à `n` points : ses sommets gardés, les points
/// ajoutés répartis sur ses côtés selon leur longueur (au plus fort reste).
pub fn repartir(l: &[P], n: usize) -> Vec<P> {
    let m = l.len();
    if m == 0 || n <= m {
        return l.to_vec();
    }
    let longueurs: Vec<f64> = (0..m).map(|k| (l[(k + 1) % m][0] - l[k][0]).hypot(l[(k + 1) % m][1] - l[k][1])).collect();
    let total: f64 = longueurs.iter().sum();
    let extra = n - m;
    let parts: Vec<f64> = longueurs.iter().map(|x| if total > 0.0 { x / total * extra as f64 } else { extra as f64 / m as f64 }).collect();
    let mut c: Vec<usize> = parts.iter().map(|x| x.floor() as usize).collect();
    let mut reste = extra.saturating_sub(c.iter().sum::<usize>());
    let mut ordre: Vec<usize> = (0..m).collect();
    ordre.sort_by(|&a, &b| (parts[b] - parts[b].floor()).total_cmp(&(parts[a] - parts[a].floor())));
    for &k in ordre.iter().cycle().take(m * 2) {
        if reste == 0 {
            break;
        }
        c[k] += 1;
        reste -= 1;
    }
    let mut r = Vec::with_capacity(n);
    for k in 0..m {
        let (a, b) = (l[k], l[(k + 1) % m]);
        r.push(a);
        for j in 1..=c[k] {
            let t = j as f64 / (c[k] + 1) as f64;
            r.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    r
}

/// `b` (autant de points que `a`) recommencé au point qui le tord le moins par
/// rapport à `a` : le décalage qui rend la somme des carrés des écarts la plus
/// petite.
pub fn aligner(a: &[P], b: &[P]) -> Vec<P> {
    let n = b.len();
    if n == 0 || a.len() != n {
        return b.to_vec();
    }
    let ecart = |s: usize| (0..n).map(|i| (a[i][0] - b[(i + s) % n][0]).powi(2) + (a[i][1] - b[(i + s) % n][1]).powi(2)).sum::<f64>();
    let s = (0..n).min_by(|&x, &y| ecart(x).total_cmp(&ecart(y))).unwrap_or(0);
    (0..n).map(|i| b[(i + s) % n]).collect()
}

/// Des contours fermés mis d'accord pour être reliés : tournés dans le sens
/// direct, portés au même nombre de points (celui du plus détaillé, sommets
/// gardés), chacun recommencé là où il se tord le moins par rapport au
/// précédent.
pub fn accorder(profils: &[Vec<P>]) -> Result<Vec<Vec<P>>, String> {
    let mut l: Vec<Vec<P>> = Vec::with_capacity(profils.len());
    for (i, p) in profils.iter().enumerate() {
        let mut p = p.clone();
        p.dedup_by(|b, a| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
        while p.len() > 1 && (p[0][0] - p[p.len() - 1][0]).hypot(p[0][1] - p[p.len() - 1][1]) < 1e-9 {
            p.pop();
        }
        if p.len() < 3 {
            return Err(format!("profil {i} : un contour fermé d'au moins trois points"));
        }
        if aire(&p) < 0.0 {
            p[1..].reverse();
        }
        l.push(p);
    }
    let n = l.iter().map(|p| p.len()).max().unwrap_or(0);
    let mut r: Vec<Vec<P>> = Vec::with_capacity(l.len());
    for p in &l {
        let q = repartir(p, n);
        let q = match r.last() {
            Some(prec) => aligner(prec, &q),
            None => q,
        };
        r.push(q);
    }
    Ok(r)
}

/// Le texte d'un profil, sans son calque : ce qui fait sa géométrie (les
/// empreintes de calcul le prennent).
pub fn ecrire(p: &Profil) -> String {
    let mut d = Document::new(EXT);
    d.sections[0].mettre("id", &p.id);
    p.ecrire_cles(&mut d.sections[0]);
    stock::ecrire(&d)
}

/// Le fichier d'un profil de la bibliothèque : son texte et son calque.
pub fn ecrire_fichier(p: &Profil) -> String {
    let mut d = Document::new(EXT);
    d.sections[0].mettre("id", &p.id);
    p.ecrire_cles(&mut d.sections[0]);
    if let Some(c) = &p.calque {
        d.sections[0].mettre("calque", c.ligne());
    }
    if !p.noeuds.is_empty() {
        d.sections[0].mettre("noeuds", p.noeuds.iter().map(|n| n.code()).collect::<Vec<_>>().join(" "));
    }
    stock::ecrire(&d)
}

pub fn lire(texte: &str) -> Result<Profil, String> {
    let d = stock::lire(texte)?;
    d.verifier(EXT)?;
    let id = d.tete().get("id").filter(|x| !x.is_empty()).ok_or("profil sans id")?;
    let mut p = Profil::de_section(id, d.tete())?;
    // Un calque illisible est oublié, le profil reste
    p.calque = d.tete().get("calque").and_then(|v| Calque::de_ligne(v).ok());
    // Des types illisibles sont oubliés : les nœuds restent libres
    if let Some(v) = d.tete().get("noeuds") {
        p.noeuds = v.split_whitespace().map(Noeud::de_code).collect::<Option<Vec<_>>>().unwrap_or_default();
        p.normaliser_noeuds();
    }
    Ok(p)
}

/// La constante des quarts de cercle en Bézier cubique.
const K: f64 = 0.552_284_749_830_793_4;

/// Un rectangle `l` × `h` centré, aux coins arrondis de rayon `r` (0 : vifs).
pub fn rectangle(id: &str, nom: &str, l: f64, h: f64, r: f64) -> Profil {
    let (x, y) = (l / 2.0, h / 2.0);
    let r = r.min(x).min(y).max(0.0);
    let mut s = Vec::new();
    if r == 0.0 {
        for p in [[x, -y], [x, y], [-x, y], [-x, -y]] {
            s.push(Segment::Ligne(p));
        }
        return Profil { id: id.into(), nom: nom.into(), ferme: true, depart: [-x, -y], segments: s, calque: None, noeuds: Vec::new() };
    }
    let k = r * K;
    // Côté bas, coin bas droit, côté droit, etc., dans le sens direct
    let coins = [([x - r, -y], [x, -y + r], [1.0, 0.0], [0.0, 1.0]), ([x, y - r], [x - r, y], [0.0, 1.0], [-1.0, 0.0]), ([-x + r, y], [-x, y - r], [-1.0, 0.0], [0.0, -1.0]), ([-x, -y + r], [-x + r, -y], [0.0, -1.0], [1.0, 0.0])];
    for (a, b, ta, tb) in coins {
        if s.is_empty() || s.last().map(|g: &Segment| g.fin()) != Some(a) {
            s.push(Segment::Ligne(a));
        }
        s.push(Segment::Courbe([a[0] + ta[0] * k, a[1] + ta[1] * k], [b[0] - tb[0] * k, b[1] - tb[1] * k], b));
    }
    // Les côtés droits de longueur nulle (oblong, cercle) disparaissent
    let depart = [-x + r, -y];
    s.retain(|g| !matches!(g, Segment::Ligne(p) if *p == depart));
    let mut p = Profil { id: id.into(), nom: nom.into(), ferme: true, depart, segments: Vec::new(), calque: None, noeuds: Vec::new() };
    let mut prec = depart;
    for g in s {
        if matches!(g, Segment::Ligne(q) if q == prec) {
            continue;
        }
        prec = g.fin();
        p.segments.push(g);
    }
    p.deviner_noeuds();
    p
}

/// Une ellipse centrée de rayons `rx`, `ry`, en quatre quarts.
pub fn ellipse(id: &str, nom: &str, rx: f64, ry: f64) -> Profil {
    let (kx, ky) = (rx * K, ry * K);
    let mut p = Profil {
        id: id.into(),
        nom: nom.into(),
        ferme: true,
        depart: [rx, 0.0],
        segments: vec![
            Segment::Courbe([rx, ky], [kx, ry], [0.0, ry]),
            Segment::Courbe([-kx, ry], [-rx, ky], [-rx, 0.0]),
            Segment::Courbe([-rx, -ky], [-kx, -ry], [0.0, -ry]),
            Segment::Courbe([kx, -ry], [rx, -ky], [rx, 0.0]),
        ],
        calque: None,
        noeuds: Vec::new(),
    };
    p.deviner_noeuds();
    p
}

/// Un polygone régulier centré de `n` côtés inscrit dans le cercle de diamètre
/// `d`, le côté du bas horizontal.
pub fn polygone(id: &str, nom: &str, n: usize, d: f64) -> Profil {
    let n = n.max(3);
    let r = d / 2.0;
    let pi = std::f64::consts::PI;
    let sommet = |k: usize| {
        let t = -pi / 2.0 - pi / n as f64 + 2.0 * pi * k as f64 / n as f64;
        [net(r * t.cos()), net(r * t.sin())]
    };
    let depart = sommet(0);
    let mut segments: Vec<Segment> = (1..n).map(|k| Segment::Ligne(sommet(k))).collect();
    segments.push(Segment::Ligne(depart));
    Profil { id: id.into(), nom: nom.into(), ferme: true, depart, segments, calque: None, noeuds: Vec::new() }
}

/// Un nombre sans reste de calcul (au milliardième de mm) ni « -0 ».
fn net(x: f64) -> f64 {
    (x * 1e9).round() / 1e9 + 0.0
}

/// Les profils de départ, écrits quand le dossier n'existe pas encore.
pub fn de_depart() -> Vec<Profil> {
    vec![
        ellipse("pf-cercle", "cercle Ø 20", 10.0, 10.0),
        ellipse("pf-cercle-16", "cercle Ø 16", 8.0, 8.0),
        ellipse("pf-ellipse", "ellipse 30 × 20", 15.0, 10.0),
        rectangle("pf-rectangle", "rectangle 20 × 10", 20.0, 10.0, 0.0),
        rectangle("pf-rectangle-arrondi", "rectangle arrondi 20 × 10", 20.0, 10.0, 3.0),
        rectangle("pf-oblong", "oblong 30 × 10", 30.0, 10.0, 5.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        for p in de_depart() {
            let q = lire(&ecrire(&p)).unwrap();
            assert_eq!(p, q);
            assert!(p.defaut().is_none(), "{} : {:?}", p.nom, p.defaut());
            let l = p.points(0);
            assert_eq!(trianguler(&l).len(), l.len() - 2, "{}", p.nom);
        }
    }

    #[test]
    fn oblong_sans_cote_nul() {
        let p = rectangle("o", "o", 30.0, 10.0, 5.0);
        // deux côtés droits, deux demi-cercles en deux quarts chacun
        assert_eq!(p.segments.len(), 6);
        let c = ellipse("c", "c", 10.0, 10.0);
        assert!((aire(&c.points(0)) - std::f64::consts::PI * 100.0).abs() < 0.5);
    }

    #[test]
    fn accord_cercle_rectangle() {
        let c = ellipse("c", "c", 10.0, 10.0).points(0);
        let r = rectangle("r", "r", 20.0, 10.0, 0.0).points(0);
        let l = accorder(&[c.clone(), r]).unwrap();
        assert_eq!(l[0].len(), c.len());
        assert_eq!(l[1].len(), c.len());
        // les quatre coins sont gardés
        for q in [[-10.0, -5.0], [10.0, -5.0], [10.0, 5.0], [-10.0, 5.0]] {
            assert!(l[1].contains(&q));
        }
        // plus de point aligné sans triangle
        assert_eq!(trianguler(&l[1]).len(), l[1].len() - 2);
    }

    #[test]
    fn reechantillonnage() {
        let l = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let r = reechantillonner(&l, 8, true);
        assert_eq!(r.len(), 8);
        assert_eq!(r[0], [0.0, 0.0]);
        assert_eq!(r[1], [5.0, 0.0]);
        assert_eq!(r[2], [10.0, 0.0]);
    }
}
