//! Le mode Réseau : l'éditeur 3D du réseau choisi (voir `crate::reseau`), et sa
//! bibliothèque dans le panneau Profils et réseaux. La vue montre le sol
//! quadrillé, les arêtes et les sommets ; on glisse un sommet à plat (sur le plan
//! horizontal de sa hauteur), ou le long d'un axe par les flèches X, Y, Z du
//! sommet choisi, toujours aimanté sur la grille. Sous la vue : les champs de ce
//! qui est choisi et les gestes (Prolonger, Relier à…, Couper, Supprimer). On
//! modifie une copie de travail, qu'on enregistre ou abandonne.
//!
//! Chaque cellule Réseau a sa vue (1.80) : la 3D (caméra libre, ou placée en
//! isométrie), ou une vue d'axe orthogonale (côté XY, dessus XZ, face ZY) où
//! un doigt déplace la vue, deux la zooment, et où un sommet glisse dans le
//! plan. Chaque plan peut recevoir une photo en calque, calée comme celle des
//! profils, gardée dans le fichier du réseau.

use super::*;
use crate::reseau::{net, Plan, Reseau, P3};

const CHAMPS_RESEAU: Id = id("champs-reseau");
const CORPS_RESEAU: Id = id("corps-reseau");
const LIENS_RESEAU: Id = id("liens-reseau");
const PANNEAU_RESEAUX: Id = id("panneau-reseaux");
const RECADRER_RESEAU: Id = id("recadrer-reseau");
const VUES_RESEAU: Id = id("vues-reseau");
const GRILLE_RESEAU: Id = id("grille-reseau");
/// Le doigt capturé dans la vue d'une cellule Réseau.
const DOIGT_RESEAU: Id = id("doigt-reseau");

/// Unités de la scène par mm (l'échelle des procédures par défaut).
const ECHELLE: f64 = 0.01;
/// Les pas de grille proposés, en mm.
const PAS: [f64; 5] = [1.0, 5.0, 10.0, 20.0, 50.0];

/// La copie de travail du réseau choisi.
pub(super) struct CopieReseau {
    pub reseau: Reseau,
    pub modifie: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum ChoixReseau {
    Sommet(usize),
    Arete(usize),
}

/// La vue d'axe d'une cellule Réseau : son plan, le point du plan au centre
/// de la vue (mm) et l'échelle (pixels par mm).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct VueAxe {
    pub plan: Plan,
    pub centre: [f64; 2],
    pub k: f64,
}

/// La construction du verse posée en calque dans la vue d'une cellule Réseau
/// (6.40) : translucide, dans le repère d'un de ses slots, celui qui portera la
/// brique tirée du réseau (le slot vient sur l'origine du réseau, axes alignés,
/// comme une brique dont le slot est à son origine s'y accroche).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fond {
    pub visible: bool,
    /// L'opacité, de 0,05 à 1.
    pub opacite: f64,
    /// Le slot de repère : (rang d'instance, id du slot) ; rien : l'origine de
    /// la construction.
    pub slot: Option<(usize, String)>,
    /// Le plan de la construction où se dessine le profil, dans une cellule
    /// Profil (6.80).
    pub plan: Plan,
    /// Ce plan vu de l'autre côté (6.80.1).
    pub renverse: bool,
    /// À la place du plan : celui d'une section du balayage d'un réseau
    /// (6.90).
    pub section: Option<super::profils::PlanSection>,
}

/// Les opacités proposées pour le calque de construction.
pub(super) const OPACITES_FOND: [f64; 5] = [0.2, 0.35, 0.5, 0.75, 1.0];

/// Un pourcentage pour l'affichage.
pub(super) fn pourcent(x: f64) -> String {
    format!("{} %", (x * 100.0).round())
}

/// La matrice (unités Briques → écran) et l'œil de la vue d'une cellule Réseau :
/// la caméra en 3D ; dans une vue d'axe, la projection orthogonale de `Projo`,
/// la profondeur selon l'axe de la vue (6.40).
pub(super) fn vue_reseau(cam: &Camera, axe: Option<VueAxe>, zone: Rect) -> (Mat4, [f32; 3]) {
    let (_, mvp, eye) = vue(cam, zone);
    let Some(a) = axe else { return (mvp, eye) };
    let (u, v): (P3, P3) = match a.plan {
        Plan::XY => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        Plan::XZ => ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        Plan::ZY => ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
    };
    vue_plan(u, v, a.centre, a.k, zone)
}

/// La projection orthogonale du plan (`u`, `v`) du monde sur `zone` : `centre`
/// (mm, dans le plan) au milieu, `k` pixels par mm, la profondeur selon u × v,
/// vers l'œil (6.80 : partagée avec la toile du profil).
pub(super) fn vue_plan(u: P3, v: P3, centre: [f64; 2], k: f64, zone: Rect) -> (Mat4, [f32; 3]) {
    let d: P3 = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    // Des axes à l'échelle (le plan d'une section, 6.90) : la profondeur unitaire
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-12);
    let d: P3 = d.map(|x| x / n);
    let a = VueAxe { plan: Plan::XY, centre, k };
    let (sx, sy) = (2.0 * a.k / zone.w.max(1.0) as f64, 2.0 * a.k / zone.h.max(1.0) as f64);
    // ±200 unités (20 m) de profondeur
    let s = 1.0 / 200.0;
    let mut m = [0.0f32; 16];
    for k in 0..3 {
        m[k * 4] = (u[k] * sx / ECHELLE) as f32;
        m[k * 4 + 1] = (v[k] * sy / ECHELLE) as f32;
        m[k * 4 + 2] = (-d[k] * s) as f32;
    }
    m[12] = (-a.centre[0] * sx) as f32;
    m[13] = (-a.centre[1] * sy) as f32;
    m[15] = 1.0;
    (m, d.map(|x| (x * 1000.0) as f32))
}

/// Le conjugué d'un quaternion unitaire.
fn conj(q: [f64; 4]) -> [f64; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

/// Ce que le doigt a pris en se posant.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Prise {
    /// Un slot de la construction en calque, pendant le choix du repère (son
    /// rang dans `slots_fond`).
    SlotFond(usize),
    /// La flèche d'un axe du sommet choisi.
    Fleche(usize),
    Sommet(usize),
    Arete(usize),
    /// Un point du calage du calque (A : 0, B : 1).
    Calage(usize),
    /// Rien : un toucher bref ne choisit plus rien, un glisser tourne la vue.
    Vide,
}

/// Un doigt posé dans la vue d'une cellule Réseau.
pub(super) struct DoigtReseau {
    f: CelluleId,
    zone: Rect,
    prise: Prise,
    /// Où il s'est posé.
    x0: f32,
    y0: f32,
    /// La place du sommet pris, au départ (mm).
    depart: P3,
    /// Le long d'une flèche : sa direction à l'écran et ses pixels par mm.
    u: [f32; 2],
    ppmm: f32,
    /// À plat : l'écart entre le point visé sous le doigt et le sommet (mm).
    decalage: P3,
    /// Sa dernière place (pour glisser un calque).
    dernier: (f32, f32),
}

/// Un geste du mode Réseau ou du panneau.
enum GesteReseau {
    Prolonger(usize),
    /// Le sommet devient lisse (oui) ou un coude ordinaire (non).
    Lisse(usize, bool),
    /// Tous les coudes deviennent lisses.
    LisserTout,
    /// La construction en calque : montrée ou masquée, son opacité, le choix de
    /// son slot de repère (commencé ou abandonné), le retour à l'origine.
    FondVisible(bool),
    FondOpacite(f64),
    FondChoisir(bool),
    FondOrigine,
    /// Les sections du balayage (6.50) : en ajouter une, en retirer une, ouvrir
    /// (ou fermer) la liste des profils d'une section, lui donner un profil.
    AjouterSection,
    RetirerSection(usize),
    OuvrirSection(Option<usize>),
    ProfilSection(usize, String),
    Relier(usize),
    Renoncer,
    Couper(usize),
    SupprimerSommet(usize),
    SupprimerArete(usize),
    NouveauSommet,
    Pas(f64),
    Recadrer,
    Enregistrer,
    Abandonner,
    /// La vue de la cellule : 3D (aucun plan) ou une vue d'axe.
    Vue(Option<Plan>),
    /// La 3D, la caméra en isométrie.
    Iso,
    Calque(calques::GesteCalque),
}

/// La vue (en haut) et les réglages (en bas) d'une cellule Réseau.
pub(super) fn zones_reseau(c: Rect) -> (Rect, Rect) {
    let haut = (c.h * 0.6).round();
    (Rect::new(c.x, c.y, c.w, haut), Rect::new(c.x, c.y + haut, c.w, c.h - haut))
}

/// `x` sur la grille de pas `pas`.
fn sur_grille(x: f64, pas: f64) -> f64 {
    net((x / pas).round() * pas)
}

/// Une ligne de résumé : sommets, arêtes, longueur (celle que suivent tubulure
/// et balayage, arcs des coudes compris : 6.70).
fn resume(r: &Reseau) -> String {
    let (n, m) = (r.sommets.len(), r.aretes.len());
    let l: f64 = crate::tubulure::longueurs_suivies(r, SEG_MESURE).iter().sum();
    format!("{n} sommet{} · {m} arête{} · {} mm", if n > 1 { "s" } else { "" }, if m > 1 { "s" } else { "" }, mm1(l))
}

/// Segments d'un quart de tour pour mesurer un réseau : ceux du niveau de
/// détail 0 du balayage et de la tubulure.
const SEG_MESURE: usize = 12;

/// Une longueur en mm, au dixième.
fn mm1(x: f64) -> String {
    fr(net((x * 10.0).round() / 10.0))
}

/// Ce que le degré d'un sommet en fera dans une tubulure.
fn role(d: usize) -> &'static str {
    match d {
        0 => "isolé",
        1 => "bout libre",
        2 => "coude",
        _ => "nœud",
    }
}

/// La projection d'une cellule Réseau : mm → écran, en perspective par la
/// caméra, ou orthogonale dans une vue d'axe.
struct Projo {
    mvp: Mat4,
    zone: Rect,
    /// La direction de l'œil vue du point visé (unitaire).
    oeil: [f32; 3],
    axe: Option<VueAxe>,
}

impl Projo {
    fn new(cam: &Camera, zone: Rect, axe: Option<VueAxe>) -> Projo {
        let (_, mvp, _) = vue(cam, zone);
        let (sy, cy, sp, cp) = (cam.yaw.sin(), cam.yaw.cos(), cam.pitch.sin(), cam.pitch.cos());
        let oeil = match axe {
            Some(a) => {
                let mut o = [0.0; 3];
                o[a.plan.profondeur()] = 1.0;
                o
            }
            None => [sy * cp, sp, cy * cp],
        };
        Projo { mvp, zone, oeil, axe }
    }

    /// Un point (u, v) du plan d'une vue d'axe, à l'écran.
    fn ecran_uv(&self, a: &VueAxe, uv: [f64; 2]) -> [f32; 2] {
        [self.zone.cx() + ((uv[0] - a.centre[0]) * a.k) as f32, self.zone.cy() - ((uv[1] - a.centre[1]) * a.k) as f32]
    }

    /// Le point (u, v) du plan sous l'écran (x, y), dans une vue d'axe.
    fn plan_en(&self, x: f32, y: f32) -> Option<[f64; 2]> {
        let a = self.axe?;
        Some([a.centre[0] + (x - self.zone.cx()) as f64 / a.k, a.centre[1] - (y - self.zone.cy()) as f64 / a.k])
    }

    fn ecran(&self, p: P3) -> Option<[f32; 2]> {
        if let Some(a) = &self.axe {
            return Some(self.ecran_uv(a, a.plan.uv(p)));
        }
        let q = p.map(|x| (x * ECHELLE) as f32);
        let m = &self.mvp;
        let x = m[0] * q[0] + m[4] * q[1] + m[8] * q[2] + m[12];
        let y = m[1] * q[0] + m[5] * q[1] + m[9] * q[2] + m[13];
        let w = m[3] * q[0] + m[7] * q[1] + m[11] * q[2] + m[15];
        let c = self.zone;
        (w > 0.03).then(|| [c.x + (x / w + 1.0) / 2.0 * c.w, c.y + (1.0 - y / w) / 2.0 * c.h])
    }

    /// Les flèches du sommet `v` : (axe, pointe, direction à l'écran, pixels par
    /// mm) ; un axe presque dans l'axe de la vue n'en a pas.
    fn fleches(&self, v: P3, longueur: f32) -> Vec<(usize, [f32; 2], [f32; 2], f32)> {
        let Some(e) = self.ecran(v) else { return Vec::new() };
        let mut l = Vec::new();
        for k in 0..3 {
            if self.oeil[k].abs() > 0.96 {
                continue;
            }
            let mut w = v;
            w[k] += 1.0;
            let Some(e1) = self.ecran(w) else { continue };
            let d = [e1[0] - e[0], e1[1] - e[1]];
            let n = d[0].hypot(d[1]);
            if n < 1e-4 {
                continue;
            }
            let u = [d[0] / n, d[1] / n];
            l.push((k, [e[0] + u[0] * longueur, e[1] + u[1] * longueur], u, n));
        }
        l
    }
}

/// La distance de `q` au segment `a`–`b`, à l'écran.
fn distance_ecran(q: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (q[0] - a[0] - t * dx).hypot(q[1] - a[1] - t * dy)
}

