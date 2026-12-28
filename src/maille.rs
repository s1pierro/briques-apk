//! Les maillages de la bibliothèque (`Briques/maillages`, 5.10) : des triangles
//! tels qu'ils viennent d'un fichier OBJ, ouverts ou abîmés, qu'on examine et
//! nettoie dans le mode Maillage avant d'en faire une brique. Cotes en mm, Y
//! vertical, comme les profils et les réseaux.
//!
//! ```text
//! format = briques-maillage 1
//! id = ma-xxxx
//! nom = selle booster
//! fichier = selle booster.obj
//! v = -138.898 802.53 45.709
//! f = 1 2 3
//! symetrie = z 69.6
//! ```
//!
//! Les sommets sont gardés tels quels (rien n'est soudé à l'import) : le bilan
//! dit ce qui ne va pas, et chaque nettoyage est un geste de l'utilisateur.

use crate::stock::{self, Document};
use std::collections::{HashMap, HashSet};

pub const EXT: &str = "maillage";

pub type P3 = [f64; 3];

/// Le déplacement (mm) qui amène un maillage à l'origine voulue d'une brique
/// (5.50) : `Centre`, le centre de sa boîte ; `Base`, centré en X et Z, le plus
/// bas en Y à 0. Un plan de symétrie passe par l'origine : sur son axe, sa
/// position l'emporte. `TelleQuelle` : rien.
pub fn decalage(boite: Option<(P3, P3)>, symetrie: Option<Symetrie>, o: crate::import::Origine) -> P3 {
    use crate::import::Origine;
    let Some((lo, hi)) = boite else { return [0.0; 3] };
    if o == Origine::TelleQuelle {
        return [0.0; 3];
    }
    let mut p: P3 = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
    if o == Origine::Base {
        p[1] = lo[1];
    }
    if let Some(s) = symetrie {
        p[s.axe] = s.position;
    }
    p.map(|x| if x == 0.0 { 0.0 } else { -x })
}

/// Les unités proposées à l'import d'un OBJ : leur nom et leur valeur en mm.
/// Les tolérances de simplification proposées (mm, 5.80).
pub const TOLERANCES: [f64; 4] = [0.2, 0.5, 1.0, 2.0];

pub const UNITES: [(&str, f64); 4] = [("mm", 1.0), ("cm", 10.0), ("m", 1000.0), ("unités Briques", 100.0)];

/// La part du plus gros morceau sous laquelle un morceau est un îlot.
pub const PART_ILOT: f64 = 0.02;
/// Les trous que « Tout nettoyer » bouche : jusqu'à ce nombre d'arêtes.
pub const PETIT_TROU: usize = 8;
/// L'écart (degrés) à un bord droit au-delà duquel un sommet du bord compte
/// dans un zigzag, quand un voisin du bord tourne fort dans l'autre sens (5.20).
pub const VIRAGE_ZIGZAG: f64 = 25.0;
/// L'ouverture (degrés) sous laquelle une encoche du bord se comble (5.20).
pub const ENCOCHE: f64 = 60.0;
/// Le pas du lissage du bord : la part du chemin vers le milieu des voisins.
pub const PAS_LISSAGE: f64 = 0.5;

/// Un plan de symétrie parallèle à un plan d'axes (5.20) : l'axe qu'il coupe
/// (0 x, 1 y, 2 z) et sa position sur cet axe (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Symetrie {
    pub axe: usize,
    pub position: f64,
}

pub const AXES: [&str; 3] = ["x", "y", "z"];

#[derive(Clone, Debug, PartialEq)]
pub struct Maille {
    pub id: String,
    pub nom: String,
    /// Le fichier OBJ d'où il vient.
    pub source: String,
    pub sommets: Vec<P3>,
    pub triangles: Vec<[u32; 3]>,
    /// Le plan de symétrie choisi (5.20), gardé dans le fichier.
    pub symetrie: Option<Symetrie>,
}

/// Ce que l'examen du bord a trouvé (5.20) : les dents (triangles à deux
/// arêtes de bord ou plus), les sommets en zigzag, les encoches à combler
/// (le sommet du fond et ses deux voisins du bord).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bord {
    pub dents: Vec<usize>,
    pub zigzags: Vec<u32>,
    pub encoches: Vec<(u32, u32, u32)>,
}

/// Ce que l'examen d'un maillage a trouvé.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bilan {
    pub sommets: usize,
    pub triangles: usize,
    /// Les sommets qu'aucun triangle n'emploie.
    pub inutilises: usize,
    /// Les sommets employés à la place d'un autre (à souder).
    pub confondus: usize,
    /// Les triangles sans aire ou à sommet répété.
    pub degeneres: usize,
    /// Les triangles en double (mêmes trois sommets).
    pub doublons: usize,
    /// Les arêtes bordées par une seule face, et les trous qu'elles bordent.
    pub bords: usize,
    pub trous: usize,
    /// Les arêtes bordées par trois faces ou plus.
    pub replis: usize,
    /// Les arêtes que leurs deux faces parcourent dans le même sens.
    pub retournees: usize,
    /// Les morceaux (triangles reliés par leurs sommets).
    pub composantes: usize,
    /// Le bord (5.20) : dents, sommets en zigzag, encoches.
    pub dents: usize,
    pub zigzags: usize,
    pub encoches: usize,
    /// Le volume (mm³) : il n'a de sens que fermé.
    pub volume: f64,
    pub boite: Option<(P3, P3)>,
}

impl Bilan {
    /// Un volume fermé, sans défaut : il peut devenir une brique.
    pub fn ferme(&self) -> bool {
        self.triangles > 0 && self.bords == 0 && self.replis == 0 && self.retournees == 0 && self.degeneres == 0 && self.doublons == 0
    }

    /// Les défauts, en clair (vide : aucun).
    pub fn defauts(&self) -> Vec<String> {
        let mut d = Vec::new();
        let mut dire = |n: usize, un: &str, plusieurs: &str| {
            if n > 0 {
                d.push(format!("{n} {}", if n > 1 { plusieurs } else { un }));
            }
        };
        dire(self.bords, "arête de bord", "arêtes de bord");
        dire(self.trous, "trou", "trous");
        dire(self.replis, "arête à 3 faces ou plus", "arêtes à 3 faces ou plus");
        dire(self.retournees, "arête entre faces retournées", "arêtes entre faces retournées");
        dire(self.degeneres, "triangle dégénéré", "triangles dégénérés");
        dire(self.doublons, "triangle en double", "triangles en double");
        dire(self.confondus, "sommet à souder", "sommets à souder");
        dire(self.inutilises, "sommet inutilisé", "sommets inutilisés");
        d
    }

    /// Les défauts du bord, en clair (vide : aucun).
    pub fn defauts_bord(&self) -> Vec<String> {
        let mut d = Vec::new();
        let mut dire = |n: usize, un: &str, plusieurs: &str| {
            if n > 0 {
                d.push(format!("{n} {}", if n > 1 { plusieurs } else { un }));
            }
        };
        dire(self.dents, "dent", "dents");
        dire(self.zigzags, "sommet en zigzag", "sommets en zigzag");
        dire(self.encoches, "encoche", "encoches");
        d
    }
}

