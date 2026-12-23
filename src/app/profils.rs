//! Le panneau Profils (la bibliothèque `Briques/profils`) et le mode Profil :
//! l'éditeur 2D du profil choisi, sur une grille en millimètres (voir
//! `crate::profil`). On modifie une copie de travail, qu'on enregistre ou
//! abandonne ; les briques gardent la copie des profils qu'elles reçoivent.
//!
//! Un doigt déplace la toile, deux la zooment (1.70). Une photo de
//! `Briques/calques` peut être posée en calque sous le profil, calée par deux
//! points de distance connue ; son réglage est gardé dans le fichier du profil.

use super::*;
use crate::profil::{Profil, Segment, P};

const PANNEAU_PROFILS: Id = id("panneau-profils");
const CHAMPS_PROFIL: Id = id("champs-profil");
const PRISES: Id = id("prises-profil");
const CORPS_PROFIL: Id = id("corps-profil");
const LIENS_PROFIL: Id = id("liens-profil");
const DOIGT_PROFIL: Id = id("doigt-profil");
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

/// Les opacités proposées pour le calque.
const OPACITES: [f64; 4] = [0.25, 0.5, 0.75, 1.0];

/// Les pas de grille proposés, en mm.
const PAS: [f64; 6] = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0];

/// Un geste de l'éditeur ou du panneau.
enum GesteProfil {
    SupprimerPoint(usize),
    Basculer(usize),
    Inserer(usize),
    Fermer(bool),
    Pas(f64),
    Recadrer,
    Enregistrer,
    Abandonner,
    /// Ouvrir ou fermer la liste des photos.
    ListeCalques(bool),
    ChoisirCalque(String),
    RetirerCalque,
    Opacite(f64),
    Masquer(bool),
    /// Un quart de tour dans le sens direct, autour du centre de la photo.
    Tourner,
    CadrerCalque,
    /// Commencer (vrai) ou annuler le calage.
    Caler(bool),
    Horizontale(bool),
    Origine(bool),
    Deplacer(bool),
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

/// Les côtés du profil : (point de départ, segment) ; un profil fermé qui ne
/// revient pas à son départ y gagne le côté droit qui le referme.
fn cotes(p: &Profil) -> Vec<(P, Segment)> {
    let mut l = Vec::new();
    let mut a = p.depart;
    for g in &p.segments {
        l.push((a, g.clone()));
        a = g.fin();
    }
    if p.ferme && !p.boucle() && !p.segments.is_empty() {
        l.push((a, Segment::Ligne(p.depart)));
    }
    l
}

/// Les points qu'on peut prendre : tous, sauf le dernier quand il est le départ.
fn points_pris(p: &Profil) -> Vec<usize> {
    let n = p.nombre_points();
    (0..n).filter(|&k| !(k > 0 && k == n - 1 && p.boucle())).collect()
}

/// Déplace le point `k` en `q` : les poignées qui y tiennent suivent, et le
/// départ entraîne la fin d'un profil qui y revient.
fn deplacer_point(p: &mut Profil, k: usize, q: P) {
    let Some(avant) = p.point(k) else { return };
    let d = [q[0] - avant[0], q[1] - avant[1]];
    let n = p.segments.len();
    let entrant = if k > 0 { Some(k - 1) } else if p.boucle() { Some(n - 1) } else { None };
    if let Some(i) = entrant {
        match &mut p.segments[i] {
            Segment::Courbe(_, c2, fin) => {
                c2[0] += d[0];
                c2[1] += d[1];
                *fin = q;
            }
            Segment::Ligne(fin) => *fin = q,
        }
    }
    if k < n {
        if let Segment::Courbe(c1, ..) = &mut p.segments[k] {
            c1[0] += d[0];
            c1[1] += d[1];
        }
    }
    if k == 0 {
        p.depart = q;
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

fn supprimer_point(p: &mut Profil, k: usize) -> Result<(), String> {
    let min = if p.ferme { 3 } else { 2 };
    if points_pris(p).len() <= min {
        return Err(format!("un profil {} garde au moins {min} points", if p.ferme { "fermé" } else { "ouvert" }));
    }
    let n = p.segments.len();
    if k == 0 {
        let boucle = p.boucle();
        let s = p.segments.remove(0);
        p.depart = s.fin();
        if boucle {
            let d = p.depart;
            if let Some(g) = p.segments.last_mut() {
                *g.fin_mut() = d;
            }
        }
    } else if k <= n {
        // Le segment qui y arrive disparaît ; celui qui en part part du point d'avant
        p.segments.remove(k - 1);
    } else {
        return Err("point inconnu".into());
    }
    Ok(())
}

/// Coupe le côté `i` en son milieu ; renvoie le rang du point ajouté.
fn inserer_point(p: &mut Profil, i: usize) -> Result<usize, String> {
    let (a, g) = cotes(p).get(i).cloned().ok_or("segment inconnu")?;
    if i == p.segments.len() {
        p.segments.push(Segment::Ligne(milieu(a, p.depart)));
        return Ok(i + 1);
    }
    match g {
        Segment::Ligne(b) => {
            p.segments[i] = Segment::Ligne(milieu(a, b));
            p.segments.insert(i + 1, Segment::Ligne(b));
        }
        Segment::Courbe(c1, c2, b) => {
            // de Casteljau à mi-course
            let (p01, p12, p23) = (milieu(a, c1), milieu(c1, c2), milieu(c2, b));
            let (p012, p123) = (milieu(p01, p12), milieu(p12, p23));
            let m = milieu(p012, p123);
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
    };
    if i == p.segments.len() {
        p.segments.push(nouveau);
    } else {
        p.segments[i] = nouveau;
    }
    Ok(())
}

/// Largeur et hauteur du contour, en mm.
fn dimensions(p: &Profil) -> (f64, f64) {
    let l = p.points(0);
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
    format!("{n} points{} · {} × {} mm{}", if courbes > 0 { format!(", {courbes} courbe{}", if courbes > 1 { "s" } else { "" }) } else { String::new() }, fr(l), fr(h), if p.ferme { "" } else { " · ouvert" })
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
        self.jeter_profil = false;
        Ok(())
    }

    /// Applique `f` à la copie de travail ; elle est modifiée si le profil change.
    fn modifier_copie(&mut self, f: impl FnOnce(&mut Profil) -> Result<(), String>) -> Result<(), String> {
        let c = self.profil_copie.as_mut().ok_or("aucun profil choisi")?;
        let mut p = c.profil.clone();
        f(&mut p)?;
        // L'égalité des profils ignore le calque : il compte ici
        if p != c.profil || p.calque != c.profil.calque {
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
                    deplacer_point(p, k, q);
                    Ok(())
                })
            }
            Champ::ControleProfil(j, axe) => {
                let x = lire_nombre(t)?;
                let Some(ChoixProfil::Segment(i)) = self.profil_choix else { return Err("aucun segment choisi".into()) };
                let (j, axe) = (*j, *axe);
                self.modifier_copie(|p| match p.segments.get_mut(i) {
                    Some(Segment::Courbe(c1, c2, _)) => {
                        if j == 0 {
                            c1[axe.min(1)] = x;
                        } else {
                            c2[axe.min(1)] = x;
                        }
                        Ok(())
                    }
                    _ => Err("ce segment n'est pas une courbe".into()),
                })
            }
            Champ::Calage => {
                let d = lire_nombre(t)?;
                self.appliquer_calage(d)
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
            GesteProfil::Basculer(i) => self.modifier_copie(|p| basculer(p, i))?,
            GesteProfil::Inserer(i) => {
                let mut k = 0;
                self.modifier_copie(|p| {
                    k = inserer_point(p, i)?;
                    Ok(())
                })?;
                self.profil_choix = Some(ChoixProfil::Point(k));
            }
            GesteProfil::Fermer(x) => {
                self.modifier_copie(|p| {
                    p.ferme = x;
                    Ok(())
                })?;
                self.profil_choix = None;
            }
            GesteProfil::Pas(x) => self.profil_pas = x,
            GesteProfil::Recadrer => {
                self.profil_vues.remove(&f);
            }
            GesteProfil::Enregistrer => return self.enregistrer_profil().map(Some),
            GesteProfil::Abandonner => self.abandonner_profil()?,
            GesteProfil::ListeCalques(x) => {
                self.calque_liste = if x { Some(self.lister_calques()?) } else { None };
            }
            GesteProfil::ChoisirCalque(nom) => {
                self.poser_calque(f, &nom)?;
                self.calque_liste = None;
            }
            GesteProfil::RetirerCalque => {
                self.modifier_copie(|p| {
                    p.calque = None;
                    Ok(())
                })?;
                self.profil_calage = None;
                self.profil_deplacer = false;
            }
            GesteProfil::Opacite(x) => self.modifier_calque(|c| c.opacite = x)?,
            GesteProfil::Masquer(x) => self.calque_masque = x,
            GesteProfil::Tourner => self.modifier_calque(|c| c.angle = crate::profil::angle_net(c.angle + 90.0))?,
            GesteProfil::CadrerCalque => self.cadrer_calque(f)?,
            GesteProfil::Caler(x) => {
                self.profil_calage = x.then(Vec::new);
                self.profil_deplacer = false;
                self.calque_masque = false;
            }
            GesteProfil::Horizontale(x) => self.calage_horizontale = x,
            GesteProfil::Origine(x) => self.calage_origine = x,
            GesteProfil::Deplacer(x) => {
                self.profil_deplacer = x;
                if x {
                    self.profil_calage = None;
                    self.calque_masque = false;
                }
            }
        }
        Ok(None)
    }

    /// Les photos du dossier des calques.
    fn lister_calques(&self) -> Result<Vec<String>, String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        Stock::new(dossier).calques()
    }