fn disque(cx: &mut Cx, e: [f32; 2], r: f32, teinte: Color) {
    cx.dl.rrect(Rect::new(e[0] - r, e[1] - r, 2.0 * r, 2.0 * r), r, teinte);
}

pub(super) fn avec_alpha(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], (c[3] as f32 * a) as u8]
}

/// Un trait de `a` à `b` en tirets.
fn tirets(cx: &mut Cx, a: [f32; 2], b: [f32; 2], epais: f32, pas: f32, teinte: Color) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy);
    let n = ((l / pas) as usize).clamp(1, 200);
    for i in (0..n).step_by(2) {
        let (t0, t1) = (i as f32 / n as f32, ((i + 1) as f32 / n as f32).min(1.0));
        cx.dl.line([a[0] + dx * t0, a[1] + dy * t0], [a[0] + dx * t1, a[1] + dy * t1], epais, teinte);
    }
}

impl App {
    pub(super) fn bibliotheque_reseaux(&self) -> Vec<Arc<Reseau>> {
        self.catalogue.as_ref().map(|c| c.reseaux.clone()).unwrap_or_default()
    }

    /// Le réseau `id` tel qu'on le voit : la copie de travail si c'est lui, sinon
    /// celui de la bibliothèque.
    pub(super) fn reseau_vu(&self, id: &str) -> Option<Arc<Reseau>> {
        if let Some(c) = self.reseau_copie.as_ref().filter(|c| c.reseau.id == id) {
            return Some(Arc::new(c.reseau.clone()));
        }
        self.catalogue.as_ref()?.reseaux.iter().find(|r| r.id == id).cloned()
    }

    /// Choisit le réseau `id` (rien : aucun) ; refusé tant que la copie de travail
    /// d'un autre a des modifications.
    fn choisir_reseau(&mut self, id: Option<String>) -> Result<(), String> {
        let actuel = self.reseau_copie.as_ref().map(|c| c.reseau.id.clone());
        if actuel == id {
            return Ok(());
        }
        if let Some(c) = self.reseau_copie.as_ref().filter(|c| c.modifie) {
            return Err(format!("« {} » a des modifications : Enregistrer ou Abandonner d'abord", c.reseau.nom));
        }
        if !self.valider_saisie() {
            self.saisie = None;
        }
        self.reseau_calage = None;
        self.reseau_deplacer = false;
        self.reseau_calque_liste = None;
        self.reseau_copie = match &id {
            Some(id) => Some(CopieReseau { reseau: self.catalogue.as_ref().and_then(|c| c.reseaux.iter().find(|r| &r.id == id)).map(|r| r.as_ref().clone()).ok_or(format!("réseau inconnu : {id}"))?, modifie: false }),
            None => None,
        };
        self.reseau_choix = None;
        self.reseau_relier = None;
        self.jeter_reseau = false;
        self.avis_reseaux = None;
        Ok(())
    }

    /// Applique `f` à la copie de travail ; elle est modifiée si le réseau change.
    fn modifier_reseau_copie<T>(&mut self, f: impl FnOnce(&mut Reseau) -> Result<T, String>) -> Result<T, String> {
        let c = self.reseau_copie.as_mut().ok_or("aucun réseau choisi")?;
        let mut r = c.reseau.clone();
        let x = f(&mut r)?;
        // L'égalité des réseaux ignore les calques : ils comptent ici
        if r != c.reseau || r.calques != c.reseau.calques {
            c.reseau = r;
            c.modifie = true;
        }
        Ok(x)
    }