fn moins(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn vectoriel(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn scalaire(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norme(a: P3) -> f64 {
    scalaire(a, a).sqrt()
}

/// L'angle entre deux vecteurs, en degrés.
fn angle(a: P3, b: P3) -> f64 {
    norme(vectoriel(a, b)).atan2(scalaire(a, b)).to_degrees()
}

/// Le double de l'aire signée du triangle a b c dans le plan (positif : sens direct).
fn orient(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

/// Les segments a–b et c–d se coupent-ils (hors bouts) ?
fn se_coupent(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    orient(a, b, c) * orient(a, b, d) < 0.0 && orient(c, d, a) * orient(c, d, b) < 0.0
}

/// Le plus petit angle (radians) d'un triangle du plan.
fn angle_min2(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    [(a, b, c), (b, c, a), (c, a, b)]
        .iter()
        .map(|(x, y, z)| {
            let (p, q) = ([y[0] - x[0], y[1] - x[1]], [z[0] - x[0], z[1] - x[1]]);
            (p[0] * q[1] - p[1] * q[0]).abs().atan2(p[0] * q[0] + p[1] * q[1])
        })
        .fold(f64::INFINITY, f64::min)
}

/// d est-il dans le cercle de a b c (en sens direct) ?
fn dans_cercle(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    let m = [a, b, c].map(|p| [p[0] - d[0], p[1] - d[1], (p[0] - d[0]).powi(2) + (p[1] - d[1]).powi(2)]);
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// Retourne les arêtes intérieures tant qu'elles enfreignent le critère de
/// Delaunay (le bord, qui n'a qu'un triangle, ne bouge pas).
fn retourner_delaunay(pts: &[[f64; 2]], tris: &mut [[usize; 3]], eps: f64, h: f64) {
    for _ in 0..100 {
        let mut aretes: HashMap<(usize, usize), usize> = HashMap::with_capacity(tris.len() * 3);
        for (j, t) in tris.iter().enumerate() {
            for k in 0..3 {
                aretes.insert((t[k], t[(k + 1) % 3]), j);
            }
        }
        let mut touches: HashSet<usize> = HashSet::new();
        let mut cles: Vec<(usize, usize)> = aretes.keys().copied().collect();
        cles.sort();
        let mut n = 0;
        for (a, b) in cles {
            let (Some(&j), Some(&j2)) = (aretes.get(&(a, b)), aretes.get(&(b, a))) else { continue };
            if touches.contains(&j) || touches.contains(&j2) {
                continue;
            }
            let c = tris[j].into_iter().find(|x| *x != a && *x != b).unwrap_or(a);
            let d = tris[j2].into_iter().find(|x| *x != a && *x != b).unwrap_or(a);
            if dans_cercle(pts[a], pts[b], pts[c], pts[d]) > eps * h * h {
                let (t1, t2) = ([a, d, c], [d, b, c]);
                if orient(pts[t1[0]], pts[t1[1]], pts[t1[2]]) > eps && orient(pts[t2[0]], pts[t2[1]], pts[t2[2]]) > eps {
                    tris[j] = t1;
                    tris[j2] = t2;
                    touches.extend([j, j2]);
                    n += 1;
                }
            }
        }
        if n == 0 {
            break;
        }
    }
}

/// La normale (non unitaire) du triangle `t` parmi les sommets `ps`.
fn normale_de(ps: &[P3], t: [u32; 3]) -> P3 {
    let [a, b, c] = t.map(|i| ps[i as usize]);
    vectoriel(moins(b, a), moins(c, a))
}

/// La place du sommet `i`, ou `np` si c'est le sommet `v` qu'on essaie de déplacer.
fn pos(ps: &[P3], np: P3, v: u32, i: u32) -> P3 {
    if i == v { np } else { ps[i as usize] }
}

/// Une grille de points, pour trouver vite le plus proche d'un point.
struct Grille {
    pas: f64,
    cases: HashMap<[i64; 3], Vec<P3>>,
}

impl Grille {
    fn new(pts: &[P3], pas: f64) -> Grille {
        let pas = pas.max(1e-9);
        let mut cases: HashMap<[i64; 3], Vec<P3>> = HashMap::new();
        for p in pts {
            cases.entry(p.map(|x| (x / pas).floor() as i64)).or_default().push(*p);
        }
        Grille { pas, cases }
    }

    /// La distance au point le plus proche, bornée au pas de la grille.
    fn plus_proche(&self, q: P3) -> f64 {
        let k = q.map(|x| (x / self.pas).floor() as i64);
        let mut d = self.pas;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(l) = self.cases.get(&[k[0] + dx, k[1] + dy, k[2] + dz]) {
                        for p in l {
                            d = d.min(norme(moins(*p, q)));
                        }
                    }
                }
            }
        }
        d
    }
}

fn unitaire(a: P3) -> P3 {
    let n = norme(a);
    if n > 0.0 { a.map(|x| x / n) } else { [0.0; 3] }
}

/// Le nombre au millionième de mm, au plus court (5.10.1 : sans le bruit
/// d'une conversion d'unité, comme -134.59799999999998).
fn nombre(x: f64) -> String {
    let x = (x * 1e6).round() / 1e6;
    if x == 0.0 { "0".into() } else { format!("{x}") }
}

/// L'arête non orientée de `a` à `b`.
fn cle(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// Les trois côtés d'un triangle, dans son sens.
fn cotes(t: [u32; 3]) -> [(u32, u32); 3] {
    [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]
}

/// Le triangle parcourt-il l'arête `k` de son petit numéro vers son grand ?
fn montant(t: [u32; 3], k: (u32, u32)) -> bool {
    cotes(t).iter().any(|&(a, b)| (a, b) == k)
}

/// Un ensemble disjoint, pour les morceaux et les trous.
struct Ensembles(Vec<u32>);

impl Ensembles {
    fn new(n: usize) -> Ensembles {
        Ensembles((0..n as u32).collect())
    }

    fn racine(&mut self, mut i: u32) -> u32 {
        while self.0[i as usize] != i {
            let p = self.0[self.0[i as usize] as usize];
            self.0[i as usize] = p;
            i = p;
        }
        i
    }

    fn unir(&mut self, a: u32, b: u32) {
        let (a, b) = (self.racine(a), self.racine(b));
        if a != b {
            self.0[a as usize] = b;
        }
    }
}

fn s(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

impl Maille {
    /// La boîte des sommets employés.
    pub fn boite(&self) -> Option<(P3, P3)> {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for t in &self.triangles {
            for &i in t {
                let p = self.sommets[i as usize];
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        (lo[0] <= hi[0]).then_some((lo, hi))
    }

    /// La diagonale de la boîte (1 si vide).
    pub fn diagonale(&self) -> f64 {
        self.boite().map_or(1.0, |(lo, hi)| norme(moins(hi, lo))).max(1e-9)
    }

    fn normale(&self, t: [u32; 3]) -> P3 {
        let [a, b, c] = t.map(|i| self.sommets[i as usize]);
        vectoriel(moins(b, a), moins(c, a))
    }

    fn degenere(&self, t: [u32; 3], diag: f64) -> bool {
        t[0] == t[1] || t[1] == t[2] || t[0] == t[2] || norme(self.normale(t)) <= diag * diag * 1e-12
    }

    /// Chaque arête non orientée et les triangles qui la bordent.
    fn aretes(&self) -> HashMap<(u32, u32), Vec<usize>> {
        let mut m: HashMap<(u32, u32), Vec<usize>> = HashMap::with_capacity(self.triangles.len() * 2);
        for (j, t) in self.triangles.iter().enumerate() {
            for (a, b) in cotes(*t) {
                if a != b {
                    m.entry(cle(a, b)).or_default().push(j);
                }
            }
        }
        m
    }

    /// Les arêtes à montrer : celles de bord, et celles de 3 faces ou plus.
    pub fn aretes_defauts(&self) -> (Vec<(u32, u32)>, Vec<(u32, u32)>) {
        let mut bords = Vec::new();
        let mut replis = Vec::new();
        for (k, l) in self.aretes() {
            match l.len() {
                1 => bords.push(k),
                2 => {}
                _ => replis.push(k),
            }
        }
        bords.sort();
        replis.sort();
        (bords, replis)
    }

    pub fn bilan(&self) -> Bilan {
        let diag = self.diagonale();
        let mut b = Bilan { sommets: self.sommets.len(), triangles: self.triangles.len(), boite: self.boite(), ..Bilan::default() };
        let mut emploi = vec![false; self.sommets.len()];
        for t in &self.triangles {
            for &i in t {
                emploi[i as usize] = true;
            }
        }
        b.inutilises = emploi.iter().filter(|x| !**x).count();
        let pas = diag * 1e-6;
        let mut places: HashSet<[i64; 3]> = HashSet::new();
        for (i, p) in self.sommets.iter().enumerate() {
            if emploi[i] && !places.insert(p.map(|x| (x / pas).round() as i64)) {
                b.confondus += 1;
            }
        }
        let mut vus: HashSet<[u32; 3]> = HashSet::new();
        for t in &self.triangles {
            if self.degenere(*t, diag) {
                b.degeneres += 1;
            }
            let mut k = *t;
            k.sort();
            if !vus.insert(k) {
                b.doublons += 1;
            }
        }
        let mut trous = Ensembles::new(self.sommets.len());
        let mut aux_bords: HashSet<u32> = HashSet::new();
        for (k, l) in self.aretes() {
            match l.len() {
                1 => {
                    b.bords += 1;
                    trous.unir(k.0, k.1);
                    aux_bords.insert(k.0);
                }
                2 => {
                    let (s, t) = (self.triangles[l[0]], self.triangles[l[1]]);
                    if montant(s, k) == montant(t, k) {
                        b.retournees += 1;
                    }
                }
                _ => b.replis += 1,
            }
        }
        b.trous = aux_bords.iter().map(|&i| trous.racine(i)).collect::<HashSet<_>>().len();
        let mut morceaux = Ensembles::new(self.sommets.len());
        for t in &self.triangles {
            morceaux.unir(t[0], t[1]);
            morceaux.unir(t[1], t[2]);
        }
        b.composantes = (0..self.sommets.len() as u32).filter(|i| emploi[*i as usize]).map(|i| morceaux.racine(i)).collect::<HashSet<_>>().len();
        b.volume = self.volume();
        let bord = self.examen_bord();
        (b.dents, b.zigzags, b.encoches) = (bord.dents.len(), bord.zigzags.len(), bord.encoches.len());
        b
    }

    /// Pour chaque sommet du bord qui en a exactement deux, ses deux voisins
    /// du bord.
    fn voisins_bord(&self, aretes: &HashMap<(u32, u32), Vec<usize>>) -> HashMap<u32, [u32; 2]> {
        let mut v: HashMap<u32, Vec<u32>> = HashMap::new();
        for (k, l) in aretes {
            if l.len() == 1 {
                v.entry(k.0).or_default().push(k.1);
                v.entry(k.1).or_default().push(k.0);
            }
        }
        v.into_iter().filter(|(_, l)| l.len() == 2).map(|(i, l)| (i, [l[0], l[1]])).collect()
    }

    /// L'angle de surface en chaque sommet (degrés) : la somme des angles des
    /// triangles qui s'y rejoignent ; 180 sur un bord droit et plat.
    fn angles_sommets(&self) -> Vec<f64> {
        let mut a = vec![0.0; self.sommets.len()];
        for t in &self.triangles {
            for c in 0..3 {
                let (i, j, k) = (t[c], t[(c + 1) % 3], t[(c + 2) % 3]);
                let (p, q, r) = (self.sommets[i as usize], self.sommets[j as usize], self.sommets[k as usize]);
                a[i as usize] += angle(moins(q, p), moins(r, p));
            }
        }
        a
    }

    /// L'examen du bord (5.20).
    pub fn examen_bord(&self) -> Bord {
        let aretes = self.aretes();
        let au_bord = |a: u32, b: u32| aretes.get(&cle(a, b)).is_some_and(|l| l.len() == 1);
        let mut b = Bord::default();
        for (j, t) in self.triangles.iter().enumerate() {
            if cotes(*t).iter().filter(|(x, y)| x != y && au_bord(*x, *y)).count() >= 2 {
                b.dents.push(j);
            }
        }
        let voisins = self.voisins_bord(&aretes);
        if voisins.is_empty() {
            return b;
        }
        let angles = self.angles_sommets();
        let ecart = |i: u32| angles[i as usize] - 180.0;
        for (&v, &[a, c]) in &voisins {
            let e = ecart(v);
            if e.abs() > VIRAGE_ZIGZAG && [a, c].iter().any(|w| voisins.contains_key(w) && ecart(*w).abs() > VIRAGE_ZIGZAG && ecart(*w).signum() != e.signum()) {
                b.zigzags.push(v);
            }
            let (p, q, r) = (self.sommets[v as usize], self.sommets[a as usize], self.sommets[c as usize]);
            if e > 0.0 && angle(moins(q, p), moins(r, p)) < ENCOCHE && !aretes.contains_key(&cle(a, c)) {
                b.encoches.push((v, a, c));
            }
        }
        b.zigzags.sort();
        b.encoches.sort();
        b
    }

    /// Retire les dents : les triangles à deux arêtes de bord ou plus, qui
    /// dépassent du bord ; rend leur nombre. Une passe : une dent peut en
    /// découvrir une autre.
    pub fn araser_dents(&mut self) -> usize {
        let dents: HashSet<usize> = self.examen_bord().dents.into_iter().collect();
        if dents.is_empty() {
            return 0;
        }
        let mut j = 0;
        self.triangles.retain(|_| {
            j += 1;
            !dents.contains(&(j - 1))
        });
        self.compacter();
        dents.len()
    }

    /// Comble les encoches du bord plus fermées que `ouverture` (degrés) d'un
    /// triangle, orienté comme ses voisins ; rend leur nombre.
    pub fn combler_encoches(&mut self, ouverture: f64) -> usize {
        let aretes = self.aretes();
        let voisins = self.voisins_bord(&aretes);
        let angles = self.angles_sommets();
        let mut pris: HashSet<u32> = HashSet::new();
        let mut ajouts = Vec::new();
        let mut liste: Vec<(&u32, &[u32; 2])> = voisins.iter().collect();
        liste.sort();
        for (&v, &[a, c]) in liste {
            let (p, q, r) = (self.sommets[v as usize], self.sommets[a as usize], self.sommets[c as usize]);
            if angles[v as usize] <= 180.0 || angle(moins(q, p), moins(r, p)) >= ouverture || aretes.contains_key(&cle(a, c)) || [v, a, c].iter().any(|x| pris.contains(x)) {
                continue;
            }
            // Le triangle de bord sur l'arête a–v la parcourt dans un sens : le
            // nouveau la parcourt dans l'autre
            let Some(&t) = aretes.get(&cle(a, v)).and_then(|l| l.first()) else { continue };
            let a_vers_v = cotes(self.triangles[t]).contains(&(a, v));
            ajouts.push(if a_vers_v { [v, a, c] } else { [a, v, c] });
            pris.extend([v, a, c]);
        }
        let n = ajouts.len();
        self.triangles.extend(ajouts);
        n
    }

    /// Lisse le bord : chaque sommet du bord (qui a deux voisins du bord)
    /// avance de `pas` vers le milieu de ses voisins, dans le plan tangent à la
    /// surface ; un pas qui retournerait ou écraserait un triangle est réduit,
    /// sinon abandonné. Rend le nombre de sommets déplacés à la dernière passe.
    pub fn lisser_bord(&mut self, pas: f64, passes: usize) -> usize {
        let mut autour: Vec<Vec<usize>> = vec![Vec::new(); self.sommets.len()];
        for (j, t) in self.triangles.iter().enumerate() {
            for &i in t {
                autour[i as usize].push(j);
            }
        }
        let tol = self.diagonale() * 1e-9;
        let mut bouges = 0;
        for _ in 0..passes.max(1) {
            let voisins = self.voisins_bord(&self.aretes());
            let avant = self.sommets.clone();
            bouges = 0;
            let mut liste: Vec<(&u32, &[u32; 2])> = voisins.iter().collect();
            liste.sort();
            for (&v, &[a, c]) in liste {
                let p = avant[v as usize];
                let (q, r) = (avant[a as usize], avant[c as usize]);
                // La normale du sommet : celles de ses triangles, mises dans un même sens
                let mut n = [0.0; 3];
                for &j in &autour[v as usize] {
                    let m = normale_de(&avant, self.triangles[j]);
                    let s = if scalaire(m, n) < 0.0 { -1.0 } else { 1.0 };
                    n = std::array::from_fn(|k| n[k] + s * m[k]);
                }
                let n = unitaire(n);
                let mut d: P3 = std::array::from_fn(|k| pas * ((q[k] + r[k]) / 2.0 - p[k]));
                let dn = scalaire(d, n);
                d = std::array::from_fn(|k| d[k] - dn * n[k]);
                for _ in 0..4 {
                    if norme(d) <= tol {
                        break;
                    }
                    let np: P3 = std::array::from_fn(|k| p[k] + d[k]);
                    let sain = autour[v as usize].iter().all(|&j| {
                        let t = self.triangles[j];
                        let ancien = normale_de(&avant, t);
                        let nouveau = vectoriel(moins(pos(&avant, np, v, t[1]), pos(&avant, np, v, t[0])), moins(pos(&avant, np, v, t[2]), pos(&avant, np, v, t[0])));
                        scalaire(ancien, nouveau) > 0.0 && norme(nouveau) > 0.1 * norme(ancien)
                    });
                    if sain {
                        self.sommets[v as usize] = np;
                        bouges += 1;
                        break;
                    }
                    d = d.map(|x| x / 2.0);
                }
            }
            if bouges == 0 {
                break;
            }
        }
        bouges
    }

    /// L'écart de symétrie par rapport au plan `s` : pour un échantillon des
    /// sommets, la distance de leur reflet au sommet le plus proche (bornée à
    /// `borne` mm) ; rend la liste triée.
    fn ecarts_symetrie(&self, s: Symetrie, grille: &Grille, echantillon: &[P3]) -> Vec<f64> {
        let mut e: Vec<f64> = echantillon
            .iter()
            .map(|p| {
                let mut q = *p;
                q[s.axe] = 2.0 * s.position - p[s.axe];
                grille.plus_proche(q)
            })
            .collect();
        e.sort_by(f64::total_cmp);
        e
    }

    fn echantillon(&self, n: usize) -> Vec<P3> {
        let mut emploi = vec![false; self.sommets.len()];
        for t in &self.triangles {
            for &i in t {
                emploi[i as usize] = true;
            }
        }
        let pris: Vec<P3> = self.sommets.iter().zip(&emploi).filter(|(_, e)| **e).map(|(p, _)| *p).collect();
        let pas = (pris.len() / n.max(1)).max(1);
        pris.into_iter().step_by(pas).collect()
    }

    /// Ferme la plus grande ouverture (5.30). Son bord, projeté dans son plan
    /// moyen, ne doit pas se croiser : il est découpé en triangles par oreilles
    /// (la meilleure d'abord), retournés au critère de Delaunay, affinés par
    /// leur centre jusqu'à une aire de h² (h : l'arête médiane du bord), puis
    /// les sommets intérieurs sont tendus en membrane, le bord fixe. Rend le
    /// nombre d'arêtes du bord, de triangles et de sommets ajoutés.
    pub fn fermer_ouverture(&mut self) -> Result<(usize, usize, usize), String> {
        self.reorienter();
        let b = self.boucles().into_iter().max_by_key(|b| b.len()).ok_or("aucune ouverture : les bords ne forment pas de boucle")?;
        let n = b.len();
        if n < 3 {
            return Err("ouverture trop petite".into());
        }
        if b.iter().collect::<HashSet<_>>().len() != n {
            return Err("l'ouverture passe deux fois par un même sommet".into());
        }
        let p: Vec<P3> = b.iter().map(|&i| self.sommets[i as usize]).collect();
        let c: P3 = std::array::from_fn(|k| p.iter().map(|x| x[k]).sum::<f64>() / n as f64);
        // La normale de Newell : le bord dans l'ordre du bouchon tourne autour
        let mut nn = [0.0; 3];
        for k in 0..n {
            let (a, q) = (p[k], p[(k + 1) % n]);
            nn[0] += (a[1] - q[1]) * (a[2] + q[2]);
            nn[1] += (a[2] - q[2]) * (a[0] + q[0]);
            nn[2] += (a[0] - q[0]) * (a[1] + q[1]);
        }
        let nz = unitaire(nn);
        if norme(nz) == 0.0 {
            return Err("ouverture sans plan moyen".into());
        }
        let autre = if nz[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = unitaire(vectoriel(autre, nz));
        let v = vectoriel(nz, u);
        let mut pts: Vec<[f64; 2]> = p.iter().map(|x| [scalaire(moins(*x, c), u), scalaire(moins(*x, c), v)]).collect();
        for i in 0..n {
            for j in i + 2..n {
                if i == 0 && j == n - 1 {
                    continue;
                }
                if se_coupent(pts[i], pts[(i + 1) % n], pts[j], pts[(j + 1) % n]) {
                    return Err("vue dans son plan moyen, l'ouverture se croise elle-même : elle ne peut pas encore se fermer".into());
                }
            }
        }
        let mut l: Vec<f64> = (0..n).map(|k| dist2(pts[k], pts[(k + 1) % n])).collect();
        l.sort_by(f64::total_cmp);
        let h = l[n / 2].max(1e-9);
        let eps = h * h * 1e-9;
        // Les oreilles, la mieux formée d'abord
        let mut reste: Vec<usize> = (0..n).collect();
        let mut tris: Vec<[usize; 3]> = Vec::with_capacity(n * 4);
        while reste.len() > 3 {
            let m = reste.len();
            let mut meilleure: Option<(f64, usize)> = None;
            for k in 0..m {
                let (a, s, z) = (reste[(k + m - 1) % m], reste[k], reste[(k + 1) % m]);
                if orient(pts[a], pts[s], pts[z]) <= eps {
                    continue;
                }
                let dedans = |x: usize| x != a && x != s && x != z && orient(pts[a], pts[s], pts[x]) >= -eps && orient(pts[s], pts[z], pts[x]) >= -eps && orient(pts[z], pts[a], pts[x]) >= -eps;
                if reste.iter().any(|x| dedans(*x)) {
                    continue;
                }
                let q = angle_min2(pts[a], pts[s], pts[z]);
                if meilleure.is_none_or(|x| q > x.0) {
                    meilleure = Some((q, k));
                }
            }
            let (_, k) = meilleure.ok_or("l'ouverture ne se découpe pas en triangles")?;
            let m = reste.len();
            tris.push([reste[(k + m - 1) % m], reste[k], reste[(k + 1) % m]]);
            reste.remove(k);
        }
        tris.push([reste[0], reste[1], reste[2]]);
        retourner_delaunay(&pts, &mut tris, eps, h);
        // L'affinage : chaque triangle trop grand est partagé par son centre
        for _ in 0..40 {
            let gros: Vec<usize> = (0..tris.len()).filter(|&j| orient(pts[tris[j][0]], pts[tris[j][1]], pts[tris[j][2]]) / 2.0 > h * h).collect();
            if gros.is_empty() || pts.len() > 40 * n {
                break;
            }
            for j in gros {
                let t = tris[j];
                pts.push(std::array::from_fn(|k| (pts[t[0]][k] + pts[t[1]][k] + pts[t[2]][k]) / 3.0));
                let i = pts.len() - 1;
                tris[j] = [t[0], t[1], i];
                tris.push([t[1], t[2], i]);
                tris.push([t[2], t[0], i]);
            }
            retourner_delaunay(&pts, &mut tris, eps, h);
        }
        // Le relèvement en 3D, puis la membrane (chaque sommet intérieur au
        // milieu de ses voisins), le bord fixe
        let mut q3: Vec<P3> = p.clone();
        q3.extend(pts[n..].iter().map(|x| std::array::from_fn(|k| c[k] + x[0] * u[k] + x[1] * v[k])));
        let mut voisins: Vec<HashSet<usize>> = vec![HashSet::new(); pts.len()];
        for t in &tris {
            for k in 0..3 {
                voisins[t[k]].insert(t[(k + 1) % 3]);
                voisins[t[k]].insert(t[(k + 2) % 3]);
            }
        }
        for _ in 0..80 {
            let avant = q3.clone();
            for i in n..q3.len() {
                let w = voisins[i].len().max(1) as f64;
                q3[i] = std::array::from_fn(|k| voisins[i].iter().map(|&j| avant[j][k]).sum::<f64>() / w);
            }
        }
        let base = self.sommets.len();
        self.sommets.extend_from_slice(&q3[n..]);
        let global = |x: usize| if x < n { b[x] } else { (base + x - n) as u32 };
        let ajoutes = tris.len();
        self.triangles.extend(tris.iter().map(|t| t.map(global)));
        self.reorienter();
        Ok((n, ajoutes, pts.len() - n))
    }

    /// Les écarts de symétrie (médian, 95 %, en mm) par rapport au plan `s`.
    pub fn ecart_symetrie(&self, s: Symetrie) -> (f64, f64) {
        let pts = self.echantillon(usize::MAX);
        let grille = Grille::new(&pts, self.diagonale() / 60.0);
        let ech = self.echantillon(1500);
        let e = self.ecarts_symetrie(s, &grille, &ech);
        if e.is_empty() {
            return (0.0, 0.0);
        }
        (e[e.len() / 2], e[(e.len() * 95 / 100).min(e.len() - 1)])
    }

    /// Cherche le plan de symétrie parallèle à un plan d'axes qui rapproche le
    /// plus le maillage de son reflet (5.20) ; rend aussi ses écarts (médian,
    /// 95 %, en mm).
    pub fn chercher_symetrie(&self) -> Option<(Symetrie, f64, f64)> {
        let (lo, hi) = self.boite()?;
        let pts = self.echantillon(usize::MAX);
        let grille = Grille::new(&pts, self.diagonale() / 60.0);
        let ech = self.echantillon(800);
        let score = |s: Symetrie| {
            let e = self.ecarts_symetrie(s, &grille, &ech);
            e.iter().sum::<f64>() / e.len().max(1) as f64
        };
        let mut meilleur: Option<(f64, Symetrie)> = None;
        for axe in 0..3 {
            let etendue = hi[axe] - lo[axe];
            if etendue <= 0.0 {
                continue;
            }
            // Un balayage de ±25 % de l'étendue autour du milieu, puis trois
            // balayages de plus en plus fins autour du meilleur
            let (mut centre, mut pas) = ((lo[axe] + hi[axe]) / 2.0, etendue * 0.25 / 40.0);
            let mut ici = (f64::INFINITY, centre);
            for _ in 0..4 {
                for k in -40..=40 {
                    let position = centre + k as f64 * pas;
                    let v = score(Symetrie { axe, position });
                    if v < ici.0 {
                        ici = (v, position);
                    }
                }
                centre = ici.1;
                pas /= 16.0;
            }
            if meilleur.is_none_or(|x| ici.0 < x.0) {
                meilleur = Some((ici.0, Symetrie { axe, position: ici.1 }));
            }
        }
        let (_, s) = meilleur?;
        let s = Symetrie { axe: s.axe, position: (s.position * 100.0).round() / 100.0 };
        let (med, p95) = self.ecart_symetrie(s);
        Some((s, med, p95))
    }

    /// Les défauts du bord de chaque côté du plan `s` (côté −, côté +).
    pub fn defauts_par_cote(&self, s: Symetrie) -> (usize, usize) {
        let b = self.examen_bord();
        let cote = |p: P3| p[s.axe] > s.position;
        let mut n = (0, 0);
        let mut compter = |plus: bool| if plus { n.1 += 1 } else { n.0 += 1 };
        for j in &b.dents {
            let t = self.triangles[*j];
            let c: P3 = std::array::from_fn(|k| t.iter().map(|&i| self.sommets[i as usize][k]).sum::<f64>() / 3.0);
            compter(cote(c));
        }
        for v in b.zigzags.iter().chain(b.encoches.iter().map(|e| &e.0)) {
            compter(cote(self.sommets[*v as usize]));
        }
        n
    }

    /// Garde le côté + (ou −) du plan `s`, coupé au plan, et le complète par
    /// son reflet, soudé sur le plan (5.20) ; rend le nombre de triangles.
    pub fn symetriser(&mut self, s: Symetrie, plus: bool) -> Result<usize, String> {
        let eps = self.diagonale() * 1e-6;
        let sens = if plus { 1.0 } else { -1.0 };
        let mut ps = self.sommets.clone();
        let d: Vec<f64> = ps
            .iter_mut()
            .map(|p| {
                let d = (p[s.axe] - s.position) * sens;
                if d.abs() <= eps {
                    p[s.axe] = s.position;
                    0.0
                } else {
                    d
                }
            })
            .collect();
        let mut coupes: HashMap<(u32, u32), u32> = HashMap::new();
        let mut garde: Vec<[u32; 3]> = Vec::new();
        for t in &self.triangles {
            let dt = t.map(|i| d[i as usize]);
            if dt.iter().all(|x| *x >= 0.0) {
                if dt.iter().any(|x| *x > 0.0) {
                    garde.push(*t);
                }
                continue;
            }
            if dt.iter().all(|x| *x <= 0.0) {
                continue;
            }
            // Le triangle traverse le plan : le polygone de la part gardée
            let mut poly: Vec<u32> = Vec::with_capacity(4);
            for c in 0..3 {
                let (i, j) = (t[c], t[(c + 1) % 3]);
                let (di, dj) = (d[i as usize], d[j as usize]);
                if di >= 0.0 {
                    poly.push(i);
                }
                if di * dj < 0.0 {
                    let k = *coupes.entry(cle(i, j)).or_insert_with(|| {
                        let (a, b) = (ps[i as usize], ps[j as usize]);
                        let f = di / (di - dj);
                        let mut q: P3 = std::array::from_fn(|x| a[x] + f * (b[x] - a[x]));
                        q[s.axe] = s.position;
                        ps.push(q);
                        (ps.len() - 1) as u32
                    });
                    poly.push(k);
                }
            }
            for k in 1..poly.len().saturating_sub(1) {
                garde.push([poly[0], poly[k], poly[k + 1]]);
            }
        }
        if garde.is_empty() {
            return Err("rien de ce côté du plan".into());
        }
        // Le reflet : les sommets sur le plan sont partagés
        let mut reflet: HashMap<u32, u32> = HashMap::new();
        let n = garde.len();
        for j in 0..n {
            let t = garde[j];
            let m = t.map(|i| {
                *reflet.entry(i).or_insert_with(|| {
                    let p = ps[i as usize];
                    if p[s.axe] == s.position {
                        i
                    } else {
                        let mut q = p;
                        q[s.axe] = 2.0 * s.position - p[s.axe];
                        ps.push(q);
                        (ps.len() - 1) as u32
                    }
                })
            });
            garde.push([m[0], m[2], m[1]]);
        }
        self.sommets = ps;
        self.triangles = garde;
        self.retirer_degeneres();
        self.compacter();
        self.symetrie = Some(s);
        Ok(self.triangles.len())
    }

    /// Le volume signé (mm³).
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.sommets[i as usize]);
                scalaire(a, vectoriel(b, c))
            })
            .sum::<f64>()
            / 6.0
    }

    /// Soude les sommets à moins de `tol` mm les uns des autres ; rend le nombre
    /// de sommets fondus. Les triangles devenus plats restent (voir
    /// `retirer_degeneres`).
    pub fn souder(&mut self, tol: f64) -> usize {
        let tol = tol.max(1e-12);
        let mut grille: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
        let mut gardes: Vec<P3> = Vec::new();
        let mut nouveau: Vec<u32> = Vec::with_capacity(self.sommets.len());
        for p in &self.sommets {
            let k = p.map(|x| (x / tol).floor() as i64);
            let mut trouve = None;
            'cherche: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(l) = grille.get(&[k[0] + dx, k[1] + dy, k[2] + dz]) {
                            if let Some(&j) = l.iter().find(|&&j| norme(moins(gardes[j as usize], *p)) <= tol) {
                                trouve = Some(j);
                                break 'cherche;
                            }
                        }
                    }
                }
            }
            let j = trouve.unwrap_or_else(|| {
                gardes.push(*p);
                let j = gardes.len() as u32 - 1;
                grille.entry(k).or_default().push(j);
                j
            });
            nouveau.push(j);
        }
        let fondus = self.sommets.len() - gardes.len();
        for t in &mut self.triangles {
            *t = t.map(|i| nouveau[i as usize]);
        }
        self.sommets = gardes;
        fondus
    }

    /// Retire les sommets inutilisés ; rend leur nombre.
    pub fn compacter(&mut self) -> usize {
        let mut nouveau = vec![u32::MAX; self.sommets.len()];
        let mut gardes = Vec::new();
        for t in &self.triangles {
            for &i in t {
                if nouveau[i as usize] == u32::MAX {
                    nouveau[i as usize] = gardes.len() as u32;
                    gardes.push(self.sommets[i as usize]);
                }
            }
        }
        let n = self.sommets.len() - gardes.len();
        for t in &mut self.triangles {
            *t = t.map(|i| nouveau[i as usize]);
        }
        self.sommets = gardes;
        n
    }

    /// Retire les triangles dégénérés, puis ceux en double (le premier reste) ;
    /// rend les deux nombres.
    pub fn retirer_degeneres(&mut self) -> (usize, usize) {
        let diag = self.diagonale();
        let n0 = self.triangles.len();
        let ts = std::mem::take(&mut self.triangles);
        let ts: Vec<[u32; 3]> = ts.into_iter().filter(|t| !self.degenere(*t, diag)).collect();
        let n1 = ts.len();
        let mut vus: HashSet<[u32; 3]> = HashSet::new();
        self.triangles = ts
            .into_iter()
            .filter(|t| {
                let mut k = *t;
                k.sort();
                vus.insert(k)
            })
            .collect();
        (n0 - n1, n1 - self.triangles.len())
    }

    /// Sur chaque arête bordée par 3 faces ou plus, garde les deux qui se
    /// prolongent le mieux et retire les autres ; rend le nombre de triangles
    /// retirés. Le mieux : parcourues en sens contraires, normales proches, et
    /// sans bord libre (une ailette pend par ses deux autres côtés).
    pub fn retirer_replis(&mut self) -> usize {
        let normales: Vec<P3> = self.triangles.iter().map(|t| unitaire(self.normale(*t))).collect();
        let aretes = self.aretes();
        let libres: Vec<f64> = self.triangles.iter().map(|t| cotes(*t).iter().filter(|(a, b)| aretes.get(&cle(*a, *b)).is_some_and(|l| l.len() == 1)).count() as f64).collect();
        let mut cles: Vec<(u32, u32)> = aretes.iter().filter(|(_, l)| l.len() > 2).map(|(k, _)| *k).collect();
        cles.sort();
        let mut retire = vec![false; self.triangles.len()];
        for k in cles {
            let l: Vec<usize> = aretes[&k].iter().copied().filter(|j| !retire[*j]).collect();
            if l.len() <= 2 {
                continue;
            }
            let mut mieux = (f64::NEG_INFINITY, 0, 1);
            for i in 0..l.len() {
                for j in i + 1..l.len() {
                    let d = scalaire(normales[l[i]], normales[l[j]]);
                    let accord = if montant(self.triangles[l[i]], k) != montant(self.triangles[l[j]], k) { 2.0 + d } else { -d };
                    let s = accord - 2.0 * (libres[l[i]] + libres[l[j]]);
                    if s > mieux.0 {
                        mieux = (s, i, j);
                    }
                }
            }
            for (q, j) in l.iter().enumerate() {
                if q != mieux.1 && q != mieux.2 {
                    retire[*j] = true;
                }
            }
        }
        let n = retire.iter().filter(|x| **x).count();
        let mut k = 0;
        self.triangles.retain(|_| {
            k += 1;
            !retire[k - 1]
        });
        n
    }

    /// Retire les morceaux de moins de `part` fois les triangles du plus gros ;
    /// rend le nombre de morceaux et de triangles retirés.
    pub fn retirer_ilots(&mut self, part: f64) -> (usize, usize) {
        let mut e = Ensembles::new(self.sommets.len());
        for t in &self.triangles {
            e.unir(t[0], t[1]);
            e.unir(t[1], t[2]);
        }
        let racines: Vec<u32> = self.triangles.iter().map(|t| e.racine(t[0])).collect();
        let mut tailles: HashMap<u32, usize> = HashMap::new();
        for r in &racines {
            *tailles.entry(*r).or_default() += 1;
        }
        let gros = tailles.values().copied().max().unwrap_or(0);
        let seuil = (gros as f64 * part).ceil() as usize;
        let petits: HashSet<u32> = tailles.iter().filter(|(_, n)| **n < seuil).map(|(r, _)| *r).collect();
        let n0 = self.triangles.len();
        let mut k = 0;
        self.triangles.retain(|_| {
            k += 1;
            !petits.contains(&racines[k - 1])
        });
        (petits.len(), n0 - self.triangles.len())
    }

    /// Les trous : chaque boucle de bord, dans le sens où son bouchon doit la
    /// parcourir (contraire de celui des faces qui la bordent).
    pub fn boucles(&self) -> Vec<Vec<u32>> {
        let aretes = self.aretes();
        let mut bords: Vec<(u32, u32)> = Vec::new();
        let mut entrant: HashMap<u32, Vec<u32>> = HashMap::new();
        for t in &self.triangles {
            for (a, b) in cotes(*t) {
                if a != b && aretes.get(&cle(a, b)).is_some_and(|l| l.len() == 1) {
                    bords.push((a, b));
                    entrant.entry(b).or_default().push(a);
                }
            }
        }
        let mut pris: HashSet<(u32, u32)> = HashSet::new();
        let mut boucles = Vec::new();
        for &(a0, b0) in &bords {
            if !pris.insert((a0, b0)) {
                continue;
            }
            // Le bouchon va de b0 à a0, puis de a0 au sommet x d'un bord x → a0…
            let mut boucle = vec![b0, a0];
            let mut cur = a0;
            let mut fermee = false;
            for _ in 0..bords.len() {
                let Some(x) = entrant.get(&cur).and_then(|l| l.iter().copied().find(|x| !pris.contains(&(*x, cur)))) else { break };
                pris.insert((x, cur));
                if x == b0 {
                    fermee = true;
                    break;
                }
                boucle.push(x);
                cur = x;
            }
            if fermee {
                boucles.push(boucle);
            }
        }
        boucles
    }

    /// Bouche les trous d'au plus `max` arêtes (un triangle, sinon un éventail
    /// autour de leur centre) ; rend le nombre de trous bouchés et de triangles
    /// ajoutés.
    /// Les faces sont d'abord orientées : sans cela les bords d'une ouverture ne
    /// se suivent pas et ne forment pas de boucle.
    pub fn boucher_trous(&mut self, max: usize) -> (usize, usize) {
        self.reorienter();
        let (mut trous, mut ajoutes) = (0, 0);
        for b in self.boucles() {
            if b.len() < 3 || b.len() > max {
                continue;
            }
            trous += 1;
            if b.len() == 3 {
                self.triangles.push([b[0], b[1], b[2]]);
                ajoutes += 1;
                continue;
            }
            let mut c = [0.0; 3];
            for &i in &b {
                for k in 0..3 {
                    c[k] += self.sommets[i as usize][k] / b.len() as f64;
                }
            }
            self.sommets.push(c);
            let ic = self.sommets.len() as u32 - 1;
            for k in 0..b.len() {
                self.triangles.push([b[k], b[(k + 1) % b.len()], ic]);
                ajoutes += 1;
            }
        }
        (trous, ajoutes)
    }

    /// Rend les faces voisines cohérentes (de proche en proche par les arêtes à
    /// deux faces), puis tourne chaque morceau pour que son volume soit positif ;
    /// rend le nombre de triangles retournés.
    pub fn reorienter(&mut self) -> usize {
        let aretes = self.aretes();
        let n = self.triangles.len();
        let mut vu = vec![false; n];
        let mut tourne = vec![false; n];
        let sens = |t: [u32; 3], r: bool| if r { [t[0], t[2], t[1]] } else { t };
        for s in 0..n {
            if vu[s] {
                continue;
            }
            vu[s] = true;
            let mut file = vec![s];
            let mut morceau = vec![s];
            while let Some(t) = file.pop() {
                let tt = sens(self.triangles[t], tourne[t]);
                for (a, b) in cotes(tt) {
                    let k = cle(a, b);
                    let Some(l) = aretes.get(&k).filter(|l| l.len() == 2) else { continue };
                    let u = if l[0] == t { l[1] } else { l[0] };
                    if vu[u] {
                        continue;
                    }
                    vu[u] = true;
                    tourne[u] = montant(self.triangles[u], k) == montant(tt, k);
                    file.push(u);
                    morceau.push(u);
                }
            }
            // Le volume du morceau vu de son centre : négatif, il est à l'envers
            let mut c = [0.0; 3];
            for &t in &morceau {
                for &i in &self.triangles[t] {
                    for k in 0..3 {
                        c[k] += self.sommets[i as usize][k];
                    }
                }
            }
            let c = c.map(|x| x / (3 * morceau.len()) as f64);
            let v: f64 = morceau
                .iter()
                .map(|&t| {
                    let [a, b, d] = sens(self.triangles[t], tourne[t]).map(|i| moins(self.sommets[i as usize], c));
                    scalaire(a, vectoriel(b, d))
                })
                .sum();
            if v < 0.0 {
                for &t in &morceau {
                    tourne[t] = !tourne[t];
                }
            }
        }
        let mut nb = 0;
        for (t, r) in self.triangles.iter_mut().zip(&tourne) {
            if *r {
                t.swap(1, 2);
                nb += 1;
            }
        }
        nb
    }

    /// Tous les nettoyages, dans l'ordre : souder, dégénérés et doublons, replis,
    /// îlots, petits trous, orientation, sommets inutilisés. Rend ce qui a été fait.
    pub fn tout_nettoyer(&mut self) -> Vec<String> {
        let mut r = Vec::new();
        let n = self.souder(self.diagonale() * 1e-6);
        if n > 0 {
            r.push(format!("{n} sommet{} soudé{}", s(n), s(n)));
        }
        let (d, dd) = self.retirer_degeneres();
        if d + dd > 0 {
            r.push(format!("{} triangle{} dégénéré{} ou en double retiré{}", d + dd, s(d + dd), s(d + dd), s(d + dd)));
        }
        let n = self.retirer_replis();
        if n > 0 {
            r.push(format!("{n} triangle{} de repli retiré{}", s(n), s(n)));
        }
        let (m, n) = self.retirer_ilots(PART_ILOT);
        if m > 0 {
            r.push(format!("{m} îlot{} retiré{} ({n} triangle{})", s(m), s(m), s(n)));
        }
        let n = self.reorienter();
        if n > 0 {
            r.push(format!("{n} triangle{} retourné{}", s(n), s(n)));
        }
        let (t, n) = self.boucher_trous(PETIT_TROU);
        if t > 0 {
            r.push(format!("{t} petit{} trou{} bouché{} ({n} triangle{})", s(t), s(t), s(t), s(n)));
        }
        let n = self.compacter();
        if n > 0 {
            r.push(format!("{n} sommet{} inutilisé{} retiré{}", s(n), s(n), s(n)));
        }
        r
    }

    /// Le maillage d'une étape de brique : en unités Briques (1 = 100 mm),
    /// fermé et accepté par le moteur booléen.
    /// Simplifie par fusion d'arêtes (5.80) : chaque sommet garde la somme des
    /// plans de ses faces (une quadrique) ; les arêtes se fusionnent de la moins
    /// coûteuse à la plus coûteuse, tant que l'écart moyen aux plans d'origine reste
    /// sous `tol` (mm). Le bord ne bouge que le long de lui-même, un sommet d'une
    /// arête à 3 faces ou plus ne bouge pas, un sommet du plan de symétrie reste
    /// dessus ; une fusion qui retournerait une face ou pincerait la surface est
    /// refusée. Rend le nombre de triangles retirés.
    pub fn simplifier(&mut self, tol: f64) -> usize {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let n = self.sommets.len();
        if self.triangles.len() < 4 || tol <= 0.0 {
            return 0;
        }
        let mut tris = self.triangles.clone();
        let mut vivant = vec![true; tris.len()];
        let mut pos = self.sommets.clone();
        let mut autour: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (k, t) in tris.iter().enumerate() {
            for &i in t {
                autour[i as usize].push(k);
            }
        }
        let mut compte: HashMap<(u32, u32), u32> = HashMap::with_capacity(tris.len() * 2);
        for t in &tris {
            for (a, b) in cotes(*t) {
                *compte.entry(cle(a, b)).or_default() += 1;
            }
        }
        let mut bord = vec![false; n];
        let mut fige = vec![false; n];
        for (&(a, b), &c) in &compte {
            if c == 1 {
                bord[a as usize] = true;
                bord[b as usize] = true;
            } else if c > 2 {
                fige[a as usize] = true;
                fige[b as usize] = true;
            }
        }
        let diag = self.diagonale().max(1e-9);
        let sur_plan = |p: P3| self.symetrie.is_some_and(|s| (p[s.axe] - s.position).abs() <= 1e-6 * diag);
        let mut plan: Vec<bool> = pos.iter().map(|p| sur_plan(*p)).collect();
        // Les quadriques : a², ab, ac, ad, b², bc, bd, c², cd, d²
        let mut q = vec![[0.0f64; 10]; n];
        let mut w = vec![0.0f64; n];
        let ajouter = |q: &mut [f64; 10], [a, b, c, d]: [f64; 4], k: f64| {
            for (x, v) in q.iter_mut().zip([a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d]) {
                *x += k * v;
            }
        };
        for t in &tris {
            let nf = unitaire(normale_de(&pos, *t));
            if nf == [0.0; 3] {
                continue;
            }
            let d = -scalaire(nf, pos[t[0] as usize]);
            for &i in t {
                ajouter(&mut q[i as usize], [nf[0], nf[1], nf[2], d], 1.0);
                w[i as usize] += 1.0;
            }
            // Le bord : un plan qui le contient, perpendiculaire à sa face, lourd
            for (a, b) in cotes(*t) {
                if compte.get(&cle(a, b)) == Some(&1) {
                    let m = unitaire(vectoriel(moins(pos[b as usize], pos[a as usize]), nf));
                    if m != [0.0; 3] {
                        let d = -scalaire(m, pos[a as usize]);
                        ajouter(&mut q[a as usize], [m[0], m[1], m[2], d], 10.0);
                        ajouter(&mut q[b as usize], [m[0], m[1], m[2], d], 10.0);
                    }
                }
            }
        }
        let cout = |q: &[f64; 10], w: f64, p: P3| -> f64 {
            let [x, y, z] = p;
            let e = q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y + q[7] * z * z + 2.0 * q[8] * z + q[9];
            e.max(0.0) / w.max(1.0)
        };
        let tol2 = tol * tol;
        let mut mort = vec![false; n];
        // Les voisins d'un sommet, par ses faces vivantes
        fn voisins(autour: &[Vec<usize>], tris: &[[u32; 3]], vivant: &[bool], u: usize) -> Vec<usize> {
            let mut v: Vec<usize> = autour[u].iter().filter(|&&k| vivant[k]).flat_map(|&k| tris[k]).map(|i| i as usize).filter(|&i| i != u).collect();
            v.sort_unstable();
            v.dedup();
            v
        }
        // Le coût de fusionner u et v, et la place du sommet qui reste
        let evaluer = |u: usize, v: usize, pos: &[P3], tris: &[[u32; 3]], vivant: &[bool], autour: &[Vec<usize>], q: &[[f64; 10]], w: &[f64], bord: &[bool], plan: &[bool], fige: &[bool]| -> Option<(f64, P3)> {
            if fige[u] || fige[v] {
                return None;
            }
            let partages = autour[u].iter().filter(|&&k| vivant[k] && tris[k].contains(&(v as u32))).count();
            if partages == 0 {
                return None;
            }
            let arete_bord = partages == 1;
            // Le lien : u et v n'ont en commun que les sommets de leurs faces partagées
            let (nu, nv) = (voisins(autour, tris, vivant, u), voisins(autour, tris, vivant, v));
            if nu.iter().filter(|x| nv.binary_search(x).is_ok()).count() != partages {
                return None;
            }
            let qs: [f64; 10] = std::array::from_fn(|i| q[u][i] + q[v][i]);
            let ws = w[u] + w[v];
            let (pu, pv) = (pos[u], pos[v]);
            let mut cands: Vec<P3> = match (bord[u], bord[v]) {
                (true, true) if !arete_bord => return None,
                (true, false) => vec![pu],
                (false, true) => vec![pv],
                _ => {
                    let mut c = vec![pu, pv, std::array::from_fn(|i| (pu[i] + pv[i]) / 2.0)];
                    // Le point qui annule la dérivée de la quadrique, s'il existe
                    let m = [[qs[0], qs[1], qs[2]], [qs[1], qs[4], qs[5]], [qs[2], qs[5], qs[7]]];
                    let r = [-qs[3], -qs[6], -qs[8]];
                    let det = |m: [[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
                    let dm = det(m);
                    if dm.abs() > 1e-10 * (qs[0] + qs[4] + qs[7]).powi(3).max(1e-30) {
                        let p: P3 = std::array::from_fn(|k| {
                            let mut mk = m;
                            for (l, rl) in r.iter().enumerate() {
                                mk[l][k] = *rl;
                            }
                            det(mk) / dm
                        });
                        // Pas trop loin de l'arête
                        let l = norme(moins(pv, pu));
                        if norme(moins(p, pu)).min(norme(moins(p, pv))) <= 2.0 * l {
                            c.insert(0, p);
                        }
                    }
                    c
                }
            };
            // Le plan de symétrie : on y reste
            match (plan[u], plan[v]) {
                (true, true) => {
                    if let Some(s) = self.symetrie {
                        for c in &mut cands {
                            c[s.axe] = s.position;
                        }
                    }
                }
                (true, false) => cands.retain(|c| *c == pu),
                (false, true) => cands.retain(|c| *c == pv),
                _ => {}
            }
            let mut meilleur: Option<(f64, P3)> = None;
            'cand: for p in cands {
                // Aucune face voisine ne se retourne ni ne s'aplatit
                for &k in autour[u].iter().chain(&autour[v]) {
                    let t = tris[k];
                    if !vivant[k] || (t.contains(&(u as u32)) && t.contains(&(v as u32))) {
                        continue;
                    }
                    let avant = normale_de(pos, t);
                    let pts: [P3; 3] = t.map(|i| if i as usize == u || i as usize == v { p } else { pos[i as usize] });
                    let apres = vectoriel(moins(pts[1], pts[0]), moins(pts[2], pts[0]));
                    let (na, nb) = (norme(avant), norme(apres));
                    if nb <= 1e-12 * diag * diag || scalaire(avant, apres) <= 0.3 * na * nb {
                        continue 'cand;
                    }
                }
                let c = cout(&qs, ws, p);
                if meilleur.map_or(true, |(m, _)| c < m) {
                    meilleur = Some((c, p));
                }
            }
            meilleur
        };
        let mut tas: BinaryHeap<Reverse<(u64, usize, usize)>> = BinaryHeap::new();
        for &(a, b) in compte.keys() {
            let (a, b) = (a as usize, b as usize);
            if let Some((c, _)) = evaluer(a, b, &pos, &tris, &vivant, &autour, &q, &w, &bord, &plan, &fige) {
                if c <= tol2 {
                    tas.push(Reverse((c.to_bits(), a, b)));
                }
            }
        }
        let mut retires = 0;
        while let Some(Reverse((bits, u, v))) = tas.pop() {
            if mort[u] || mort[v] {
                continue;
            }
            let Some((c, p)) = evaluer(u, v, &pos, &tris, &vivant, &autour, &q, &w, &bord, &plan, &fige) else { continue };
            if c > tol2 {
                continue;
            }
            // Le coût a monté depuis : remis à sa place
            if c > f64::from_bits(bits) * (1.0 + 1e-9) + 1e-18 {
                tas.push(Reverse((c.to_bits(), u, v)));
                continue;
            }
            // v se fond dans u
            pos[u] = p;
            for i in 0..10 {
                q[u][i] += q[v][i];
            }
            w[u] += w[v];
            bord[u] |= bord[v];
            plan[u] |= plan[v];
            for k in std::mem::take(&mut autour[v]) {
                if !vivant[k] {
                    continue;
                }
                if tris[k].contains(&(u as u32)) {
                    vivant[k] = false;
                    retires += 1;
                } else {
                    for i in tris[k].iter_mut() {
                        if *i as usize == v {
                            *i = u as u32;
                        }
                    }
                    autour[u].push(k);
                }
            }
            mort[v] = true;
            let gardes: Vec<usize> = autour[u].iter().copied().filter(|&k| vivant[k]).collect();
            autour[u] = gardes;
            autour[u].sort_unstable();
            autour[u].dedup();
            for x in voisins(&autour, &tris, &vivant, u) {
                if let Some((c, _)) = evaluer(u, x, &pos, &tris, &vivant, &autour, &q, &w, &bord, &plan, &fige) {
                    if c <= tol2 {
                        tas.push(Reverse((c.to_bits(), u, x)));
                    }
                }
            }
        }
        if retires == 0 {
            return 0;
        }
        self.sommets = pos;
        self.triangles = tris.into_iter().zip(vivant).filter(|(_, v)| *v).map(|(t, _)| t).collect();
        self.compacter();
        retires
    }

    /// Vrai si la copie `c` gardée dans une brique est ce maillage (6.10) : mêmes
    /// triangles une fois les sommets inutilisés retirés, mêmes sommets au
    /// millionième de mm près (la brique les garde en briques, ×0,01).
    pub fn meme_que(&self, c: &crate::modele::Maillage) -> bool {
        if self.triangles.len() != c.triangles.len() {
            return false;
        }
        let mut nouveau = vec![u32::MAX; self.sommets.len()];
        let mut n = 0u32;
        for (t, u) in self.triangles.iter().zip(&c.triangles) {
            for k in 0..3 {
                let Some(x) = nouveau.get_mut(t[k] as usize) else { return false };
                if *x == u32::MAX {
                    *x = n;
                    let (Some(p), Some(q)) = (self.sommets.get(t[k] as usize), c.sommets.get(n as usize)) else { return false };
                    if (0..3).any(|i| (p[i] * 0.01 - q[i]).abs() > 1e-8) {
                        return false;
                    }
                    n += 1;
                }
                if *x != u[k] {
                    return false;
                }
            }
        }
        n as usize == c.sommets.len()
    }

    pub fn vers_brique(&self) -> Result<crate::modele::Maillage, String> {
        let b = self.bilan();
        if !b.ferme() {
            // Ouvert (5.40) : une surface, gardée telle quelle, sans volume
            let mut m = self.clone();
            m.compacter();
            if m.triangles.is_empty() {
                return Err(format!("« {} » n'a aucun triangle", self.nom));
            }
            if crate::csg::ferme(&m.triangles) {
                return Err(format!("« {} » est fermé mais à reprendre ({}) : nettoyer d'abord", self.nom, b.defauts().join(", ")));
            }
            let sommets: Vec<P3> = m.sommets.iter().map(|p| p.map(|x| x * 0.01)).collect();
            return Ok(crate::modele::Maillage { id: m.id.clone(), source: m.nom.clone(), sommets, triangles: m.triangles });
        }
        if b.volume <= 0.0 {
            return Err("volume négatif : réorienter d'abord".into());
        }
        let mut m = self.clone();
        m.compacter();
        let sommets: Vec<P3> = m.sommets.iter().map(|p| p.map(|x| x * 0.01)).collect();
        let faces: Vec<Vec<u32>> = m.triangles.iter().map(|t| t.to_vec()).collect();
        crate::booleens::volume_f64(&sommets, &faces).map_err(|x| format!("refusé par le moteur booléen ({x})"))?;
        Ok(crate::modele::Maillage { id: m.id.clone(), source: m.nom.clone(), sommets, triangles: m.triangles })
    }
}

