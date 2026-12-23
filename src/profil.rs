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

use crate::stock::{self, Document, Section};

pub const EXT: &str = "profil";

pub type P = [f64; 2];

#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    Ligne(P),
    /// Les deux points de contrôle, puis le point d'arrivée.
    Courbe(P, P, P),
}

impl Segment {
    pub fn fin(&self) -> P {
        match self {
            Segment::Ligne(p) | Segment::Courbe(_, _, p) => *p,
        }
    }

    pub fn fin_mut(&mut self) -> &mut P {
        match self {
            Segment::Ligne(p) | Segment::Courbe(_, _, p) => p,
        }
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
}

/// Deux profils sont égaux par leur géométrie et leur nom : le calque n'en fait
/// pas partie.
impl PartialEq for Profil {
    fn eq(&self, o: &Profil) -> bool {
        self.id == o.id && self.nom == o.nom && self.ferme == o.ferme && self.depart == o.depart && self.segments == o.segments
    }
}

/// Une photo de `Briques/calques` posée sous un profil : son centre (mm), sa
/// largeur (mm ; la hauteur suit les proportions de l'image), son angle (degrés,
/// sens direct) et son opacité (0 à 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Calque {
    pub fichier: String,
    pub centre: P,
    pub largeur: f64,
    pub angle: f64,
    pub opacite: f64,
}

impl Calque {
    /// Les coins d'une image de `w` × `h` pixels posée selon le calque : haut
    /// gauche, haut droit, bas gauche, bas droit (en mm, y vers le haut).
    pub fn coins(&self, w: f64, h: f64) -> [P; 4] {
        let (l, ht) = (self.largeur / 2.0, self.largeur * h / w.max(1.0) / 2.0);
        let (s, c) = self.angle.to_radians().sin_cos();
        let r = |x: f64, y: f64| [self.centre[0] + x * c - y * s, self.centre[1] + x * s + y * c];
        [r(-l, ht), r(l, ht), r(-l, -ht), r(l, -ht)]
    }

    /// Le calque recalé par `r` (voir `Recalage`).
    pub fn caler(&self, r: &Recalage) -> Calque {
        let mut n = self.clone();
        n.largeur *= r.facteur;
        n.centre = r.appliquer(self.centre);
        n.angle = angle_net(n.angle + r.angle.to_degrees());
        n
    }

    /// La ligne `calque = x y largeur angle opacité fichier`.
    pub fn ligne(&self) -> String {
        format!("{} {} {} {} {} {}", nb(self.centre[0]), nb(self.centre[1]), nb(self.largeur), nb(self.angle), nb(self.opacite), self.fichier)
    }

    pub fn de_ligne(v: &str) -> Result<Calque, String> {
        let mut it = v.trim().splitn(6, ' ');
        let mut n = [0.0; 5];
        for x in &mut n {
            *x = it.next().and_then(|t| t.parse::<f64>().ok()).filter(|x| x.is_finite()).ok_or("calque : x y largeur angle opacité fichier")?;
        }
        let fichier = it.next().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).ok_or("calque sans fichier")?;
        if n[2] <= 0.0 {
            return Err("calque : largeur positive attendue".into());
        }
        Ok(Calque { fichier, centre: [n[0], n[1]], largeur: n[2], angle: n[3], opacite: n[4].clamp(0.0, 1.0) })
    }
}

/// Le calage d'un calque : les points `a` et `b` (en mm, tels qu'on les voit
/// sur la photo) distants de `d` mm en réalité. `a` reste en place, tout
/// s'agrandit autour de lui du `facteur` ; avec `horizontale`, tout tourne
/// autour de `a` de l'`angle` (radians, le plus petit) qui met `ab` à
/// l'horizontale ; avec `origine`, `a` vient ensuite sur l'origine.
#[derive(Clone, Copy, Debug)]
pub struct Recalage {
    pub a: P,
    pub facteur: f64,
    pub angle: f64,
    pub origine: bool,
}