    /// Pose la photo `nom` en calque sous le profil choisi : centrée sur la vue
    /// de la cellule `f`, de la largeur qu'on y voit (un ancien calque garde sa
    /// place et sa taille).
    fn poser_calque(&mut self, f: CelluleId, nom: &str) -> Result<(), String> {
        if self.calque_echec.as_ref().is_some_and(|e| e.0 == nom) {
            self.calque_echec = None;
        }
        let (centre, largeur) = self.profil_vues.get(&f).map_or(([0.0; 2], 100.0), |v| (v.centre, (v.toile.w as f64 / v.k * 0.9).max(1e-3)));
        self.modifier_copie(|p| {
            p.calque = Some(match p.calque.take() {
                Some(c) => crate::profil::Calque { fichier: nom.to_string(), ..c },
                None => crate::profil::Calque { fichier: nom.to_string(), centre, largeur, angle: 0.0, opacite: 0.5 },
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
        let ph = self.calque_photo.clone().filter(|ph| ph.fichier == c.fichier).ok_or("photo pas encore lue")?;
        let coins = c.coins(ph.w as f64, ph.h as f64);
        let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
        for q in coins {
            for i in 0..2 {
                min[i] = min[i].min(q[i]);
                max[i] = max[i].max(q[i]);
            }
        }
        let v = self.profil_vues.get_mut(&f).ok_or("pas de vue")?;
        let t = v.toile;
        v.centre = milieu(min, max);
        v.k = ((t.w as f64 / (max[0] - min[0]).max(1e-6)).min(t.h as f64 / (max[1] - min[1]).max(1e-6)) * 0.95).clamp(1e-3, 1e4);
        Ok(())
    }

    /// Demande la lecture de la photo `nom` si elle n'est ni lue, ni en échec,
    /// ni déjà demandée : la boucle de rendu la lit avant l'image suivante.
    fn demander_photo(&mut self, nom: &str) {
        if self.calque_photo.as_ref().is_some_and(|p| p.fichier == nom) || self.calque_echec.as_ref().is_some_and(|e| e.0 == nom) || self.calque_demande.as_ref().is_some_and(|d| d.0 == nom) {
            return;
        }
        let Some(d) = self.dossier.clone() else { return };
        self.calque_demande = Some((nom.to_string(), Stock::new(d).dossier_calques().join(nom)));
        self.image_de_plus = true;
    }

    /// Le chemin de la photo à lire, s'il y en a une de demandée.
    pub fn calque_a_lire(&self) -> Option<PathBuf> {
        self.calque_demande.as_ref().map(|d| d.1.clone())
    }

    /// La photo demandée, lue (largeur, hauteur, RGBA) ou non.
    pub fn calque_lu(&mut self, r: Option<(usize, usize, Vec<u8>)>) {
        let Some((fichier, _)) = self.calque_demande.take() else { return };
        match r {
            Some((w, h, rgba)) => {
                let num = self.calque_photo.as_ref().map_or(0, |p| p.num) + 1;
                self.calque_photo = Some(Arc::new(Photo { fichier, w, h, rgba, num }));
                self.calque_echec = None;
            }
            None => self.calque_echec = Some((fichier, "photo absente ou illisible".into())),
        }
        self.image_de_plus = true;
    }

    /// La photo lue, pour la texture du rendu.
    pub fn photo(&self) -> Option<&Photo> {
        self.calque_photo.as_deref()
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

    /// Un toucher bref en (`x`, `y`) sur la toile de la cellule `f` : un point du
    /// calage en cours, sinon le côté le plus proche choisi.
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
        let Some(p) = self.profil_copie.as_ref().map(|c| c.profil.clone()) else { return };
        let ecran = |q: P| -> [f32; 2] { [t.cx() + ((q[0] - centre[0]) * k) as f32, t.cy() - ((q[1] - centre[1]) * k) as f32] };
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
                if cx.row_info(&mut b, sub_id(LIENS_PROFIL, f as usize * 10_000 + 100 + i), &x.nom, None, &resume(x), false) {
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
        cx.dl.rrect(toile, 0.0, col.surface);
        // Le calque, sous la grille et le profil
        if let Some(cq) = p.calque.clone() {
            self.demander_photo(&cq.fichier);
            if let Some(ph) = self.calque_photo.as_ref().filter(|ph| ph.fichier == cq.fichier && !self.calque_masque) {
                cx.dl.photo(cq.coins(ph.w as f64, ph.h as f64).map(ecran), cq.opacite as f32);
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
        for (i, (a, g)) in cs.iter().enumerate() {
            if let Segment::Courbe(c1, c2, b) = g {
                let sel = choix == Some(ChoixProfil::Segment(i));
                for (bout, q) in [(*a, *c1), (*b, *c2)] {
                    cx.dl.line(ecran(bout), ecran(q), 1.0 * dp, if sel { col.accent } else { col.pale });
                    disque(cx, ecran(q), if sel { 5.0 * dp } else { 4.0 * dp }, POIGNEE);
                }
            }
        }
        // Les points ; le départ en carré
        for kp in points_pris(&p) {
            let Some(q) = p.point(kp) else { continue };
            let e = ecran(q);
            let sel = choix == Some(ChoixProfil::Point(kp));
            let r = if sel { 7.0 * dp } else { 5.0 * dp };
            let teinte = if sel { col.accent } else { col.texte };
            if kp == 0 {
                cx.dl.rrect(Rect::new(e[0] - r, e[1] - r, 2.0 * r, 2.0 * r), 1.5 * dp, teinte);
            } else {
                disque(cx, e, r, teinte);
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
        } else if let Some((pr, pos, bouge)) = tenue {
            self.active = f;
            let nouveau = Some(match pr {
                Prise::Point(k) | Prise::Calage(k) => ChoixProfil::Point(k),
                Prise::Poignee(i, _) => ChoixProfil::Segment(i),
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
                        Prise::Point(k) => deplacer_point(p, k, q),
                        Prise::Poignee(i, j) => poser_poignee(p, i, j, q),
                        Prise::Calage(_) => {}
                    }
                    Ok(())
                });
            }
        }

        // Les réglages, sous la toile
        let mut b = cx.body(sub_id(CORPS_PROFIL, f as usize), corps, &self.scrolls);
        let modifie = self.profil_copie.as_ref().is_some_and(|c| c.modifie);
        let lien = |k: usize| sub_id(LIENS_PROFIL, f as usize * 10_000 + k);
        cx.section(&mut b, if modifie { "PROFIL (MODIFIÉ)" } else { "PROFIL" });
        cx.note(&mut b, &format!("{} : {}", p.nom, resume(&p)));
        if let Some(x) = &self.avis_profils {
            cx.note(&mut b, x);
        }
        if let Some(d) = p.defaut() {
            cx.note(&mut b, &format!("Inutilisable comme section : {d}."));
        }
        let mut geste: Option<GesteProfil> = None;
        let mut nouvelle: Option<Saisie> = None;
        let champs = |r: usize| move |j: usize| sub_id(CHAMPS_PROFIL, (f as usize * 8 + r) * 4 + j);
        match self.profil_choix {
            Some(ChoixProfil::Point(kp)) if p.point(kp).is_some() => {
                let q = p.point(kp).unwrap_or_default();
                let titre = if kp == 0 { "départ".to_string() } else { format!("point {kp}") };
                rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(0), &titre, vec![(Champ::PointProfil(0), fr(q[0])), (Champ::PointProfil(1), fr(q[1]))], 0, &p.id);
                if cx.liens(&mut b, lien(1), &["Supprimer le point"]).is_some() {
                    geste = Some(GesteProfil::SupprimerPoint(kp));
                }
            }
            Some(ChoixProfil::Segment(i)) if i < cs.len() => {
                let courbe = matches!(cs[i].1, Segment::Courbe(..));
                let ferme_seul = i == p.segments.len();
                cx.note(&mut b, &format!("Segment {} : {}{}", i + 1, if courbe { "courbe de Bézier" } else { "droit" }, if ferme_seul { ", il referme le profil" } else { "" }));
                if let (Segment::Courbe(c1, c2, _), false) = (&cs[i].1, ferme_seul) {
                    rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(1), "contrôle 1", vec![(Champ::ControleProfil(0, 0), fr(c1[0])), (Champ::ControleProfil(0, 1), fr(c1[1]))], 0, &p.id);
                    rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(2), "contrôle 2", vec![(Champ::ControleProfil(1, 0), fr(c2[0])), (Champ::ControleProfil(1, 1), fr(c2[1]))], 0, &p.id);
                }
                match cx.liens(&mut b, lien(2), &[if courbe { "En segment droit" } else { "En courbe" }, "Insérer un point"]) {
                    Some(0) => geste = Some(GesteProfil::Basculer(i)),
                    Some(_) => geste = Some(GesteProfil::Inserer(i)),
                    None => {}
                }
            }
            _ => cx.note(&mut b, "Toucher un point pour le glisser ou le régler, un segment pour le choisir."),
        }
        let t = if p.ferme { ["[fermé]", "ouvert"] } else { ["fermé", "[ouvert]"] };
        match cx.liens(&mut b, lien(3), &t) {
            Some(0) if !p.ferme => geste = Some(GesteProfil::Fermer(true)),
            Some(1) if p.ferme => geste = Some(GesteProfil::Fermer(false)),
            _ => {}
        }
        cx.note(&mut b, "Grille, en mm :");
        let t: Vec<String> = PAS.iter().map(|x| if (x - self.profil_pas).abs() < 1e-12 { format!("[{}]", fr(*x)) } else { fr(*x) }).collect();
        if let Some(k) = cx.liens(&mut b, lien(4), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
            geste = Some(GesteProfil::Pas(PAS[k]));
        }
        if cx.liens(&mut b, lien(5), &["Recadrer"]).is_some() {
            geste = Some(GesteProfil::Recadrer);
        }
        // Le calque
        match p.calque.clone() {
            None => {
                if self.calque_liste.is_none() && cx.liens(&mut b, lien(10), &["Calque…"]).is_some() {
                    geste = Some(GesteProfil::ListeCalques(true));
                }
            }
            Some(cq) => {
                cx.note(&mut b, &format!("Calque : {} · {} mm de large", cq.fichier, fr((cq.largeur * 10.0).round() / 10.0)));
                if let Some(e) = self.calque_echec.as_ref().filter(|e| e.0 == cq.fichier) {
                    cx.note(&mut b, &format!("{} : {}.", e.0, e.1));
                } else if self.calque_demande.is_some() {
                    cx.note(&mut b, "Lecture de la photo…");
                }
                match self.profil_calage.as_ref().map(|l| l.len()) {
                    Some(n) if n < 2 => {
                        cx.note(&mut b, if n == 0 { "Calage : toucher le point A sur la photo." } else { "Calage : toucher le point B." });
                        if cx.liens(&mut b, lien(11), &["Annuler le calage"]).is_some() {
                            geste = Some(GesteProfil::Caler(false));
                        }
                    }
                    Some(_) => {
                        let l = self.profil_calage.clone().unwrap_or_default();
                        let vu = (l[1][0] - l[0][0]).hypot(l[1][1] - l[0][1]);
                        cx.note(&mut b, "A et B se glissent au doigt. Leur distance réelle :");
                        rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(3), "en mm", vec![(Champ::Calage, fr((vu * 100.0).round() / 100.0))], 0, &p.id);
                        let t = [if self.calage_horizontale { "[A–B horizontal]" } else { "A–B horizontal" }, if self.calage_origine { "[A sur l'origine]" } else { "A sur l'origine" }];
                        match cx.liens(&mut b, lien(12), &t) {
                            Some(0) => geste = Some(GesteProfil::Horizontale(!self.calage_horizontale)),
                            Some(_) => geste = Some(GesteProfil::Origine(!self.calage_origine)),
                            None => {}
                        }
                        if cx.liens(&mut b, lien(13), &["Annuler le calage"]).is_some() {
                            geste = Some(GesteProfil::Caler(false));
                        }
                    }
                    None => {
                        let t: Vec<String> = OPACITES.iter().map(|x| {
                            let s = format!("{} %", (x * 100.0).round());
                            if (x - cq.opacite).abs() < 1e-9 { format!("[{s}]") } else { s }
                        }).collect();
                        if let Some(k) = cx.liens(&mut b, lien(14), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                            geste = Some(GesteProfil::Opacite(OPACITES[k]));
                        }
                        let deplacer = if self.profil_deplacer { "[Déplacer]" } else { "Déplacer" };
                        match cx.liens(&mut b, lien(15), &["Caler", deplacer, "Tourner d'un quart"]) {
                            Some(0) => geste = Some(GesteProfil::Caler(true)),
                            Some(1) => geste = Some(GesteProfil::Deplacer(!self.profil_deplacer)),
                            Some(_) => geste = Some(GesteProfil::Tourner),
                            None => {}
                        }
                        match cx.liens(&mut b, lien(16), &[if self.calque_masque { "Montrer" } else { "Masquer" }, "Cadrer", "Changer…", "Retirer"]) {
                            Some(0) => geste = Some(GesteProfil::Masquer(!self.calque_masque)),
                            Some(1) => geste = Some(GesteProfil::CadrerCalque),
                            Some(2) => geste = Some(GesteProfil::ListeCalques(self.calque_liste.is_none())),
                            Some(_) => geste = Some(GesteProfil::RetirerCalque),
                            None => {}
                        }
                        if self.profil_deplacer {
                            cx.note(&mut b, "Un doigt glisse la photo ; deux doigts gardent la vue.");
                        }
                    }
                }
            }
        }
        if let Some(l) = self.calque_liste.clone() {
            if l.is_empty() {
                cx.note(&mut b, "Aucune photo : déposer des images (jpg, png, webp) dans Briques/calques.");
            } else {
                cx.note(&mut b, "Photos de Briques/calques :");
                if let Some(k) = cx.liens(&mut b, lien(17), &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                    geste = Some(GesteProfil::ChoisirCalque(l[k].clone()));
                }
            }
            if cx.liens(&mut b, lien(18), &["Fermer la liste"]).is_some() {
                geste = Some(GesteProfil::ListeCalques(false));
            }
        }
        if modifie {
            match cx.liens(&mut b, lien(6), &["Enregistrer", "Abandonner"]) {
                Some(0) => geste = Some(GesteProfil::Enregistrer),
                Some(_) => geste = Some(GesteProfil::Abandonner),
                None => {}
            }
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
        cx.text_at(onglets.x, onglets.cy(), "Profils et réseaux", 15.0, texte);
        let mut b = cx.body(PANNEAU_PROFILS, corps, &self.scrolls);
        let nouveau = cx.section_lien(&mut b, sub_id(PANNEAU_PROFILS, 1), "PROFILS", "Nouveau");
        if let Some(x) = &self.avis_profils {
            cx.note(&mut b, x);
        }
        let liste = self.bibliotheque_profils();
        if liste.is_empty() {
            cx.note(&mut b, "Aucun profil dans Briques/profils.");
        }
        let mut choix: Option<Option<String>> = None;
        let mut nouvelle: Option<Saisie> = None;
        // 0 : copier, 1 : demander la corbeille, 2 : confirmer, 3 : renoncer
        let mut geste: Option<usize> = None;
        let choisi = self.profil_copie.as_ref().map(|c| (c.profil.clone(), c.modifie));
        for (i, x) in liste.iter().enumerate() {
            let est = choisi.as_ref().is_some_and(|c| c.0.id == x.id);
            let vu = choisi.as_ref().filter(|_| est).map_or(x.as_ref().clone(), |c| c.0.clone());
            let info = if est && choisi.as_ref().is_some_and(|c| c.1) { format!("modifié · {}", resume(&vu)) } else { resume(&vu) };
            if cx.row_info(&mut b, sub_id(PANNEAU_PROFILS, 100 + i), &vu.nom, None, &info, est) {
                choix = Some(if est { None } else { Some(x.id.clone()) });
            }
            if !est {
                continue;
            }
            rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, |k| sub_id(CHAMPS_PROFIL, 1_000_000 + k), "nom", vec![(Champ::NomProfil, vu.nom.clone())], 0, &x.id);
            let usages = self.usages_profil(&x.id);
            cx.note(&mut b, &match usages.len() {
                0 => "Aucune brique du catalogue n'en garde de copie.".to_string(),
                n if n <= 4 => format!("Copié dans : {}.", usages.join(", ")),
                n => format!("Copié dans {n} briques, dont {}.", usages[..3].join(", ")),
            });
            cx.note(&mut b, &format!("Briques/profils/{}.{}", x.id, crate::profil::EXT));
            if self.jeter_profil {
                cx.note(&mut b, "Mettre ce profil à la corbeille ? Les briques gardent leur copie.");
                match cx.liens(&mut b, sub_id(PANNEAU_PROFILS, 4), &["Confirmer la suppression", "Fermer"]) {
                    Some(0) => geste = Some(2),
                    Some(_) => geste = Some(3),
                    None => {}
                }
            } else {
                match cx.liens(&mut b, sub_id(PANNEAU_PROFILS, 5), &["Copier", "Supprimer le profil"]) {
                    Some(0) => geste = Some(0),
                    Some(_) => geste = Some(1),
                    None => {}
                }
            }
        }
        self.section_reseaux(cx, &mut b, &mut nouvelle);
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
                        });
                    }
                    if let Some(d) = p.defaut() {
                        l.push(format!("  défaut : {d}"));
                    }
                    l.push(format!("  choisi : {:?}", s.profil_choix));
                    if let Some(c) = &p.calque {
                        let lu = match (&s.calque_photo, &s.calque_echec) {
                            (Some(ph), _) if ph.fichier == c.fichier => format!("lu {} × {} px", ph.w, ph.h),
                            (_, Some(e)) if e.0 == c.fichier => e.1.clone(),
                            _ => "pas encore lu".into(),
                        };
                        l.push(format!("  calque {} : centre {} {}, largeur {}, angle {}°, opacité {} ({lu}){}", c.fichier, fr(c.centre[0]), fr(c.centre[1]), fr(c.largeur), fr(c.angle), fr(c.opacite), if s.calque_masque { ", masqué" } else { "" }));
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
                        deplacer_point(p, k, q);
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
                        let mut k = 0;
                        self.modifier_copie(|p| {
                            k = inserer_point(p, i)?;
                            Ok(())
                        })?;
                        self.profil_choix = Some(ChoixProfil::Point(k));
                    }
                    Some(c @ ("c1" | "c2")) => {
                        let q = [lire_nombre(m.get(3).ok_or("c1|c2 x y")?)?, lire_nombre(m.get(4).ok_or("c1|c2 x y")?)?];
                        let j = if c == "c1" { 0 } else { 1 };
                        if !courbe {
                            return Err("ce segment n'est pas une courbe".into());
                        }
                        self.modifier_copie(|p| {
                            poser_poignee(p, i, j, q);
                            Ok(())
                        })?;
                    }
                    Some(x) => return Err(format!("profil-segment <i> [courbe|droit|inserer|c1 x y|c2 x y], pas {x}")),
                }
                Ok(etat(self))
            }
            "profil-supprimer-point" => {
                let k = num(1)?;
                self.modifier_copie(|p| supprimer_point(p, k))?;
                self.profil_choix = None;
                Ok(etat(self))
            }
            "profil-calques" => Ok(self.lister_calques()?.join("\n")),
            "profil-calque" => {
                // profil-calque [aucun|<fichier>] : retirer ou poser une photo
                if reste == "aucun" {
                    self.geste_profil(self.active, GesteProfil::RetirerCalque)?;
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