/// Un maillage tiré du texte d'un OBJ (v et f seulement, polygones en
/// éventail), mis en mm par `mm` (la valeur en mm d'une unité du fichier).
pub fn depuis_obj(texte: &str, id: &str, nom: &str, source: &str, mm: f64) -> Result<Maille, String> {
    let mut sommets: Vec<P3> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for (n, l) in texte.lines().enumerate() {
        let mut m = l.split_whitespace();
        match m.next() {
            Some("v") => {
                let c: Vec<f64> = m.take(3).filter_map(|x| x.parse().ok()).collect();
                if c.len() != 3 || c.iter().any(|x| !x.is_finite()) {
                    return Err(format!("ligne {} : sommet illisible", n + 1));
                }
                sommets.push([c[0] * mm, c[1] * mm, c[2] * mm]);
            }
            Some("f") => {
                let mut p: Vec<u32> = Vec::new();
                for t in m {
                    let i: i64 = t.split('/').next().and_then(|x| x.parse().ok()).ok_or(format!("ligne {} : face illisible", n + 1))?;
                    let i = if i < 0 { sommets.len() as i64 + i } else { i - 1 };
                    if i < 0 || i as usize >= sommets.len() {
                        return Err(format!("ligne {} : la face renvoie à un sommet absent", n + 1));
                    }
                    p.push(i as u32);
                }
                for k in 1..p.len().saturating_sub(1) {
                    triangles.push([p[0], p[k], p[k + 1]]);
                }
            }
            _ => {}
        }
    }
    if triangles.is_empty() {
        return Err("aucune face".into());
    }
    Ok(Maille { id: id.into(), nom: nom.into(), source: source.into(), sommets, triangles, symetrie: None })
}

