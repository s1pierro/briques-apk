//! Les réseaux : des sommets 3D reliés par des arêtes, rangés dans
//! `Briques/reseaux` (un fichier par réseau). Une tubulure balaie un profil le
//! long de ses arêtes ; un coude, à un sommet de degré 2, y est cintré du rayon
//! `cintrage` de ce sommet (0 : un onglet vif).
//!
//! Un coude peut aussi être **lisse** (6.30) : le chemin y passe en courbe, sans
//! cassure. Chaque arête qui touche un sommet lisse devient une courbe de
//! Hermite cubique ; au sommet lisse, sa tangente est celle de la parabole qui
//! passe par lui et ses deux voisins, pondérée par la longueur des arêtes
//! (Bessel) ; à un bout qui n'est pas lisse, la courbe arrive sans courbure
//! (bout naturel). Une arête sans bout lisse reste droite. Le cintrage d'un
//! sommet lisse est ignoré ; un sommet marqué lisse qui n'est pas de degré 2
//! (bout libre, nœud) se comporte comme s'il ne l'était pas.
//!
//! Un réseau sans nœud (une seule chaîne) peut porter des **sections** (6.50),
//! que la procédure Balayage fait suivre : `section = 35 pf-cercle 2.1 30`
//! place, à 35 % de la longueur du chemin, le profil `pf-cercle` de la
//! bibliothèque à l'échelle 2,1, tourné de 30° autour du chemin (6.60 ;
//! échelle et rotation facultatives). Ce ne sont que des renvois : les profils restent dans leur
//! bibliothèque. La tubulure les ignore.
//!
//! ```text
//! format = briques-reseau 1
//! id = rs-collecteur
//! nom = collecteur 2 en 1
//! sommet = s1 -20 0 0
//! sommet = s2 20 0 0
//! sommet = s3 0 40 0 cintrage 15
//! sommet = s4 0 80 10 lisse oui
//! arete = s1 s3
//! arete = s2 s3
//! arete = s3 s4
//! ```
//!
//! Les cotes sont en millimètres, Y vertical. Une arête désigne ses deux bouts
//! par leur nom ; ce qui suit ces deux noms est réservé (une section le long de
//! l'arête, plus tard) et gardé tel quel.
//!
//! Le fichier peut garder une photo par plan de vue (1.80), posée en calque
//! dans les vues d'axe de l'éditeur : `calque = xy x y largeur angle opacité
//! [miroir] fichier` (plans `xy` côté, `xz` dessus, `zy` face). Ces calques ne
//! font pas partie du réseau : ni les briques ni les calculs ne les voient.

use crate::stock::{self, Document, Section};

pub const EXT: &str = "reseau";

