//! Les réseaux : des sommets 3D reliés par des arêtes, rangés dans
//! `Briques/reseaux` (un fichier par réseau). Une tubulure (à venir) balaiera un
//! profil le long de ses arêtes ; un coude, à un sommet de degré 2, y sera cintré
//! du rayon `cintrage` de ce sommet (0 : un onglet vif).
//!
//! ```text
//! format = briques-reseau 1
//! id = rs-collecteur
//! nom = collecteur 2 en 1
//! sommet = s1 -20 0 0
//! sommet = s2 20 0 0
//! sommet = s3 0 40 0 cintrage 15
//! sommet = s4 0 80 10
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arete {
    /// Les rangs de ses deux bouts dans `sommets`.
    pub a: usize,
    pub b: usize,
    /// Ce qui suivait les deux noms dans le fichier : gardé tel quel.
    pub suite: String,
}

#[derive(Clone, Debug)]
pub struct Reseau {
    pub id: String,
    pub nom: String,
    pub sommets: Vec<Sommet>,
    pub aretes: Vec<Arete>,
    /// Les photos posées dans les vues d'axe, une par plan au plus.
    pub calques: Vec<(Plan, crate::calque::Calque)>,
}

/// Deux réseaux sont égaux par leurs sommets, leurs arêtes et leur nom : les
/// calques n'en font pas partie.
impl PartialEq for Reseau {
    fn eq(&self, o: &Reseau) -> bool {
        self.id == o.id && self.nom == o.nom && self.sommets == o.sommets && self.aretes == o.aretes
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

impl Reseau {
    pub fn vide(id: &str, nom: &str) -> Reseau {
        Reseau { id: id.into(), nom: nom.into(), sommets: Vec::new(), aretes: Vec::new(), calques: Vec::new() }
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

    /// La longueur totale des arêtes, en mm.
    pub fn longueur(&self) -> f64 {
        self.aretes.iter().filter_map(|e| Some(distance(self.sommets.get(e.a)?.p, self.sommets.get(e.b)?.p))).sum()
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
        l
    }

    /// Ajoute un sommet ; renvoie son rang.
    pub fn ajouter(&mut self, p: P3) -> usize {
        let nom = self.nom_libre();
        self.sommets.push(Sommet { nom, p: p.map(net), cintrage: 0.0 });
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
    /// sa dernière arête (selon +X pour un sommet seul) ; renvoie son rang.
    pub fn prolonger(&mut self, i: usize, pas: f64) -> Result<usize, String> {
        let s = self.sommets.get(i).ok_or("sommet inconnu")?.p;
        let dir = self
            .voisins(i)
            .last()
            .map(|&(_, autre)| {
                let o = self.sommets[autre].p;
                let d = [s[0] - o[0], s[1] - o[1], s[2] - o[2]];
                let n = distance(s, o);
                if n > 1e-9 {
                    d.map(|x| x / n)
                } else {
                    [1.0, 0.0, 0.0]
                }
            })
            .unwrap_or([1.0, 0.0, 0.0]);
        let k = self.ajouter([s[0] + dir[0] * pas, s[1] + dir[1] * pas, s[2] + dir[2] * pas]);
        self.relier(i, k)?;
        Ok(k)
    }

    /// Coupe l'arête `j` en son milieu ; renvoie le rang du sommet ajouté.
    pub fn couper(&mut self, j: usize) -> Result<usize, String> {
        let e = self.aretes.get(j).cloned().ok_or("arête inconnue")?;
        let (a, b) = (self.sommets[e.a].p, self.sommets[e.b].p);
        let k = self.ajouter(std::array::from_fn(|i| (a[i] + b[i]) / 2.0));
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
            s.mettre("sommet", format!("{} {} {} {}{c}", v.nom, nb(v.p[0]), nb(v.p[1]), nb(v.p[2])));
        }
        for e in &self.aretes {
            let (Some(a), Some(b)) = (self.sommets.get(e.a), self.sommets.get(e.b)) else { continue };
            let suite = if e.suite.is_empty() { String::new() } else { format!(" {}", e.suite) };
            s.mettre("arete", format!("{} {}{suite}", a.nom, b.nom));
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
                    let mut it = reste.iter();
                    while let Some(cle) = it.next() {
                        let val = it.next().ok_or(format!("sommet {nom} : {cle} sans valeur"))?;
                        if *cle == "cintrage" {
                            cintrage = nombre(val)?;
                        }
                    }
                    r.sommets.push(Sommet { nom: nom.to_string(), p: [nombre(x)?, nombre(y)?, nombre(z)?], cintrage });
                }
                "arete" => {
                    let [a, b, reste @ ..] = mots.as_slice() else { return Err("arete : deux noms de sommets attendus".into()) };
                    aretes.push((a.to_string(), b.to_string(), reste.join(" ")));
                }
                _ => {}
            }
        }
        for (a, b, suite) in aretes {
            let ia = r.sommet(&a).ok_or(format!("arete : pas de sommet {a}"))?;
            let ib = r.sommet(&b).ok_or(format!("arete : pas de sommet {b}"))?;
            r.aretes.push(Arete { a: ia, b: ib, suite });
        }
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
}