pub fn ecrire_fichier(m: &Maille) -> String {
    let mut d = Document::new(EXT);
    let s = &mut d.sections[0];
    s.mettre("id", &m.id);
    s.mettre("nom", &m.nom);
    s.mettre("fichier", &m.source);
    for p in &m.sommets {
        s.mettre("v", format!("{} {} {}", nombre(p[0]), nombre(p[1]), nombre(p[2])));
    }
    for t in &m.triangles {
        s.mettre("f", format!("{} {} {}", t[0] + 1, t[1] + 1, t[2] + 1));
    }
    if let Some(y) = m.symetrie {
        s.mettre("symetrie", format!("{} {}", AXES[y.axe], nombre(y.position)));
    }
    stock::ecrire(&d)
}

/// Le maillage en OBJ (5.80), en mm, pour le retoucher dans un autre logiciel.
pub fn vers_obj(m: &Maille) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(32 * (m.sommets.len() + m.triangles.len()) + 128);
    let _ = writeln!(s, "# {} ({}), exporté par Briques, en mm", m.nom, m.id);
    let _ = writeln!(s, "# {} sommets, {} triangles", m.sommets.len(), m.triangles.len());
    let _ = writeln!(s, "o {}", m.nom.replace(char::is_whitespace, "_"));
    for p in &m.sommets {
        let _ = writeln!(s, "v {} {} {}", nombre(p[0]), nombre(p[1]), nombre(p[2]));
    }
    for t in &m.triangles {
        let _ = writeln!(s, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1);
    }
    s
}