pub type P3 = [f64; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Sommet {
    pub nom: String,
    pub p: P3,
    /// Le rayon du coude cintré à ce sommet, en mm (0 : onglet vif).
    pub cintrage: f64,
    /// Le chemin passe ici en courbe lisse (un coude, de degré 2, seulement).
    pub lisse: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arete {
    /// Les rangs de ses deux bouts dans `sommets`.
    pub a: usize,
    pub b: usize,
    /// Ce qui suivait les deux noms dans le fichier : gardé tel quel.
    pub suite: String,
}

/// Une section le long du chemin (6.50) : sa place, en % de la longueur, le
/// profil qui la fait, son échelle, et sa rotation autour du chemin en degrés
/// (6.60).
#[derive(Clone, Debug, PartialEq)]
pub struct SectionBalayage {
    pub position: f64,
    pub profil: String,
    pub echelle: f64,
    pub rotation: f64,
}

#[derive(Clone, Debug)]
pub struct Reseau {
    pub id: String,
    pub nom: String,
    pub sommets: Vec<Sommet>,
    pub aretes: Vec<Arete>,
    /// Les sections du balayage, rangées par place.
    pub sections: Vec<SectionBalayage>,
    /// Les photos posées dans les vues d'axe, une par plan au plus.
    pub calques: Vec<(Plan, crate::calque::Calque)>,
}

/// Deux réseaux sont égaux par leurs sommets, leurs arêtes et leur nom : les
/// calques n'en font pas partie.
impl PartialEq for Reseau {
    fn eq(&self, o: &Reseau) -> bool {
        self.id == o.id && self.nom == o.nom && self.sommets == o.sommets && self.aretes == o.aretes && self.sections == o.sections
    }
}

/// Le plan d'une vue d'axe, et ses coordonnées (u à droite, v en haut à
/// l'écran) : côté XY (u = x, v = y, vu depuis +Z), dessus XZ (u = x, v = -z,
/// vu d'en haut), face ZY (u = -z, v = y, vu depuis +X).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    XY,
    XZ,
    ZY,
}

impl Plan {
    pub const TOUS: [Plan; 3] = [Plan::XY, Plan::XZ, Plan::ZY];

    pub fn code(self) -> &'static str {
        match self {
            Plan::XY => "xy",
            Plan::XZ => "xz",
            Plan::ZY => "zy",
        }
    }

    pub fn de_code(t: &str) -> Option<Plan> {
        Plan::TOUS.into_iter().find(|p| p.code() == t)
    }

    pub fn nom(self) -> &'static str {
        match self {
            Plan::XY => "Côté",
            Plan::XZ => "Dessus",
            Plan::ZY => "Face",
        }
    }

    /// L'axe de la profondeur (vers l'œil).
    pub fn profondeur(self) -> usize {
        match self {
            Plan::XY => 2,
            Plan::XZ => 1,
            Plan::ZY => 0,
        }
    }

    /// Les coordonnées (u, v) du point `p`.
    pub fn uv(self, p: P3) -> [f64; 2] {
        match self {
            Plan::XY => [p[0], p[1]],
            Plan::XZ => [p[0], -p[2]],
            Plan::ZY => [-p[2], p[1]],
        }
    }

    /// Le point de coordonnées `uv`, à la profondeur de `p`.
    pub fn poser(self, p: P3, uv: [f64; 2]) -> P3 {
        match self {
            Plan::XY => [uv[0], uv[1], p[2]],
            Plan::XZ => [uv[0], p[1], -uv[1]],
            Plan::ZY => [p[0], uv[1], -uv[0]],
        }
    }
}

/// Un nombre au plus court, sans « -0 ».
fn nb(x: f64) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    format!("{x}")
}

fn nombre(v: &str) -> Result<f64, String> {
    v.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).ok_or(format!("« {v} » n'est pas un nombre"))
}

/// `x` sans reste de calcul ni « -0 ».
pub fn net(x: f64) -> f64 {
    (x * 1e6).round() / 1e6 + 0.0
}

pub fn distance(a: P3, b: P3) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// La direction unitaire de `a` vers `b` (nulle s'ils se confondent).
fn direction(a: P3, b: P3) -> P3 {
    let n = distance(a, b);
    if n > 1e-12 {
        std::array::from_fn(|k| (b[k] - a[k]) / n)
    } else {
        [0.0; 3]
    }
}

/// L'angle entre deux directions unitaires.
fn angle_entre(a: P3, b: P3) -> f64 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos()
}

impl Reseau {
    pub fn vide(id: &str, nom: &str) -> Reseau {
        Reseau { id: id.into(), nom: nom.into(), sommets: Vec::new(), aretes: Vec::new(), sections: Vec::new(), calques: Vec::new() }
    }

    /// Le rang du sommet nommé `nom`.
    pub fn sommet(&self, nom: &str) -> Option<usize> {
        self.sommets.iter().position(|s| s.nom == nom)
    }

    /// Le nombre d'arêtes qui touchent le sommet `i`.
    pub fn degre(&self, i: usize) -> usize {
        self.aretes.iter().filter(|e| e.a == i || e.b == i).count()
    }

    /// Les arêtes qui touchent le sommet `i` : (rang de l'arête, l'autre bout).
    pub fn voisins(&self, i: usize) -> Vec<(usize, usize)> {
        self.aretes.iter().enumerate().filter_map(|(j, e)| if e.a == i { Some((j, e.b)) } else if e.b == i { Some((j, e.a)) } else { None }).collect()
    }

