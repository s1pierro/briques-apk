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
//! ```
//!
//! Les sommets sont gardés tels quels (rien n'est soudé à l'import) : le bilan
//! dit ce qui ne va pas, et chaque nettoyage est un geste de l'utilisateur.

use crate::stock::{self, Document};
use std::collections::{HashMap, HashSet};

pub const EXT: &str = "maillage";

pub type P3 = [f64; 3];

/// Les unités proposées à l'import d'un OBJ : leur nom et leur valeur en mm.
pub const UNITES: [(&str, f64); 4] = [("mm", 1.0), ("cm", 10.0), ("m", 1000.0), ("unités Briques", 100.0)];

/// La part du plus gros morceau sous laquelle un morceau est un îlot.
pub const PART_ILOT: f64 = 0.02;
/// Les trous que « Tout nettoyer » bouche : jusqu'à ce nombre d'arêtes.
pub const PETIT_TROU: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Maille {
    pub id: String,
    pub nom: String,
    /// Le fichier OBJ d'où il vient.
    pub source: String,
    pub sommets: Vec<P3>,
    pub triangles: Vec<[u32; 3]>,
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
        b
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
    pub fn vers_brique(&self) -> Result<crate::modele::Maillage, String> {
        let b = self.bilan();
        if !b.ferme() {
            return Err(format!("« {} » n'est pas un volume fermé ({}) : une brique ne peut pas encore le recevoir", self.nom, b.defauts().join(", ")));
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
    Ok(Maille { id: id.into(), nom: nom.into(), source: source.into(), sommets, triangles })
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
    stock::ecrire(&d)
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
    Ok(Maille { id, nom, source: t.get("fichier").unwrap_or("").to_string(), sommets, triangles })
}

/// Les teintes de l'affichage : dessus, dessous (l'intérieur vu par un trou),
/// arêtes de bord, arêtes à 3 faces ou plus.
pub const TEINTES: [[f32; 3]; 4] = [[0.74, 0.74, 0.76], [0.80, 0.60, 0.34], [0.90, 0.12, 0.12], [0.16, 0.32, 0.96]];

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
    for t in &m.triangles {
        tris.push(t.map(|i| i as usize));
        aspects.push(0);
    }
    let retrait = diag * 4e-4;
    for t in &m.triangles {
        let [a, b, c] = t.map(|i| ps[i as usize]);
        let n = unitaire(vectoriel(moins(b, a), moins(c, a)));
        let base = ps.len();
        for p in [a, c, b] {
            ps.push([p[0] - n[0] * retrait, p[1] - n[1] * retrait, p[2] - n[2] * retrait]);
        }
        tris.push([base, base + 1, base + 2]);
        aspects.push(1);
    }
    let (bords, replis) = m.aretes_defauts();
    let r = diag * 1.6e-3;
    for (aretes, teinte) in [(bords, 2u16), (replis, 3u16)] {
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
        Maille { id: "ma-test".into(), nom: "cube".into(), source: String::new(), sommets, triangles }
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
}
