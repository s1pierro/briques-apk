//! Le panneau Profils (la bibliothèque `Briques/profils`) et le mode Profil :
//! l'éditeur 2D du profil choisi, sur une grille en millimètres (voir
//! `crate::profil`). On modifie une copie de travail, qu'on enregistre ou
//! abandonne ; les briques gardent la copie des profils qu'elles reçoivent.
//!
//! Un doigt déplace la toile, deux la zooment (1.70). Une photo de
//! `Briques/calques` peut être posée en calque sous le profil, calée par deux
//! points de distance connue ; son réglage est gardé dans le fichier du profil.

use super::*;
use crate::profil::{Noeud, Profil, Segment, P};
use crate::reseau::{net, Plan};
use super::reseaux::{avec_alpha, pourcent, OPACITES_FOND};

pub(super) const PANNEAU_PROFILS: Id = id("panneau-profils");
const CHAMPS_PROFIL: Id = id("champs-profil");
const PRISES: Id = id("prises-profil");
const CORPS_PROFIL: Id = id("corps-profil");
const LIENS_PROFIL: Id = id("liens-profil");
const DOIGT_PROFIL: Id = id("doigt-profil");
const GRILLE_PROFIL: Id = id("grille-profil");
const RECADRER_PROFIL: Id = id("recadrer-profil");
/// Les poignées des courbes.
const POIGNEE: Color = [0x3B, 0x82, 0xF6, 255];

/// La copie de travail du profil choisi.
pub(super) struct CopieProfil {
    pub profil: Profil,
    pub modifie: bool,
}

/// Ce qui est choisi dans l'éditeur : un point (0 : le départ, `k` : la fin du
/// segment `k - 1`) ou un segment (pour un profil fermé qui ne revient pas à son
/// départ, le rang qui suit le dernier : le côté droit qui le referme).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum ChoixProfil {
    Point(usize),
    Segment(usize),
}

/// Ce qu'un doigt déplace : un point, une poignée (segment, 0 | 1), ou un point
/// du calage du calque (A : 0, B : 1).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Prise {
    Point(usize),
    Poignee(usize, usize),
    Calage(usize),
    /// Le point en attente d'insertion (2.50).
    Insertion,
}

/// Le cadrage d'une cellule Profil : le profil cadré, le centre (mm),
/// l'échelle (pixels par mm) et la toile à l'image dernière.
pub(super) struct VueProfil {
    pub id: String,
    pub centre: P,
    pub k: f64,
    pub toile: Rect,
}

/// Un doigt posé sur la toile, hors des points : un toucher bref choisit (ou
/// place un point du calage) ; glissé, il déplace la vue, ou le calque.
pub(super) struct DoigtProfil {
    f: CelluleId,
    dernier: (f32, f32),
}

/// La toile d'une cellule Profil de contenu `c` : le haut de la cellule.
fn toile_profil(c: Rect, dp: f32) -> Rect {
    let haut = if c.h > 300.0 * dp { (c.h * 0.6).round() } else { (c.h * 0.5).round() };
    Rect::new(c.x, c.y, c.w, haut)
}


/// Les pas de grille proposés, en mm.
const PAS: [f64; 6] = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0];

/// Un geste de l'éditeur ou du panneau.
enum GesteProfil {
    SupprimerPoint(usize),
    /// Retirer le point avec ses deux segments, en mode ouvert (2.70).
    RetirerSommet(usize),
    /// Supprimer le segment, en mode ouvert (2.70).
    SupprimerSegment(usize),
    Basculer(usize),
    /// Ouvrir l'insertion d'un point sur le segment (2.50).
    OuvrirInsertion(usize),
    /// La distance du point à insérer (mm).
    DistanceInsertion(f64),
    /// Valider l'insertion.
    Inserer(usize),
    RenoncerInsertion,
    Fermer(bool),
    Pas(f64),
    Recadrer,
    Enregistrer,
    Abandonner,
    Calque(calques::GesteCalque),
    /// Ouvrir (ou fermer) la rubrique d'une forme.
    Forme(Option<Forme>),
    /// Le centre de la forme : celui de la vue, ou l'origine.
    CentreForme(bool),
    /// Remplacer le contour par la forme.
    Remplacer,
    /// Ajouter la forme au profil, comme un tracé de plus (2.80).
    AjouterForme,
    /// Le type d'un point (2.00).
    TypeNoeud(usize, Noeud),
    /// La construction du verse en calque (6.80) : montrée ou masquée, son
    /// opacité, le choix d'un slot de repère, l'origine, le plan du profil.
    FondVisible(bool),
    FondOpacite(f64),
    FondChoisir(bool),
    FondOrigine,
    FondPlan(Plan),
    /// Le plan vu de l'autre côté, ou remis à l'endroit (6.80.1).
    FondRenverser,
    /// Le plan d'une section du balayage d'un réseau (6.90) ; touché de
    /// nouveau, la liste des réseaux s'ouvre ou se ferme.
    FondSection,
    FondReseau(String),
    FondPlace(PlaceSection),
}

/// Les axes du monde que suivent x et y du profil dans le plan `plan` de la
/// construction en calque (6.80) : XZ comme l'extrusion (x → X, y → Z), XY
/// comme la révolution (x → X, y → Y), ZY (x → Z, y → Y). Renversé, le plan est
/// vu de l'autre côté, Y restant en haut (6.80.1) : XZ donne y → −Z (la vue
/// de dessus du réseau), XY x → −X, ZY x → −Z.
fn axes_plan(plan: Plan, renverse: bool) -> ([f64; 3], [f64; 3]) {
    let (u, v) = match plan {
        Plan::XY => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        Plan::XZ => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        Plan::ZY => ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
    };
    match (renverse, plan) {
        (false, _) => (u, v),
        (true, Plan::XZ) => (u, v.map(|x: f64| -x)),
        (true, _) => (u.map(|x: f64| -x), v),
    }
}

/// Le nom d'un plan du calque de construction, dans l'atelier.
fn nom_plan(plan: Plan) -> &'static str {
    match plan {
        Plan::XZ => "XZ · extrusion",
        Plan::XY => "XY · révolution",
        Plan::ZY => "ZY",
    }
}

/// L'ordre des plans proposés.
const PLANS_PROFIL: [Plan; 3] = [Plan::XZ, Plan::XY, Plan::ZY];

/// Le plan d'une section du balayage d'un réseau, pour y poser la construction
/// en calque sous le profil (6.90) : la toile prend le repère que le balayage
/// donne au profil à cette place.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PlanSection {
    pub reseau: String,
    pub place: PlaceSection,
}

/// Où, le long du chemin : le départ ou l'arrivée (la section de base, sans
/// rotation ni échelle), une section du réseau (sa place, son échelle, sa
/// rotation), ou une place en %.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PlaceSection {
    Depart,
    Arrivee,
    Section(usize),
    Pourcent(f64),
}

impl PlaceSection {
    pub fn code(self) -> String {
        match self {
            PlaceSection::Depart => "depart".into(),
            PlaceSection::Arrivee => "arrivee".into(),
            PlaceSection::Section(i) => format!("{}", i + 1),
            PlaceSection::Pourcent(p) => format!("{}%", net(p)),
        }
    }

    pub fn de_code(t: &str) -> Option<PlaceSection> {
        match t {
            "depart" | "départ" => Some(PlaceSection::Depart),
            "arrivee" | "arrivée" => Some(PlaceSection::Arrivee),
            _ if t.ends_with('%') => lire_nombre(t.trim_end_matches('%')).ok().filter(|p| (0.0..=100.0).contains(p)).map(PlaceSection::Pourcent),
            _ => t.parse::<usize>().ok().and_then(|k| k.checked_sub(1)).map(PlaceSection::Section),
        }
    }
}

/// Le profil posé dans le repère du calque : son origine (mm) et les axes que
/// suivent x et y (en mm du repère par mm du profil).
#[derive(Clone, Copy, Debug)]
struct Cadre {
    o: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
}

fn scal(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Cadre {
    /// Un point du repère (mm), ramené dans le profil.
    fn profil(&self, x: [f64; 3]) -> P {
        let d = [x[0] - self.o[0], x[1] - self.o[1], x[2] - self.o[2]];
        [scal(self.a, d) / scal(self.a, self.a).max(1e-12), scal(self.b, d) / scal(self.b, self.b).max(1e-12)]
    }
}

/// Les formes cotées qui remplacent le contour d'un profil (1.90).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Forme {
    Cercle,
    Ellipse,
    Rectangle,
    Oblong,
    Polygone,
}

impl Forme {
    const TOUTES: [Forme; 5] = [Forme::Cercle, Forme::Ellipse, Forme::Rectangle, Forme::Oblong, Forme::Polygone];

    fn nom(self) -> &'static str {
        match self {
            Forme::Cercle => "Cercle",
            Forme::Ellipse => "Ellipse",
            Forme::Rectangle => "Rectangle",
            Forme::Oblong => "Oblong",
            Forme::Polygone => "Polygone",
        }
    }

    fn de_nom(t: &str) -> Option<Forme> {
        Forme::TOUTES.into_iter().find(|f| f.nom().eq_ignore_ascii_case(t))
    }

    /// Le libellé de ses cotes, et leur nombre.
    fn cotes(self) -> (&'static str, usize) {
        match self {
            Forme::Cercle => ("Ø", 1),
            Forme::Ellipse | Forme::Oblong => ("l × h", 2),
            Forme::Rectangle => ("l × h × r", 3),
            Forme::Polygone => ("côtés · Ø", 2),
        }
    }
}

/// Une forme en cours de réglage : ses cotes (mm ; le nombre de côtés d'un
/// polygone) et son centre.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct FormeProfil {
    forme: Forme,
    v: [f64; 3],
    centre: P,
}

impl FormeProfil {
    /// Une forme aux cotes de la boîte du profil `p`.
    fn pour(forme: Forme, p: &Profil) -> FormeProfil {
        let (min, max) = p.boite();
        let arrondi = |x: f64| if x.is_finite() && x > 1e-6 { (x * 100.0).round() / 100.0 } else { 20.0 };
        let (w, h) = (arrondi(max[0] - min[0]), arrondi(max[1] - min[1]));
        let v = match forme {
            Forme::Cercle => [w.max(h), 0.0, 0.0],
            Forme::Ellipse | Forme::Oblong => [w, h, 0.0],
            Forme::Rectangle => [w, h, 0.0],
            Forme::Polygone => [6.0, w.max(h), 0.0],
        };
        FormeProfil { forme, v, centre: [0.0; 2] }
    }

    /// Le contour de la forme (id et nom vides).
    fn contour(&self) -> Result<Profil, String> {
        let [a, b, c] = self.v;
        let positif = |x: f64, quoi: &str| if x > 0.0 && x.is_finite() { Ok(x) } else { Err(format!("{quoi} : un nombre positif")) };
        let mut p = match self.forme {
            Forme::Cercle => {
                let d = positif(a, "diamètre")?;
                crate::profil::ellipse("", "", d / 2.0, d / 2.0)
            }
            Forme::Ellipse => crate::profil::ellipse("", "", positif(a, "largeur")? / 2.0, positif(b, "hauteur")? / 2.0),
            Forme::Rectangle => {
                let (l, h) = (positif(a, "largeur")?, positif(b, "hauteur")?);
                if !(c >= 0.0) {
                    return Err("rayon : positif ou nul".into());
                }
                crate::profil::rectangle("", "", l, h, c.min(l / 2.0).min(h / 2.0))
            }
            Forme::Oblong => {
                let (l, h) = (positif(a, "largeur")?, positif(b, "hauteur")?);
                crate::profil::rectangle("", "", l, h, l.min(h) / 2.0)
            }
            Forme::Polygone => {
                if a.fract() != 0.0 || !(3.0..=64.0).contains(&a) {
                    return Err("côtés : un entier de 3 à 64".into());
                }
                crate::profil::polygone("", "", a as usize, positif(b, "diamètre")?)
            }
        };
        p.decaler(self.centre);
        Ok(p)
    }
}

/// `x` sur la grille de pas `pas`, sans reste de calcul ni « -0 ».
fn sur_grille(x: f64, pas: f64) -> f64 {
    ((x / pas).round() * pas * 1e6).round() / 1e6 + 0.0
}