    /// L'arête qui relie `a` et `b`, dans un sens ou dans l'autre.
    pub fn arete_entre(&self, a: usize, b: usize) -> Option<usize> {
        self.aretes.iter().position(|e| (e.a == a && e.b == b) || (e.a == b && e.b == a))
    }

    /// Un nom de sommet libre : s1, s2…
    pub fn nom_libre(&self) -> String {
        (1..).map(|k| format!("s{k}")).find(|n| self.sommet(n).is_none()).unwrap_or_default()
    }

    /// La boîte des sommets (rien : un réseau vide).
    pub fn boite(&self) -> Option<(P3, P3)> {
        let mut it = self.sommets.iter();
        let s = it.next()?;
        let (mut min, mut max) = (s.p, s.p);
        for s in it {
            for k in 0..3 {
                min[k] = min[k].min(s.p[k]);
                max[k] = max[k].max(s.p[k]);
            }
        }
        Some((min, max))
    }

    /// La longueur totale des arêtes, en mm (le long des courbes).
    pub fn longueur(&self) -> f64 {
        (0..self.aretes.len())
            .map(|j| {
                let l = self.courbe(j, 32);
                l.windows(2).map(|w| distance(w[0], w[1])).sum::<f64>()
            })
            .sum()
    }

    /// Le sommet `i` est-il lisse : marqué, et de degré 2 ?
    pub fn est_lisse(&self, i: usize) -> bool {
        self.sommets.get(i).is_some_and(|s| s.lisse) && self.degre(i) == 2
    }

    /// La tangente unitaire au sommet lisse `v`, tournée vers son voisin `o` :
    /// celle de la parabole qui passe par ses deux voisins et lui (Bessel).
    fn tangente(&self, v: usize, o: usize) -> P3 {
        let p = self.sommets[v].p;
        let b = self.sommets[o].p;
        let corde = direction(p, b);
        let Some(prec) = self.voisins(v).into_iter().map(|x| x.1).find(|&w| w != o) else { return corde };
        let a = self.sommets[prec].p;
        let (l1, l2) = (distance(a, p), distance(p, b));
        if l1 < 1e-9 || l2 < 1e-9 {
            return corde;
        }
        let t: P3 = std::array::from_fn(|k| l2 / (l1 + l2) * (p[k] - a[k]) / l1 + l1 / (l1 + l2) * (b[k] - p[k]) / l2);
        let n = distance(t, [0.0; 3]);
        if n < 1e-9 {
            corde
        } else {
            t.map(|x| x / n)
        }
    }

    /// La courbe de l'arête `j`, de son bout a à son bout b : (a, dérivée en a,
    /// b, dérivée en b) de Hermite ; rien si elle est droite (aucun bout lisse).
    fn hermite(&self, j: usize) -> Option<(P3, P3, P3, P3)> {
        let e = self.aretes.get(j)?;
        let (la, lb) = (self.est_lisse(e.a), self.est_lisse(e.b));
        if !la && !lb {
            return None;
        }
        let (a, b) = (self.sommets.get(e.a)?.p, self.sommets.get(e.b)?.p);
        let l = distance(a, b);
        if l < 1e-9 {
            return None;
        }
        let ma = la.then(|| self.tangente(e.a, e.b).map(|x| x * l));
        let mb = lb.then(|| self.tangente(e.b, e.a).map(|x| -x * l));
        // Un bout qui n'est pas lisse : la courbe y arrive sans courbure
        let naturel = |m: P3| -> P3 { std::array::from_fn(|k| (3.0 * (b[k] - a[k]) - m[k]) / 2.0) };
        let (ma, mb) = match (ma, mb) {
            (Some(x), Some(y)) => (x, y),
            (Some(x), None) => (x, naturel(x)),
            (None, Some(y)) => (naturel(y), y),
            (None, None) => return None,
        };
        Some((a, ma, b, mb))
    }

    /// L'arête `j` est-elle courbe ?
    pub fn est_courbe(&self, j: usize) -> bool {
        self.hermite(j).is_some()
    }