pub fn lire(texte: &str) -> Result<Maille, String> {
    let d = stock::lire(texte)?;
    d.verifier(EXT)?;
    let t = d.tete();
    let id = t.get("id").filter(|x| !x.is_empty()).ok_or("maillage sans id")?.to_string();
    let mut sommets = Vec::new();
    for v in t.toutes("v") {
        let c: Vec<f64> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        match c[..] {
            [x, y, z] => sommets.push([x, y, z]),
            _ => return Err(format!("sommet illisible : {v}")),
        }
    }
    let n = sommets.len() as u32;
    let mut triangles = Vec::new();
    for f in t.toutes("f") {
        let i: Vec<u32> = f.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        match i[..] {
            [a, b, c] if [a, b, c].iter().all(|x| (1..=n).contains(x)) => triangles.push([a - 1, b - 1, c - 1]),
            _ => return Err(format!("face illisible : {f}")),
        }
    }
    let nom = t.get("nom").filter(|x| !x.is_empty()).unwrap_or(&id).to_string();
    let symetrie = match t.get("symetrie") {
        None => None,
        Some(v) => {
            let m: Vec<&str> = v.split_whitespace().collect();
            match m[..] {
                [a, x] => Some(Symetrie { axe: AXES.iter().position(|n| *n == a).ok_or(format!("symétrie illisible : {v}"))?, position: x.parse().map_err(|_| format!("symétrie illisible : {v}"))? }),
                _ => return Err(format!("symétrie illisible : {v}")),
            }
        }
    };
    Ok(Maille { id, nom, source: t.get("fichier").unwrap_or("").to_string(), sommets, triangles, symetrie })
}