fn milieu(a: P, b: P) -> P {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

fn entre(a: P, b: P, t: f64) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Les points d'un segment parti de `a`, pour le dessiner.
fn trace(a: P, g: &Segment) -> Vec<P> {
    match g {
        Segment::Ligne(p) => vec![a, *p],
        Segment::Saut(_) => Vec::new(),
        Segment::Courbe(c1, c2, p) => (0..=24)
            .map(|k| {
                let t = k as f64 / 24.0;
                let u = 1.0 - t;
                let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                [w0 * a[0] + w1 * c1[0] + w2 * c2[0] + w3 * p[0], w0 * a[1] + w1 * c1[1] + w2 * c2[1] + w3 * p[1]]
            })
            .collect(),
    }
}

/// Le point du côté (a, g) au paramètre t.
fn point_cote(a: P, g: &Segment, t: f64) -> P {
    match g {
        Segment::Ligne(b) | Segment::Saut(b) => entre(a, *b, t),
        Segment::Courbe(c1, c2, b) => {
            let u = 1.0 - t;
            let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            [w0 * a[0] + w1 * c1[0] + w2 * c2[0] + w3 * b[0], w0 * a[1] + w1 * c1[1] + w2 * c2[1] + w3 * b[1]]
        }
    }
}

/// Les longueurs cumulées du côté (a, g), en mm, pour t = k / N (2.50).
fn longueurs_cote(a: P, g: &Segment) -> Vec<f64> {
    const N: usize = 256;
    let mut l = vec![0.0];
    let mut q0 = a;
    for k in 1..=N {
        let q = point_cote(a, g, k as f64 / N as f64);
        l.push(l[k - 1] + ((q[0] - q0[0]).powi(2) + (q[1] - q0[1]).powi(2)).sqrt());
        q0 = q;
    }
    l
}

/// Le paramètre t du côté qui se trouve à la distance `d` (mm) de son début,
/// mesurée le long du côté.
fn t_de_distance(l: &[f64], d: f64) -> f64 {
    let n = l.len() - 1;
    let d = d.clamp(0.0, l[n]);
    let k = l.partition_point(|x| *x < d).clamp(1, n);
    let (l0, l1) = (l[k - 1], l[k]);
    let f = if l1 > l0 { (d - l0) / (l1 - l0) } else { 0.0 };
    ((k - 1) as f64 + f) / n as f64
}

/// La distance, le long du côté, de son point le plus proche de `q`.
fn distance_proche(a: P, g: &Segment, l: &[f64], q: P) -> f64 {
    let n = l.len() - 1;
    let mut best = (f64::MAX, 0.0);
    for k in 0..=n {
        let c = point_cote(a, g, k as f64 / n as f64);
        let e = (c[0] - q[0]).powi(2) + (c[1] - q[1]).powi(2);
        if e < best.0 {
            best = (e, l[k]);
        }
    }
    best.1
}

/// Les côtés du profil : (point de départ, segment) ; un profil fermé qui ne
/// revient pas à son départ y gagne le côté droit qui le referme.
///
/// Les sauts (2.70) y gardent leur rang sans se dessiner ni se prendre ; les
/// côtés qui referment les tracés viennent après les segments, dans l'ordre
/// des tracés (`fermetures`).
fn cotes(p: &Profil) -> Vec<(P, Segment)> {
    let mut l = Vec::new();
    let mut a = p.depart;
    for g in &p.segments {
        l.push((a, g.clone()));
        a = g.fin();
    }
    for (s, e) in fermetures(p) {
        l.push((p.point(e).unwrap_or_default(), Segment::Ligne(p.point(s).unwrap_or_default())));
    }
    l
}

/// Les tracés qu'un profil fermé referme par un côté droit (2.70).
fn fermetures(p: &Profil) -> Vec<(usize, usize)> {
    if !p.ferme {
        return Vec::new();
    }
    p.traces().into_iter().filter(|&(s, e)| e > s && !p.boucle_trace(s, e)).collect()
}

/// Les points qu'on peut prendre : tous, sauf le dernier d'un tracé quand il
/// revient au départ du tracé.
fn points_pris(p: &Profil) -> Vec<usize> {
    (0..p.nombre_points()).filter(|&k| p.rang(k) == k).collect()
}

/// Déplace le point `k` en `q` : les poignées qui y tiennent suivent, et le
/// départ entraîne la fin d'un profil qui y revient.
fn deplacer_point(p: &mut Profil, k: usize, q: P) {
    let Some(avant) = p.point(k) else { return };
    let d = [q[0] - avant[0], q[1] - avant[1]];
    let (s, e) = p.trace_de(k);
    // Le segment qui arrive : celui d'avant, ou le dernier du tracé bouclé ;
    // un saut ne fait que porter le premier point de son tracé
    let entrant = if k > s { Some(k - 1) } else if p.boucle_trace(s, e) { Some(e - 1) } else { None };
    if let Some(x) = p.point_mut(k) {
        *x = q;
    }
    if let Some(i) = entrant {
        match &mut p.segments[i] {
            Segment::Courbe(_, c2, fin) => {
                c2[0] += d[0];
                c2[1] += d[1];
                *fin = q;
            }
            Segment::Ligne(fin) | Segment::Saut(fin) => *fin = q,
        }
    }
    if k < e {
        if let Segment::Courbe(c1, ..) = &mut p.segments[k] {
            c1[0] += d[0];
            c1[1] += d[1];
        }
    }
}

/// Pose la poignée `j` (0 : la première) de la courbe `i` en `q`.
fn poser_poignee(p: &mut Profil, i: usize, j: usize, q: P) {
    if let Some(Segment::Courbe(c1, c2, _)) = p.segments.get_mut(i) {
        if j == 0 {
            *c1 = q;
        } else {
            *c2 = q;
        }
    }
}

/// Déplace le point `k` : les poignées suivent, puis chaque nœud se rectifie
/// selon son type (les automatiques d'après leurs voisins).
fn deplacer_noeud(p: &mut Profil, k: usize, q: P) {
    deplacer_point(p, k, q);
    p.ajuster_noeuds();
}

/// Pose une poignée ; l'autre poignée de son nœud suit le type du nœud. Tirer
/// la poignée d'un nœud automatique le rend lisse.
fn tirer_poignee(p: &mut Profil, i: usize, j: usize, q: P) {
    poser_poignee(p, i, j, q);
    let k = p.noeud_de_poignee(i, j);
    if p.noeud(k) == Noeud::Auto {
        p.poser_noeud(k, Noeud::Lisse);
    }
    p.ajuster_noeud(k, Some((i, j)));
}

/// Donne le type `t` au point `k` et rectifie ses poignées.
fn typer_noeud(p: &mut Profil, k: usize, t: Noeud) -> Result<(), String> {
    if !points_pris(p).contains(&k) {
        return Err(format!("pas de point {k}"));
    }
    p.poser_noeud(k, t);
    p.ajuster_noeud(k, None);
    Ok(())
}

/// La lettre d'un type sur la toile (rien pour libre).
fn lettre(t: Noeud) -> &'static str {
    match t {
        Noeud::Libre => "",
        Noeud::Lisse => "L",
        Noeud::Symetrique => "S",
        Noeud::Auto => "A",
    }
}

fn supprimer_point(p: &mut Profil, k: usize) -> Result<(), String> {
    supprimer_point_seul(p, k)?;
    p.ajuster_noeuds();
    Ok(())
}

fn supprimer_point_seul(p: &mut Profil, k: usize) -> Result<(), String> {
    if k >= p.nombre_points() {
        return Err("point inconnu".into());
    }
    let k = p.rang(k);
    let (s, _) = p.trace_de(k);
    let r = p.traces().iter().position(|x| x.0 == s).unwrap_or(0);
    let plusieurs = p.traces().len() > 1;
    let mut t = p.decouper();
    let x = &mut t[r];
    let boucle = x.boucle();
    let min = if p.ferme { 3 } else { 2 };
    if x.segments.len() + usize::from(!boucle) <= min {
        return Err(format!("{} {} garde au moins {min} points", if plusieurs { "un tracé" } else { "un profil" }, if p.ferme { "fermé" } else { "ouvert" }));
    }
    let m = k - s;
    if m == 0 {
        let g = x.segments.remove(0);
        x.depart = g.fin();
        if boucle {
            let d = x.depart;
            if let Some(g) = x.segments.last_mut() {
                *g.fin_mut() = d;
            }
        }
    } else {
        // Le segment qui y arrive disparaît ; celui qui en part part du point d'avant
        x.segments.remove(m - 1);
    }
    x.noeuds.remove(m);
    p.recomposer(t);
    Ok(())
}

/// Coupe le côté `i` en son milieu ; renvoie le rang du point ajouté.
/// Un point inséré dans une courbe y est symétrique (la courbe coupée en son
/// milieu y passe sans angle) ; ses voisins symétriques deviennent lisses, leur
/// poignée de ce côté étant raccourcie.
/// Insère un point sur le côté `i`, à la distance `d` (mm) de son début ; au
/// milieu de sa longueur sans `d` (2.50).
fn inserer_point(p: &mut Profil, i: usize, d: Option<f64>) -> Result<usize, String> {
    let (a, g) = cotes(p).get(i).cloned().ok_or("segment inconnu")?;
    let courbe = matches!(g, Segment::Courbe(..));
    let l = longueurs_cote(a, &g);
    let total = l[l.len() - 1];
    let d = d.unwrap_or(total / 2.0);
    if d <= 1e-6 || d >= total - 1e-6 {
        return Err(format!("le point doit tomber entre les deux bouts du segment (0 à {} mm)", fr(net((total * 100.0).round() / 100.0))));
    }
    let t = t_de_distance(&l, d);
    p.noeuds_pleins();
    let k = inserer_point_seul(p, i, t)?;
    // Dans une courbe, la coupe exacte donne deux poignées alignées : lisse les
    // garde telles quelles ; symétrique seulement si elles sont égales (2.50.1)
    let noeud = match (p.segments.get(k - 1), p.segments.get(k)) {
        (Some(Segment::Courbe(_, c2, m)), Some(Segment::Courbe(c1, _, _))) if courbe => {
            let (l0, l1) = (((m[0] - c2[0]).powi(2) + (m[1] - c2[1]).powi(2)).sqrt(), ((c1[0] - m[0]).powi(2) + (c1[1] - m[1]).powi(2)).sqrt());
            if (l0 - l1).abs() <= 1e-6 * l0.max(l1).max(1.0) { Noeud::Symetrique } else { Noeud::Lisse }
        }
        _ if courbe => Noeud::Lisse,
        _ => Noeud::Libre,
    };
    p.noeuds.insert(k, noeud);
    p.normaliser_noeuds();
    if courbe {
        for v in [k - 1, k + 1] {
            if p.noeud(v) == Noeud::Symetrique {
                p.poser_noeud(v, Noeud::Lisse);
            }
        }
    }
    p.ajuster_noeuds();
    Ok(k)
}

fn inserer_point_seul(p: &mut Profil, i: usize, t: f64) -> Result<usize, String> {
    let (a, g) = cotes(p).get(i).cloned().ok_or("segment inconnu")?;
    // Le côté qui referme un tracé : un segment droit de plus, au bout du tracé
    if i >= p.segments.len() {
        let (s, e) = *fermetures(p).get(i - p.segments.len()).ok_or("segment inconnu")?;
        let b = p.point(s).unwrap_or_default();
        p.segments.insert(e, Segment::Ligne(entre(a, b, t)));
        return Ok(e + 1);
    }
    match g {
        Segment::Saut(_) => return Err("segment inconnu".into()),
        Segment::Ligne(b) => {
            p.segments[i] = Segment::Ligne(entre(a, b, t));
            p.segments.insert(i + 1, Segment::Ligne(b));
        }
        Segment::Courbe(c1, c2, b) => {
            // de Casteljau au paramètre t
            let (p01, p12, p23) = (entre(a, c1, t), entre(c1, c2, t), entre(c2, b, t));
            let (p012, p123) = (entre(p01, p12, t), entre(p12, p23, t));
            let m = entre(p012, p123, t);
            p.segments[i] = Segment::Courbe(p01, p012, m);
            p.segments.insert(i + 1, Segment::Courbe(p123, p23, b));
        }
    }
    Ok(i + 1)
}

/// Le côté `i` droit devient une courbe (poignées au tiers et aux deux tiers),
/// une courbe devient droite.
fn basculer(p: &mut Profil, i: usize) -> Result<(), String> {
    let (a, g) = cotes(p).get(i).cloned().ok_or("segment inconnu")?;
    let nouveau = match g {
        Segment::Ligne(b) => Segment::Courbe(entre(a, b, 1.0 / 3.0), entre(a, b, 2.0 / 3.0), b),
        Segment::Courbe(_, _, b) => Segment::Ligne(b),
        Segment::Saut(_) => return Err("segment inconnu".into()),
    };
    if i >= p.segments.len() {
        // Le côté qui referme un tracé devient un segment écrit : le tracé boucle
        let (s, e) = *fermetures(p).get(i - p.segments.len()).ok_or("segment inconnu")?;
        p.noeuds_pleins();
        let t0 = p.noeuds[s];
        p.segments.insert(e, nouveau);
        p.noeuds.insert(e + 1, t0);
    } else {
        p.segments[i] = nouveau;
    }
    p.ajuster_noeuds();
    Ok(())
}

/// Largeur et hauteur du contour, en mm.
fn dimensions(p: &Profil) -> (f64, f64) {
    let l: Vec<P> = p.traces_points(0).concat();
    let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
    for q in &l {
        for i in 0..2 {
            min[i] = min[i].min(q[i]);
            max[i] = max[i].max(q[i]);
        }
    }
    if l.is_empty() {
        (0.0, 0.0)
    } else {
        (max[0] - min[0], max[1] - min[1])
    }
}

/// Une ligne de résumé : points, dimensions, droit / courbes.
fn resume(p: &Profil) -> String {
    let (l, h) = dimensions(p);
    let n = points_pris(p).len();
    let courbes = p.segments.iter().filter(|g| matches!(g, Segment::Courbe(..))).count();
    let t = p.traces().len();
    let traces = if t > 1 { format!(" · {t} tracés") } else { String::new() };
    format!("{n} points{} · {} × {} mm{traces}{}", if courbes > 0 { format!(", {courbes} courbe{}", if courbes > 1 { "s" } else { "" }) } else { String::new() }, fr(l), fr(h), if p.ferme { "" } else { " · ouvert" })
}

/// Un disque de rayon `r` centré en `e`.
fn disque(cx: &mut Cx, e: [f32; 2], r: f32, teinte: Color) {
    cx.dl.rrect(Rect::new(e[0] - r, e[1] - r, 2.0 * r, 2.0 * r), r, teinte);
}

/// La distance de `q` au segment `a`–`b`, à l'écran.
fn distance(q: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (q[0] - a[0] - t * dx).hypot(q[1] - a[1] - t * dy)
}

impl App {
    pub(super) fn bibliotheque_profils(&self) -> Vec<Arc<Profil>> {
        self.catalogue.as_ref().map(|c| c.profils.clone()).unwrap_or_default()
    }

    /// Le profil `id` tel qu'on le voit : la copie de travail si c'est lui, sinon
    /// celui de la bibliothèque.
    pub(super) fn profil_vu(&self, id: &str) -> Option<Arc<Profil>> {
        if let Some(c) = self.profil_copie.as_ref().filter(|c| c.profil.id == id) {
            return Some(Arc::new(c.profil.clone()));
        }
        self.catalogue.as_ref()?.profils.iter().find(|p| p.id == id).cloned()
    }

    /// Les briques du catalogue qui gardent une copie du profil `id`.
    fn usages_profil(&self, id: &str) -> Vec<String> {
        let Some(c) = self.catalogue.as_ref() else { return Vec::new() };
        c.briques().iter().filter(|b| b.csg.as_ref().is_some_and(|a| a.profil(id).is_some())).map(|b| b.nom.clone()).collect()
    }