    /// Le point de l'arête `j` au paramètre `t` (0 : son bout a, 1 : son bout b).
    pub fn point_arete(&self, j: usize, t: f64) -> Option<P3> {
        let e = self.aretes.get(j)?;
        let (a, b) = (self.sommets.get(e.a)?.p, self.sommets.get(e.b)?.p);
        Some(match self.hermite(j) {
            None => std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t),
            Some((p0, m0, p1, m1)) => {
                let (t2, t3) = (t * t, t * t * t);
                let (h00, h10, h01, h11) = (2.0 * t3 - 3.0 * t2 + 1.0, t3 - 2.0 * t2 + t, 3.0 * t2 - 2.0 * t3, t3 - t2);
                std::array::from_fn(|k| h00 * p0[k] + h10 * m0[k] + h01 * p1[k] + h11 * m1[k])
            }
        })
    }

    /// Les points de l'arête `j`, de a à b : `n` segments si elle est courbe,
    /// ses deux bouts si elle est droite.
    pub fn courbe(&self, j: usize, n: usize) -> Vec<P3> {
        let n = if self.est_courbe(j) { n.max(1) } else { 1 };
        (0..=n).filter_map(|k| self.point_arete(j, k as f64 / n as f64)).collect()
    }

    /// Les segments de l'arête `j` : `seg` par quart de tour de sa courbe
    /// (1 pour une arête droite).
    pub fn segments_arete(&self, j: usize, seg: usize) -> usize {
        if !self.est_courbe(j) {
            return 1;
        }
        let l = self.courbe(j, 32);
        let tour: f64 = l.windows(3).map(|w| angle_entre(direction(w[0], w[1]), direction(w[1], w[2]))).sum();
        ((tour / std::f64::consts::FRAC_PI_2 * seg.max(1) as f64).ceil() as usize).clamp(1, 64)
    }

    /// Le réseau où chaque arête courbe devient une suite d'arêtes droites, sur
    /// sa courbe (`seg` segments par quart de tour) : ce que voit la tubulure.
    /// Plus aucun sommet n'y est lisse, ni cintré là où il l'était.
    pub fn densifier(&self, seg: usize) -> Reseau {
        let mut r = Reseau::vide(&self.id, &self.nom);
        r.sommets = self.sommets.iter().enumerate().map(|(i, s)| Sommet { cintrage: if self.est_lisse(i) { 0.0 } else { s.cintrage }, lisse: false, ..s.clone() }).collect();
        for (j, e) in self.aretes.iter().enumerate() {
            let n = self.segments_arete(j, seg);
            if n <= 1 || e.a >= self.sommets.len() || e.b >= self.sommets.len() {
                r.aretes.push(e.clone());
                continue;
            }
            let pts = self.courbe(j, n);
            let mut prec = e.a;
            for (k, p) in pts[1..n].iter().enumerate() {
                let nom = format!("{}-{}.{}", self.sommets[e.a].nom, self.sommets[e.b].nom, k + 1);
                r.sommets.push(Sommet { nom, p: *p, cintrage: 0.0, lisse: false });
                let i = r.sommets.len() - 1;
                r.aretes.push(Arete { a: prec, b: i, suite: String::new() });
                prec = i;
            }
            r.aretes.push(Arete { a: prec, b: e.b, suite: e.suite.clone() });
        }
        r
    }

    /// Ce qui empêcherait d'en tirer une tubulure, une phrase par défaut.
    pub fn defauts(&self) -> Vec<String> {
        let mut l = Vec::new();
        if self.aretes.is_empty() {
            l.push("aucune arête".to_string());
        }
        for (i, s) in self.sommets.iter().enumerate() {
            if self.sommets[..i].iter().any(|t| t.nom == s.nom) {
                l.push(format!("deux sommets se nomment {}", s.nom));
            }
            if s.nom.is_empty() || s.nom.contains(char::is_whitespace) {
                l.push(format!("le sommet {} a un nom vide ou avec des espaces", i + 1));
            }
            if self.degre(i) == 0 {
                l.push(format!("{} n'est relié à rien", s.nom));
            }
            if s.cintrage < 0.0 {
                l.push(format!("{} : cintrage négatif", s.nom));
            }
        }
        for (j, e) in self.aretes.iter().enumerate() {
            let (Some(a), Some(b)) = (self.sommets.get(e.a), self.sommets.get(e.b)) else {
                l.push(format!("l'arête {} désigne un sommet absent", j + 1));
                continue;
            };
            if e.a == e.b {
                l.push(format!("l'arête {} relie {} à lui-même", j + 1, a.nom));
            } else if distance(a.p, b.p) < 1e-6 {
                l.push(format!("l'arête {}–{} est de longueur nulle", a.nom, b.nom));
            }
            if self.aretes[..j].iter().any(|f| (f.a == e.a && f.b == e.b) || (f.a == e.b && f.b == e.a)) {
                l.push(format!("l'arête {}–{} est en double", a.nom, b.nom));
            }
        }
        for s in &self.sections {
            if !(0.0..=100.0).contains(&s.position) {
                l.push(format!("une section est à {} %, hors de 0 à 100", nb(s.position)));
            }
            if s.echelle <= 0.0 {
                l.push(format!("la section à {} % a une échelle nulle ou négative", nb(s.position)));
            }
        }
        l
    }

    /// Ce qui empêche le balayage : un nœud (le chemin doit être une seule
    /// chaîne), ou des morceaux séparés.
    pub fn defaut_chaine(&self) -> Option<String> {
        if let Some(v) = (0..self.sommets.len()).find(|&v| self.degre(v) > 2) {
            return Some(format!("{} est un nœud (degré {}) : le balayage veut une seule chaîne, sans nœud", self.sommets[v].nom, self.degre(v)));
        }
        if self.sommets.is_empty() {
            return Some("aucun sommet".into());
        }
        // Une chaîne d'un seul morceau : tout sommet est atteint depuis le premier
        let mut vu = vec![false; self.sommets.len()];
        let mut pile = vec![0];
        while let Some(v) = pile.pop() {
            if !std::mem::replace(&mut vu[v], true) {
                pile.extend(self.voisins(v).into_iter().map(|x| x.1));
            }
        }
        (!vu.iter().all(|x| *x)).then(|| "le réseau est en plusieurs morceaux : le balayage veut une seule chaîne".to_string())
    }

    /// Range les sections par place.
    pub fn ranger_sections(&mut self) {
        self.sections.sort_by(|a, b| a.position.total_cmp(&b.position));
    }

    /// Ajoute un sommet ; renvoie son rang.
    pub fn ajouter(&mut self, p: P3) -> usize {
        let nom = self.nom_libre();
        self.sommets.push(Sommet { nom, p: p.map(net), cintrage: 0.0, lisse: false });
        self.sommets.len() - 1
    }

    /// Relie `a` et `b`.
    pub fn relier(&mut self, a: usize, b: usize) -> Result<usize, String> {
        if a == b {
            return Err("un sommet ne se relie pas à lui-même".into());
        }
        if a >= self.sommets.len() || b >= self.sommets.len() {
            return Err("sommet inconnu".into());
        }
        if self.arete_entre(a, b).is_some() {
            return Err(format!("{} et {} sont déjà reliés", self.sommets[a].nom, self.sommets[b].nom));
        }
        self.aretes.push(Arete { a, b, suite: String::new() });
        Ok(self.aretes.len() - 1)
    }

    /// Un nouveau sommet relié à `i`, un pas plus loin dans le prolongement de
    /// sa dernière arête, tangent à sa courbe (selon +X pour un sommet seul) ;
    /// renvoie son rang. Au bout d'un chemin lisse (6.30), `i` devient lisse, et
    /// le nouveau sommet aussi, pour que la courbe continue.
    pub fn prolonger(&mut self, i: usize, pas: f64) -> Result<usize, String> {
        let s = self.sommets.get(i).ok_or("sommet inconnu")?.p;
        let voisins = self.voisins(i);
        let dir = voisins
            .last()
            .map(|&(j, _)| {
                let l = self.courbe(j, 64);
                let n = l.len();
                if self.aretes[j].b == i {
                    direction(l[n - 2], l[n - 1])
                } else {
                    direction(l[1], l[0])
                }
            })
            .filter(|d| d.iter().any(|x| *x != 0.0))
            .unwrap_or([1.0, 0.0, 0.0]);
        let lisse = self.sommets[i].lisse || (voisins.len() == 1 && self.sommets[voisins[0].1].lisse);
        let k = self.ajouter([s[0] + dir[0] * pas, s[1] + dir[1] * pas, s[2] + dir[2] * pas]);
        self.relier(i, k)?;
        if lisse {
            self.sommets[i].lisse = true;
            self.sommets[k].lisse = true;
        }
        Ok(k)
    }

    /// Coupe l'arête `j` en son milieu, sur sa courbe ; renvoie le rang du
    /// sommet ajouté, lisse si l'arête était courbe.
    pub fn couper(&mut self, j: usize) -> Result<usize, String> {
        let e = self.aretes.get(j).cloned().ok_or("arête inconnue")?;
        let m = self.point_arete(j, 0.5).ok_or("arête inconnue")?;
        let courbe = self.est_courbe(j);
        let k = self.ajouter(m);
        self.sommets[k].lisse = courbe;
        self.aretes[j].b = k;
        self.aretes.insert(j + 1, Arete { a: k, b: e.b, suite: e.suite });
        Ok(k)
    }

    pub fn supprimer_arete(&mut self, j: usize) -> Result<(), String> {
        if j >= self.aretes.len() {
            return Err("arête inconnue".into());
        }
        self.aretes.remove(j);
        Ok(())
    }

    /// Supprime le sommet `i` : de degré 2, ses deux voisins se relient (s'ils ne
    /// l'étaient pas déjà) ; sinon ses arêtes partent avec lui.
    pub fn supprimer_sommet(&mut self, i: usize) -> Result<(), String> {
        if i >= self.sommets.len() {
            return Err("sommet inconnu".into());
        }
        let v = self.voisins(i);
        let pont = match v.as_slice() {
            [(j0, a), (_, b)] if a != b && self.arete_entre(*a, *b).is_none() => Some((*j0, *a, *b)),
            _ => None,
        };
        // L'arête qui entre garde sa place et sa suite, et va jusqu'à l'autre voisin
        if let Some((j0, a, b)) = pont {
            self.aretes[j0].a = a;
            self.aretes[j0].b = b;
        }
        let garde = pont.map(|p| p.0);
        let mut j = 0;
        self.aretes.retain(|e| {
            let r = Some(j) == garde || (e.a != i && e.b != i);
            j += 1;
            r
        });
        self.sommets.remove(i);
        for e in &mut self.aretes {
            if e.a > i {
                e.a -= 1;
            }
            if e.b > i {
                e.b -= 1;
            }
        }
        Ok(())
    }

    /// Le calque du plan `plan`.
    pub fn calque(&self, plan: Plan) -> Option<&crate::calque::Calque> {
        self.calques.iter().find(|c| c.0 == plan).map(|c| &c.1)
    }

    /// Pose (ou retire) le calque du plan `plan`.
    pub fn poser_calque(&mut self, plan: Plan, c: Option<crate::calque::Calque>) {
        self.calques.retain(|x| x.0 != plan);
        if let Some(c) = c {
            self.calques.push((plan, c));
            self.calques.sort_by_key(|x| Plan::TOUS.iter().position(|p| *p == x.0));
        }
    }

    /// Les clés du réseau (sans son id) dans une section.
    pub fn ecrire_cles(&self, s: &mut Section) {
        s.mettre("nom", &self.nom);
        for v in &self.sommets {
            let c = if v.cintrage != 0.0 { format!(" cintrage {}", nb(v.cintrage)) } else { String::new() };
            let l = if v.lisse { " lisse oui" } else { "" };
            s.mettre("sommet", format!("{} {} {} {}{c}{l}", v.nom, nb(v.p[0]), nb(v.p[1]), nb(v.p[2])));
        }
        for e in &self.aretes {
            let (Some(a), Some(b)) = (self.sommets.get(e.a), self.sommets.get(e.b)) else { continue };
            let suite = if e.suite.is_empty() { String::new() } else { format!(" {}", e.suite) };
            s.mettre("arete", format!("{} {}{suite}", a.nom, b.nom));
        }
        for x in &self.sections {
            let e = if x.rotation != 0.0 {
                format!(" {} {}", nb(x.echelle), nb(x.rotation))
            } else if x.echelle != 1.0 {
                format!(" {}", nb(x.echelle))
            } else {
                String::new()
            };
            s.mettre("section", format!("{} {}{e}", nb(x.position), x.profil));
        }
    }

    /// Relit un réseau depuis ses clés.
    pub fn de_section(id: &str, s: &Section) -> Result<Reseau, String> {
        let mut r = Reseau::vide(id, s.get("nom").unwrap_or(id));
        let mut aretes: Vec<(String, String, String)> = Vec::new();
        for (k, v) in &s.cles {
            let mots: Vec<&str> = v.split_whitespace().collect();
            match k.as_str() {
                "sommet" => {
                    let [nom, x, y, z, reste @ ..] = mots.as_slice() else { return Err("sommet : un nom et trois nombres attendus".into()) };
                    if r.sommet(nom).is_some() {
                        return Err(format!("deux sommets se nomment {nom}"));
                    }
                    let mut cintrage = 0.0;
                    let mut lisse = false;
                    let mut it = reste.iter();
                    while let Some(cle) = it.next() {
                        let val = it.next().ok_or(format!("sommet {nom} : {cle} sans valeur"))?;
                        match *cle {
                            "cintrage" => cintrage = nombre(val)?,
                            "lisse" => lisse = *val == "oui",
                            _ => {}
                        }
                    }
                    r.sommets.push(Sommet { nom: nom.to_string(), p: [nombre(x)?, nombre(y)?, nombre(z)?], cintrage, lisse });
                }
                "arete" => {
                    let [a, b, reste @ ..] = mots.as_slice() else { return Err("arete : deux noms de sommets attendus".into()) };
                    aretes.push((a.to_string(), b.to_string(), reste.join(" ")));
                }
                "section" => {
                    let (position, profil, echelle, rotation) = match mots.as_slice() {
                        [p, id] => (nombre(p)?, id.to_string(), 1.0, 0.0),
                        [p, id, e] => (nombre(p)?, id.to_string(), nombre(e)?, 0.0),
                        [p, id, e, a, ..] => (nombre(p)?, id.to_string(), nombre(e)?, nombre(a)?),
                        _ => return Err("section : une place en % et un profil attendus".into()),
                    };
                    r.sections.push(SectionBalayage { position, profil, echelle, rotation });
                }
                _ => {}
            }
        }
        for (a, b, suite) in aretes {
            let ia = r.sommet(&a).ok_or(format!("arete : pas de sommet {a}"))?;
            let ib = r.sommet(&b).ok_or(format!("arete : pas de sommet {b}"))?;
            r.aretes.push(Arete { a: ia, b: ib, suite });
        }
        r.ranger_sections();
        Ok(r)
    }
}