/// Les teintes de l'affichage : dessus, dessous (l'intérieur vu par un trou),
/// arêtes de bord, arêtes à 3 faces ou plus ; dents, bord à reprendre (zigzag,
/// encoche) et plan de symétrie (5.20).
pub const TEINTES: [[f32; 3]; 7] = [[0.74, 0.74, 0.76], [0.80, 0.60, 0.34], [0.90, 0.12, 0.12], [0.16, 0.32, 0.96], [0.96, 0.80, 0.10], [0.98, 0.50, 0.08], [0.55, 0.45, 0.95]];

/// Ce que la vue 3D du mode Maillage dessine, en unités Briques (1 = 100 mm),
/// recentré : chaque face des deux côtés (le dessous en ocre, à peine en
/// retrait pour ne pas se battre avec le dessus), et les arêtes en défaut en
/// fins prismes (rouge : bord, bleu : 3 faces ou plus).
pub fn affichage(m: &Maille) -> crate::csg::Maillage {
    let k = 0.01;
    let diag = m.diagonale() * k;
    let mut ps: Vec<P3> = m.sommets.iter().map(|p| p.map(|x| x * k)).collect();
    let mut tris: Vec<[usize; 3]> = Vec::with_capacity(m.triangles.len() * 2);
    let mut aspects: Vec<u16> = Vec::with_capacity(m.triangles.len() * 2);
    let examen = m.examen_bord();
    let mut dent = vec![false; m.triangles.len()];
    for j in &examen.dents {
        dent[*j] = true;
    }
    for (j, t) in m.triangles.iter().enumerate() {
        tris.push(t.map(|i| i as usize));
        aspects.push(if dent[j] { 4 } else { 0 });
    }
    let retrait = diag * 4e-4;
    for (j, t) in m.triangles.iter().enumerate() {
        let [a, b, c] = t.map(|i| ps[i as usize]);
        let n = unitaire(vectoriel(moins(b, a), moins(c, a)));
        let base = ps.len();
        for p in [a, c, b] {
            ps.push([p[0] - n[0] * retrait, p[1] - n[1] * retrait, p[2] - n[2] * retrait]);
        }
        tris.push([base, base + 1, base + 2]);
        aspects.push(if dent[j] { 4 } else { 1 });
    }
    let (bords, replis) = m.aretes_defauts();
    // Le bord à reprendre (zigzag, encoche) en orange
    let a_reprendre: HashSet<u32> = examen.zigzags.iter().copied().chain(examen.encoches.iter().map(|e| e.0)).collect();
    let (orange, bords): (Vec<(u32, u32)>, Vec<(u32, u32)>) = bords.into_iter().partition(|(i, j)| a_reprendre.contains(i) || a_reprendre.contains(j));
    let r = diag * 1.6e-3;
    for (aretes, teinte) in [(bords, 2u16), (replis, 3u16), (orange, 5u16)] {
        for (i, j) in aretes {
            let (p, q) = (ps[i as usize], ps[j as usize]);
            let u = unitaire(moins(q, p));
            if norme(u) == 0.0 {
                continue;
            }
            let autre = if u[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            let v1 = unitaire(vectoriel(u, autre));
            let v2 = vectoriel(u, v1);
            let base = ps.len();
            for bout in [p, q] {
                for s in 0..3 {
                    let a = s as f64 * std::f64::consts::TAU / 3.0;
                    let (co, si) = (a.cos() * r, a.sin() * r);
                    ps.push(std::array::from_fn(|k| bout[k] + co * v1[k] + si * v2[k]));
                }
            }
            for s in 0..3 {
                let s1 = (s + 1) % 3;
                tris.push([base + s, base + 3 + s1, base + 3 + s]);
                tris.push([base + s, base + s1, base + 3 + s1]);
                aspects.extend([teinte, teinte]);
            }
        }
    }
    let palette = crate::csg::Palette { teintes: TEINTES.iter().map(|c| (*c, None)).collect() };
    crate::csg::maillage_de(&ps, &tris, &aspects, &palette, None)
}

/// Le plan de symétrie à dessiner (5.20) : un rectangle un peu plus grand que
/// la boîte, des deux côtés, recentré comme l'affichage du maillage (`centre`).
pub fn affichage_plan(m: &Maille, s: Symetrie, centre: [f32; 3]) -> Option<crate::csg::Maillage> {
    let (lo, hi) = m.boite()?;
    let k = 0.01;
    let (u, v) = ((s.axe + 1) % 3, (s.axe + 2) % 3);
    let marge = |i: usize| (hi[i] - lo[i]) * 0.06;
    let coin = |a: f64, b: f64| -> P3 {
        let mut p = [0.0; 3];
        p[s.axe] = s.position * k;
        p[u] = a * k;
        p[v] = b * k;
        p
    };
    let (u0, u1, v0, v1) = (lo[u] - marge(u), hi[u] + marge(u), lo[v] - marge(v), hi[v] + marge(v));
    let ps = vec![coin(u0, v0), coin(u1, v0), coin(u1, v1), coin(u0, v1)];
    let tris = vec![[0, 1, 2], [0, 2, 3], [0, 2, 1], [0, 3, 2]];
    let palette = crate::csg::Palette { teintes: TEINTES.iter().map(|c| (*c, None)).collect() };
    Some(crate::csg::maillage_de(&ps, &tris, &[6, 6, 6, 6], &palette, Some(centre)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un cube de 10 mm, fermé et bien orienté.
    fn cube() -> Maille {
        let sommets: Vec<P3> = (0..8).map(|i| [(i & 1) as f64 * 10.0, ((i >> 1) & 1) as f64 * 10.0, ((i >> 2) & 1) as f64 * 10.0]).collect();
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let mut triangles = Vec::new();
        for q in quads {
            triangles.push([q[0], q[1], q[2]]);
            triangles.push([q[0], q[2], q[3]]);
        }
        Maille { id: "ma-test".into(), nom: "cube".into(), source: String::new(), sommets, triangles, symetrie: None }
    }

    #[test]
    fn un_cube_est_ferme() {
        let b = cube().bilan();
        assert!(b.ferme(), "{:?}", b);
        assert!((b.volume - 1000.0).abs() < 1e-9, "{}", b.volume);
        assert_eq!(b.composantes, 1);
    }

    #[test]
    fn un_trou_se_bouche() {
        let mut m = cube();
        m.triangles.truncate(10);
        let b = m.bilan();
        assert_eq!((b.bords, b.trous), (4, 1));
        assert_eq!(m.boucher_trous(8), (1, 4));
        let b = m.bilan();
        assert!(b.ferme(), "{:?}", b);
        assert!((b.volume - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn un_repli_se_retire() {
        let mut m = cube();
        m.sommets.push([5.0, -5.0, 5.0]);
        m.triangles.push([0, 1, 8]);
        assert_eq!(m.bilan().replis, 1);
        assert_eq!(m.retirer_replis(), 1);
        assert_eq!(m.retirer_ilots(PART_ILOT), (0, 0));
        assert!(m.bilan().ferme());
    }

    #[test]
    fn faces_retournees_puis_cube_a_l_envers() {
        let mut m = cube();
        m.triangles[3].swap(1, 2);
        m.triangles[7].swap(1, 2);
        assert!(m.bilan().retournees > 0);
        assert_eq!(m.reorienter(), 2);
        assert!(m.bilan().ferme());
        for t in &mut m.triangles {
            t.swap(1, 2);
        }
        assert_eq!(m.reorienter(), 12);
        assert!(m.volume() > 0.0);
    }

    #[test]
    fn un_sommet_en_double_se_soude() {
        let mut m = cube();
        m.sommets.push([0.0, 10.0, 0.0]);
        m.triangles[0] = [0, 8, 3];
        assert_eq!(m.bilan().confondus, 1);
        assert!(!m.bilan().ferme());
        assert_eq!(m.souder(1e-6), 1);
        assert!(m.bilan().ferme());
    }

    #[test]
    fn aller_retour_du_fichier() {
        let m = cube();
        assert_eq!(lire(&ecrire_fichier(&m)).unwrap(), m);
    }

    #[test]
    fn un_ilot_se_retire() {
        let mut m = cube();
        let n = m.sommets.len() as u32;
        m.sommets.extend([[50.0, 0.0, 0.0], [51.0, 0.0, 0.0], [50.0, 1.0, 0.0]]);
        m.triangles.push([n, n + 1, n + 2]);
        assert_eq!(m.bilan().composantes, 2);
        assert_eq!(m.retirer_ilots(0.5), (1, 1));
        assert_eq!(m.compacter(), 3);
        assert!(m.bilan().ferme());
    }

    #[test]
    fn un_cube_se_symetrise() {
        let mut m = cube();
        m.triangles.truncate(10); // une face ouverte, du côté x = 10
        let s = Symetrie { axe: 0, position: 5.0 };
        m.symetriser(s, false).unwrap();
        let b = m.bilan();
        assert!(b.ferme(), "{:?}", b);
        assert!((b.volume - 1000.0).abs() < 1e-6, "{}", b.volume);
        assert_eq!(m.symetrie, Some(s));
    }

    #[test]
    fn le_plan_d_un_cube_decale_se_trouve() {
        let mut m = cube();
        for p in &mut m.sommets {
            p[2] += 7.0;
        }
        let (s, med, _) = m.chercher_symetrie().unwrap();
        assert!((s.position - [5.0, 5.0, 12.0][s.axe]).abs() < 0.05, "{:?}", s);
        assert!(med < 0.01, "{med}");
    }

    #[test]
    fn une_dent_se_rase() {
        let mut m = cube();
        m.triangles.truncate(10);
        let n = m.triangles.len();
        // une dent : un triangle collé à une seule arête de bord
        m.sommets.push([10.0, 5.0, 15.0]);
        m.triangles.push([5, 7, 8]);
        assert_eq!(m.examen_bord().dents, vec![n]);
        assert_eq!(m.araser_dents(), 1);
        assert!(m.examen_bord().dents.is_empty());
    }

    #[test]
    fn une_ouverture_se_ferme() {
        let mut m = cube();
        m.triangles.truncate(10);
        let (bord, ajoutes, _) = m.fermer_ouverture().unwrap();
        assert_eq!(bord, 4);
        assert!(ajoutes >= 2);
        let b = m.bilan();
        assert!(b.ferme(), "{:?}", b);
        assert!((b.volume - 1000.0).abs() < 1e-6, "{}", b.volume);
    }
}