    /// Choisit le profil `id` (rien : aucun) ; refusé tant que la copie de travail
    /// d'un autre a des modifications.
    fn choisir_profil(&mut self, id: Option<String>) -> Result<(), String> {
        let actuel = self.profil_copie.as_ref().map(|c| c.profil.id.clone());
        if actuel == id {
            return Ok(());
        }
        if let Some(c) = self.profil_copie.as_ref().filter(|c| c.modifie) {
            return Err(format!("« {} » a des modifications : Enregistrer ou Abandonner d'abord", c.profil.nom));
        }
        if !self.valider_saisie() {
            self.saisie = None;
        }
        self.profil_copie = match &id {
            Some(id) => Some(CopieProfil { profil: self.catalogue.as_ref().and_then(|c| c.profils.iter().find(|p| &p.id == id)).map(|p| p.as_ref().clone()).ok_or(format!("profil inconnu : {id}"))?, modifie: false }),
            None => None,
        };
        self.profil_choix = None;
        self.profil_forme = None;
        self.profil_insertion = None;
        self.jeter_profil = false;
        self.avis_profils = None;
        Ok(())
    }

    /// Applique `f` à la copie de travail ; elle est modifiée si le profil change.
    fn modifier_copie(&mut self, f: impl FnOnce(&mut Profil) -> Result<(), String>) -> Result<(), String> {
        let c = self.profil_copie.as_mut().ok_or("aucun profil choisi")?;
        let mut p = c.profil.clone();
        f(&mut p)?;
        // L'égalité des profils ignore le calque et les types : ils comptent ici
        if p != c.profil || p.calque != c.profil.calque || p.noeuds != c.profil.noeuds {
            c.profil = p;
            c.modifie = true;
        }
        Ok(())
    }