pub fn ecrire(r: &Reseau) -> String {
    let mut d = Document::new(EXT);
    d.sections[0].mettre("id", &r.id);
    r.ecrire_cles(&mut d.sections[0]);
    stock::ecrire(&d)
}

/// Le fichier d'un réseau de la bibliothèque : son texte et ses calques.
pub fn ecrire_fichier(r: &Reseau) -> String {
    let mut d = Document::new(EXT);
    d.sections[0].mettre("id", &r.id);
    r.ecrire_cles(&mut d.sections[0]);
    for (p, c) in &r.calques {
        d.sections[0].mettre("calque", format!("{} {}", p.code(), c.ligne()));
    }
    stock::ecrire(&d)
}

pub fn lire(texte: &str) -> Result<Reseau, String> {
    let d = stock::lire(texte)?;
    d.verifier(EXT)?;
    let id = d.tete().get("id").filter(|x| !x.is_empty()).ok_or("réseau sans id")?;
    let mut r = Reseau::de_section(id, d.tete())?;
    // Un calque illisible est oublié, le réseau reste
    for (k, v) in &d.tete().cles {
        if k == "calque" {
            if let Some((p, reste)) = v.trim().split_once(' ') {
                if let (Some(p), Ok(c)) = (Plan::de_code(p), crate::calque::Calque::de_ligne(reste)) {
                    r.poser_calque(p, Some(c));
                }
            }
        }
    }
    Ok(r)
}