    /// Écrit le réseau dans la bibliothèque et l'y remplace.
    fn garder_reseau(&mut self, r: Reseau) -> Result<(), String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        Stock::new(dossier).enregistrer_reseau(&r)?;
        let c = self.catalogue.as_mut().ok_or("catalogue non lu")?;
        let r = Arc::new(r);
        match c.reseaux.iter_mut().find(|x| x.id == r.id) {
            Some(x) => *x = r,
            None => c.reseaux.push(r),
        }
        Ok(())
    }

    fn enregistrer_reseau(&mut self) -> Result<String, String> {
        let r = self.reseau_copie.as_ref().map(|c| c.reseau.clone()).ok_or("aucun réseau choisi")?;
        self.garder_reseau(r.clone())?;
        if let Some(c) = self.reseau_copie.as_mut() {
            c.modifie = false;
        }
        Ok(format!("« {} » enregistré.", r.nom))
    }

    fn abandonner_reseau(&mut self) -> Result<(), String> {
        let id = self.reseau_copie.as_ref().map(|c| c.reseau.id.clone()).ok_or("aucun réseau choisi")?;
        let r = self.catalogue.as_ref().and_then(|c| c.reseaux.iter().find(|r| r.id == id)).map(|r| r.as_ref().clone()).ok_or(format!("réseau {id} absent de la bibliothèque"))?;
        if !self.valider_saisie() {
            self.saisie = None;
        }
        self.reseau_copie = Some(CopieReseau { reseau: r, modifie: false });
        self.reseau_choix = None;
        self.reseau_relier = None;
        Ok(())
    }

    /// Un nouveau réseau (deux sommets à 40 mm l'un de l'autre), enregistré et
    /// choisi aussitôt.
    fn nouveau_reseau(&mut self) -> Result<String, String> {
        if self.reseau_copie.as_ref().is_some_and(|c| c.modifie) {
            return Err("le réseau choisi a des modifications : Enregistrer ou Abandonner d'abord".into());
        }
        let id = format!("rs-{}", base36(maintenant_ms()));
        let n = self.catalogue.as_ref().map_or(0, |c| c.reseaux.len()) + 1;
        let mut r = Reseau::vide(&id, &format!("réseau {n}"));
        let a = r.ajouter([0.0; 3]);
        let b = r.ajouter([40.0, 0.0, 0.0]);
        r.relier(a, b)?;
        self.garder_reseau(r)?;
        self.choisir_reseau(Some(id.clone()))?;
        Ok(id)
    }

    /// Une copie du réseau choisi, enregistrée et choisie.
    fn copier_reseau(&mut self) -> Result<String, String> {
        let c = self.reseau_copie.as_ref().ok_or("aucun réseau choisi")?;
        if c.modifie {
            return Err("Enregistrer ou Abandonner les modifications avant de copier".into());
        }
        let mut r = c.reseau.clone();
        r.id = format!("rs-{}", base36(maintenant_ms()));
        r.nom = format!("{} (copie)", r.nom);
        let id = r.id.clone();
        self.garder_reseau(r)?;
        self.choisir_reseau(Some(id.clone()))?;
        Ok(id)
    }

    /// Met le réseau choisi à la corbeille.
    fn supprimer_reseau(&mut self) -> Result<String, String> {
        let r = self.reseau_copie.as_ref().map(|c| c.reseau.clone()).ok_or("aucun réseau choisi")?;
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let dest = Stock::new(dossier).jeter_reseau(&r.id)?;
        if let Some(c) = self.catalogue.as_mut() {
            c.reseaux.retain(|x| x.id != r.id);
        }
        self.reseau_copie = None;
        self.reseau_choix = None;
        self.reseau_relier = None;
        self.jeter_reseau = false;
        Ok(format!("« {} » mis à la corbeille ({})", r.nom, dest.display()))
    }

    /// Le sommet choisi.
    fn sommet_choisi(&self) -> Result<usize, String> {
        match self.reseau_choix {
            Some(ChoixReseau::Sommet(i)) if self.reseau_copie.as_ref().is_some_and(|c| i < c.reseau.sommets.len()) => Ok(i),
            _ => Err("aucun sommet choisi".into()),
        }
    }

    /// Un champ du panneau ou du mode Réseau (l'étape de la saisie : l'id du
    /// réseau).
    pub(super) fn modifier_reseau(&mut self, id: &str, champ: &Champ, texte: &str) -> Result<(), String> {
        if self.reseau_copie.as_ref().map(|c| c.reseau.id.as_str()) != Some(id) {
            return Err("ce réseau n'est plus choisi".into());
        }
        let t = texte.trim().to_string();
        match champ {
            Champ::NomReseau => {
                if t.is_empty() {
                    return Err("un réseau a besoin d'un nom".into());
                }
                self.modifier_reseau_copie(|r| {
                    r.nom = t;
                    Ok(())
                })
            }
            Champ::NomSommet => {
                let i = self.sommet_choisi()?;
                if t.is_empty() || t.contains(char::is_whitespace) {
                    return Err("un nom de sommet, sans espace".into());
                }
                self.modifier_reseau_copie(|r| {
                    if r.sommet(&t).is_some_and(|j| j != i) {
                        return Err(format!("un autre sommet se nomme déjà {t}"));
                    }
                    r.sommets[i].nom = t;
                    Ok(())
                })
            }
            Champ::PositionSommet(axe) => {
                let i = self.sommet_choisi()?;
                let x = lire_nombre(&t)?;
                let axe = (*axe).min(2);
                self.modifier_reseau_copie(|r| {
                    r.sommets[i].p[axe] = net(x);
                    Ok(())
                })
            }
            Champ::Cintrage => {
                let i = self.sommet_choisi()?;
                let x = lire_nombre(&t)?;
                if x < 0.0 {
                    return Err("un rayon de cintrage positif, ou 0 pour un onglet vif".into());
                }
                self.modifier_reseau_copie(|r| {
                    r.sommets[i].cintrage = net(x);
                    Ok(())
                })
            }
            Champ::SectionPosition(i) => {
                let x = lire_nombre(t.trim_end_matches('%').trim())?;
                if !(0.0..=100.0).contains(&x) {
                    return Err("une place de 0 à 100 %".into());
                }
                let i = *i;
                self.modifier_reseau_copie(|r| {
                    r.sections.get_mut(i).ok_or("section inconnue")?.position = net(x);
                    r.ranger_sections();
                    Ok(())
                })
            }
            Champ::SectionEchelle(i) => {
                let x = lire_nombre(&t)?;
                if x <= 0.0 {
                    return Err("une échelle positive".into());
                }
                let i = *i;
                self.modifier_reseau_copie(|r| {
                    r.sections.get_mut(i).ok_or("section inconnue")?.echelle = net(x);
                    Ok(())
                })
            }
            Champ::SectionRotation(i) => {
                let x = lire_nombre(t.trim_end_matches('°').trim())?;
                let i = *i;
                self.modifier_reseau_copie(|r| {
                    r.sections.get_mut(i).ok_or("section inconnue")?.rotation = net(x);
                    Ok(())
                })
            }
            Champ::CalageReseau => {
                let d = lire_nombre(&t)?;
                self.appliquer_calage_reseau(d)
            }
            _ => Ok(()),
        }
    }

    fn geste_reseau(&mut self, f: CelluleId, g: GesteReseau) -> Result<Option<String>, String> {
        if !self.valider_saisie() {
            self.saisie = None;
        }
        if !matches!(g, GesteReseau::Relier(_) | GesteReseau::Pas(_) | GesteReseau::Recadrer | GesteReseau::Vue(_) | GesteReseau::Iso | GesteReseau::Calque(_)) {
            self.reseau_relier = None;
        }
        match g {
            GesteReseau::Prolonger(i) => {
                let pas = self.reseau_pas;
                let k = self.modifier_reseau_copie(|r| r.prolonger(i, pas))?;
                self.reseau_choix = Some(ChoixReseau::Sommet(k));
            }
            GesteReseau::Relier(i) => self.reseau_relier = Some(i),
            GesteReseau::Lisse(i, oui) => self.modifier_reseau_copie(|r| {
                r.sommets.get_mut(i).ok_or("sommet inconnu")?.lisse = oui;
                Ok(())
            })?,
            GesteReseau::LisserTout => {
                let n = self.modifier_reseau_copie(|r| {
                    let l: Vec<usize> = (0..r.sommets.len()).filter(|&i| r.degre(i) == 2 && !r.sommets[i].lisse).collect();
                    for &i in &l {
                        r.sommets[i].lisse = true;
                    }
                    Ok(l.len())
                })?;
                return Ok(Some(format!("{n} coude{} lissé{}.", if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" })));
            }
            GesteReseau::FondVisible(oui) => {
                let c = self.cellules.get_mut(&f).ok_or("pas de cellule")?;
                match (&mut c.fond, oui) {
                    (Some(fd), _) => fd.visible = oui,
                    (None, true) => c.fond = Some(Fond { visible: true, opacite: 0.35, slot: None, plan: Plan::XZ, renverse: false, section: None }),
                    (None, false) => {}
                }
                if !oui {
                    self.reseau_choix_slot = false;
                }
            }
            GesteReseau::FondOpacite(x) => {
                if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                    fd.opacite = x.clamp(0.05, 1.0);
                }
            }
            GesteReseau::FondChoisir(oui) => {
                if oui && self.slots_fond(f).is_empty() {
                    return Err("aucun slot dans la construction de cette cellule".into());
                }
                self.reseau_choix_slot = oui;
            }
            GesteReseau::FondOrigine => {
                if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                    fd.slot = None;
                }
                self.reseau_choix_slot = false;
            }
            GesteReseau::AjouterSection => {
                let k = self.ajouter_section()?;
                return Ok(Some(format!("Section {} ajoutée.", k + 1)));
            }
            GesteReseau::RetirerSection(i) => {
                self.modifier_reseau_copie(|r| {
                    if i >= r.sections.len() {
                        return Err("section inconnue".into());
                    }
                    r.sections.remove(i);
                    Ok(())
                })?;
                self.reseau_section = None;
            }
            GesteReseau::OuvrirSection(i) => self.reseau_section = i,
            GesteReseau::ProfilSection(i, id) => {
                let p = self.profil_vu(&id).ok_or(format!("profil inconnu : {id}"))?;
                if !p.ferme || p.contours(1).len() > 1 {
                    return Err(format!("« {} » : une section veut un profil fermé d'un seul contour", p.nom));
                }
                self.modifier_reseau_copie(|r| {
                    r.sections.get_mut(i).ok_or("section inconnue")?.profil = id;
                    Ok(())
                })?;
                self.reseau_section = None;
            }
            GesteReseau::Renoncer => {}
            GesteReseau::Couper(j) => {
                let k = self.modifier_reseau_copie(|r| r.couper(j))?;
                self.reseau_choix = Some(ChoixReseau::Sommet(k));
            }
            GesteReseau::SupprimerSommet(i) => {
                self.modifier_reseau_copie(|r| r.supprimer_sommet(i))?;
                self.reseau_choix = None;
            }
            GesteReseau::SupprimerArete(j) => {
                self.modifier_reseau_copie(|r| r.supprimer_arete(j))?;
                self.reseau_choix = None;
            }
            GesteReseau::NouveauSommet => {
                let k = self.modifier_reseau_copie(|r| Ok(r.ajouter([0.0; 3])))?;
                self.reseau_choix = Some(ChoixReseau::Sommet(k));
            }
            GesteReseau::Pas(x) => self.reseau_pas = x,
            GesteReseau::Recadrer => self.cadrer_reseau(f),
            // La disquette qui s'efface dit assez que c'est enregistré (2.30.1)
            GesteReseau::Enregistrer => {
                self.enregistrer_reseau()?;
            }
            GesteReseau::Abandonner => self.abandonner_reseau()?,
            GesteReseau::Vue(plan) => {
                if let Some(c) = self.cellules.get_mut(&f) {
                    c.vue_axe = plan.map(|plan| VueAxe { plan, centre: [0.0; 2], k: 1.0 });
                }
                if plan.is_some() {
                    self.cadrer_reseau(f);
                }
                self.reseau_calage = None;
            }
            GesteReseau::Iso => {
                if let Some(c) = self.cellules.get_mut(&f) {
                    c.vue_axe = None;
                    c.cam.yaw = std::f32::consts::FRAC_PI_4;
                    c.cam.pitch = (1.0f32 / 3.0f32.sqrt()).asin();
                }
                self.reseau_calage = None;
            }
            GesteReseau::Calque(g) => self.geste_calque_reseau(f, g)?,
        }
        Ok(None)
    }

    /// Le repère (dans le monde, en unités Briques) du calque de construction de
    /// la cellule `f` : le slot choisi ; sans slot, l'origine CSG de la brique
    /// si le verse n'en montre qu'une (6.40.1) ; rien : l'origine de la
    /// construction, ou un slot qui n'existe plus.
    fn repere_fond(&self, f: CelluleId) -> Option<([f64; 3], [f64; 4])> {
        let slot = self.cellules.get(&f)?.fond.as_ref()?.slot.clone();
        let v = self.verse_de(f)?;
        let Some((inst, id)) = slot else {
            // Une brique seule est posée le centre de sa boîte sur l'origine : son
            // origine CSG est décalée d'autant
            if v.edition.is_some() {
                let o = self.objets(v, MODE_RESEAU);
                let [(m, _, _)] = &o[..] else { return None };
                return Some((m.decalage.map(|x| -(x as f64)), crate::slots::DROIT));
            }
            let pieces = self.pieces(v);
            let [p] = &pieces[..] else { return None };
            let t = crate::slots::tourner(p.pose.1, p.m.decalage.map(|x| -(x as f64)));
            return Some((std::array::from_fn(|i| p.pose.0[i] + t[i]), p.pose.1));
        };
        let pieces = self.pieces(v);
        let p = pieces.iter().find(|p| p.inst == Some(inst))?;
        p.slots().into_iter().find(|s| s.0 == id).map(|s| s.2)
    }

    /// La construction du verse de la cellule Réseau `f`, en calque : ses objets
    /// ramenés dans le repère du slot choisi, à l'opacité réglée (rien s'il est
    /// masqué).
    pub(super) fn objets_fond(&self, f: CelluleId) -> Vec<(Arc<Maillage>, Mat4, f32)> {
        let Some(fd) = self.cellules.get(&f).and_then(|c| c.fond.as_ref()).filter(|x| x.visible) else { return Vec::new() };
        let Some(v) = self.verse_de(f) else { return Vec::new() };
        let alpha = if fd.opacite >= 0.999 { 1.0 } else { fd.opacite.clamp(0.05, 1.0) as f32 };
        let inv = self.repere_fond(f).map(|(t, q)| {
            let qi = conj(q);
            let ti = crate::slots::tourner(qi, t);
            placement([-ti[0] as f32, -ti[1] as f32, -ti[2] as f32], qi.map(|x| x as f32))
        });
        let mut o = self.objets(v, MODE_RESEAU);
        for x in &mut o {
            if let Some(m) = &inv {
                x.1 = math::mul(m, &x.1);
            }
            x.2 = alpha;
        }
        o
    }

    /// Les slots de la construction de la cellule `f`, dans le repère du calque :
    /// (rang d'instance, id du slot, nom de la brique, place en mm).
    pub(super) fn slots_fond(&self, f: CelluleId) -> Vec<(usize, String, String, P3)> {
        let Some(v) = self.verse_de(f) else { return Vec::new() };
        let rep = self.repere_fond(f);
        let mut l = Vec::new();
        for p in &self.pieces(v) {
            let Some(k) = p.inst else { continue };
            for (id, _, s) in p.slots() {
                let w = match rep {
                    Some((t, q)) => crate::slots::tourner(conj(q), std::array::from_fn(|i| s.0[i] - t[i])),
                    None => s.0,
                };
                l.push((k, id, p.brique.nom.clone(), w.map(|x| net(x / ECHELLE))));
            }
        }
        l
    }

    /// Ce que dit le calque de construction de la cellule `f` : son repère.
    pub(super) fn repere_fond_texte(&self, f: CelluleId) -> String {
        let Some(fd) = self.cellules.get(&f).and_then(|c| c.fond.as_ref()) else { return String::new() };
        match &fd.slot {
            None => match (self.repere_fond(f), self.verse_de(f)) {
                (Some(_), Some(v)) => {
                    let nom = match &v.edition {
                        Some(e) => e.brique.nom.clone(),
                        None => v.brique().and_then(|id| v.assemblage.briques.iter().find(|b| &b.id == id)).map_or(String::new(), |b| b.nom.clone()),
                    };
                    format!("repère : l'origine de la brique « {nom} »")
                }
                _ => "repère : l'origine de la construction".into(),
            },
            Some((k, id)) => {
                let nom = self.verse_de(f).and_then(|v| v.assemblage.instances.get(*k).and_then(|i| v.assemblage.briques.iter().find(|b| b.id == i.brique))).map(|b| b.nom.clone());
                match (nom, self.repere_fond(f).is_some()) {
                    (Some(n), true) => format!("repère : slot {id} de « {n} » (instance {})", k + 1),
                    _ => format!("le slot {id} de l'instance {} n'existe plus : repère à l'origine", k + 1),
                }
            }
        }
    }

    /// Ajoute une section au balayage du réseau choisi (6.50) : au milieu du plus
    /// grand intervalle libre, du profil et de l'échelle de sa voisine ; renvoie
    /// son rang.
    fn ajouter_section(&mut self) -> Result<usize, String> {
        let profils = self.bibliotheque_profils();
        let defaut = profils.iter().find(|p| p.id == "pf-cercle").or_else(|| profils.iter().find(|p| p.ferme)).map(|p| p.id.clone()).ok_or("aucun profil fermé dans la bibliothèque")?;
        let k = self.modifier_reseau_copie(|r| {
            let mut places: Vec<f64> = vec![0.0];
            places.extend(r.sections.iter().map(|s| s.position));
            places.push(100.0);
            let i = (0..places.len() - 1).max_by(|&a, &b| (places[a + 1] - places[a]).total_cmp(&(places[b + 1] - places[b]))).unwrap_or(0);
            let position = net(((places[i] + places[i + 1]) / 2.0 * 10.0).round() / 10.0);
            let voisine = r.sections.get(i.saturating_sub(1)).or(r.sections.get(i)).cloned();
            let (profil, echelle, rotation) = voisine.map_or((defaut, 1.0, 0.0), |s| (s.profil, s.echelle, s.rotation));
            r.sections.insert(i, crate::reseau::SectionBalayage { position, profil, echelle, rotation });
            Ok(i)
        })?;
        self.reseau_section = None;
        Ok(k)
    }

    /// La vue d'axe de la cellule `f`, si elle est en mode Réseau.
    pub(super) fn vue_axe(&self, f: CelluleId) -> Option<VueAxe> {
        (self.mode(f) == MODE_RESEAU).then(|| self.cellules.get(&f).and_then(|c| c.vue_axe)).flatten()
    }

    /// La vue (en haut) de la cellule `f`, telle que placée à l'image dernière.
    fn zone_reseau(&self, f: CelluleId) -> Option<Rect> {
        self.surface.placees().iter().find(|p| p.id == f).map(|p| zones_reseau(p.contenu).0)
    }

    /// Cadre la vue d'axe de la cellule `f` sur la boîte `min`–`max` du plan.
    fn cadrer_axe(&mut self, f: CelluleId, min: [f64; 2], max: [f64; 2], marge: f64) {
        let zone = self.zone_reseau(f).unwrap_or(Rect::new(0.0, 0.0, 400.0, 300.0));
        if let Some(a) = self.cellules.get_mut(&f).and_then(|c| c.vue_axe.as_mut()) {
            a.centre = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
            let (dx, dy) = ((max[0] - min[0]).max(1.0), (max[1] - min[1]).max(1.0));
            a.k = ((zone.w as f64 / dx).min(zone.h as f64 / dy) * marge).clamp(1e-3, 1e4);
        }
    }

    /// Un geste de la rubrique Calque, dans la vue d'axe de la cellule `f`.
    fn geste_calque_reseau(&mut self, f: CelluleId, g: calques::GesteCalque) -> Result<(), String> {
        use calques::GesteCalque as G;
        let a = self.vue_axe(f).ok_or("le calque se pose dans une vue d'axe")?;
        let plan = a.plan;
        let modifier = |s: &mut App, m: &dyn Fn(&mut crate::calque::Calque)| {
            s.modifier_reseau_copie(|r| {
                let mut c = r.calque(plan).cloned().ok_or("aucun calque dans ce plan")?;
                m(&mut c);
                r.poser_calque(plan, Some(c));
                Ok(())
            })
        };
        match g {
            G::Liste(x) => self.reseau_calque_liste = if x { Some(self.lister_calques()?) } else { None },
            G::Choisir(nom) => {
                self.oublier_echec(&nom);
                let zone = self.zone_reseau(f).unwrap_or(Rect::new(0.0, 0.0, 400.0, 300.0));
                let largeur = (zone.w as f64 / a.k * 0.9).max(1e-3);
                self.modifier_reseau_copie(|r| {
                    let c = match r.calque(plan).cloned() {
                        Some(c) => crate::calque::Calque { fichier: nom.clone(), ..c },
                        None => crate::calque::Calque { fichier: nom.clone(), centre: a.centre, largeur, angle: 0.0, opacite: 0.5, miroir: false },
                    };
                    r.poser_calque(plan, Some(c));
                    Ok(())
                })?;
                self.reseau_calque_liste = None;
                self.reseau_calque_masque = false;
                self.demander_photo(&nom);
            }
            G::Retirer => {
                self.modifier_reseau_copie(|r| {
                    r.poser_calque(plan, None);
                    Ok(())
                })?;
                self.reseau_calage = None;
                self.reseau_deplacer = false;
            }
            G::Opacite(x) => modifier(self, &|c| c.opacite = x)?,
            G::Masquer(x) => self.reseau_calque_masque = x,
            G::Tourner => modifier(self, &|c| c.angle = crate::calque::angle_net(c.angle + 90.0))?,
            G::Miroir => modifier(self, &|c| c.retourner())?,
            G::Cadrer => {
                let c = self.reseau_copie.as_ref().and_then(|c| c.reseau.calque(plan).cloned()).ok_or("aucun calque dans ce plan")?;
                let ph = self.photo_de(&c.fichier).ok_or("photo pas encore lue")?;
                let (min, max) = calques::boite_plan(&c.coins(ph.w as f64, ph.h as f64)).ok_or("photo vide")?;
                self.cadrer_axe(f, min, max, 0.95);
            }
            G::Caler(x) => {
                self.reseau_calage = x.then(|| (plan, Vec::new()));
                self.reseau_deplacer = false;
                self.reseau_calque_masque = false;
            }
            G::Horizontale(x) => self.calage_horizontale = x,
            G::Origine(x) => self.calage_origine = x,
            G::Deplacer(x) => {
                self.reseau_deplacer = x;
                if x {
                    self.reseau_calage = None;
                    self.reseau_calque_masque = false;
                }
            }
        }
        Ok(())
    }

    /// Cale le calque du plan du calage en cours : A et B posés, `d` leur
    /// distance réelle en mm. Les vues d'axe de ce plan suivent la photo.
    fn appliquer_calage_reseau(&mut self, d: f64) -> Result<(), String> {
        let (plan, pts) = self.reseau_calage.clone().filter(|c| c.1.len() == 2).ok_or("placer d'abord les points A et B sur la photo")?;
        let rc = crate::calque::Recalage::new(pts[0], pts[1], d, self.calage_horizontale, self.calage_origine)?;
        self.modifier_reseau_copie(|r| {
            let c = r.calque(plan).cloned().ok_or("aucun calque dans ce plan")?;
            r.poser_calque(plan, Some(c.caler(&rc)));
            Ok(())
        })?;
        for c in self.cellules.values_mut() {
            if let Some(a) = c.vue_axe.as_mut().filter(|a| a.plan == plan) {
                a.centre = rc.appliquer(a.centre);
                a.k = (a.k / rc.facteur).clamp(1e-3, 1e4);
            }
        }
        self.reseau_calage = None;
        Ok(())
    }

    /// Cadre la cellule `f` sur le réseau choisi (sur ±20 mm s'il est vide).
    pub(super) fn cadrer_reseau(&mut self, f: CelluleId) {
        if let Some(a) = self.vue_axe(f) {
            let uv: Vec<[f64; 2]> = self.reseau_copie.as_ref().map(|c| c.reseau.sommets.iter().map(|s| a.plan.uv(s.p)).collect()).unwrap_or_default();
            let (min, max) = calques::boite_plan(&uv).unwrap_or(([-20.0; 2], [20.0; 2]));
            let m = ((max[0] - min[0]).max(max[1] - min[1]) * 0.1).max(10.0);
            self.cadrer_axe(f, [min[0] - m, min[1] - m], [max[0] + m, max[1] + m], 1.0);
            return;
        }
        let (min, max) = self.reseau_copie.as_ref().and_then(|c| c.reseau.boite()).unwrap_or(([-20.0; 3], [20.0; 3]));
        let centre: [f32; 3] = std::array::from_fn(|i| ((min[i] + max[i]) / 2.0 * ECHELLE) as f32);
        let rayon = ((0..3).map(|i| (max[i] - min[i]) / 2.0).map(|x| x * x).sum::<f64>().sqrt().max(10.0) * ECHELLE) as f32;
        let zone = self.surface.placees().iter().find(|p| p.id == f).map(|p| zones_reseau(p.contenu).0);
        let rapport = zone.map_or(1.0, |z| z.w / z.h.max(1.0));
        let demi_v = FOV.to_radians() / 2.0;
        let demi = demi_v.min((demi_v.tan() * rapport).atan());
        let cam = Camera { dist: (rayon / demi.sin() * 1.25).clamp(DIST.0, DIST.1), target: centre, ..HOME };
        if let Some(c) = self.cellules.get_mut(&f) {
            c.cam = cam;
        }
    }

    /// Une cellule Réseau se cadre une fois sur chaque réseau choisi.
    pub(super) fn cadrer_cellule_reseau(&mut self, f: CelluleId) {
        let contenu = self.reseau_copie.as_ref().map(|c| format!("reseau:{}", c.reseau.id));
        if contenu.is_some() && self.cellules.get(&f).is_some_and(|c| c.cadree != contenu) {
            if let Some(c) = self.cellules.get_mut(&f) {
                c.cadree = contenu;
            }
            self.cadrer_reseau(f);
        }
    }

    /// Ce qu'un doigt posé en (x, y) prendrait dans la vue de la cellule `f`.
    fn prise_en(&self, f: CelluleId, zone: Rect, x: f32, y: f32, dp: f32) -> Option<(Prise, [f32; 2], f32)> {
        let r = &self.reseau_copie.as_ref()?.reseau;
        let axe = self.vue_axe(f);
        let pj = Projo::new(&self.cellules.get(&f)?.cam, zone, axe);
        let q = [x, y];
        let d = |e: [f32; 2]| (e[0] - x).hypot(e[1] - y);
        // Pendant un calage, ses points A et B
        if let (Some(a), Some((plan, l))) = (axe, &self.reseau_calage) {
            if a.plan == *plan {
                if let Some(i) = l.iter().position(|uv| d(pj.ecran_uv(&a, *uv)) < 18.0 * dp) {
                    return Some((Prise::Calage(i), [0.0; 2], 0.0));
                }
                return Some((Prise::Vide, [0.0; 2], 0.0));
            }
        }
        // Pendant le choix du slot de repère du calque : les slots seulement
        if self.reseau_choix_slot && self.cellules.get(&f).is_some_and(|c| c.fond.as_ref().is_some_and(|x| x.visible)) {
            let proche = self.slots_fond(f).iter().enumerate().filter_map(|(i, s)| pj.ecran(s.3).map(|e| (i, d(e)))).filter(|x| x.1 < 18.0 * dp).min_by(|a, b| a.1.total_cmp(&b.1));
            return Some((proche.map_or(Prise::Vide, |p| Prise::SlotFond(p.0)), [0.0; 2], 0.0));
        }
        if let Ok(i) = self.sommet_choisi() {
            for (k, pointe, u, ppmm) in pj.fleches(r.sommets[i].p, 60.0 * dp) {
                if d(pointe) < 22.0 * dp {
                    return Some((Prise::Fleche(k), u, ppmm));
                }
            }
        }
        let proche = r.sommets.iter().enumerate().filter_map(|(i, s)| pj.ecran(s.p).map(|e| (i, d(e)))).filter(|x| x.1 < 18.0 * dp).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = proche {
            return Some((Prise::Sommet(i), [0.0; 2], 0.0));
        }
        // Le long de la courbe de chaque arête (6.30)
        let arete = (0..r.aretes.len())
            .filter_map(|j| {
                let l: Vec<[f32; 2]> = r.courbe(j, 16).into_iter().filter_map(|p| pj.ecran(p)).collect();
                l.windows(2).map(|w| distance_ecran(q, w[0], w[1])).min_by(f32::total_cmp).map(|d| (j, d))
            })
            .filter(|x| x.1 < 12.0 * dp)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        Some((arete.map_or(Prise::Vide, |a| Prise::Arete(a.0)), [0.0; 2], 0.0))
    }

    /// Le point visé sous le doigt (x, y) pour déplacer un sommet parti de
    /// `depart` : dans une vue d'axe, le point du plan à sa profondeur ; en 3D,
    /// sur le plan horizontal de sa hauteur.
    fn vise(&self, f: CelluleId, zone: Rect, x: f32, y: f32, depart: P3) -> Option<P3> {
        match self.vue_axe(f) {
            Some(a) => Projo::new(&self.cellules.get(&f)?.cam, zone, Some(a)).plan_en(x, y).map(|uv| a.plan.poser(depart, uv)),
            None => self.a_plat(f, zone, x, y, depart[1]),
        }
    }

    /// Le point visé à plat sous le doigt (x, y) : sur le plan horizontal de
    /// hauteur `h` (mm).
    fn a_plat(&self, f: CelluleId, zone: Rect, x: f32, y: f32, h: f64) -> Option<P3> {
        let cam = &self.cellules.get(&f)?.cam;
        let (o, d) = super::assembleur::rayon(cam, zone, x, y);
        if d[1].abs() < 1e-3 {
            return None;
        }
        let t = (h * ECHELLE - o[1]) / d[1];
        (t > 0.0).then(|| std::array::from_fn(|i| (o[i] + d[i] * t) / ECHELLE))
    }

    /// Les doigts des cellules Réseau : un doigt posé sur un sommet ou une flèche
    /// est capturé pour le déplacer ; sur une arête ou dans le vide, il l'est le
    /// temps de savoir si c'est un toucher bref (qui choisit), sinon il est rendu
    /// à la vue, qu'il fait tourner.
    pub(super) fn gestes_reseau(&mut self, cx: &mut Cx, zones: &[(CelluleId, Rect)], neufs: &[(i32, f32, f32)]) {
        let dp = cx.dp;
        if self.reseau_doigt.is_none() && cx.ui.doigts() == 1 {
            for &(doigt, x, y) in neufs {
                let Some(&(f, c)) = zones.iter().find(|(f, c)| self.mode(*f) == MODE_RESEAU && zones_reseau(*c).0.contains(x, y)) else { continue };
                let zone = zones_reseau(c).0;
                let Some((prise, u, ppmm)) = self.prise_en(f, zone, x, y, dp) else { continue };
                let depart = match prise {
                    Prise::Fleche(_) => self.sommet_choisi().ok(),
                    Prise::Sommet(i) => Some(i),
                    _ => None,
                }
                .and_then(|i| self.reseau_copie.as_ref().map(|c| c.reseau.sommets[i].p))
                .unwrap_or([0.0; 3]);
                let decalage = match prise {
                    Prise::Sommet(_) => self.vise(f, zone, x, y, depart).map_or([0.0; 3], |v| std::array::from_fn(|i| v[i] - depart[i])),
                    _ => [0.0; 3],
                };
                cx.ui.capturer(doigt, DOIGT_RESEAU);
                self.active = f;
                self.reseau_doigt = Some(DoigtReseau { f, zone, prise, x0: x, y0: y, depart, u, ppmm, decalage, dernier: (x, y) });
            }
        }
        let Some(mut g) = self.reseau_doigt.take() else { return };
        if let Some((x, y, glisse)) = cx.ui.lache(DOIGT_RESEAU) {
            if !glisse {
                self.toucher_reseau(g.f, g.zone, g.prise, x, y);
            }
            return;
        }
        let Some(d) = cx.ui.suivi(DOIGT_RESEAU) else { return };
        let axe = self.vue_axe(g.f);
        // Dans une vue d'axe, « Déplacer » : le vide glisse la photo du plan
        let calque = axe.filter(|a| self.reseau_deplacer && matches!(g.prise, Prise::Vide) && self.reseau_copie.as_ref().is_some_and(|c| c.reseau.calque(a.plan).is_some()));
        let deplace = matches!(g.prise, Prise::Sommet(_) | Prise::Fleche(_) | Prise::Calage(_)) || calque.is_some();
        // Un glisser hors d'un sommet, ou un second doigt : c'est pour la vue
        // (la photo qu'on glisse laisse aussi deux doigts zoomer)
        let rendre = if calque.is_some() { cx.ui.doigts() > 1 } else { !deplace && (d.moved || cx.ui.doigts() > 1) };
        if rendre {
            cx.ui.rendre(DOIGT_RESEAU);
            return;
        }
        if let (Some(a), true) = (calque, d.moved) {
            let (du, dv) = ((d.x - g.dernier.0) as f64 / a.k, -(d.y - g.dernier.1) as f64 / a.k);
            let plan = a.plan;
            let _ = self.modifier_reseau_copie(|r| {
                if let Some(mut c) = r.calque(plan).cloned() {
                    c.centre = [c.centre[0] + du, c.centre[1] + dv];
                    r.poser_calque(plan, Some(c));
                }
                Ok(())
            });
            g.dernier = (d.x, d.y);
            self.reseau_doigt = Some(g);
            return;
        }
        if let (Prise::Calage(i), Some(a), true) = (g.prise, axe, d.moved) {
            if let Some(uv) = Projo::new(&self.cellules.get(&g.f).map(|c| c.cam).unwrap_or(HOME), g.zone, Some(a)).plan_en(d.x, d.y) {
                if let Some(q) = self.reseau_calage.as_mut().and_then(|c| c.1.get_mut(i)) {
                    *q = uv;
                }
            }
            self.reseau_doigt = Some(g);
            return;
        }
        if matches!(g.prise, Prise::Calage(_)) {
            self.reseau_doigt = Some(g);
            return;
        }
        if deplace && d.moved {
            let i = match g.prise {
                Prise::Sommet(i) => i,
                _ => match self.sommet_choisi() {
                    Ok(i) => i,
                    Err(_) => return,
                },
            };
            if self.reseau_choix != Some(ChoixReseau::Sommet(i)) || self.saisie.is_some() {
                if !self.valider_saisie() {
                    self.saisie = None;
                }
                self.saisie = None;
            }
            self.reseau_choix = Some(ChoixReseau::Sommet(i));
            self.reseau_relier = None;
            let pas = self.reseau_pas;
            let q = match g.prise {
                Prise::Fleche(k) => {
                    let t = ((d.x - g.x0) * g.u[0] + (d.y - g.y0) * g.u[1]) / g.ppmm.max(1e-6);
                    let mut q = g.depart;
                    q[k] = sur_grille(g.depart[k] + t as f64, pas);
                    Some(q)
                }
                _ => {
                    // La profondeur (vue d'axe) ou la hauteur (3D) ne change pas
                    let fixe = axe.map_or(1, |a| a.plan.profondeur());
                    self.vise(g.f, g.zone, d.x, d.y, g.depart).map(|v| std::array::from_fn(|k| if k == fixe { g.depart[k] } else { sur_grille(v[k] - g.decalage[k], pas) }))
                }
            };
            if let Some(q) = q {
                let _ = self.modifier_reseau_copie(|r| {
                    if let Some(s) = r.sommets.get_mut(i) {
                        s.p = q;
                    }
                    Ok(())
                });
            }
        }
        self.reseau_doigt = Some(g);
    }

    /// Un toucher bref en (x, y) dans la vue de la cellule `f` : un point du
    /// calage en cours, sinon choisir (ou relier au sommet en attente).
    fn toucher_reseau(&mut self, f: CelluleId, zone: Rect, prise: Prise, x: f32, y: f32) {
        if let (Some(a), Some((plan, _))) = (self.vue_axe(f), &self.reseau_calage) {
            if a.plan == *plan {
                let cam = self.cellules.get(&f).map_or(HOME, |c| c.cam);
                if let Some(uv) = Projo::new(&cam, zone, Some(a)).plan_en(x, y) {
                    if let Some(l) = self.reseau_calage.as_mut().map(|c| &mut c.1).filter(|l| l.len() < 2 && !matches!(prise, Prise::Calage(_))) {
                        l.push(uv);
                    }
                }
                return;
            }
        }
        if !self.valider_saisie() {
            self.saisie = None;
        }
        match prise {
            Prise::Sommet(i) => {
                if let Some(a) = self.reseau_relier.take().filter(|a| *a != i) {
                    self.avis_reseaux = self.modifier_reseau_copie(|r| r.relier(a, i)).err();
                }
                self.reseau_choix = Some(ChoixReseau::Sommet(i));
            }
            Prise::Arete(j) => {
                self.reseau_relier = None;
                self.reseau_choix = Some(ChoixReseau::Arete(j));
            }
            Prise::Vide => {
                self.reseau_relier = None;
                self.reseau_choix = None;
            }
            Prise::SlotFond(i) => {
                if let Some((k, id, nom, _)) = self.slots_fond(f).into_iter().nth(i) {
                    if let Some(fd) = self.cellules.get_mut(&f).and_then(|c| c.fond.as_mut()) {
                        fd.slot = Some((k, id.clone()));
                    }
                    self.reseau_choix_slot = false;
                    self.avis_reseaux = Some(format!("Le slot {id} de « {nom} » est sur l'origine du réseau."));
                }
            }
            Prise::Fleche(_) | Prise::Calage(_) => {}
        }
    }

    /// Le mode Réseau de la cellule `f` : la vue 3D (dessinée par-dessus le rendu
    /// vide de la cellule), puis les réglages de ce qui est choisi.
    pub(super) fn contenu_reseau(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        let dp = cx.dp;
        self.reseau_dp = dp;
        let col = cx.couleurs();
        let (zone, corps) = zones_reseau(c);
        let Some(r) = self.reseau_copie.as_ref().map(|c| c.reseau.clone()) else {
            let mut b = cx.body(sub_id(CORPS_RESEAU, f as usize), c, &self.scrolls);
            cx.section(&mut b, "RÉSEAU");
            if let Some(x) = &self.avis_reseaux {
                cx.note(&mut b, x);
            }
            cx.note(&mut b, "Aucun réseau choisi : en toucher un ci-dessous ou dans le panneau Profils et réseaux.");
            let mut choix = None;
            for (i, x) in self.bibliotheque_reseaux().iter().enumerate() {
                if cx.ligne_double(&mut b, sub_id(LIENS_RESEAU, f as usize * 10_000 + 100 + i), &x.nom, None, &resume(x), false) {
                    choix = Some(x.id.clone());
                }
            }
            cx.body_end(b, &mut self.scrolls);
            if let Some(id) = choix {
                self.active = f;
                self.avis_reseaux = self.choisir_reseau(Some(id)).err();
            }
            return;
        };
        let Some(cam) = self.cellules.get(&f).map(|x| x.cam) else { return };
        let axe = self.vue_axe(f);
        let pj = Projo::new(&cam, zone, axe);
        cx.clip(Some(zone));
        let (min, max) = r.boite().unwrap_or(([-20.0; 3], [20.0; 3]));
        let sol = avec_alpha(col.ligne, 0.9);
        let trait3 = |cx: &mut Cx, a: P3, b: P3, epais: f32, teinte: Color| {
            // Découpé, pour que la perspective reste juste près de l'œil
            let n = if axe.is_some() { 1 } else { 8 };
            for s in 0..n {
                let t0 = s as f64 / n as f64;
                let t1 = (s + 1) as f64 / n as f64;
                let p0: P3 = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t0);
                let p1: P3 = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t1);
                if let (Some(e0), Some(e1)) = (pj.ecran(p0), pj.ecran(p1)) {
                    cx.dl.line(e0, e1, epais, teinte);
                }
            }
        };
        let etendue = (max[0] - min[0]).max(max[2] - min[2]).max(40.0);
        if let Some(a) = axe {
            // Vue d'axe : le calque du plan, puis la grille qui couvre la vue
            if let Some(cq) = r.calque(a.plan).cloned() {
                self.demander_photo(&cq.fichier);
                if let Some(ph) = self.photo_de(&cq.fichier).filter(|_| !self.reseau_calque_masque) {
                    cx.dl.photo(ph.num, cq.coins(ph.w as f64, ph.h as f64).map(|uv| pj.ecran_uv(&a, uv)), cq.opacite as f32);
                }
            }
            let mut g = self.reseau_pas;
            while g * a.k < 10.0 * dp as f64 {
                g *= 10.0;
            }
            let (bg, hd) = (pj.plan_en(zone.x, zone.bottom()).unwrap_or_default(), pj.plan_en(zone.right(), zone.y).unwrap_or_default());
            for k in 0..2 {
                let (i0, i1) = ((bg[k] / g).floor() as i64, (hd[k] / g).ceil() as i64);
                if i1 - i0 > 400 {
                    continue;
                }
                for i in i0..=i1 {
                    let v = i as f64 * g;
                    let (epais, teinte) = if i == 0 { (1.5 * dp, col.pale) } else { (1.0 * dp, sol) };
                    if k == 0 {
                        let x = pj.ecran_uv(&a, [v, 0.0])[0];
                        cx.dl.line([x, zone.y], [x, zone.bottom()], epais, teinte);
                    } else {
                        let y = pj.ecran_uv(&a, [0.0, v])[1];
                        cx.dl.line([zone.x, y], [zone.right(), y], epais, teinte);
                    }
                }
            }
            // Les deux axes du plan, depuis l'origine
            let l = (etendue * 0.5).max(5.0 * g);
            for (k, teinte) in COULEURS_AXES.iter().enumerate() {
                if k != a.plan.profondeur() {
                    let mut b = [0.0; 3];
                    b[k] = l;
                    trait3(cx, [0.0; 3], b, 1.5 * dp, avec_alpha(*teinte, 0.7));
                }
            }
        } else {
            // Le sol : la grille du pas choisi (dix fois plus large si elle serait
            // trop serrée), autour du réseau
            let mut g = self.reseau_pas;
            while etendue / g > 40.0 {
                g *= 10.0;
            }
            let marge = etendue * 0.25;
            let (x0, x1) = (((min[0] - marge) / g).floor() as i64, ((max[0] + marge) / g).ceil() as i64);
            let (z0, z1) = (((min[2] - marge) / g).floor() as i64, ((max[2] + marge) / g).ceil() as i64);
            for i in x0..=x1 {
                let x = i as f64 * g;
                trait3(cx, [x, 0.0, z0 as f64 * g], [x, 0.0, z1 as f64 * g], 1.0 * dp, sol);
            }
            for k in z0..=z1 {
                let z = k as f64 * g;
                trait3(cx, [x0 as f64 * g, 0.0, z], [x1 as f64 * g, 0.0, z], 1.0 * dp, sol);
            }
            // Les axes à l'origine
            let l = (etendue * 0.5).max(5.0 * g);
            for (k, teinte) in COULEURS_AXES.iter().enumerate() {
                let mut b = [0.0; 3];
                b[k] = l;
                trait3(cx, [0.0; 3], b, 1.5 * dp, avec_alpha(*teinte, 0.7));
            }
            // L'aplomb des sommets qui ne sont pas au sol
            for s in &r.sommets {
                if s.p[1].abs() > 1e-9 {
                    if let (Some(a), Some(b)) = (pj.ecran(s.p), pj.ecran([s.p[0], 0.0, s.p[2]])) {
                        tirets(cx, a, b, 1.0 * dp, 4.0 * dp, col.pale);
                        disque(cx, b, 2.0 * dp, col.pale);
                    }
                }
            }
        }
        // Les arêtes, la choisie en accent
        let choix = self.reseau_choix;
        for j in 0..r.aretes.len() {
            let sel = choix == Some(ChoixReseau::Arete(j));
            let l = r.courbe(j, r.segments_arete(j, 6).max(if r.est_courbe(j) { 8 } else { 1 }));
            for w in l.windows(2) {
                trait3(cx, w[0], w[1], if sel { 4.0 * dp } else { 2.5 * dp }, if sel { col.accent } else { col.texte });
            }
        }
        // Les sections du balayage, à leur place sur le chemin (6.50)
        if !r.sections.is_empty() && r.defaut_chaine().is_none() {
            let places: Vec<f64> = r.sections.iter().map(|s| s.position / 100.0).collect();
            if let Ok(rep) = crate::tubulure::reperes(&r, &places, 8) {
                for (k, (s, (p, u, v))) in r.sections.iter().zip(rep).enumerate() {
                    let Some(pr) = self.profil_vu(&s.profil) else { continue };
                    let ouverte = self.reseau_section == Some(k);
                    // Tournée autour du chemin (6.60), comme le balayage la pose
                    let (sn, cs) = s.rotation.to_radians().sin_cos();
                    let (u, v): (P3, P3) = (std::array::from_fn(|i| u[i] * cs + v[i] * sn), std::array::from_fn(|i| v[i] * cs - u[i] * sn));
                    let q: Vec<P3> = pr.points(1).iter().map(|w| std::array::from_fn(|i| p[i] + (u[i] * w[0] + v[i] * w[1]) * s.echelle)).collect();
                    for j in 0..q.len() {
                        trait3(cx, q[j], q[(j + 1) % q.len()], if ouverte { 2.5 * dp } else { 1.5 * dp }, if ouverte { col.accent } else { avec_alpha(col.accent, 0.75) });
                    }
                }
            }
        }
        // Les sommets et leur nom (avec le rayon de cintrage, ou lisse)
        for (i, s) in r.sommets.iter().enumerate() {
            let Some(e) = pj.ecran(s.p) else { continue };
            let sel = choix == Some(ChoixReseau::Sommet(i));
            let attente = self.reseau_relier == Some(i);
            let rayon = if sel { 7.0 * dp } else { 5.0 * dp };
            let teinte = if sel || attente { col.accent } else { col.texte };
            if r.degre(i) == 1 {
                // Un bout libre : un carré
                cx.dl.rrect(Rect::new(e[0] - rayon, e[1] - rayon, 2.0 * rayon, 2.0 * rayon), 1.5 * dp, teinte);
            } else {
                disque(cx, e, rayon, teinte);
            }
            let nom = if r.est_lisse(i) {
                format!("{} · lisse", s.nom)
            } else if s.cintrage > 0.0 {
                format!("{} · r{}", s.nom, fr(s.cintrage))
            } else {
                s.nom.clone()
            };
            cx.text_at(e[0] + rayon + 4.0 * dp, e[1] - 9.0 * dp, &nom, 11.5, if sel { col.accent } else { col.pale });
        }
        // Les flèches du sommet choisi
        if let Ok(i) = self.sommet_choisi() {
            if let Some(e) = pj.ecran(r.sommets[i].p) {
                for (k, pointe, u, _) in pj.fleches(r.sommets[i].p, 60.0 * dp) {
                    let teinte = COULEURS_AXES[k];
                    cx.dl.line(e, pointe, 3.0 * dp, teinte);
                    let (a, w) = (10.0 * dp, 5.0 * dp);
                    for sgn in [-1.0, 1.0] {
                        cx.dl.line(pointe, [pointe[0] - u[0] * a + sgn * u[1] * w, pointe[1] - u[1] * a - sgn * u[0] * w], 3.0 * dp, teinte);
                    }
                    disque(cx, pointe, 9.0 * dp, avec_alpha(teinte, 0.35));
                }
            }
        }
        // Les slots de la construction en calque, pendant le choix du repère
        if self.reseau_choix_slot && self.cellules.get(&f).is_some_and(|c| c.fond.as_ref().is_some_and(|x| x.visible)) {
            for s in self.slots_fond(f) {
                if let Some(e) = pj.ecran(s.3) {
                    disque(cx, e, 7.0 * dp, avec_alpha(col.accent, 0.45));
                    disque(cx, e, 3.0 * dp, col.accent);
                }
            }
        }
        // Les points A et B du calage, dans la vue de son plan
        if let (Some(a), Some((plan, calage))) = (axe, &self.reseau_calage) {
            if a.plan == *plan {
                if calage.len() == 2 {
                    cx.dl.line(pj.ecran_uv(&a, calage[0]), pj.ecran_uv(&a, calage[1]), 1.5 * dp, col.accent);
                }
                for (i, q) in calage.iter().enumerate() {
                    let e = pj.ecran_uv(&a, *q);
                    let rr = 9.0 * dp;
                    cx.dl.line([e[0] - rr, e[1]], [e[0] + rr, e[1]], 2.0 * dp, col.accent);
                    cx.dl.line([e[0], e[1] - rr], [e[0], e[1] + rr], 2.0 * dp, col.accent);
                    cx.text_at(e[0] + 6.0 * dp, e[1] - 14.0 * dp, if i == 0 { "A" } else { "B" }, 13.0, col.accent);
                }
            }
        }
        cx.clip(None);
        // Recadrer, dans le coin haut droit de la vue
        let (h, m) = ((cx.commande() * 0.8).round(), cx.ecart());
        let mut geste: Option<GesteReseau> = None;
        if zone.h > h + 2.0 * m && zone.w > h + 2.0 * m && cx.icone_discrete(sub_id(RECADRER_RESEAU, f as usize), coin(zone, 0, h, m), Icon::Cadrer) {
            self.active = f;
            geste = Some(GesteReseau::Recadrer);
        }
        // La vue (coin haut gauche) et la grille (coin bas droit), dans la vue
        // elle-même (2.20)
        if zone.h > 3.0 * h && zone.w > 4.0 * h {
            let vues: [(&str, bool); 5] = [("3D", axe.is_none()), ("Iso", false), ("Côté", axe.is_some_and(|a| a.plan == Plan::XY)), ("Dessus", axe.is_some_and(|a| a.plan == Plan::XZ)), ("Face", axe.is_some_and(|a| a.plan == Plan::ZY))];
            let t: Vec<String> = vues.iter().map(|(n, x)| if *x { format!("[{n}]") } else { n.to_string() }).collect();
            match cx.choix_coin(sub_id(VUES_RESEAU, f as usize), zone, &t.iter().map(|x| x.as_str()).collect::<Vec<_>>(), zone.w - 3.0 * m - h - 16.0 * dp, false) {
                Some(0) => geste = Some(GesteReseau::Vue(None)),
                Some(1) => geste = Some(GesteReseau::Iso),
                Some(k) => geste = Some(GesteReseau::Vue(Some(Plan::TOUS[k - 2]))),
                None => {}
            }
            let t = grille_coin(&PAS, self.reseau_pas);
            if let Some(k) = cx.choix_coin(sub_id(GRILLE_RESEAU, f as usize), zone, &t.iter().map(|x| x.as_str()).collect::<Vec<_>>(), zone.w - 2.0 * m - 16.0 * dp, true) {
                geste = Some(GesteReseau::Pas(PAS[k]));
            }
            if geste.is_some() {
                self.active = f;
            }
        }

        // Les réglages, sous la vue
        let mut b = cx.body(sub_id(CORPS_RESEAU, f as usize), corps, &self.scrolls);
        let modifie = self.reseau_copie.as_ref().is_some_and(|c| c.modifie);
        let lien = |k: usize| sub_id(LIENS_RESEAU, f as usize * 10_000 + k);
        // L'en-tête : le nom ; modifié, la disquette et l'abandon (2.30)
        match cx.entete_copie(&mut b, lien(6), &r.nom, modifie) {
            Some(true) => geste = Some(GesteReseau::Enregistrer),
            Some(false) => geste = Some(GesteReseau::Abandonner),
            None => {}
        }
        // La taille du réseau, toujours sous son nom (6.70)
        cx.note(&mut b, &resume(&r));
        if let Some(x) = &self.avis_reseaux {
            cx.note(&mut b, x);
        }
        let defauts = r.defauts();
        if !defauts.is_empty() {
            let n = defauts.len();
            let mut t = defauts.into_iter().take(3).collect::<Vec<_>>().join(" ; ");
            if n > 3 {
                t.push_str(&format!(" ; et {} autre{}", n - 3, if n > 4 { "s" } else { "" }));
            }
            cx.note(&mut b, &format!("À reprendre : {t}."));
        }
        let mut nouvelle: Option<Saisie> = None;
        let champs = |rg: usize| move |j: usize| sub_id(CHAMPS_RESEAU, (f as usize * 8 + rg) * 4 + j);
        // Les notes d'aide, à la fin de l'atelier (2.30)
        let mut aide: Vec<String> = Vec::new();
        if let Some(a) = self.reseau_relier.and_then(|a| r.sommets.get(a)) {
            aide.push(format!("Toucher dans la vue le sommet à relier à {}.", a.nom));
            if cx.liens(&mut b, lien(1), &["Renoncer"]).is_some() {
                geste = Some(GesteReseau::Renoncer);
            }
        }
        match self.reseau_choix {
            Some(ChoixReseau::Sommet(i)) if i < r.sommets.len() => {
                let s = &r.sommets[i];
                let d = r.degre(i);
                rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(0), "sommet", vec![(Champ::NomSommet, s.nom.clone())], 0, &r.id);
                rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(1), "x y z", vec![(Champ::PositionSommet(0), fr(s.p[0])), (Champ::PositionSommet(1), fr(s.p[1])), (Champ::PositionSommet(2), fr(s.p[2]))], 0, &r.id);
                let lisse = r.est_lisse(i);
                if d == 2 {
                    // Coude ou lisse (6.30)
                    let t = if lisse { ["Coude", "[Lisse]"] } else { ["[Coude]", "Lisse"] };
                    match cx.choix(&mut b, lien(5), &t) {
                        Some(0) if lisse => geste = Some(GesteReseau::Lisse(i, false)),
                        Some(1) if !lisse => geste = Some(GesteReseau::Lisse(i, true)),
                        _ => {}
                    }
                }
                if !lisse {
                    rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, champs(2), "cintrage", vec![(Champ::Cintrage, fr(s.cintrage))], 0, &r.id);
                }
                let genre = if lisse {
                    ", le chemin y passe en courbe"
                } else if d == 2 && s.cintrage == 0.0 {
                    ", onglet vif"
                } else {
                    ""
                };
                cx.note(&mut b, &format!("Degré {d} : {}{genre}", role(d)));
                // Sa place le long d'une chaîne, pour poser une section (6.70)
                if let Some((places, total)) = crate::tubulure::abscisses(&r, SEG_MESURE) {
                    if let Some(x) = places.get(i).copied().flatten() {
                        cx.note(&mut b, &format!("À {} mm du départ du chemin, {} %.", mm1(x), mm1(100.0 * x / total.max(1e-9))));
                    }
                }
                match cx.liens(&mut b, lien(2), &["Prolonger", "Relier à…", "Supprimer"]) {
                    Some(0) => geste = Some(GesteReseau::Prolonger(i)),
                    Some(1) => geste = Some(GesteReseau::Relier(i)),
                    Some(_) => geste = Some(GesteReseau::SupprimerSommet(i)),
                    None => {}
                }
            }
            Some(ChoixReseau::Arete(j)) if j < r.aretes.len() => {
                let e = &r.aretes[j];
                let (a, bb) = (&r.sommets[e.a], &r.sommets[e.b]);
                let longueur = crate::tubulure::longueurs_suivies(&r, SEG_MESURE).get(j).copied().unwrap_or(0.0);
                cx.note(&mut b, &format!("Arête {} : {} – {}, {}{} mm", j + 1, a.nom, bb.nom, if r.est_courbe(j) { "courbe, " } else { "" }, mm1(longueur)));
                match cx.liens(&mut b, lien(3), &["Couper l'arête", "Supprimer l'arête"]) {
                    Some(0) => geste = Some(GesteReseau::Couper(j)),
                    Some(_) => geste = Some(GesteReseau::SupprimerArete(j)),
                    None => {}
                }
            }
            _ => {
                aide.push(if axe.is_some() { "Toucher un sommet pour le choisir, le glisser dans le plan ou par ses flèches ; une arête pour la choisir." } else { "Toucher un sommet pour le choisir, le glisser à plat ou par ses flèches ; une arête pour la choisir." }.into());
                let a_lisser = (0..r.sommets.len()).any(|i| r.degre(i) == 2 && !r.sommets[i].lisse);
                let t: &[&str] = if a_lisser { &["Nouveau sommet", "Lisser tous les coudes"] } else { &["Nouveau sommet"] };
                match cx.liens(&mut b, lien(4), t) {
                    Some(0) => geste = Some(GesteReseau::NouveauSommet),
                    Some(_) => geste = Some(GesteReseau::LisserTout),
                    None => {}
                }
                // Les sections du balayage (6.50) : pour un réseau sans nœud
                let chaine = r.defaut_chaine();
                if chaine.is_none() || !r.sections.is_empty() {
                    cx.note(&mut b, &match (&chaine, r.sections.len()) {
                        (Some(d), _) => format!("Sections du balayage : {d}."),
                        (None, 0) => "Sections du balayage : aucune, la section de base de la procédure sert tout du long.".to_string(),
                        (None, _) => "Sections du balayage : profil, place en % de la longueur du chemin, échelle, rotation en degrés ; la section de base de la procédure tient les bouts.".to_string(),
                    });
                    let champ_section = |i: usize| move |j: usize| sub_id(CHAMPS_RESEAU, 1_000_000 + (f as usize * 64 + i) * 4 + j);
                    // Une ligne par section (6.60.1) : « n : », le profil (un lien,
                    // qui ouvre la liste), les trois champs % · échelle · ° à parts
                    // égales, et la corbeille
                    for (i, s) in r.sections.iter().enumerate() {
                        let (dp, couleurs) = (cx.dp, cx.couleurs());
                        let h = (cx.commande() * 0.8).round();
                        let ecart = 6.0 * dp;
                        let y = b.y + 3.0 * dp;
                        let x0 = b.x + 8.0 * dp;
                        let numero = format!("{} :", i + 1);
                        cx.text_at(x0, y + h / 2.0, &numero, 13.5, couleurs.pale);
                        let xp = x0 + cx.mesure(&numero, 13.5) + 10.0 * dp;
                        let ouverte = self.reseau_section == Some(i);
                        let nom = self.profil_vu(&s.profil).map_or(format!("{} (absent)", s.profil), |p| p.nom.clone());
                        let nom = cx.raccourcir(&nom, 15.0, (b.w * 0.3).max(60.0 * dp));
                        let wn = cx.measure(&nom, 15.0);
                        let kp = sub_id(lien(400 + i), 0);
                        if cx.ui.click(kp, Rect::new(xp - 6.0 * dp, y, wn + 12.0 * dp, h), Some(b.id())) {
                            geste = Some(GesteReseau::OuvrirSection(if ouverte { None } else { Some(i) }));
                        }
                        let teinte = if ouverte || cx.ui.pressed(kp) { couleurs.accent } else { couleurs.texte };
                        cx.text_at(xp, y + h / 2.0, &nom, 15.0, teinte);
                        // La corbeille, au bout de la ligne
                        let rc = Rect::new(b.x + b.w - h, y, h, h);
                        let kc = sub_id(lien(400 + i), 1);
                        if cx.ui.click(kc, rc, Some(b.id())) {
                            geste = Some(GesteReseau::RetirerSection(i));
                        }
                        if cx.ui.pressed(kc) {
                            let rayon = cx.theme.rayon(h);
                            cx.dl.rrect(rc, rayon, couleurs.puce);
                        }
                        cx.icon(rc.inset(h * 0.22), Icon::Corbeille, couleurs.pale);
                        // Les trois champs, dans l'espace qui reste
                        let xc = xp + wn + 12.0 * dp;
                        let w = ((rc.x - ecart - xc - 2.0 * ecart) / 3.0).max(30.0 * dp);
                        let champs = vec![(Champ::SectionPosition(i), fr(s.position)), (Champ::SectionEchelle(i), fr(s.echelle)), (Champ::SectionRotation(i), fr(s.rotation))];
                        champs_a(cx, &b, &mut self.saisie, &mut self.clavier, &mut nouvelle, &champ_section(i), champs, 0, &r.id, Rect::new(xc, y, w, h), ecart, false);
                        b.y += h + ecart;
                        if ouverte {
                            let l: Vec<(String, String)> = self.bibliotheque_profils().iter().filter(|p| p.ferme).map(|p| (p.id.clone(), p.nom.clone())).collect();
                            if let Some(k) = cx.liens_serres(&mut b, lien(600 + i), &l.iter().map(|x| x.1.as_str()).collect::<Vec<_>>()) {
                                geste = Some(GesteReseau::ProfilSection(i, l[k].0.clone()));
                            }
                        }
                    }
                    if chaine.is_none() && cx.liens(&mut b, lien(399), &["Ajouter une section"]).is_some() {
                        geste = Some(GesteReseau::AjouterSection);
                    }
                }
            }
        }
        // La construction du verse en calque (6.40)
        let fond = self.cellules.get(&f).and_then(|c| c.fond.clone()).filter(|x| x.visible);
        match &fond {
            None => {
                if self.verse_de(f).is_some_and(|v| !v.assemblage.instances.is_empty() || v.edition.is_some()) && cx.liens(&mut b, lien(7), &["Construction en calque"]).is_some() {
                    geste = Some(GesteReseau::FondVisible(true));
                }
            }
            Some(fd) => {
                cx.note(&mut b, &format!("Construction en calque, {}.", self.repere_fond_texte(f)));
                let t: Vec<String> = OPACITES_FOND.iter().map(|o| if (o - fd.opacite).abs() < 1e-3 { format!("[{}]", pourcent(*o)) } else { pourcent(*o) }).collect();
                if let Some(k) = cx.choix(&mut b, lien(8), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                    geste = Some(GesteReseau::FondOpacite(OPACITES_FOND[k]));
                }
                let mut l = vec![if self.reseau_choix_slot { "Renoncer au slot" } else { "Repère sur un slot" }];
                if fd.slot.is_some() {
                    l.push("Origine");
                }
                l.push("Masquer");
                match cx.liens(&mut b, lien(9), &l).map(|k| l[k]) {
                    Some("Repère sur un slot") => geste = Some(GesteReseau::FondChoisir(true)),
                    Some("Renoncer au slot") => geste = Some(GesteReseau::FondChoisir(false)),
                    Some("Origine") => geste = Some(GesteReseau::FondOrigine),
                    Some(_) => geste = Some(GesteReseau::FondVisible(false)),
                    None => {}
                }
                if self.reseau_choix_slot {
                    aide.push("Toucher dans la vue le slot qui portera la brique du réseau : il vient sur l'origine, axes alignés.".into());
                }
            }
        }
        // Le calque du plan, dans une vue d'axe
        if let Some(a) = axe {
            let cq = r.calque(a.plan);
            let lecture = cq.and_then(|c| self.lecture_calque(&c.fichier));
            let calage = self.reseau_calage.as_ref().filter(|c| c.0 == a.plan).map(|c| c.1.clone());
            let etat = calques::EtatCalque {
                calque: cq,
                lecture,
                calage: calage.as_deref(),
                horizontale: self.calage_horizontale,
                origine: self.calage_origine,
                deplacer: self.reseau_deplacer,
                masque: self.reseau_calque_masque,
                liste: self.reseau_calque_liste.as_deref(),
            };
            if let Some(g) = calques::corps_calque(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, |k| lien(20 + k), champs(3), Champ::CalageReseau, &r.id, etat) {
                geste = Some(GesteReseau::Calque(g));
            }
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
            self.avis_reseaux = None;
            self.saisie = Some(n);
        }
        if let Some(g) = geste {
            self.active = f;
            match self.geste_reseau(f, g) {
                Ok(m) => self.avis_reseaux = m,
                Err(x) => self.avis_reseaux = Some(x),
            }
        }
    }

    /// La section Réseaux du panneau Profils et réseaux : la bibliothèque, le nom
    /// du réseau choisi, Copier et Supprimer.
    pub(super) fn section_reseaux(&mut self, cx: &mut Cx, b: &mut Body, nouvelle: &mut Option<Saisie>) {
        let (bascule, nouveau) = cx.section_repliable(b, sub_id(PANNEAU_RESEAUX, 1), "RÉSEAUX", !self.bib_plis[1], Some("Nouveau"));
        if bascule {
            self.bib_plis[1] = !self.bib_plis[1];
        }
        if nouveau {
            self.bib_plis[1] = false;
        }
        if let Some(x) = &self.avis_reseaux {
            cx.note(b, x);
        }
        let liste = if self.bib_plis[1] { Vec::new() } else { self.bibliotheque_reseaux() };
        if liste.is_empty() && !self.bib_plis[1] {
            cx.note(b, "Aucun réseau dans Briques/reseaux.");
        }
        let mut choix: Option<Option<String>> = None;
        // 0 : copier, 1 : demander la corbeille, 2 : confirmer, 3 : renoncer
        let mut geste: Option<usize> = None;
        let choisi = self.reseau_copie.as_ref().map(|c| (c.reseau.clone(), c.modifie));
        let lignes: Vec<(String, String, bool)> = liste
            .iter()
            .map(|x| {
                let est = choisi.as_ref().is_some_and(|c| c.0.id == x.id);
                let vu = choisi.as_ref().filter(|_| est).map_or(x.as_ref().clone(), |c| c.0.clone());
                let info = if est && choisi.as_ref().is_some_and(|c| c.1) { format!("modifié · {}", resume(&vu)) } else { resume(&vu) };
                (vu.nom, info, est)
            })
            .collect();
        let (saisie, clavier, jeter) = (&mut self.saisie, &mut self.clavier, self.jeter_reseau);
        let touche = profils::liste_en_colonnes(cx, b, sub_id(PANNEAU_RESEAUX, 100), &lignes, |cx, b, i| {
            let id = &liste[i].id;
            rangee_champs(cx, b, saisie, clavier, nouvelle, |k| sub_id(CHAMPS_RESEAU, 1_000_000 + k), "nom", vec![(Champ::NomReseau, lignes[i].0.clone())], 0, id);
            cx.note(b, &format!("Briques/reseaux/{}.{}", id, crate::reseau::EXT));
            if jeter {
                cx.note(b, "Mettre ce réseau à la corbeille ?");
                match cx.liens(b, sub_id(PANNEAU_RESEAUX, 4), &["Confirmer la suppression", "Fermer"]) {
                    Some(0) => geste = Some(2),
                    Some(_) => geste = Some(3),
                    None => {}
                }
            } else {
                match cx.liens(b, sub_id(PANNEAU_RESEAUX, 5), &["Copier", "Supprimer le réseau"]) {
                    Some(0) => geste = Some(0),
                    Some(_) => geste = Some(1),
                    None => {}
                }
            }
        });
        if let Some(i) = touche {
            choix = Some(if lignes[i].2 { None } else { Some(liste[i].id.clone()) });
        }
        let r = if nouveau {
            self.nouveau_reseau().map(|_| None)
        } else if let Some(c) = choix {
            self.choisir_reseau(c).map(|_| None)
        } else {
            match geste {
                Some(0) => self.copier_reseau().map(|_| None),
                Some(1) => {
                    self.jeter_reseau = true;
                    Ok(None)
                }
                Some(2) => self.supprimer_reseau().map(Some),
                Some(_) => {
                    self.jeter_reseau = false;
                    Ok(None)
                }
                None => Err(String::new()),
            }
        };
        match r {
            Ok(m) => self.avis_reseaux = m,
            Err(x) if !x.is_empty() => self.avis_reseaux = Some(x),
            Err(_) => {}
        }
    }

    /// L'état du réseau choisi, pour le pilote.
    fn etat_reseau(&self) -> String {
        let Some(c) = &self.reseau_copie else { return "aucun réseau choisi".into() };
        let r = &c.reseau;
        let mut l = vec![format!("{} « {} »{} : {}", r.id, r.nom, if c.modifie { " (modifié)" } else { "" }, resume(r))];
        let places = crate::tubulure::abscisses(r, SEG_MESURE);
        for (i, s) in r.sommets.iter().enumerate() {
            let cin = if s.cintrage > 0.0 { format!(" cintrage {}", fr(s.cintrage)) } else { String::new() };
            let lisse = if r.est_lisse(i) { " lisse" } else if s.lisse { " lisse (sans effet hors d'un coude)" } else { "" };
            let place = match &places {
                Some((p, total)) => p.get(i).copied().flatten().map_or(String::new(), |x| format!(" à {} mm ({} %)", mm1(x), mm1(100.0 * x / total.max(1e-9)))),
                None => String::new(),
            };
            l.push(format!("  sommet {} {} {} {} {}{cin}{lisse} (degré {}){place}", i + 1, s.nom, fr(s.p[0]), fr(s.p[1]), fr(s.p[2]), r.degre(i)));
        }
        let longueurs = crate::tubulure::longueurs_suivies(r, SEG_MESURE);
        for (j, e) in r.aretes.iter().enumerate() {
            let (a, b) = (r.sommets.get(e.a).map_or("?", |s| s.nom.as_str()), r.sommets.get(e.b).map_or("?", |s| s.nom.as_str()));
            l.push(format!("  arête {} {a} {b}{} {} mm", j + 1, if r.est_courbe(j) { format!(" courbe ({} segments au niveau 0)", r.segments_arete(j, 12)) } else { String::new() }, mm1(longueurs.get(j).copied().unwrap_or(0.0))));
        }
        for (k, s) in r.sections.iter().enumerate() {
            let nom = self.profil_vu(&s.profil).map_or("absent".to_string(), |p| format!("« {} »", p.nom));
            l.push(format!("  section {} : {} % {} {nom} échelle {} rotation {}°", k + 1, fr(s.position), s.profil, fr(s.echelle), fr(s.rotation)));
        }
        for d in r.defauts() {
            l.push(format!("  défaut : {d}"));
        }
        l.push(format!("  choisi : {}", match self.reseau_choix {
            Some(ChoixReseau::Sommet(i)) => r.sommets.get(i).map_or("?".into(), |s| format!("sommet {}", s.nom)),
            Some(ChoixReseau::Arete(j)) => format!("arête {}", j + 1),
            None => "rien".into(),
        }));
        if let Some(a) = self.reseau_relier.and_then(|a| r.sommets.get(a)) {
            l.push(format!("  à relier : {}", a.nom));
        }
        l.push(format!("  grille {} mm", fr(self.reseau_pas)));
        for (p, cq) in &r.calques {
            let lu = match self.photo_de(&cq.fichier) {
                Some(ph) => format!("lu {} × {} px", ph.w, ph.h),
                None => self.lecture_calque(&cq.fichier).unwrap_or_default(),
            };
            l.push(format!("  calque {} {} : centre {} {}, largeur {}, angle {}°, opacité {}{} ({lu})", p.code(), cq.fichier, fr(cq.centre[0]), fr(cq.centre[1]), fr(cq.largeur), fr(cq.angle), fr(cq.opacite), if cq.miroir { ", miroir" } else { "" }));
        }
        if let Some((p, pts)) = &self.reseau_calage {
            l.push(format!("  calage {} : {} point(s) posé(s)", p.code(), pts.len()));
        }
        // Les vues des cellules Réseau
        let mut ids: Vec<CelluleId> = self.cellules.keys().copied().filter(|f| self.mode(*f) == MODE_RESEAU).collect();
        ids.sort();
        for f in ids {
            let fond = match self.cellules.get(&f).and_then(|c| c.fond.as_ref()) {
                Some(fd) if fd.visible => format!(", construction en calque {}, {}{}", pourcent(fd.opacite), self.repere_fond_texte(f), if self.reseau_choix_slot && f == self.active { ", choix du slot en cours" } else { "" }),
                Some(_) => ", construction masquée".into(),
                None => String::new(),
            };
            l.push(match self.vue_axe(f) {
                Some(a) => format!("  cellule {f} : vue {} centre {} {} échelle {} px/mm{fond}", a.plan.code(), fr((a.centre[0] * 100.0).round() / 100.0), fr((a.centre[1] * 100.0).round() / 100.0), fr((a.k * 1000.0).round() / 1000.0)),
                None => format!("  cellule {f} : vue 3d{fond}"),
            });
        }
        l.join("\n")
    }

    /// Un sommet désigné par son nom ou son rang (compté depuis 1).
    fn sommet_designe(&self, x: &str) -> Result<usize, String> {
        let r = &self.reseau_copie.as_ref().ok_or("aucun réseau choisi")?.reseau;
        r.sommet(x).or_else(|| x.parse::<usize>().ok().and_then(|k| k.checked_sub(1)).filter(|k| *k < r.sommets.len())).ok_or(format!("pas de sommet {x}"))
    }

    /// Les commandes du pilote des réseaux.
    pub(super) fn piloter_reseaux(&mut self, m: &[String]) -> Result<String, String> {
        let reste = m.get(1..).map(|x| x.join(" ")).unwrap_or_default();
        let nombre = |i: usize| -> Result<f64, String> { lire_nombre(m.get(i).ok_or(format!("{} : un nombre attendu", m[0]))?) };
        match m[0].as_str() {
            "reseaux" => Ok(self
                .bibliotheque_reseaux()
                .iter()
                .map(|r| {
                    let choisi = if self.reseau_copie.as_ref().is_some_and(|c| c.reseau.id == r.id) { " (choisi)" } else { "" };
                    format!("{} « {} » : {}{choisi}", r.id, r.nom, resume(r))
                })
                .collect::<Vec<_>>()
                .join("\n")),
            "reseau" => {
                if reste.is_empty() {
                    return Ok(self.etat_reseau());
                }
                let id = if reste == "aucun" {
                    None
                } else {
                    Some(self.bibliotheque_reseaux().iter().find(|r| r.id == reste || r.nom.eq_ignore_ascii_case(&reste)).map(|r| r.id.clone()).ok_or(format!("réseau inconnu : {reste}"))?)
                };
                self.choisir_reseau(id)?;
                Ok(self.etat_reseau())
            }
            "reseau-nouveau" => self.nouveau_reseau().map(|id| format!("{id} créé et choisi")),
            "reseau-copier" => self.copier_reseau().map(|id| format!("{id} créé et choisi")),
            "reseau-corbeille" => self.supprimer_reseau(),
            "reseau-enregistrer" => self.enregistrer_reseau(),
            "reseau-abandonner" => self.abandonner_reseau().map(|_| self.etat_reseau()),
            "reseau-nom" => {
                let id = self.reseau_copie.as_ref().map(|c| c.reseau.id.clone()).ok_or("aucun réseau choisi")?;
                self.modifier_reseau(&id, &Champ::NomReseau, &reste)?;
                Ok(self.etat_reseau())
            }
            "reseau-sommet" => {
                // reseau-sommet <nom|n> [x y z] : choisir le sommet, et le poser
                let i = self.sommet_designe(m.get(1).ok_or("reseau-sommet <nom|n> [x y z]")?)?;
                self.reseau_choix = Some(ChoixReseau::Sommet(i));
                if m.len() >= 5 {
                    let q = [net(nombre(2)?), net(nombre(3)?), net(nombre(4)?)];
                    self.modifier_reseau_copie(|r| {
                        r.sommets[i].p = q;
                        Ok(())
                    })?;
                }
                Ok(self.etat_reseau())
            }
            "reseau-arete" => {
                let r = &self.reseau_copie.as_ref().ok_or("aucun réseau choisi")?.reseau;
                let j = m.get(1).and_then(|x| x.parse::<usize>().ok()).and_then(|k| k.checked_sub(1)).filter(|j| *j < r.aretes.len()).ok_or("reseau-arete <n> (compté depuis 1)")?;
                self.reseau_choix = Some(ChoixReseau::Arete(j));
                Ok(self.etat_reseau())
            }
            "reseau-renommer" | "reseau-cintrage" => {
                let id = self.reseau_copie.as_ref().map(|c| c.reseau.id.clone()).ok_or("aucun réseau choisi")?;
                let champ = if m[0] == "reseau-renommer" { Champ::NomSommet } else { Champ::Cintrage };
                self.modifier_reseau(&id, &champ, &reste)?;
                Ok(self.etat_reseau())
            }
            "reseau-fond" => {
                // reseau-fond [oui|non | <%> | origine | slots | slot <n>]
                let f = self.active;
                if self.mode(f) != MODE_RESEAU {
                    return Err("la cellule active n'est pas en mode Réseau".into());
                }
                let g = match m.get(1).map(|x| x.as_str()) {
                    None => None,
                    Some("oui") => Some(GesteReseau::FondVisible(true)),
                    Some("non") => Some(GesteReseau::FondVisible(false)),
                    Some("origine") => Some(GesteReseau::FondOrigine),
                    Some("slots") => {
                        return Ok(self.slots_fond(f).iter().enumerate().map(|(i, s)| format!("slot {} : {} de « {} » (instance {}) à {} {} {} mm", i + 1, s.1, s.2, s.0 + 1, fr(s.3[0]), fr(s.3[1]), fr(s.3[2]))).collect::<Vec<_>>().join("\n"));
                    }
                    Some("slot") => {
                        let l = self.slots_fond(f);
                        let i = m.get(2).and_then(|x| x.parse::<usize>().ok()).and_then(|k| k.checked_sub(1)).filter(|i| *i < l.len()).ok_or("reseau-fond slot <n> (compté depuis 1, voir reseau-fond slots)")?;
                        if !self.cellules.get(&f).is_some_and(|c| c.fond.as_ref().is_some_and(|x| x.visible)) {
                            self.geste_reseau(f, GesteReseau::FondVisible(true))?;
                        }
                        self.toucher_reseau(f, Rect::new(0.0, 0.0, 1.0, 1.0), Prise::SlotFond(i), 0.0, 0.0);
                        None
                    }
                    Some(x) => {
                        let p = lire_nombre(x.trim_end_matches('%')).map_err(|_| format!("reseau-fond [oui|non | <%> | origine | slots | slot <n>], pas « {x} »"))?;
                        if !self.cellules.get(&f).is_some_and(|c| c.fond.is_some()) {
                            self.geste_reseau(f, GesteReseau::FondVisible(true))?;
                        }
                        Some(GesteReseau::FondOpacite(p / 100.0))
                    }
                };
                if let Some(g) = g {
                    self.geste_reseau(f, g)?;
                }
                Ok(self.etat_reseau())
            }
            "reseau-section" => {
                // reseau-section [ajouter [% [profil [échelle]]] | <n> <%|profil|echelle> <valeur> | retirer <n>]
                let id = self.reseau_copie.as_ref().map(|c| c.reseau.id.clone()).ok_or("aucun réseau choisi")?;
                let f = self.active;
                let usage = "reseau-section [ajouter [% [profil [échelle [rotation]]]] | <n> <%|profil|echelle|rotation> <valeur> | retirer <n>]";
                match m.get(1).map(|x| x.as_str()) {
                    None => {}
                    Some("ajouter") => {
                        let k = self.ajouter_section()?;
                        if let Some(p) = m.get(2) {
                            self.modifier_reseau(&id, &Champ::SectionPosition(k), p)?;
                        }
                        // Rangée par sa place : la retrouver
                        let k = match m.get(2).map(|p| lire_nombre(p.trim_end_matches('%'))) {
                            Some(p) => {
                                let p = net(p?);
                                self.reseau_copie.as_ref().and_then(|c| c.reseau.sections.iter().position(|s| s.position == p)).unwrap_or(k)
                            }
                            None => k,
                        };
                        if let Some(pr) = m.get(3) {
                            self.geste_reseau(f, GesteReseau::ProfilSection(k, pr.clone()))?;
                        }
                        if let Some(e) = m.get(4) {
                            self.modifier_reseau(&id, &Champ::SectionEchelle(k), e)?;
                        }
                        if let Some(a) = m.get(5) {
                            self.modifier_reseau(&id, &Champ::SectionRotation(k), a)?;
                        }
                    }
                    Some("retirer") => {
                        let i = m.get(2).and_then(|x| x.parse::<usize>().ok()).and_then(|k| k.checked_sub(1)).ok_or(usage)?;
                        self.geste_reseau(f, GesteReseau::RetirerSection(i))?;
                    }
                    Some(x) => {
                        let i = x.parse::<usize>().ok().and_then(|k| k.checked_sub(1)).ok_or(usage)?;
                        let v = m.get(3).ok_or(usage)?;
                        match m.get(2).map(|x| x.as_str()) {
                            Some("%") | Some("place") => self.modifier_reseau(&id, &Champ::SectionPosition(i), v)?,
                            Some("echelle") => self.modifier_reseau(&id, &Champ::SectionEchelle(i), v)?,
                            Some("rotation") => self.modifier_reseau(&id, &Champ::SectionRotation(i), v)?,
                            Some("profil") => {
                                self.geste_reseau(f, GesteReseau::ProfilSection(i, v.clone()))?;
                            }
                            _ => return Err(usage.into()),
                        }
                    }
                }
                Ok(self.etat_reseau())
            }
            "reseau-lisse" => {
                // reseau-lisse [oui|non] : le sommet choisi ; tout : tous les coudes
                let g = match m.get(1).map(|x| x.as_str()) {
                    Some("tout") => GesteReseau::LisserTout,
                    Some("non") => GesteReseau::Lisse(self.sommet_choisi()?, false),
                    None | Some("oui") => GesteReseau::Lisse(self.sommet_choisi()?, true),
                    Some(x) => return Err(format!("reseau-lisse [oui|non|tout], pas « {x} »")),
                };
                let f = self.active;
                let avis = self.geste_reseau(f, g)?;
                Ok(format!("{}{}", avis.map(|a| format!("{a}\n")).unwrap_or_default(), self.etat_reseau()))
            }
            "reseau-relier" => {
                let a = self.sommet_designe(m.get(1).ok_or("reseau-relier <a> <b>")?)?;
                let b = self.sommet_designe(m.get(2).ok_or("reseau-relier <a> <b>")?)?;
                self.modifier_reseau_copie(|r| r.relier(a, b))?;
                Ok(self.etat_reseau())
            }
            "reseau-prolonger" => {
                let i = self.sommet_choisi()?;
                self.geste_reseau(self.active, GesteReseau::Prolonger(i))?;
                Ok(self.etat_reseau())
            }
            "reseau-couper" => {
                let Some(ChoixReseau::Arete(j)) = self.reseau_choix else { return Err("aucune arête choisie".into()) };
                self.geste_reseau(self.active, GesteReseau::Couper(j))?;
                Ok(self.etat_reseau())
            }
            "reseau-supprimer" => {
                let g = match self.reseau_choix {
                    Some(ChoixReseau::Sommet(i)) => GesteReseau::SupprimerSommet(i),
                    Some(ChoixReseau::Arete(j)) => GesteReseau::SupprimerArete(j),
                    None => return Err("rien de choisi".into()),
                };
                self.geste_reseau(self.active, g)?;
                Ok(self.etat_reseau())
            }
            "reseau-pas" => {
                let x = lire_nombre(&reste)?;
                if x <= 0.0 {
                    return Err("un pas positif".into());
                }
                self.reseau_pas = x;
                Ok(format!("grille de {} mm", fr(x)))
            }
            "reseau-vue" => {
                // reseau-vue <3d|iso|xy|xz|zy> [cu cv k] : la vue de la cellule active
                let f = self.active;
                if self.mode(f) != MODE_RESEAU {
                    return Err("la cellule active n'est pas en mode Réseau".into());
                }
                let quoi = m.get(1).map(|x| x.as_str()).ok_or("reseau-vue <3d|iso|xy|xz|zy> [cu cv k]")?;
                let g = match quoi {
                    "3d" => GesteReseau::Vue(None),
                    "iso" => GesteReseau::Iso,
                    p => GesteReseau::Vue(Some(Plan::de_code(p).ok_or("reseau-vue <3d|iso|xy|xz|zy> [cu cv k]")?)),
                };
                self.geste_reseau(f, g)?;
                if m.len() >= 5 {
                    let (cu, cv, k) = (nombre(2)?, nombre(3)?, nombre(4)?);
                    if k <= 0.0 {
                        return Err("une échelle positive (px/mm)".into());
                    }
                    if let Some(a) = self.cellules.get_mut(&f).and_then(|c| c.vue_axe.as_mut()) {
                        a.centre = [cu, cv];
                        a.k = k.clamp(1e-3, 1e4);
                    }
                }
                Ok(self.etat_reseau())
            }
            "reseau-calques" => self.lister_calques().map(|l| if l.is_empty() { "aucune photo dans Briques/calques".into() } else { l.join("\n") }),
            "reseau-calque" | "reseau-calque-opacite" | "reseau-calque-place" | "reseau-calque-miroir" | "reseau-caler" | "reseau-calque-masquer" => {
                // Dans la vue d'axe de la cellule active
                use calques::GesteCalque as G;
                let f = self.active;
                let a = self.vue_axe(f).ok_or("la cellule active n'est pas dans une vue d'axe (reseau-vue xy|xz|zy)")?;
                match m[0].as_str() {
                    "reseau-calque" => {
                        let g = if reste == "aucun" { G::Retirer } else { G::Choisir(reste.clone()) };
                        if reste.is_empty() {
                            return Err("reseau-calque <fichier|aucun>".into());
                        }
                        if reste != "aucun" && !self.lister_calques()?.contains(&reste) {
                            return Err(format!("pas de photo {reste} dans Briques/calques"));
                        }
                        self.geste_calque_reseau(f, g)?;
                    }
                    "reseau-calque-opacite" => {
                        let x = nombre(1)?;
                        self.geste_calque_reseau(f, G::Opacite((x / 100.0).clamp(0.0, 1.0)))?;
                    }
                    "reseau-calque-miroir" => self.geste_calque_reseau(f, G::Miroir)?,
                    "reseau-calque-masquer" => self.reseau_calque_masque = reste != "non",
                    "reseau-calque-place" => {
                        // reseau-calque-place cu cv largeur angle
                        let (cu, cv, l, an) = (nombre(1)?, nombre(2)?, nombre(3)?, nombre(4)?);
                        if l <= 0.0 {
                            return Err("une largeur positive".into());
                        }
                        let plan = a.plan;
                        self.modifier_reseau_copie(|r| {
                            let mut c = r.calque(plan).cloned().ok_or("aucun calque dans ce plan")?;
                            c.centre = [cu, cv];
                            c.largeur = l;
                            c.angle = crate::calque::angle_net(an);
                            r.poser_calque(plan, Some(c));
                            Ok(())
                        })?;
                    }
                    _ => {
                        // reseau-caler au av bu bv distance [h] [o] (coordonnées du plan, mm)
                        let (au, av, bu, bv, d) = (nombre(1)?, nombre(2)?, nombre(3)?, nombre(4)?, nombre(5)?);
                        self.calage_horizontale = m.iter().skip(6).any(|x| x == "h");
                        self.calage_origine = m.iter().skip(6).any(|x| x == "o");
                        self.reseau_calage = Some((a.plan, vec![[au, av], [bu, bv]]));
                        self.appliquer_calage_reseau(d)?;
                    }
                }
                Ok(self.etat_reseau())
            }
            "reseau-ecran" => {
                // Les sommets et les flèches à l'écran, dans la cellule active
                let f = self.active;
                if self.mode(f) != MODE_RESEAU {
                    return Err("la cellule active n'est pas en mode Réseau".into());
                }
                let zone = self.surface.placees().iter().find(|p| p.id == f).map(|p| zones_reseau(p.contenu).0).ok_or("cellule non placée")?;
                let cam = self.cellules.get(&f).map(|c| c.cam).ok_or("cellule inconnue")?;
                let r = &self.reseau_copie.as_ref().ok_or("aucun réseau choisi")?.reseau;
                let pj = Projo::new(&cam, zone, self.vue_axe(f));
                let mut l = vec![format!("vue {} {} {} {}", zone.x.round(), zone.y.round(), zone.w.round(), zone.h.round())];
                for s in &r.sommets {
                    l.push(pj.ecran(s.p).map_or(format!("{} derrière l'œil", s.nom), |e| format!("{} {} {}", s.nom, e[0].round(), e[1].round())));
                }
                if let Ok(i) = self.sommet_choisi() {
                    let dp = self.reseau_dp;
                    for (k, p, _, ppmm) in pj.fleches(r.sommets[i].p, 60.0 * dp) {
                        l.push(format!("flèche {} {} {} ({:.1} px/mm)", ["x", "y", "z"][k], p[0].round(), p[1].round(), ppmm));
                    }
                }
                Ok(l.join("\n"))
            }
            _ => Ok(self.etat_reseau()),
        }
    }
}

/// Les pas de grille pour la rangée du coin de la vue : le choisi entre
/// crochets, « mm » après le dernier.
pub(super) fn grille_coin(liste: &[f64], pas: f64) -> Vec<String> {
    let n = liste.len();
    liste.iter()
        .enumerate()
        .map(|(i, x)| {
            let t = if i + 1 == n { format!("{} mm", fr(*x)) } else { fr(*x) };
            if (x - pas).abs() < 1e-12 { format!("[{t}]") } else { t }
        })
        .collect()
}