    /// Écrit le profil dans la bibliothèque et l'y remplace.
    fn garder_profil(&mut self, p: Profil) -> Result<(), String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        Stock::new(dossier).enregistrer_profil(&p)?;
        let c = self.catalogue.as_mut().ok_or("catalogue non lu")?;
        let p = Arc::new(p);
        match c.profils.iter_mut().find(|x| x.id == p.id) {
            Some(x) => *x = p,
            None => c.profils.push(p),
        }
        Ok(())
    }

    fn enregistrer_profil(&mut self) -> Result<String, String> {
        let c = self.profil_copie.as_ref().ok_or("aucun profil choisi")?;
        let p = c.profil.clone();
        self.garder_profil(p.clone())?;
        if let Some(c) = self.profil_copie.as_mut() {
            c.modifie = false;
        }
        let n = self.usages_profil(&p.id).len();
        Ok(if n == 0 { format!("« {} » enregistré.", p.nom) } else { format!("« {} » enregistré ; {n} brique{} en garde{} l'ancienne copie (Mettre à jour le profil, dans la Recette).", p.nom, if n > 1 { "s" } else { "" }, if n > 1 { "nt" } else { "" }) })
    }

    fn abandonner_profil(&mut self) -> Result<(), String> {
        let id = self.profil_copie.as_ref().map(|c| c.profil.id.clone()).ok_or("aucun profil choisi")?;
        let p = self.catalogue.as_ref().and_then(|c| c.profils.iter().find(|p| p.id == id)).map(|p| p.as_ref().clone()).ok_or(format!("profil {id} absent de la bibliothèque"))?;
        if !self.valider_saisie() {
            self.saisie = None;
        }
        self.profil_copie = Some(CopieProfil { profil: p, modifie: false });
        self.profil_choix = None;
        self.profil_insertion = None;
        Ok(())
    }

    /// Un nouveau profil (un carré de 20 mm), enregistré et choisi aussitôt.
    fn nouveau_profil(&mut self) -> Result<String, String> {
        let id = format!("pf-{}", base36(maintenant_ms()));
        let n = self.catalogue.as_ref().map_or(0, |c| c.profils.len()) + 1;
        if self.profil_copie.as_ref().is_some_and(|c| c.modifie) {
            return Err("le profil choisi a des modifications : Enregistrer ou Abandonner d'abord".into());
        }
        self.garder_profil(crate::profil::rectangle(&id, &format!("profil {n}"), 20.0, 20.0, 0.0))?;
        self.choisir_profil(Some(id.clone()))?;
        Ok(id)
    }

    /// Une copie du profil choisi, enregistrée et choisie.
    fn copier_profil(&mut self) -> Result<String, String> {
        let c = self.profil_copie.as_ref().ok_or("aucun profil choisi")?;
        if c.modifie {
            return Err("Enregistrer ou Abandonner les modifications avant de copier".into());
        }
        let mut p = c.profil.clone();
        p.id = format!("pf-{}", base36(maintenant_ms()));
        p.nom = format!("{} (copie)", p.nom);
        let id = p.id.clone();
        self.garder_profil(p)?;
        self.choisir_profil(Some(id.clone()))?;
        Ok(id)
    }

    /// Met le profil choisi à la corbeille ; les briques gardent leur copie.
    fn supprimer_profil(&mut self) -> Result<String, String> {
        let p = self.profil_copie.as_ref().map(|c| c.profil.clone()).ok_or("aucun profil choisi")?;
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let dest = Stock::new(dossier).jeter_profil(&p.id)?;
        if let Some(c) = self.catalogue.as_mut() {
            c.profils.retain(|x| x.id != p.id);
        }
        self.profil_copie = None;
        self.profil_choix = None;
        self.jeter_profil = false;
        Ok(format!("« {} » mis à la corbeille ({})", p.nom, dest.display()))
    }

    /// Un champ du panneau Profils ou du mode Profil (l'étape de la saisie : l'id
    /// du profil).
    pub(super) fn modifier_profil(&mut self, id: &str, champ: &Champ, texte: &str) -> Result<(), String> {
        if self.profil_copie.as_ref().map(|c| c.profil.id.as_str()) != Some(id) {
            return Err("ce profil n'est plus choisi".into());
        }
        let t = texte.trim();
        match champ {
            Champ::NomProfil => {
                if t.is_empty() {
                    return Err("un profil a besoin d'un nom".into());
                }
                let t = t.to_string();
                self.modifier_copie(|p| {
                    p.nom = t;
                    Ok(())
                })
            }
            Champ::PointProfil(axe) => {
                let x = lire_nombre(t)?;
                let Some(ChoixProfil::Point(k)) = self.profil_choix else { return Err("aucun point choisi".into()) };
                let axe = *axe;
                self.modifier_copie(|p| {
                    let mut q = p.point(k).ok_or("point inconnu")?;
                    q[axe.min(1)] = x;
                    deplacer_noeud(p, k, q);
                    Ok(())
                })
            }
            Champ::ControleProfil(j, axe) => {
                let x = lire_nombre(t)?;
                let Some(ChoixProfil::Segment(i)) = self.profil_choix else { return Err("aucun segment choisi".into()) };
                let (j, axe) = (*j, *axe);
                self.modifier_copie(|p| {
                    let mut q = p.poignee(i, j).ok_or("ce segment n'est pas une courbe")?;
                    q[axe.min(1)] = x;
                    tirer_poignee(p, i, j, q);
                    Ok(())
                })
            }
            Champ::Calage => {
                let d = lire_nombre(t)?;
                self.appliquer_calage(d)
            }
            Champ::InsertionProfil => {
                let x = lire_nombre(t)?;
                let ins = self.profil_insertion.as_mut().ok_or("aucune insertion en cours")?;
                ins.1 = x.max(0.0);
                Ok(())
            }
            Champ::FormeProfil(k) => {
                let x = lire_nombre(t)?;
                let mut fp = self.profil_forme.ok_or("aucune forme")?;
                match k {
                    0..=2 => fp.v[*k] = x,
                    _ => fp.centre[(k - 3).min(1)] = x,
                }
                // Une cote qui ne donne pas de forme est refusée à la saisie
                fp.contour()?;
                self.profil_forme = Some(fp);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn geste_profil(&mut self, f: CelluleId, g: GesteProfil) -> Result<Option<String>, String> {
        if !self.valider_saisie() {
            self.saisie = None;
        }
        match g {
            GesteProfil::SupprimerPoint(k) => {
                self.modifier_copie(|p| supprimer_point(p, k))?;
                self.profil_choix = None;
            }
            GesteProfil::RetirerSommet(k) => {
                self.modifier_copie(|p| {
                    p.retirer_sommet(k)?;
                    p.ajuster_noeuds();
                    Ok(())
                })?;
                self.profil_choix = None;
            }
            GesteProfil::SupprimerSegment(i) => {
                self.modifier_copie(|p| {
                    p.couper_segment(i)?;
                    p.ajuster_noeuds();
                    Ok(())
                })?;
                self.profil_choix = None;
            }
            GesteProfil::Basculer(i) => self.modifier_copie(|p| basculer(p, i))?,
            GesteProfil::OuvrirInsertion(i) => {
                let p = self.profil_copie.as_ref().map(|c| c.profil.clone()).ok_or("aucun profil choisi")?;
                let (a, g) = cotes(&p).get(i).cloned().ok_or("segment inconnu")?;
                let l = longueurs_cote(a, &g);
                self.profil_insertion = Some((i, l[l.len() - 1] / 2.0));
            }
            GesteProfil::DistanceInsertion(d) => {
                if let Some(x) = self.profil_insertion.as_mut() {
                    x.1 = d;
                }
            }
            GesteProfil::Inserer(i) => {
                let d = self.profil_insertion.filter(|x| x.0 == i).map(|x| x.1);
                let mut k = 0;
                self.modifier_copie(|p| {
                    k = inserer_point(p, i, d)?;
                    Ok(())
                })?;
                self.profil_insertion = None;
                self.profil_choix = Some(ChoixProfil::Point(k));
            }
            GesteProfil::RenoncerInsertion => self.profil_insertion = None,
            GesteProfil::Fermer(x) => {
                self.modifier_copie(|p| {
                    p.ferme = x;
                    p.ajuster_noeuds();
                    Ok(())
                })?;
                self.profil_choix = None;
            }
            GesteProfil::Pas(x) => self.profil_pas = x,
            GesteProfil::Recadrer => {
                self.profil_vues.remove(&f);
            }
            // La disquette qui s'efface dit assez que c'est enregistré ; reste
            // l'avis des briques qui gardent l'ancienne copie (2.40)
            GesteProfil::Enregistrer => {
                let m = self.enregistrer_profil()?;
                let id = self.profil_copie.as_ref().map(|c| c.profil.id.clone()).unwrap_or_default();
                if !self.usages_profil(&id).is_empty() {
                    return Ok(Some(m));
                }
            }
            GesteProfil::Abandonner => self.abandonner_profil()?,
            GesteProfil::Calque(c) => self.geste_calque_profil(f, c)?,
            GesteProfil::FondVisible(oui) => {
                let c = self.cellules.get_mut(&f).ok_or("pas de cellule")?;
                match (&mut c.fond, oui) {
                    (Some(fd), _) => fd.visible = oui,
                    (None, true) => c.fond = Some(super::reseaux::Fond { visible: true, opacite: 0.35, slot: None, plan: Plan::XZ, renverse: false, section: None }),
                    (None, false) => {}
                }
                if !oui {
                    self.profil_choix_slot = false;
                }
            }
            GesteProfil::FondOpacite(x) => {
                if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                    fd.opacite = x.clamp(0.05, 1.0);
                }
            }
            GesteProfil::FondChoisir(oui) => {
                if oui && self.slots_fond(f).is_empty() {
                    return Err("aucun slot dans la construction de cette cellule".into());
                }
                self.profil_choix_slot = oui;
            }
            GesteProfil::FondOrigine => {
                if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                    fd.slot = None;
                }
                self.profil_choix_slot = false;
            }
            GesteProfil::FondPlan(plan) => {
                if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                    if fd.plan != plan || fd.section.is_some() {
                        fd.plan = plan;
                        fd.renverse = false;
                        fd.section = None;
                    }
                }
                self.profil_fond_liste = false;
            }
            GesteProfil::FondSection => {
                let deja = self.cellules.get(&f).and_then(|c| c.fond.as_ref()).is_some_and(|x| x.section.is_some());
                if deja {
                    self.profil_fond_liste = !self.profil_fond_liste;
                    return Ok(None);
                }
                // D'abord le réseau en cours d'édition, sinon le premier qui se balaie
                let mut ids: Vec<String> = self.reseau_copie.iter().map(|c| c.reseau.id.clone()).collect();
                ids.extend(self.bibliotheque_reseaux().iter().map(|r| r.id.clone()));
                let id = ids.into_iter().find(|id| self.reseau_vu(id).is_some_and(|r| crate::tubulure::reperes(&r, &[0.0], 12).is_ok())).ok_or("aucun réseau en chaîne dans la bibliothèque")?;
                if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                    fd.section = Some(PlanSection { reseau: id, place: PlaceSection::Depart });
                }
            }
            GesteProfil::FondReseau(id) => {
                let r = self.reseau_vu(&id).ok_or(format!("réseau inconnu : {id}"))?;
                crate::tubulure::reperes(&r, &[0.0], 12).map_err(|e| format!("« {} » : {e}", r.nom))?;
                if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                    fd.section = Some(PlanSection { reseau: id, place: PlaceSection::Depart });
                }
                self.profil_fond_liste = false;
            }
            GesteProfil::FondPlace(place) => {
                if let Some(ps) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()).and_then(|x| x.section.as_mut()) {
                    ps.place = place;
                }
            }
            GesteProfil::FondRenverser => {
                if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                    fd.renverse = !fd.renverse;
                }
            }
            GesteProfil::Forme(x) => {
                let p = self.profil_copie.as_ref().map(|c| c.profil.clone()).ok_or("aucun profil choisi")?;
                self.profil_forme = x.map(|forme| match self.profil_forme {
                    // Le centre reste d'une forme à l'autre
                    Some(fp) => FormeProfil { forme, centre: fp.centre, ..FormeProfil::pour(forme, &p) },
                    None => FormeProfil::pour(forme, &p),
                });
            }
            GesteProfil::CentreForme(vue) => {
                let c = if vue { self.profil_vues.get(&f).map_or([0.0; 2], |v| v.centre) } else { [0.0; 2] };
                if let Some(fp) = self.profil_forme.as_mut() {
                    fp.centre = c.map(|x| (x * 100.0).round() / 100.0 + 0.0);
                }
            }
            GesteProfil::Remplacer => self.remplacer_contour()?,
            GesteProfil::AjouterForme => self.ajouter_forme()?,
            GesteProfil::TypeNoeud(k, t) => self.modifier_copie(|p| typer_noeud(p, k, t))?,
        }
        Ok(None)
    }

    /// Remplace le contour du profil choisi par la forme en réglage ; le nom,
    /// l'id et le calque restent.
    fn remplacer_contour(&mut self) -> Result<(), String> {
        let n = self.profil_forme.ok_or("aucune forme")?.contour()?;
        self.modifier_copie(|p| {
            p.depart = n.depart;
            p.segments = n.segments;
            p.noeuds = n.noeuds;
            p.ferme = true;
            Ok(())
        })?;
        self.profil_choix = None;
        Ok(())
    }

    /// Ajoute la forme en réglage au profil choisi, comme un tracé de plus
    /// (2.80) : dans un contour fermé, elle y fait un trou.
    fn ajouter_forme(&mut self) -> Result<(), String> {
        let n = self.profil_forme.ok_or("aucune forme")?.contour()?;
        self.modifier_copie(|p| {
            let mut t = p.decouper();
            t.extend(n.decouper());
            p.recomposer(t);
            Ok(())
        })?;
        self.profil_choix = None;
        Ok(())
    }

    /// Un geste de la rubrique Calque de l'éditeur de profil.
    fn geste_calque_profil(&mut self, f: CelluleId, g: calques::GesteCalque) -> Result<(), String> {
        use calques::GesteCalque as G;
        match g {
            G::Liste(x) => self.calque_liste = if x { Some(self.lister_calques()?) } else { None },
            G::Choisir(nom) => {
                self.poser_calque(f, &nom)?;
                self.calque_liste = None;
            }
            G::Retirer => {
                self.modifier_copie(|p| {
                    p.calque = None;
                    Ok(())
                })?;
                self.profil_calage = None;
                self.profil_deplacer = false;
            }
            G::Opacite(x) => self.modifier_calque(|c| c.opacite = x)?,
            G::Masquer(x) => self.calque_masque = x,
            G::Tourner => self.modifier_calque(|c| c.angle = crate::profil::angle_net(c.angle + 90.0))?,
            G::Miroir => self.modifier_calque(|c| c.retourner())?,
            G::Cadrer => self.cadrer_calque(f)?,
            G::Caler(x) => {
                self.profil_calage = x.then(Vec::new);
                self.profil_deplacer = false;
                self.calque_masque = false;
            }
            G::Horizontale(x) => self.calage_horizontale = x,
            G::Origine(x) => self.calage_origine = x,
            G::Deplacer(x) => {
                self.profil_deplacer = x;
                if x {
                    self.profil_calage = None;
                    self.calque_masque = false;
                }
            }
        }
        Ok(())
    }

    /// Pose la photo `nom` en calque sous le profil choisi : centrée sur la vue
    /// de la cellule `f`, de la largeur qu'on y voit (un ancien calque garde sa
    /// place et sa taille).
    fn poser_calque(&mut self, f: CelluleId, nom: &str) -> Result<(), String> {
        self.oublier_echec(nom);
        let (centre, largeur) = self.profil_vues.get(&f).map_or(([0.0; 2], 100.0), |v| (v.centre, (v.toile.w as f64 / v.k * 0.9).max(1e-3)));
        self.modifier_copie(|p| {
            p.calque = Some(match p.calque.take() {
                Some(c) => crate::profil::Calque { fichier: nom.to_string(), ..c },
                None => crate::profil::Calque { fichier: nom.to_string(), centre, largeur, angle: 0.0, opacite: 0.5, miroir: false },
            });
            Ok(())
        })?;
        self.calque_masque = false;
        self.demander_photo(nom);
        Ok(())
    }

    fn modifier_calque(&mut self, g: impl FnOnce(&mut crate::profil::Calque)) -> Result<(), String> {
        self.modifier_copie(|p| {
            let c = p.calque.as_mut().ok_or("aucun calque")?;
            g(c);
            Ok(())
        })
    }

    /// Cadre la photo du calque dans la toile de la cellule `f`.
    fn cadrer_calque(&mut self, f: CelluleId) -> Result<(), String> {
        let c = self.profil_copie.as_ref().and_then(|c| c.profil.calque.clone()).ok_or("aucun calque")?;
        let ph = self.photo_de(&c.fichier).ok_or("photo pas encore lue")?;
        let (min, max) = calques::boite_plan(&c.coins(ph.w as f64, ph.h as f64)).ok_or("photo vide")?;
        let v = self.profil_vues.get_mut(&f).ok_or("pas de vue")?;
        let t = v.toile;
        v.centre = milieu(min, max);
        v.k = ((t.w as f64 / (max[0] - min[0]).max(1e-6)).min(t.h as f64 / (max[1] - min[1]).max(1e-6)) * 0.95).clamp(1e-3, 1e4);
        Ok(())
    }

    /// Cale le calque : A et B posés, `d` leur distance réelle en mm. La vue des
    /// cellules suit la photo, qui reste ainsi en place à l'écran.
    fn appliquer_calage(&mut self, d: f64) -> Result<(), String> {
        let pts = self.profil_calage.clone().filter(|l| l.len() == 2).ok_or("placer d'abord les points A et B sur la photo")?;
        let r = crate::profil::Recalage::new(pts[0], pts[1], d, self.calage_horizontale, self.calage_origine)?;
        self.modifier_copie(|p| {
            let c = p.calque.as_ref().ok_or("aucun calque")?;
            p.calque = Some(c.caler(&r));
            Ok(())
        })?;
        let id = self.profil_copie.as_ref().map(|c| c.profil.id.clone()).unwrap_or_default();
        for v in self.profil_vues.values_mut().filter(|v| v.id == id) {
            v.centre = r.appliquer(v.centre);
            v.k = (v.k / r.facteur).clamp(1e-3, 1e4);
        }
        self.profil_calage = None;
        Ok(())
    }

    /// Le calque de construction de la cellule Profil `f`, s'il est montré et
    /// que le verse a une construction (6.80).
    fn fond_profil(&self, f: CelluleId) -> Option<&super::reseaux::Fond> {
        let fd = self.cellules.get(&f)?.fond.as_ref().filter(|x| x.visible)?;
        self.verse_de(f).filter(|v| !v.assemblage.instances.is_empty() || v.edition.is_some())?;
        Some(fd)
    }

    /// Le repère de la section `s` (dans celui du réseau, en mm) et ce qu'il est
    /// (6.90) : comme le balayage pose le profil à cette place.
    fn cadre_section(&self, s: &PlanSection) -> Result<(Cadre, String), String> {
        let r = self.reseau_vu(&s.reseau).ok_or(format!("réseau inconnu : {}", s.reseau))?;
        let (pct, echelle, rotation, quoi) = match s.place {
            PlaceSection::Depart => (0.0, 1.0, 0.0, "au départ".to_string()),
            PlaceSection::Arrivee => (100.0, 1.0, 0.0, "à l'arrivée".to_string()),
            PlaceSection::Section(i) => {
                let x = r.sections.get(i).ok_or(format!("« {} » n'a pas de section {}", r.nom, i + 1))?;
                (x.position, x.echelle, x.rotation, format!("section {} à {} %", i + 1, fr(net(x.position))))
            }
            PlaceSection::Pourcent(p) => (p, 1.0, 0.0, format!("à {} %", fr(net(p)))),
        };
        let rep = crate::tubulure::reperes(&r, &[pct / 100.0], 12).map_err(|e| format!("« {} » : {e}", r.nom))?;
        let (o, u, v) = rep[0];
        let e = if echelle.abs() > 1e-9 { echelle } else { 1.0 };
        let (sn, cs) = rotation.to_radians().sin_cos();
        let a: [f64; 3] = std::array::from_fn(|i| (u[i] * cs + v[i] * sn) * e);
        let b: [f64; 3] = std::array::from_fn(|i| (v[i] * cs - u[i] * sn) * e);
        let mut t = format!("plan de « {} », {quoi}", r.nom);
        if (e - 1.0).abs() > 1e-9 {
            t += &format!(", échelle {}", fr(net(e)));
        }
        if rotation.abs() > 1e-9 {
            t += &format!(", rotation {} °", fr(net(rotation)));
        }
        Ok((Cadre { o, a, b }, t))
    }

    /// Le cadre du profil dans le repère du calque de la cellule `f` : un plan
    /// d'axes, ou celui d'une section (6.90) ; rien sans calque montré.
    fn cadre_fond_profil(&self, f: CelluleId) -> Option<Result<(Cadre, String), String>> {
        let fd = self.fond_profil(f)?;
        Some(match &fd.section {
            Some(s) => self.cadre_section(s),
            None => {
                let (a, b) = axes_plan(fd.plan, fd.renverse);
                Ok((Cadre { o: [0.0; 3], a, b }, format!("plan {}{}", nom_plan(fd.plan), if fd.renverse { " renversé" } else { "" })))
            }
        })
    }

    /// La vue 3D du calque de construction sous la toile de la cellule Profil
    /// `f` (6.80) : la toile, sa matrice et l'œil ; rien sans profil choisi ou
    /// sans calque montré.
    pub(super) fn vue_fond_profil(&self, f: CelluleId) -> Option<(Rect, Mat4, [f32; 3])> {
        self.profil_copie.as_ref()?;
        let (c, _) = self.cadre_fond_profil(f)?.ok()?;
        let v = self.profil_vues.get(&f)?;
        // x = a·(X − o) / |a|² : les axes divisés par leur carré, le centre décalé
        let ua = c.a.map(|x| x / scal(c.a, c.a).max(1e-12));
        let ub = c.b.map(|x| x / scal(c.b, c.b).max(1e-12));
        let centre = [v.centre[0] + scal(ua, c.o), v.centre[1] + scal(ub, c.o)];
        let (m, oeil) = super::reseaux::vue_plan(ua, ub, centre, v.k, v.toile);
        Some((v.toile, m, oeil))
    }

    /// Les slots du calque de construction de la cellule `f`, dans le plan du
    /// profil (mm) : (rang dans `slots_fond`, place).
    fn slots_fond_profil(&self, f: CelluleId) -> Vec<(usize, P)> {
        let Some(Ok((c, _))) = self.cadre_fond_profil(f) else { return Vec::new() };
        self.slots_fond(f).iter().enumerate().map(|(i, s)| (i, c.profil(s.3))).collect()
    }

    /// Un toucher bref en (`x`, `y`) sur la toile de la cellule `f` : un point du
    /// calage en cours, le slot de repère du calque de construction pendant son
    /// choix, sinon le côté le plus proche choisi.
    fn toucher_profil(&mut self, f: CelluleId, x: f32, y: f32, dp: f32) {
        let Some(v) = self.profil_vues.get(&f) else { return };
        let (t, centre, k) = (v.toile, v.centre, v.k);
        self.active = f;
        if let Some(l) = self.profil_calage.as_mut() {
            if l.len() < 2 {
                l.push([centre[0] + (x - t.cx()) as f64 / k, centre[1] - (y - t.cy()) as f64 / k]);
            }
            return;
        }
        let ecran = |q: P| -> [f32; 2] { [t.cx() + ((q[0] - centre[0]) * k) as f32, t.cy() - ((q[1] - centre[1]) * k) as f32] };
        if self.profil_choix_slot && self.fond_profil(f).is_some() {
            let proche = self.slots_fond_profil(f).into_iter().map(|(i, q)| {
                let e = ecran(q);
                (i, ((e[0] - x).powi(2) + (e[1] - y).powi(2)).sqrt())
            }).filter(|s| s.1 < 18.0 * dp).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = proche {
                self.choisir_slot_fond_profil(f, i);
            }
            return;
        }
        let Some(p) = self.profil_copie.as_ref().map(|c| c.profil.clone()) else { return };
        let mut meilleur: Option<(usize, f32)> = None;
        for (i, (a, g)) in cotes(&p).iter().enumerate() {
            for w in trace(*a, g).windows(2) {
                let d = distance([x, y], ecran(w[0]), ecran(w[1]));
                if d < 18.0 * dp && meilleur.is_none_or(|m| d < m.1) {
                    meilleur = Some((i, d));
                }
            }
        }
        if !self.valider_saisie() {
            self.saisie = None;
        }
        self.profil_choix = meilleur.map(|m| ChoixProfil::Segment(m.0));
    }

    /// Le slot `i` (rang dans `slots_fond`) devient le repère du calque de
    /// construction de la cellule `f` (6.80).
    fn choisir_slot_fond_profil(&mut self, f: CelluleId, i: usize) {
        if let Some((k, id, nom, _)) = self.slots_fond(f).into_iter().nth(i) {
            if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                fd.slot = Some((k, id.clone()));
            }
            self.profil_choix_slot = false;
            self.avis_profils = Some(format!("Le slot {id} de « {nom} » est sur l'origine du profil."));
        }
    }

    /// Les doigts posés sur la toile d'une cellule Profil, hors des points : un
    /// toucher bref, un glissé du calque ; sinon ils sont rendus à l'espace de
    /// travail, qui déplace et zoome la vue.
    pub(super) fn gestes_profil(&mut self, cx: &mut Cx, zones: &[(CelluleId, Rect)], neufs: &[(i32, f32, f32)]) {
        let dp = cx.dp;
        if self.profil_doigt.is_none() && cx.ui.doigts() == 1 && self.profil_copie.is_some() {
            for &(doigt, x, y) in neufs {
                let Some(&(f, _)) = zones.iter().find(|(f, c)| self.mode(*f) == MODE_PROFIL && toile_profil(*c, dp).contains(x, y)) else { continue };
                cx.ui.capturer(doigt, DOIGT_PROFIL);
                self.active = f;
                self.profil_doigt = Some(DoigtProfil { f, dernier: (x, y) });
            }
        }
        let Some(mut g) = self.profil_doigt.take() else { return };
        if let Some((x, y, glisse)) = cx.ui.lache(DOIGT_PROFIL) {
            if !glisse {
                self.toucher_profil(g.f, x, y, dp);
            }
            return;
        }
        let Some(d) = cx.ui.suivi(DOIGT_PROFIL) else { return };
        let calque = self.profil_copie.as_ref().is_some_and(|c| c.profil.calque.is_some());
        if cx.ui.doigts() > 1 || (d.moved && !(self.profil_deplacer && calque)) {
            cx.ui.rendre(DOIGT_PROFIL);
            return;
        }
        if d.moved {
            if let Some(k) = self.profil_vues.get(&g.f).map(|v| v.k) {
                let (dx, dy) = ((d.x - g.dernier.0) as f64 / k, -(d.y - g.dernier.1) as f64 / k);
                let _ = self.modifier_calque(|c| {
                    c.centre[0] += dx;
                    c.centre[1] += dy;
                });
            }
            g.dernier = (d.x, d.y);
        }
        self.profil_doigt = Some(g);
    }

    /// Cadre le profil `p` dans la toile `t` de la cellule `f`.
    fn cadrer_profil(&mut self, f: CelluleId, p: &Profil, t: Rect, marge: f32) {
        let (min, max) = p.boite();
        let (dx, dy) = ((max[0] - min[0]).max(1.0), (max[1] - min[1]).max(1.0));
        let k = (((t.w - 2.0 * marge).max(20.0) as f64) / dx).min(((t.h - 2.0 * marge).max(20.0) as f64) / dy);
        self.profil_vues.insert(f, VueProfil { id: p.id.clone(), centre: milieu(min, max), k, toile: t });
    }

    /// Le mode Profil de la cellule `f` : la toile (grille, contour, poignées,
    /// points), puis les réglages de ce qui est choisi.
    pub(super) fn contenu_profil(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        let dp = cx.dp;
        let col = cx.couleurs();
        let Some(p) = self.profil_copie.as_ref().map(|c| c.profil.clone()) else {
            let mut b = cx.body(sub_id(CORPS_PROFIL, f as usize), c, &self.scrolls);
            cx.section(&mut b, "PROFIL");
            if let Some(x) = &self.avis_profils {
                cx.note(&mut b, x);
            }
            cx.note(&mut b, "Aucun profil choisi : en toucher un ci-dessous ou dans le panneau Profils.");
            let mut choix = None;
            for (i, x) in self.bibliotheque_profils().iter().enumerate() {
                if cx.ligne_double(&mut b, sub_id(LIENS_PROFIL, f as usize * 10_000 + 100 + i), &x.nom, None, &resume(x), false) {
                    choix = Some(x.id.clone());
                }
            }
            cx.body_end(b, &mut self.scrolls);
            if let Some(id) = choix {
                self.active = f;
                self.avis_profils = self.choisir_profil(Some(id)).err();
            }
            return;
        };
        let toile = toile_profil(c, dp);
        let corps = Rect::new(c.x, c.y + toile.h, c.w, c.h - toile.h);
        let marge = 28.0 * dp;
        if self.profil_vues.get(&f).is_none_or(|v| v.id != p.id) {
            self.cadrer_profil(f, &p, toile, marge);
        }
        if let Some(v) = self.profil_vues.get_mut(&f) {
            v.toile = toile;
        }
        let (centre, k) = self.profil_vues.get(&f).map_or(([0.0; 2], 1.0), |v| (v.centre, v.k));
        let ecran = |q: P| -> [f32; 2] { [toile.cx() + ((q[0] - centre[0]) * k) as f32, toile.cy() - ((q[1] - centre[1]) * k) as f32] };
        let plan = |x: f32, y: f32| -> P { [centre[0] + (x - toile.cx()) as f64 / k, centre[1] - (y - toile.cy()) as f64 / k] };
        cx.clip(Some(toile));
        // Le calque de construction se voit à travers : rendu dessous (6.80)
        if self.fond_profil(f).is_none() {
            cx.dl.rrect(toile, 0.0, col.surface);
        }
        // Le calque, sous la grille et le profil
        if let Some(cq) = p.calque.clone() {
            self.demander_photo(&cq.fichier);
            if let Some(ph) = self.photo_de(&cq.fichier).filter(|_| !self.calque_masque) {
                cx.dl.photo(ph.num, cq.coins(ph.w as f64, ph.h as f64).map(ecran), cq.opacite as f32);
            }
        }
        // La grille : le pas choisi, ou dix fois plus quand il serait trop serré
        let mut g = self.profil_pas;
        while g * k < 10.0 * dp as f64 {
            g *= 10.0;
        }
        let (bas_gauche, haut_droit) = (plan(toile.x, toile.bottom()), plan(toile.right(), toile.y));
        for axe in 0..2 {
            let (i0, i1) = ((bas_gauche[axe] / g).floor() as i64, (haut_droit[axe] / g).ceil() as i64);
            if i1 - i0 > 400 {
                continue;
            }
            for i in i0..=i1 {
                let v = i as f64 * g;
                let fort = i == 0;
                let (epais, teinte) = if fort { (1.5 * dp, col.pale) } else { (1.0 * dp, col.ligne) };
                if axe == 0 {
                    let s = ecran([v, 0.0])[0];
                    cx.dl.line([s, toile.y], [s, toile.bottom()], epais, teinte);
                } else {
                    let s = ecran([0.0, v])[1];
                    cx.dl.line([toile.x, s], [toile.right(), s], epais, teinte);
                }
            }
        }
        // Fermé, l'intérieur légèrement teinté : la surface qu'une procédure
        // prendra (2.60)
        // (les trous laissés vides, 2.80)
        if p.ferme && p.defaut().is_none() {
            let (l, tris) = crate::profil::trianguler_avec_trous(&p.contours(0));
            let mut fond = col.accent;
            fond[3] = 34;
            for [a, b2, c2] in tris {
                cx.dl.triangle(ecran(l[a]), ecran(l[b2]), ecran(l[c2]), fond);
            }
        }
        // Le contour, le côté choisi en accent
        let choix = self.profil_choix;
        let cs = cotes(&p);
        for (i, (a, g)) in cs.iter().enumerate() {
            let sel = choix == Some(ChoixProfil::Segment(i));
            let (epais, teinte) = if sel { (3.5 * dp, col.accent) } else { (2.0 * dp, col.texte) };
            for w in trace(*a, g).windows(2) {
                cx.dl.line(ecran(w[0]), ecran(w[1]), epais, teinte);
            }
        }
        // Les poignées des courbes
        // (creuses quand leur nœud est automatique)
        for (i, (a, g)) in cs.iter().enumerate() {
            if let Segment::Courbe(c1, c2, b) = g {
                let sel = choix == Some(ChoixProfil::Segment(i));
                for (j, (bout, q)) in [(*a, *c1), (*b, *c2)].into_iter().enumerate() {
                    cx.dl.line(ecran(bout), ecran(q), 1.0 * dp, if sel { col.accent } else { col.pale });
                    let r = if sel { 5.0 * dp } else { 4.0 * dp };
                    disque(cx, ecran(q), r, POIGNEE);
                    if p.noeud(p.noeud_de_poignee(i, j)) == Noeud::Auto {
                        disque(cx, ecran(q), r - 1.5 * dp, col.surface);
                    }
                }
            }
        }
        // Ouvert, l'arrivée cerclée d'un anneau : la ligne s'arrête là, même
        // quand elle revient sur son départ (2.60)
        if !p.ferme {
            for (s, e) in p.traces() {
                if let Some(q) = p.point(e).filter(|_| e > s) {
                    cx.dl.secteur(ecran(q), 9.0 * dp, 11.0 * dp, 0.0, std::f32::consts::TAU, 0.0, col.texte);
                }
            }
        }
        // Les points ; le départ de chaque tracé en carré (2.80)
        let departs: Vec<usize> = p.traces().iter().map(|t| t.0).collect();
        for kp in points_pris(&p) {
            let Some(q) = p.point(kp) else { continue };
            let e = ecran(q);
            let sel = choix == Some(ChoixProfil::Point(kp));
            let r = if sel { 7.0 * dp } else { 5.0 * dp };
            let teinte = if sel { col.accent } else { col.texte };
            if kp == 0 || departs.contains(&kp) {
                cx.dl.rrect(Rect::new(e[0] - r, e[1] - r, 2.0 * r, 2.0 * r), 1.5 * dp, teinte);
            } else {
                disque(cx, e, r, teinte);
            }
            // L'étiquette du type, quand une courbe le touche
            let t = lettre(p.noeud(kp));
            if !t.is_empty() && p.noeud_courbe(kp) {
                cx.text_at(e[0] + r + 2.0 * dp, e[1] - r - 4.0 * dp, t, 12.0, POIGNEE);
            }
        }
        // Le point en attente d'insertion, creux, sur son segment (2.50) ;
        // l'insertion se ferme quand ce segment n'est plus le choisi
        if self.profil_insertion.is_some_and(|x| choix != Some(ChoixProfil::Segment(x.0)) || x.0 >= cs.len()) {
            self.profil_insertion = None;
        }
        let insertion = self.profil_insertion.map(|(i, d)| {
            let (a, g) = &cs[i];
            let l = longueurs_cote(*a, g);
            let total = l[l.len() - 1];
            (i, d.min(total), total, point_cote(*a, g, t_de_distance(&l, d)), l)
        });
        if let Some((_, _, _, q, _)) = &insertion {
            let e = ecran(*q);
            disque(cx, e, 7.5 * dp, col.accent);
            disque(cx, e, 4.5 * dp, col.surface);
        }
        // Les slots du calque de construction, pendant le choix du repère
        if self.profil_choix_slot {
            for (_, q) in self.slots_fond_profil(f) {
                let e = ecran(q);
                disque(cx, e, 7.0 * dp, avec_alpha(col.accent, 0.45));
                disque(cx, e, 3.0 * dp, col.accent);
            }
        }
        // Les points A et B du calage
        let calage = self.profil_calage.clone().unwrap_or_default();
        if calage.len() == 2 {
            cx.dl.line(ecran(calage[0]), ecran(calage[1]), 1.5 * dp, col.accent);
        }
        for (i, q) in calage.iter().enumerate() {
            let e = ecran(*q);
            let r = 9.0 * dp;
            cx.dl.line([e[0] - r, e[1]], [e[0] + r, e[1]], 2.0 * dp, col.accent);
            cx.dl.line([e[0], e[1] - r], [e[0], e[1] + r], 2.0 * dp, col.accent);
            cx.text_at(e[0] + 6.0 * dp, e[1] - 14.0 * dp, if i == 0 { "A" } else { "B" }, 13.0, col.accent);
        }
        // Les points et les poignées se glissent au doigt ; un toucher ailleurs sur
        // la toile passe par `gestes_profil`
        let mut prises: Vec<(Prise, P)> = Vec::new();
        for (i, g) in p.segments.iter().enumerate() {
            if let Segment::Courbe(c1, c2, _) = g {
                prises.push((Prise::Poignee(i, 0), *c1));
                prises.push((Prise::Poignee(i, 1), *c2));
            }
        }
        for kp in points_pris(&p) {
            if let Some(q) = p.point(kp) {
                prises.push((Prise::Point(kp), q));
            }
        }
        // Le point à insérer passe devant les autres
        if let Some((_, _, _, q, _)) = &insertion {
            prises.push((Prise::Insertion, *q));
        }
        // Pendant le calage, seuls A et B se prennent
        if self.profil_calage.is_some() {
            prises = calage.iter().enumerate().map(|(i, q)| (Prise::Calage(i), *q)).collect();
        }
        let rayon = 16.0 * dp;
        let mut tenue: Option<(Prise, [f32; 2], bool)> = None;
        for (pr, q) in &prises {
            let e = ecran(*q);
            let cle = match pr {
                Prise::Point(k) => k * 4,
                Prise::Poignee(i, j) => i * 4 + 1 + j,
                Prise::Calage(i) => 99_990 + i,
                Prise::Insertion => 99_980,
            };
            if let Some(d) = cx.ui.drag(sub_id(PRISES, f as usize * 100_000 + cle), Rect::new(e[0] - rayon, e[1] - rayon, 2.0 * rayon, 2.0 * rayon)) {
                tenue = Some((*pr, [d.x, d.y], d.moved));
            }
        }
        cx.clip(None);
        if let Some((Prise::Calage(i), pos, true)) = tenue {
            self.active = f;
            let q = plan(pos[0], pos[1]);
            if let Some(q0) = self.profil_calage.as_mut().and_then(|l| l.get_mut(i)) {
                *q0 = q;
            }
        } else if let Some((Prise::Calage(_), _, false)) = tenue {
            self.active = f;
        } else if let Some((Prise::Insertion, pos, bouge)) = tenue {
            // Il glisse le long de son segment, au dixième de mm
            self.active = f;
            if let (true, Some((i, _, _, _, l))) = (bouge, &insertion) {
                let (a, g) = &cs[*i];
                let d = (distance_proche(*a, g, l, plan(pos[0], pos[1])) * 10.0).round() / 10.0;
                if !self.valider_saisie() {
                    self.saisie = None;
                }
                self.profil_insertion = Some((*i, d));
            }
        } else if let Some((pr, pos, bouge)) = tenue {
            self.active = f;
            let nouveau = Some(match pr {
                Prise::Point(k) | Prise::Calage(k) => ChoixProfil::Point(k),
                Prise::Poignee(i, _) => ChoixProfil::Segment(i),
                Prise::Insertion => ChoixProfil::Segment(0),
            });
            // Le champ en cours vise ce qui était choisi : validé avant le changement
            if (nouveau != self.profil_choix || bouge) && !self.valider_saisie() {
                self.saisie = None;
            }
            self.profil_choix = nouveau;
            if bouge {
                let pas = self.profil_pas;
                let q = plan(pos[0], pos[1]);
                let q = [sur_grille(q[0], pas), sur_grille(q[1], pas)];
                let _ = self.modifier_copie(|p| {
                    match pr {
                        Prise::Point(k) => deplacer_noeud(p, k, q),
                        Prise::Poignee(i, j) => tirer_poignee(p, i, j, q),
                        Prise::Calage(_) | Prise::Insertion => {}
                    }
                    Ok(())
                });
            }
        }

        // Recadrer, dans le coin haut droit de la toile, comme en mode Réseau (2.60)
        let (hc, mc) = ((cx.commande() * 0.8).round(), cx.ecart());
        let recadrer = toile.h > hc + 2.0 * mc && toile.w > hc + 2.0 * mc && cx.icone_discrete(sub_id(RECADRER_PROFIL, f as usize), coin(toile, 0, hc, mc), Icon::Cadrer);
        if recadrer {
            self.active = f;
        }
        // La grille, dans le coin bas droit de la toile (2.20)
        let pas_choisi = if toile.h > 80.0 * dp && toile.w > 160.0 * dp {
            let t = super::reseaux::grille_coin(&PAS, self.profil_pas);
            cx.choix_coin(sub_id(GRILLE_PROFIL, f as usize), toile, &t.iter().map(|x| x.as_str()).collect::<Vec<_>>(), toile.w - 28.0 * dp, true)
        } else {
            None
        };
        if pas_choisi.is_some() {
            self.active = f;
        }

        // Les réglages, sous la toile
        let mut b = cx.body(sub_id(CORPS_PROFIL, f as usize), corps, &self.scrolls);
        let modifie = self.profil_copie.as_ref().is_some_and(|c| c.modifie);
        let lien = |k: usize| sub_id(LIENS_PROFIL, f as usize * 10_000 + k);
        let mut geste: Option<GesteProfil> = None;
        // L'en-tête : le nom ; modifié, la disquette et l'abandon (2.40)
        match cx.entete_copie(&mut b, lien(6), &p.nom, modifie) {
            Some(true) => geste = Some(GesteProfil::Enregistrer),
            Some(false) => geste = Some(GesteProfil::Abandonner),
            None => {}
        }
        if let Some(x) = &self.avis_profils {
            cx.note(&mut b, x);
        }
        if let Some(d) = p.defaut() {
            cx.note(&mut b, &format!("Inutilisable comme section : {d}."));
        } else if p.ferme && p.traces().len() > 1 {
            cx.note(&mut b, "Dans une procédure, le paramètre seul ne donne que le contour 1 ; tous les contours : son nom suivi de _contours.");
        }
        // Les notes d'aide, à la fin de l'atelier (2.40)
        let mut aide: Vec<&str> = Vec::new();
        let mut nouvelle: Option<Saisie> = None;
        let champs = |r: usize| move |j: usize| sub_id(CHAMPS_PROFIL, (f as usize * 8 + r) * 4 + j);
        match self.profil_choix {
            Some(ChoixProfil::Point(kp)) if p.point(kp).is_some() => {
                let q = p.point(kp).unwrap_or_default();
                let titre = if kp == 0 { "départ".to_string() } else { format!("point {kp}") };
                rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(0), &titre, vec![(Champ::PointProfil(0), fr(q[0])), (Champ::PointProfil(1), fr(q[1]))], 0, &p.id);
                if p.noeud_courbe(kp) {
                    let actuel = p.noeud(kp);
                    let t: Vec<String> = Noeud::TOUS.iter().map(|x| if *x == actuel { format!("[{}]", x.nom()) } else { x.nom().to_string() }).collect();
                    cx.note(&mut b, "Nœud :");
                    if let Some(i) = cx.choix(&mut b, lien(7), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                        geste = Some(GesteProfil::TypeNoeud(kp, Noeud::TOUS[i]));
                    }
                }
                // Ouvert, le point peut aussi partir avec ses deux segments (2.70)
                let l: &[&str] = if p.ferme { &["Supprimer le point"] } else { &["Supprimer le point", "Retirer avec ses segments"] };
                match cx.liens(&mut b, lien(1), l) {
                    Some(0) => geste = Some(GesteProfil::SupprimerPoint(kp)),
                    Some(_) => geste = Some(GesteProfil::RetirerSommet(kp)),
                    None => {}
                }
            }
            Some(ChoixProfil::Segment(i)) if i < cs.len() => {
                let courbe = matches!(cs[i].1, Segment::Courbe(..));
                let ferme_seul = i >= p.segments.len();
                cx.note(&mut b, &format!("Segment {} : {}{}", i + 1, if courbe { "courbe de Bézier" } else { "droit" }, if ferme_seul { ", il referme le profil" } else { "" }));
                if let (Segment::Courbe(c1, c2, _), false) = (&cs[i].1, ferme_seul) {
                    rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(1), "contrôle 1", vec![(Champ::ControleProfil(0, 0), fr(c1[0])), (Champ::ControleProfil(0, 1), fr(c1[1]))], 0, &p.id);
                    rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(2), "contrôle 2", vec![(Champ::ControleProfil(1, 0), fr(c2[0])), (Champ::ControleProfil(1, 1), fr(c2[1]))], 0, &p.id);
                }
                match insertion.as_ref().filter(|x| x.0 == i) {
                    // L'insertion en deux temps : le curseur, la distance, puis
                    // Insérer (2.50)
                    Some((_, d, total, _, _)) => {
                        let (d, total) = (*d, *total);
                        cx.note(&mut b, &format!("Point à insérer, sur {} mm :", fr(net((total * 100.0).round() / 100.0))));
                        let mut v = if total > 0.0 { (d / total * 100.0) as f32 } else { 0.0 };
                        let avant = v;
                        cx.slider(&mut b, lien(8), "position", &format!("{} %", fr(net((v as f64).round()))), &mut v, 0.0, 100.0);
                        if v != avant {
                            geste = Some(GesteProfil::DistanceInsertion((v as f64).round() / 100.0 * total));
                        }
                        rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(6), "distance", vec![(Champ::InsertionProfil, fr(net((d * 100.0).round() / 100.0)))], 0, &p.id);
                        match cx.liens(&mut b, lien(9), &["Insérer", "Renoncer"]) {
                            Some(0) => geste = Some(GesteProfil::Inserer(i)),
                            Some(_) => geste = Some(GesteProfil::RenoncerInsertion),
                            None => {}
                        }
                        aide.push("Glisser le point creux le long du segment, ou régler sa distance depuis le début du segment.");
                    }
                    // Ouvert, le segment peut aussi se supprimer (2.70)
                    None => {
                        let bascule = if courbe { "En segment droit" } else { "En courbe" };
                        let l: Vec<&str> = if p.ferme { vec![bascule, "Insérer un point"] } else { vec![bascule, "Insérer un point", "Supprimer le segment"] };
                        match cx.liens(&mut b, lien(2), &l) {
                            Some(0) => geste = Some(GesteProfil::Basculer(i)),
                            Some(1) => geste = Some(GesteProfil::OuvrirInsertion(i)),
                            Some(_) => geste = Some(GesteProfil::SupprimerSegment(i)),
                            None => {}
                        }
                    }
                }
            }
            _ => aide.push("Toucher un point pour le glisser ou le régler, un segment pour le choisir."),
        }
        let t = if p.ferme { ["[fermé]", "ouvert"] } else { ["fermé", "[ouvert]"] };
        let y0 = b.y;
        match cx.choix(&mut b, lien(3), &t) {
            Some(0) if !p.ferme => geste = Some(GesteProfil::Fermer(true)),
            Some(1) if p.ferme => geste = Some(GesteProfil::Fermer(false)),
            _ => {}
        }
        // L'aire, à côté du switch, quand le contour fermé en a une (2.60)
        if p.ferme && p.defaut().is_none() {
            let a = p.aire_matiere().abs();
            cx.text_right(b.x + b.w, (y0 + b.y) / 2.0, &format!("aire : {} mm²", fr(net((a * 100.0).round() / 100.0))), 14.0, col.pale);
        }
        if let Some(k) = pas_choisi {
            geste = Some(GesteProfil::Pas(PAS[k]));
        }
        if recadrer {
            geste = Some(GesteProfil::Recadrer);
        }
        // Les formes cotées
        let forme = self.profil_forme;
        cx.note(&mut b, "Forme :");
        let t: Vec<String> = Forme::TOUTES.iter().map(|x| if forme.is_some_and(|fp| fp.forme == *x) { format!("[{}]", x.nom()) } else { x.nom().to_string() }).collect();
        if let Some(k) = cx.choix(&mut b, lien(30), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
            let x = Forme::TOUTES[k];
            geste = Some(GesteProfil::Forme((forme.map(|fp| fp.forme) != Some(x)).then_some(x)));
        }
        if let Some(fp) = forme {
            let (libelle, n) = fp.forme.cotes();
            let valeurs = (0..n).map(|k| (Champ::FormeProfil(k), fr(fp.v[k]))).collect();
            rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(4), libelle, valeurs, 0, &p.id);
            rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(5), "centre x y", vec![(Champ::FormeProfil(3), fr(fp.centre[0])), (Champ::FormeProfil(4), fr(fp.centre[1]))], 0, &p.id);
            match cx.liens(&mut b, lien(31), &["Centre de la vue", "Origine"]) {
                Some(0) => geste = Some(GesteProfil::CentreForme(true)),
                Some(_) => geste = Some(GesteProfil::CentreForme(false)),
                None => {}
            }
            match cx.liens(&mut b, lien(32), &["Remplacer le contour", "Ajouter au profil", "Fermer"]) {
                Some(0) => geste = Some(GesteProfil::Remplacer),
                Some(1) => geste = Some(GesteProfil::AjouterForme),
                Some(_) => geste = Some(GesteProfil::Forme(None)),
                None => {}
            }
        }
        // La construction du verse en calque (6.80), comme dans l'éditeur de réseau
        let fond = self.cellules.get(&f).and_then(|c| c.fond.clone()).filter(|x| x.visible);
        match &fond {
            None => {
                if self.verse_de(f).is_some_and(|v| !v.assemblage.instances.is_empty() || v.edition.is_some()) && cx.liens(&mut b, lien(50), &["Construction en calque"]).is_some() {
                    geste = Some(GesteProfil::FondVisible(true));
                }
            }
            Some(fd) => {
                cx.note(&mut b, &format!("Construction en calque, {}.", self.repere_fond_texte(f)));
                // Le plan choisi, touché de nouveau, se renverse (6.80.1) ; ou celui
                // d'une section du balayage (6.90)
                let mut t: Vec<String> = PLANS_PROFIL.iter().map(|x| if *x == fd.plan && fd.section.is_none() { format!("[{}{}]", nom_plan(*x), if fd.renverse { " renversé" } else { "" }) } else { nom_plan(*x).to_string() }).collect();
                t.push(if fd.section.is_some() { "[Section]".into() } else { "Section".into() });
                if let Some(k) = cx.choix(&mut b, lien(53), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                    geste = Some(match PLANS_PROFIL.get(k) {
                        None => GesteProfil::FondSection,
                        Some(x) if *x == fd.plan && fd.section.is_none() => GesteProfil::FondRenverser,
                        Some(x) => GesteProfil::FondPlan(*x),
                    });
                }
                if fd.renverse && fd.section.is_none() {
                    cx.note(&mut b, "Vue renversée : une extrusion ou une révolution sortirait ce profil en miroir.");
                }
                if let Some(ps) = &fd.section {
                    let r = self.reseau_vu(&ps.reseau);
                    let nom = r.as_ref().map_or(ps.reseau.clone(), |r| r.nom.clone());
                    let ouvert = self.profil_fond_liste;
                    // Le nom du réseau, touché, ouvre ou ferme la liste des réseaux
                    if cx.liens(&mut b, lien(54), &[format!("Réseau « {nom} »").as_str()]).is_some() {
                        geste = Some(GesteProfil::FondSection);
                    }
                    if ouvert {
                        for (i, x) in self.bibliotheque_reseaux().iter().enumerate() {
                            if cx.liens(&mut b, lien(1000 + i), &[x.nom.as_str()]).is_some() {
                                geste = Some(GesteProfil::FondReseau(x.id.clone()));
                            }
                        }
                    }
                    if let Some(r) = &r {
                        let mut places = vec![PlaceSection::Depart];
                        places.extend((0..r.sections.len()).map(PlaceSection::Section));
                        places.push(PlaceSection::Arrivee);
                        if let PlaceSection::Pourcent(_) = ps.place {
                            places.push(ps.place);
                        }
                        let t: Vec<String> = places.iter().map(|x| {
                            let n = match x {
                                PlaceSection::Depart => "Départ".to_string(),
                                PlaceSection::Arrivee => "Arrivée".to_string(),
                                PlaceSection::Section(i) => format!("{} · {} %", i + 1, fr(net(r.sections[*i].position))),
                                PlaceSection::Pourcent(p) => format!("{} %", fr(net(*p))),
                            };
                            if *x == ps.place { format!("[{n}]") } else { n }
                        }).collect();
                        if let Some(k) = cx.choix(&mut b, lien(55), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                            geste = Some(GesteProfil::FondPlace(places[k]));
                        }
                    }
                    match self.cadre_fond_profil(f) {
                        Some(Ok((_, t))) => {
                            cx.note(&mut b, &format!("Dans le {t} : le profil tombe où le balayage le posera, la construction dans le repère du réseau."));
                        }
                        Some(Err(e)) => {
                            cx.note(&mut b, &format!("Plan de section impossible : {e}."));
                        }
                        None => {}
                    }
                }
                let t: Vec<String> = OPACITES_FOND.iter().map(|o| if (o - fd.opacite).abs() < 1e-3 { format!("[{}]", pourcent(*o)) } else { pourcent(*o) }).collect();
                if let Some(k) = cx.choix(&mut b, lien(51), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                    geste = Some(GesteProfil::FondOpacite(OPACITES_FOND[k]));
                }
                let mut l = vec![if self.profil_choix_slot { "Renoncer au slot" } else { "Repère sur un slot" }];
                if fd.slot.is_some() {
                    l.push("Origine");
                }
                l.push("Masquer");
                match cx.liens(&mut b, lien(52), &l).map(|k| l[k]) {
                    Some("Repère sur un slot") => geste = Some(GesteProfil::FondChoisir(true)),
                    Some("Renoncer au slot") => geste = Some(GesteProfil::FondChoisir(false)),
                    Some("Origine") => geste = Some(GesteProfil::FondOrigine),
                    Some(_) => geste = Some(GesteProfil::FondVisible(false)),
                    None => {}
                }
                if self.profil_choix_slot {
                    aide.push("Toucher sur la toile le slot qui portera la brique du profil : il vient sur l'origine, axes alignés.");
                }
            }
        }
        // Le calque
        let lecture = p.calque.as_ref().and_then(|c| self.lecture_calque(&c.fichier));
        let etat = calques::EtatCalque {
            calque: p.calque.as_ref(),
            lecture,
            calage: self.profil_calage.as_deref(),
            horizontale: self.calage_horizontale,
            origine: self.calage_origine,
            deplacer: self.profil_deplacer,
            masque: self.calque_masque,
            liste: self.calque_liste.as_deref(),
        };
        if let Some(g) = calques::corps_calque(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, |k| lien(10 + k), champs(3), Champ::Calage, &p.id, etat) {
            geste = Some(GesteProfil::Calque(g));
        }
        for x in &aide {
            cx.note(&mut b, x);
        }
        cx.body_end(b, &mut self.scrolls);
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.active = f;
            self.avis_profils = None;
            self.saisie = Some(n);
        }
        if let Some(g) = geste {
            self.active = f;
            match self.geste_profil(f, g) {
                Ok(m) => self.avis_profils = m,
                Err(x) => self.avis_profils = Some(x),
            }
        }
    }

    /// Le panneau Profils et réseaux : la bibliothèque des profils, le nom du
    /// profil choisi, ses usages, Copier et Supprimer ; puis celle des réseaux.
    pub(super) fn panneau_profils(&mut self, cx: &mut Cx, onglets: Rect, corps: Rect) {
        let texte = cx.couleurs().texte;
        cx.text_at(onglets.x, onglets.cy(), "Profils, réseaux et maillages", 15.0, texte);
        let mut b = cx.body(PANNEAU_PROFILS, corps, &self.scrolls);
        // 5.10.1 : chaque section se replie, comme celles du panneau Méca
        let (bascule, nouveau) = cx.section_repliable(&mut b, sub_id(PANNEAU_PROFILS, 1), "PROFILS", !self.bib_plis[0], Some("Nouveau"));
        if bascule {
            self.bib_plis[0] = !self.bib_plis[0];
        }
        if nouveau {
            self.bib_plis[0] = false;
        }
        if let Some(x) = &self.avis_profils {
            cx.note(&mut b, x);
        }
        let liste = if self.bib_plis[0] { Vec::new() } else { self.bibliotheque_profils() };
        if liste.is_empty() && !self.bib_plis[0] {
            cx.note(&mut b, "Aucun profil dans Briques/profils.");
        }
        let mut choix: Option<Option<String>> = None;
        let mut nouvelle: Option<Saisie> = None;
        // 0 : copier, 1 : demander la corbeille, 2 : confirmer, 3 : renoncer
        let mut geste: Option<usize> = None;
        let choisi = self.profil_copie.as_ref().map(|c| (c.profil.clone(), c.modifie));
        let lignes: Vec<(String, String, bool)> = liste
            .iter()
            .map(|x| {
                let est = choisi.as_ref().is_some_and(|c| c.0.id == x.id);
                let vu = choisi.as_ref().filter(|_| est).map_or(x.as_ref().clone(), |c| c.0.clone());
                let info = if est && choisi.as_ref().is_some_and(|c| c.1) { format!("modifié · {}", resume(&vu)) } else { resume(&vu) };
                (vu.nom, info, est)
            })
            .collect();
        let usages = lignes.iter().position(|l| l.2).map(|i| self.usages_profil(&liste[i].id)).unwrap_or_default();
        let (saisie, clavier, jeter) = (&mut self.saisie, &mut self.clavier, self.jeter_profil);
        let touche = liste_en_colonnes(cx, &mut b, sub_id(PANNEAU_PROFILS, 100), &lignes, |cx, b, i| {
            let id = &liste[i].id;
            rangee_champs(cx, b, saisie, clavier, &mut nouvelle, |k| sub_id(CHAMPS_PROFIL, 1_000_000 + k), "nom", vec![(Champ::NomProfil, lignes[i].0.clone())], 0, id);
            cx.note(b, &match usages.len() {
                0 => "Aucune brique du catalogue n'en garde de copie.".to_string(),
                n if n <= 4 => format!("Copié dans : {}.", usages.join(", ")),
                n => format!("Copié dans {n} briques, dont {}.", usages[..3].join(", ")),
            });
            cx.note(b, &format!("Briques/profils/{}.{}", id, crate::profil::EXT));
            if jeter {
                cx.note(b, "Mettre ce profil à la corbeille ? Les briques gardent leur copie.");
                match cx.liens(b, sub_id(PANNEAU_PROFILS, 4), &["Confirmer la suppression", "Fermer"]) {
                    Some(0) => geste = Some(2),
                    Some(_) => geste = Some(3),
                    None => {}
                }
            } else {
                match cx.liens(b, sub_id(PANNEAU_PROFILS, 5), &["Copier", "Supprimer le profil"]) {
                    Some(0) => geste = Some(0),
                    Some(_) => geste = Some(1),
                    None => {}
                }
            }
        });
        if let Some(i) = touche {
            choix = Some(if lignes[i].2 { None } else { Some(liste[i].id.clone()) });
        }
        self.section_reseaux(cx, &mut b, &mut nouvelle);
        self.section_maillages(cx, &mut b, &mut nouvelle);
        cx.body_end(b, &mut self.scrolls);
        let r = if nouveau {
            self.nouveau_profil().map(|_| None)
        } else if let Some(c) = choix {
            self.choisir_profil(c).map(|_| None)
        } else {
            match geste {
                Some(0) => self.copier_profil().map(|_| None),
                Some(1) => {
                    self.jeter_profil = true;
                    Ok(None)
                }
                Some(2) => self.supprimer_profil().map(Some),
                Some(_) => {
                    self.jeter_profil = false;
                    Ok(None)
                }
                None => Err(String::new()),
            }
        };
        match r {
            Ok(m) => self.avis_profils = m,
            Err(x) if !x.is_empty() => self.avis_profils = Some(x),
            Err(_) => {}
        }
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.avis_profils = None;
            self.saisie = Some(n);
        }
    }

    /// La commande `bibliotheque-replier` du pilote (5.10.1) : replie ou déplie
    /// une section du panneau Profils, réseaux et maillages.
    pub(super) fn piloter_plis_bibliotheque(&mut self, m: &[String]) -> Result<String, String> {
        const NOMS: [&str; 3] = ["profils", "reseaux", "maillages"];
        let aide = "bibliotheque-replier <profils|reseaux|maillages> [oui|non]";
        let k = NOMS.iter().position(|x| Some(*x) == m.get(1).map(|s| s.as_str())).ok_or(aide)?;
        self.bib_plis[k] = match m.get(2).map(|s| s.as_str()) {
            Some("oui") => true,
            Some("non") => false,
            None => !self.bib_plis[k],
            Some(_) => return Err(aide.into()),
        };
        Ok(NOMS.iter().zip(self.bib_plis).map(|(n, p)| format!("{n} {}", if p { "replié" } else { "déplié" })).collect::<Vec<_>>().join(" · "))
    }

    /// Les commandes du pilote des profils.
    pub(super) fn piloter_profils(&mut self, m: &[String]) -> Result<String, String> {
        let reste = m.get(1..).map(|x| x.join(" ")).unwrap_or_default();
        let num = |i: usize| -> Result<usize, String> { m.get(i).and_then(|x| x.parse().ok()).ok_or(format!("{} : un rang attendu", m[0])) };
        let etat = |s: &App| -> String {
            match &s.profil_copie {
                None => "aucun profil choisi".into(),
                Some(c) => {
                    let p = &c.profil;
                    let mut l = vec![format!("{} « {} »{} : {}", p.id, p.nom, if c.modifie { " (modifié)" } else { "" }, resume(p))];
                    l.push(format!("  départ {} {}", fr(p.depart[0]), fr(p.depart[1])));
                    for (i, g) in p.segments.iter().enumerate() {
                        l.push(match g {
                            Segment::Ligne(q) => format!("  {} ligne {} {}", i + 1, fr(q[0]), fr(q[1])),
                            Segment::Courbe(a, b, q) => format!("  {} courbe {} {}  {} {}  {} {}", i + 1, fr(a[0]), fr(a[1]), fr(b[0]), fr(b[1]), fr(q[0]), fr(q[1])),
                            Segment::Saut(q) => format!("  {} saut {} {}", i + 1, fr(q[0]), fr(q[1])),
                        });
                    }
                    if !p.noeuds.is_empty() {
                        l.push(format!("  nœuds : {}", points_pris(p).iter().map(|&k| p.noeud(k).code()).collect::<Vec<_>>().join(" ")));
                    }
                    if let Some(d) = p.defaut() {
                        l.push(format!("  défaut : {d}"));
                    } else if p.ferme {
                        l.push(format!("  aire : {} mm²", fr(net((p.aire_matiere().abs() * 100.0).round() / 100.0))));
                    }
                    l.push(format!("  choisi : {:?}", s.profil_choix));
                    if let Some((i, d)) = s.profil_insertion {
                        if let Some((a, g)) = cotes(p).get(i) {
                            let lg = longueurs_cote(*a, g);
                            let total = lg[lg.len() - 1];
                            let q = point_cote(*a, g, t_de_distance(&lg, d));
                            l.push(format!("  insertion : segment {} à {} mm sur {} mm, en {} {}", i + 1, fr(net((d * 100.0).round() / 100.0)), fr(net((total * 100.0).round() / 100.0)), fr(net((q[0] * 1000.0).round() / 1000.0)), fr(net((q[1] * 1000.0).round() / 1000.0))));
                        }
                    }
                    if let Some(c) = &p.calque {
                        let lu = match s.photo_de(&c.fichier) {
                            Some(ph) => format!("lu {} × {} px", ph.w, ph.h),
                            None => s.lecture_calque(&c.fichier).unwrap_or_default(),
                        };
                        l.push(format!("  calque {} : centre {} {}, largeur {}, angle {}°, opacité {}{} ({lu}){}", c.fichier, fr(c.centre[0]), fr(c.centre[1]), fr(c.largeur), fr(c.angle), fr(c.opacite), if c.miroir { ", miroir" } else { "" }, if s.calque_masque { ", masqué" } else { "" }));
                    }
                    if let Some(a) = &s.profil_calage {
                        l.push(format!("  calage : {}", a.iter().map(|q| format!("{} {}", fr(q[0]), fr(q[1]))).collect::<Vec<_>>().join(" ; ")));
                    }
                    l.join("\n")
                }
            }
        };
        match m[0].as_str() {
            "profils" => Ok(self
                .bibliotheque_profils()
                .iter()
                .map(|p| {
                    let choisi = if self.profil_copie.as_ref().is_some_and(|c| c.profil.id == p.id) { " (choisi)" } else { "" };
                    format!("{} « {} » : {}{choisi}", p.id, p.nom, resume(p))
                })
                .collect::<Vec<_>>()
                .join("\n")),
            "profil" => {
                if reste.is_empty() {
                    return Ok(etat(self));
                }
                let id = if reste == "aucun" {
                    None
                } else {
                    Some(self.bibliotheque_profils().iter().find(|p| p.id == reste || p.nom.eq_ignore_ascii_case(&reste)).map(|p| p.id.clone()).ok_or(format!("profil inconnu : {reste}"))?)
                };
                self.choisir_profil(id)?;
                Ok(etat(self))
            }
            "profil-nouveau" => self.nouveau_profil().map(|id| format!("{id} créé et choisi")),
            "profil-copier" => self.copier_profil().map(|id| format!("{id} créé et choisi")),
            "profil-corbeille" => self.supprimer_profil(),
            "profil-enregistrer" => self.enregistrer_profil(),
            "profil-abandonner" => self.abandonner_profil().map(|_| etat(self)),
            "profil-nom" => {
                let id = self.profil_copie.as_ref().map(|c| c.profil.id.clone()).ok_or("aucun profil choisi")?;
                self.modifier_profil(&id, &Champ::NomProfil, &reste)?;
                Ok(etat(self))
            }
            "profil-ferme" => {
                let x = match reste.as_str() {
                    "oui" => true,
                    "non" => false,
                    _ => return Err("profil-ferme <oui|non>".into()),
                };
                self.modifier_copie(|p| {
                    p.ferme = x;
                    Ok(())
                })?;
                Ok(etat(self))
            }
            "profil-point" => {
                // profil-point <k> [x y] : choisir le point, et le poser
                let k = num(1)?;
                let p = self.profil_copie.as_ref().map(|c| c.profil.clone()).ok_or("aucun profil choisi")?;
                if !points_pris(&p).contains(&k) {
                    return Err(format!("pas de point {k}"));
                }
                self.profil_choix = Some(ChoixProfil::Point(k));
                if m.len() >= 4 {
                    let q = [lire_nombre(&m[2])?, lire_nombre(&m[3])?];
                    self.modifier_copie(|p| {
                        deplacer_noeud(p, k, q);
                        Ok(())
                    })?;
                }
                Ok(etat(self))
            }
            "profil-segment" => {
                // profil-segment <i> [courbe|droit|inserer|c1 x y|c2 x y] (i compté depuis 1)
                let i = num(1)?.checked_sub(1).ok_or("les segments se comptent depuis 1")?;
                let p = self.profil_copie.as_ref().map(|c| c.profil.clone()).ok_or("aucun profil choisi")?;
                let cs = cotes(&p);
                let courbe = matches!(cs.get(i).ok_or(format!("pas de segment {}", i + 1))?.1, Segment::Courbe(..));
                self.profil_choix = Some(ChoixProfil::Segment(i));
                match m.get(2).map(|x| x.as_str()) {
                    None => {}
                    Some("courbe") if !courbe => self.modifier_copie(|p| basculer(p, i))?,
                    Some("droit") if courbe => self.modifier_copie(|p| basculer(p, i))?,
                    Some("courbe") | Some("droit") => {}
                    Some("inserer") => {
                        let d = m.get(3).map(|x| lire_nombre(x)).transpose()?;
                        let mut k = 0;
                        self.modifier_copie(|p| {
                            k = inserer_point(p, i, d)?;
                            Ok(())
                        })?;
                        self.profil_insertion = None;
                        self.profil_choix = Some(ChoixProfil::Point(k));
                    }
                    Some(c @ ("c1" | "c2")) => {
                        let q = [lire_nombre(m.get(3).ok_or("c1|c2 x y")?)?, lire_nombre(m.get(4).ok_or("c1|c2 x y")?)?];
                        let j = if c == "c1" { 0 } else { 1 };
                        if !courbe {
                            return Err("ce segment n'est pas une courbe".into());
                        }
                        self.modifier_copie(|p| {
                            tirer_poignee(p, i, j, q);
                            Ok(())
                        })?;
                    }
                    Some(x) => return Err(format!("profil-segment <i> [courbe|droit|inserer|c1 x y|c2 x y], pas {x}")),
                }
                Ok(etat(self))
            }
            "profil-noeud" => {
                // profil-noeud <k> [libre|lisse|sym|auto] : choisir le point, et son type
                let k = num(1)?;
                let p = self.profil_copie.as_ref().map(|c| c.profil.clone()).ok_or("aucun profil choisi")?;
                if !points_pris(&p).contains(&k) {
                    return Err(format!("pas de point {k}"));
                }
                self.profil_choix = Some(ChoixProfil::Point(k));
                if let Some(x) = m.get(2) {
                    let t = Noeud::de_code(x).ok_or("profil-noeud <k> [libre|lisse|sym|auto]")?;
                    self.modifier_copie(|p| typer_noeud(p, k, t))?;
                }
                let p = self.profil_copie.as_ref().map(|c| c.profil.clone()).ok_or("aucun profil choisi")?;
                Ok(format!("point {k} : {}{}\n{}", p.noeud(k).nom(), if p.noeud_courbe(k) { "" } else { " (aucune courbe ne le touche)" }, etat(self)))
            }
            "profil-supprimer-point" => {
                let k = num(1)?;
                self.modifier_copie(|p| supprimer_point(p, k))?;
                self.profil_choix = None;
                Ok(etat(self))
            }
            "profil-retirer-point" | "profil-supprimer-segment" => {
                // profil-retirer-point <k> : le point et ses deux segments ;
                // profil-supprimer-segment <i> (compté depuis 1) ; en mode ouvert (2.70)
                if self.profil_copie.as_ref().is_some_and(|c| c.profil.ferme) {
                    return Err("en mode ouvert seulement".into());
                }
                let point = m[0] == "profil-retirer-point";
                let x = if point { num(1)? } else { num(1)?.checked_sub(1).ok_or("les segments se comptent depuis 1")? };
                let g = if point { GesteProfil::RetirerSommet(x) } else { GesteProfil::SupprimerSegment(x) };
                self.geste_profil(self.active, g)?;
                Ok(etat(self))
            }
            "profil-calques" => Ok(self.lister_calques()?.join("\n")),
            "profil-calque" => {
                // profil-calque [aucun|<fichier>] : retirer ou poser une photo
                if reste == "aucun" {
                    self.geste_profil(self.active, GesteProfil::Calque(calques::GesteCalque::Retirer))?;
                } else if !reste.is_empty() {
                    if !self.lister_calques()?.contains(&reste) {
                        return Err(format!("pas de photo {reste} dans Briques/calques"));
                    }
                    self.poser_calque(self.active, &reste)?;
                }
                Ok(etat(self))
            }
            "profil-calque-opacite" => {
                let x = lire_nombre(&reste)?;
                self.modifier_calque(|c| c.opacite = (x / 100.0).clamp(0.0, 1.0))?;
                Ok(etat(self))
            }
            "profil-calque-miroir" => {
                self.modifier_calque(|c| c.retourner())?;
                Ok(etat(self))
            }
            "profil-calque-place" => {
                // profil-calque-place x y largeur angle
                let v: Vec<f64> = m[1..].iter().map(|x| lire_nombre(x)).collect::<Result<_, _>>()?;
                let [x, y, l, a] = v[..] else { return Err("profil-calque-place x y largeur angle".into()) };
                if l <= 0.0 {
                    return Err("largeur positive".into());
                }
                self.modifier_calque(|c| {
                    c.centre = [x, y];
                    c.largeur = l;
                    c.angle = crate::profil::angle_net(a);
                })?;
                Ok(etat(self))
            }
            "profil-caler" => {
                // profil-caler ax ay bx by distance [h] [o] : h = A–B horizontal, o = A sur l'origine
                let v: Vec<f64> = m[1..6.min(m.len())].iter().map(|x| lire_nombre(x)).collect::<Result<_, _>>()?;
                let [ax, ay, bx, by, d] = v[..] else { return Err("profil-caler ax ay bx by distance [h] [o]".into()) };
                self.profil_calage = Some(vec![[ax, ay], [bx, by]]);
                self.calage_horizontale = m[6..].iter().any(|x| x == "h");
                self.calage_origine = m[6..].iter().any(|x| x == "o");
                let r = self.appliquer_calage(d);
                self.profil_calage = None;
                r?;
                Ok(etat(self))
            }
            "profil-forme" => {
                // profil-forme <cercle d | ellipse l h | rectangle l h r | oblong l h | polygone n d> [cx cy] [ajouter]
                let usage = "profil-forme <cercle d | ellipse l h | rectangle l h r | oblong l h | polygone n d> [cx cy] [ajouter]";
                let forme = m.get(1).and_then(|x| Forme::de_nom(x)).ok_or(usage)?;
                let n = forme.cotes().1;
                let ajouter = m.last().is_some_and(|x| x == "ajouter");
                let fin = m.len() - usize::from(ajouter);
                let v: Vec<f64> = m[2..fin].iter().map(|x| lire_nombre(x)).collect::<Result<_, _>>()?;
                if v.len() != n && v.len() != n + 2 {
                    return Err(usage.into());
                }
                let mut fp = FormeProfil { forme, v: [0.0; 3], centre: [0.0; 2] };
                fp.v[..n].copy_from_slice(&v[..n]);
                if v.len() == n + 2 {
                    fp.centre = [v[n], v[n + 1]];
                }
                fp.contour()?;
                self.profil_forme = Some(fp);
                if ajouter {
                    self.ajouter_forme()?;
                } else {
                    self.remplacer_contour()?;
                }
                Ok(etat(self))
            }
            "profil-fond" => {
                // profil-fond [oui|non | <%> | xz|xy|zy | renverser | section [<réseau>] | place <depart|arrivee|n|p%> | origine | slots | slot <n>] (6.80, 6.90)
                let f = self.active;
                if self.mode(f) != MODE_PROFIL {
                    return Err("la cellule active n'est pas en mode Profil".into());
                }
                let montre = |s: &App| s.cellules.get(&f).is_some_and(|c| c.fond.as_ref().is_some_and(|x| x.visible));
                let g = match m.get(1).map(|x| x.as_str()) {
                    None => None,
                    Some("oui") => Some(GesteProfil::FondVisible(true)),
                    Some("non") => Some(GesteProfil::FondVisible(false)),
                    Some("origine") => Some(GesteProfil::FondOrigine),
                    Some("renverser") => Some(GesteProfil::FondRenverser),
                    Some("section") => {
                        if !montre(self) {
                            self.geste_profil(f, GesteProfil::FondVisible(true))?;
                        }
                        let nom = m.get(2..).map(|x| x.join(" ")).unwrap_or_default();
                        if nom.is_empty() {
                            let deja = self.cellules.get(&f).and_then(|c| c.fond.as_ref()).is_some_and(|x| x.section.is_some());
                            (!deja).then_some(GesteProfil::FondSection)
                        } else {
                            let id = self.bibliotheque_reseaux().iter().find(|r| r.id == nom || r.nom == nom).map(|r| r.id.clone()).ok_or(format!("réseau inconnu : {nom}"))?;
                            Some(GesteProfil::FondReseau(id))
                        }
                    }
                    Some("place") => {
                        let x = m.get(2).map(|x| x.as_str()).unwrap_or("");
                        let place = PlaceSection::de_code(x).ok_or(format!("profil-fond place <depart|arrivee|n|p%>, pas « {x} »"))?;
                        if !self.cellules.get(&f).and_then(|c| c.fond.as_ref()).is_some_and(|x| x.section.is_some()) {
                            return Err("pas de plan de section : profil-fond section [<réseau>] d'abord".into());
                        }
                        Some(GesteProfil::FondPlace(place))
                    }
                    Some(x) if Plan::de_code(x).is_some() => {
                        if !montre(self) {
                            self.geste_profil(f, GesteProfil::FondVisible(true))?;
                        }
                        Plan::de_code(x).map(GesteProfil::FondPlan)
                    }
                    Some("slots") => {
                        let plan = self.slots_fond_profil(f);
                        return Ok(self.slots_fond(f).iter().enumerate().map(|(i, s)| {
                            let q = plan.iter().find(|x| x.0 == i).map_or(String::new(), |x| format!(", dans le profil {} {}", fr(net((x.1[0] * 100.0).round() / 100.0)), fr(net((x.1[1] * 100.0).round() / 100.0))));
                            format!("slot {} : {} de « {} » (instance {}) à {} {} {} mm{q}", i + 1, s.1, s.2, s.0 + 1, fr(s.3[0]), fr(s.3[1]), fr(s.3[2]))
                        }).collect::<Vec<_>>().join("\n"));
                    }
                    Some("slot") => {
                        let n = self.slots_fond(f).len();
                        let i = m.get(2).and_then(|x| x.parse::<usize>().ok()).and_then(|k| k.checked_sub(1)).filter(|i| *i < n).ok_or("profil-fond slot <n> (compté depuis 1, voir profil-fond slots)")?;
                        if !montre(self) {
                            self.geste_profil(f, GesteProfil::FondVisible(true))?;
                        }
                        self.choisir_slot_fond_profil(f, i);
                        None
                    }
                    Some(x) => {
                        let p = lire_nombre(x.trim_end_matches('%')).map_err(|_| format!("profil-fond [oui|non | <%> | xz|xy|zy | renverser | section [<réseau>] | place <depart|arrivee|n|p%> | origine | slots | slot <n>], pas « {x} »"))?;
                        if !self.cellules.get(&f).is_some_and(|c| c.fond.is_some()) {
                            self.geste_profil(f, GesteProfil::FondVisible(true))?;
                        }
                        Some(GesteProfil::FondOpacite(p / 100.0))
                    }
                };
                if let Some(g) = g {
                    self.geste_profil(f, g)?;
                }
                Ok(match self.cellules.get(&f).and_then(|c| c.fond.as_ref()) {
                    Some(fd) if fd.visible => {
                        let plan = match self.cadre_fond_profil(f) {
                            None => format!("plan {} (pas de construction dans le verse)", fd.plan.code()),
                            Some(Ok((c, t))) => {
                                let v = |x: [f64; 3]| x.iter().map(|y| fr(net((y * 1000.0).round() / 1000.0))).collect::<Vec<_>>().join(" ");
                                format!("{t} (origine {} mm, x → {}, y → {})", v(c.o), v(c.a), v(c.b))
                            }
                            Some(Err(e)) => format!("plan de section impossible : {e}"),
                        };
                        format!("cellule {f} : construction en calque {}, {plan}, {}{}", pourcent(fd.opacite), self.repere_fond_texte(f), if self.profil_choix_slot { ", choix du slot en cours" } else { "" })
                    }
                    _ => format!("cellule {f} : pas de construction en calque"),
                })
            }
            "profil-vue" => {
                // profil-vue [cx cy k] : la vue de la cellule active (k en pixels par mm)
                let f = self.active;
                if m.len() >= 4 {
                    let (x, y, k) = (lire_nombre(&m[1])?, lire_nombre(&m[2])?, lire_nombre(&m[3])?);
                    let v = self.profil_vues.get_mut(&f).ok_or("pas de vue Profil dans la cellule active")?;
                    v.centre = [x, y];
                    v.k = k.clamp(1e-3, 1e4);
                }
                let v = self.profil_vues.get(&f).ok_or("pas de vue Profil dans la cellule active")?;
                Ok(format!("vue de la cellule {f} : centre {} {}, {} px/mm, toile {} × {} px", fr(v.centre[0]), fr(v.centre[1]), fr(v.k), v.toile.w, v.toile.h))
            }
            "profil-insertion" => {
                // profil-insertion [<i> [mm] | valider | renoncer] : l'insertion en
                // deux temps de l'atelier (2.50)
                match m.get(1).map(|x| x.as_str()) {
                    None => {}
                    Some("valider") => {
                        let (i, _) = self.profil_insertion.ok_or("aucune insertion en cours")?;
                        self.geste_profil(self.active, GesteProfil::Inserer(i))?;
                    }
                    Some("renoncer") => self.profil_insertion = None,
                    Some(_) => {
                        let i = num(1)?.checked_sub(1).ok_or("les segments se comptent depuis 1")?;
                        let p = self.profil_copie.as_ref().map(|c| c.profil.clone()).ok_or("aucun profil choisi")?;
                        cotes(&p).get(i).ok_or(format!("pas de segment {}", i + 1))?;
                        self.profil_choix = Some(ChoixProfil::Segment(i));
                        self.geste_profil(self.active, GesteProfil::OuvrirInsertion(i))?;
                        if let Some(x) = m.get(2) {
                            self.profil_insertion = Some((i, lire_nombre(x)?.max(0.0)));
                        }
                    }
                }
                Ok(etat(self))
            }
            "profil-pas" => {
                let x = lire_nombre(&reste)?;
                if x <= 0.0 {
                    return Err("un pas positif".into());
                }
                self.profil_pas = x;
                Ok(format!("grille de {} mm", fr(x)))
            }
            _ => Ok(etat(self)),
        }
    }
}