/// Un réseau fait d'un chemin de sommets (x y z, cintrage), reliés dans l'ordre.
fn chemin(id: &str, nom: &str, points: &[(P3, f64)]) -> Reseau {
    let mut r = Reseau::vide(id, nom);
    for (k, (p, c)) in points.iter().enumerate() {
        let i = r.ajouter(*p);
        r.sommets[i].cintrage = *c;
        if k > 0 {
            let _ = r.relier(i - 1, i);
        }
    }
    r
}

/// Les réseaux de départ, écrits quand le dossier n'existe pas encore.
pub fn de_depart() -> Vec<Reseau> {
    let coude = chemin("rs-coude", "coude", &[([0.0, 0.0, 0.0], 0.0), ([40.0, 0.0, 0.0], 15.0), ([40.0, 40.0, 0.0], 0.0)]);
    let mut collecteur = chemin("rs-collecteur", "collecteur 2 en 1", &[([-20.0, 0.0, 0.0], 0.0), ([0.0, 40.0, 0.0], 0.0), ([0.0, 80.0, 10.0], 0.0)]);
    let k = collecteur.ajouter([20.0, 0.0, 0.0]);
    let _ = collecteur.relier(k, 1);
    vec![coude, collecteur]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        for r in de_depart() {
            assert_eq!(lire(&ecrire(&r)).unwrap(), r);
            assert!(r.defauts().is_empty(), "{} : {:?}", r.nom, r.defauts());
        }
    }

    #[test]
    fn suppression_d_un_sommet_de_degre_2() {
        let mut r = de_depart().remove(0);
        r.supprimer_sommet(1).unwrap();
        assert_eq!(r.sommets.len(), 2);
        assert_eq!(r.aretes.len(), 1);
        assert_eq!((r.aretes[0].a, r.aretes[0].b), (0, 1));
    }

    #[test]
    fn prolonger_et_couper() {
        let mut r = de_depart().remove(0);
        let k = r.prolonger(2, 10.0).unwrap();
        assert_eq!(r.sommets[k].p, [40.0, 50.0, 0.0]);
        let m = r.couper(0).unwrap();
        assert_eq!(r.sommets[m].p, [20.0, 0.0, 0.0]);
        assert_eq!(r.degre(m), 2);
    }

    #[test]
    fn courbe_lisse() {
        // s1 (0,0) – s2 (40,0) lisse – s3 (40,40) : une courbe qui passe par s2
        let mut r = de_depart().remove(0);
        r.sommets[1].lisse = true;
        assert!(r.est_courbe(0) && r.est_courbe(1));
        assert_eq!(r.point_arete(0, 1.0).unwrap(), [40.0, 0.0, 0.0]);
        let d = r.densifier(8);
        assert!(d.sommets.len() > 3 && d.aretes.len() == d.sommets.len() - 1);
        assert!(d.sommets.iter().all(|s| !s.lisse && s.cintrage == 0.0));
        assert_eq!(lire(&ecrire(&r)).unwrap(), r);
        // Un bout libre marqué lisse n'y change rien
        let mut q = de_depart().remove(0);
        q.sommets[0].lisse = true;
        assert!(!q.est_courbe(0));
    }

    #[test]
    fn sections() {
        let mut r = de_depart().remove(0);
        r.sections.push(SectionBalayage { position: 60.0, profil: "pf-ellipse".into(), echelle: 1.0, rotation: 30.0 });
        r.sections.push(SectionBalayage { position: 35.0, profil: "pf-cercle".into(), echelle: 2.1, rotation: 0.0 });
        r.ranger_sections();
        let l = lire(&ecrire(&r)).unwrap();
        assert_eq!(l, r);
        assert_eq!(l.sections[0].echelle, 2.1);
        assert!(r.defaut_chaine().is_none());
        assert!(de_depart()[1].defaut_chaine().is_some());
    }
}