impl Recalage {
    pub fn new(a: P, b: P, d: f64, horizontale: bool, origine: bool) -> Result<Recalage, String> {
        let ab = (b[0] - a[0]).hypot(b[1] - a[1]);
        if ab < 1e-9 {
            return Err("les points A et B sont confondus".into());
        }
        if !(d > 0.0 && d.is_finite()) {
            return Err("une distance positive, en mm".into());
        }
        let mut t = 0.0;
        if horizontale {
            t = -(b[1] - a[1]).atan2(b[0] - a[0]);
            if t > std::f64::consts::FRAC_PI_2 {
                t -= std::f64::consts::PI;
            } else if t < -std::f64::consts::FRAC_PI_2 {
                t += std::f64::consts::PI;
            }
        }
        Ok(Recalage { a, facteur: d / ab, angle: t, origine })
    }

    /// Où va le point `q` du plan.
    pub fn appliquer(&self, q: P) -> P {
        let (s, c) = self.angle.sin_cos();
        let v = [(q[0] - self.a[0]) * self.facteur, (q[1] - self.a[1]) * self.facteur];
        let r = [v[0] * c - v[1] * s, v[0] * s + v[1] * c];
        if self.origine { r } else { [self.a[0] + r[0], self.a[1] + r[1]] }
    }
}

/// Un angle ramené dans ]-180, 180].
pub fn angle_net(a: f64) -> f64 {
    let a = a.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}

/// Un nombre au plus court, sans « -0 ».
fn nb(x: f64) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    format!("{x}")
}

fn nombres(v: &str) -> Result<Vec<f64>, String> {
    v.split_whitespace().map(|x| x.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).ok_or(format!("« {x} » n'est pas un nombre"))).collect()
}

impl Profil {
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

    /// Le nombre de points du contour (départ compris).
    pub fn nombre_points(&self) -> usize {
        self.segments.len() + 1
    }

    /// Le dernier point revient-il exactement au départ ?
    pub fn boucle(&self) -> bool {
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
            }
        }
    }

    /// Relit un profil depuis ses clés.
    pub fn de_section(id: &str, s: &Section) -> Result<Profil, String> {
        let mut p = Profil { id: id.into(), nom: s.get("nom").unwrap_or(id).to_string(), ferme: s.get("ferme") != Some("non"), depart: [0.0; 2], segments: Vec::new(), calque: None };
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
    pub fn points(&self, niveau: usize) -> Vec<P> {
        let pas = [24, 12, 6, 3][niveau.min(3)];
        let mut l = vec![self.depart];
        let mut prec = self.depart;
        for g in &self.segments {
            match g {
                Segment::Ligne(p) => l.push(*p),
                Segment::Courbe(a, b, p) => {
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
                Segment::Ligne(p) => voir(p),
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
    pub fn defaut(&self) -> Option<String> {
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
    stock::ecrire(&d)
}

pub fn lire(texte: &str) -> Result<Profil, String> {
    let d = stock::lire(texte)?;
    d.verifier(EXT)?;
    let id = d.tete().get("id").filter(|x| !x.is_empty()).ok_or("profil sans id")?;
    let mut p = Profil::de_section(id, d.tete())?;
    // Un calque illisible est oublié, le profil reste
    p.calque = d.tete().get("calque").and_then(|v| Calque::de_ligne(v).ok());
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
        return Profil { id: id.into(), nom: nom.into(), ferme: true, depart: [-x, -y], segments: s, calque: None };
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
    let mut p = Profil { id: id.into(), nom: nom.into(), ferme: true, depart, segments: Vec::new(), calque: None };
    let mut prec = depart;
    for g in s {
        if matches!(g, Segment::Ligne(q) if q == prec) {
            continue;
        }
        prec = g.fin();
        p.segments.push(g);
    }
    p
}

/// Une ellipse centrée de rayons `rx`, `ry`, en quatre quarts.
pub fn ellipse(id: &str, nom: &str, rx: f64, ry: f64) -> Profil {
    let (kx, ky) = (rx * K, ry * K);
    Profil {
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
    }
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