/// Une liste de bibliothèque sur plusieurs colonnes quand le panneau est assez
/// large (5.10.1, comme les types de slots du panneau Méca) : des lignes (nom,
/// légende, choisie) en rangées ; `detail` dessine le détail de la ligne choisie
/// sous sa rangée, sur toute la largeur. Rend le rang de la ligne touchée.
pub(super) fn liste_en_colonnes(cx: &mut Cx, b: &mut Body, base: Id, lignes: &[(String, String, bool)], mut detail: impl FnMut(&mut Cx, &mut Body, usize)) -> Option<usize> {
    let dp = cx.dp;
    let ecart = 12.0 * dp;
    let ncol = (((b.w + ecart) / (150.0 * dp + ecart)).floor() as usize).clamp(1, lignes.len().max(1));
    let lc = (b.w - ecart * (ncol as f32 - 1.0)) / ncol as f32;
    let mut touche = None;
    for (rang, rangee) in lignes.chunks(ncol).enumerate() {
        let y0 = b.y;
        let mut bas = y0;
        let mut ouvert = None;
        for (k, (titre, legende, est)) in rangee.iter().enumerate() {
            let i = rang * ncol + k;
            let x = b.x + k as f32 * (lc + ecart);
            let zone = if ncol == 1 { (b.rect().x, b.rect().w) } else { (x - ecart / 2.0, lc + ecart) };
            b.y = y0;
            if cx.ligne_double_dans(b, sub_id(base, i), zone, (x, lc), titre, None, legende, *est, true) {
                touche = Some(i);
            }
            bas = bas.max(b.y);
            if *est {
                ouvert = Some(i);
            }
        }
        b.y = bas;
        if let Some(i) = ouvert {
            detail(cx, b, i);
            b.y += 6.0 * dp;
        }
    }
    touche
}
