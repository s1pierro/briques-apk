//! Le mode Assembleur, « atomique » : une cellule montre un verse d'une ou de
//! plusieurs briques. Un doigt posé à côté des briques tourne la vue ; posé sur
//! une brique, il saisit son slot le plus proche (le slot capturé). Glissé
//! jusqu'à une cellule Assembleur d'un autre verse, il montre la copie de la
//! brique en fantôme, accrochée au slot compatible et libre le plus proche du
//! doigt (le slot ciblé) ; levé, il pose cette copie. Dans son propre verse, il
//! déplace la brique vers le slot ciblé. L'accroche est celle de rBang : le
//! repère du slot capturé vient sur celui du slot ciblé (brique = cible ×
//! source⁻¹), si une liaison de la méca relie leurs types.
//!
//! Un toucher bref sur une brique la sélectionne : blanche à 60 %, on voit au
//! travers ses jonctions (ses slots qui coïncident avec ceux d'autres briques par
//! une liaison), qu'un toucher choisit. Les degrés de liberté d'assemblage de la
//! jonction choisie ont chacun un cadran 3D et un curseur au bas de la vue, qui
//! fait tourner ou glisser la brique sélectionnée, seule, de cran en cran.
//!
//! Une cellule verrouillée (le cadenas de sa barre) est figée : ni sélection, ni
//! réglage, ni dépôt ; un doigt posé sur une de ses briques emporte tout son
//! assemblage, qui s'accroche en bloc par le slot capturé, dans une cellule de
//! n'importe quel mode (à l'origine d'un verse vide). Lâché dans sa propre
//! cellule sur un slot compatible et libre d'une autre classe, il ferme une
//! boucle (module `boucle`) : le mécanisme y amène le slot attrapé en ne jouant
//! que sur ses liaisons.
//!
//! Une liaison dont deux degrés de liberté d'assemblage ont des axes opposés
//! (rBang : +Z et -Z) permet deux sens : la brique se retourne d'un demi-tour
//! autour de l'axe X du slot ciblé, par le pivot. Au dépôt, le sens qui chevauche
//! le moins l'emporte (slots qui coïncident sans être compatibles, slots et
//! centres tombés dans une brique de l'autre côté) ; une brique seule
//! sélectionnée se retourne par l'icône voisine de la corbeille.
//!
//! Un verse modifié devient un brouillon : une construction gardée dans
//! Briques/brouillons et nommée par espace.txt, jusqu'à « Enregistrer comme
//! construction » (panneau Constructions).

use super::*;
use crate::modele::{Ddl, Liaison};

mod boucle;
use crate::slots::Quat;

/// La capture du doigt posé sur une brique.
const GLISSE: Id = id("glisse-assembleur");
const JONCTIONS: Id = id("jonctions-assembleur");
const CURSEURS: Id = id("curseurs-assembleur");
const RETIRER: Id = id("retirer-assembleur");
const RETOURNER: Id = id("retourner-assembleur");
/// La distance sous laquelle deux slots coïncident, donc sont occupés : 0,01
/// unité (1 mm à 100 mm l'unité, 0,08 mm au tenon Lego de 8 mm ; rBang prenait
/// 0,12, trop large à l'échelle d'un véhicule).
pub(super) const COINCIDENCE: f64 = 0.01;

/// La vitesse la plus grande d'un moteur, en tours par minute (4.30).
const VITESSE_MOTEUR: f64 = 120.0;

/// Un moteur (4.30) : le réglage `k` de la liaison `e` (rang d'arête du graphe)
/// tourne de `tr_min` tours par minute ; `dernier` : l'instant de l'image
/// précédente.
pub(super) struct Moteur {
    e: usize,
    k: usize,
    tr_min: f64,
    dernier: Option<std::time::Instant>,
}
/// La transparence de la copie en cours de pose, et de la brique sélectionnée.
const FANTOME_POSE: f32 = 0.5;
const SELECTIONNEE: f32 = 0.6;
/// La transparence qui fait dessiner un glyphe au travers des briques (rendu).
const AU_TRAVERS: f32 = 2.0;
/// Les crans par défaut à l'assemblage : 16 par tour (rBang), 20 sur la course
/// d'une glissière. En simulation (le graphe d'un assemblage verrouillé), un degré
/// de liberté sans pas se règle en continu (3.70).
const CRANS_TOUR: f64 = 16.0;
const CRANS_COURSE: f64 = 20.0;

type Pose = ([f64; 3], Quat);

/// Une brique d'un verse telle que les cellules la montrent : sa définition, sa
/// pose (où le maillage recentré est placé) et son maillage.
pub(super) struct Piece<'a> {
    /// Le rang de l'instance dans la construction ; rien pour la brique seule.
    pub inst: Option<usize>,
    pub brique: &'a Brique,
    pub pose: Pose,
    pub m: Arc<Maillage>,
}

impl Piece<'_> {
    /// Les slots, répétitions comprises : (id, type, repère local dans le maillage
    /// recentré).
    fn slots_locaux(&self) -> Vec<(String, String, Pose)> {
        let d = self.m.decalage;
        let mut r = Vec::new();
        for s in &self.brique.slots {
            for (id, p) in s.etendre() {
                r.push((id, s.type_id.clone(), (std::array::from_fn(|i| p[i] - d[i] as f64), s.quaternion)));
            }
        }
        r
    }

    /// Les slots dans le monde : (id, type, repère).
    pub(super) fn slots(&self) -> Vec<(String, String, Pose)> {
        self.slots_locaux().into_iter().map(|(id, t, l)| (id, t, composer(self.pose, l))).collect()
    }
}

/// Ce que tient un doigt posé sur une brique.
pub(super) struct Prise {
    de: CelluleId,
    verse: usize,
    /// Le rang d'instance de la brique saisie (rien pour la brique seule).
    inst: Option<usize>,
    /// Ce que le dépôt copie : chaque brique, son maillage et sa pose dans le
    /// repère du bloc. La brique saisie seule (à l'identité), ou tout
    /// l'assemblage d'une cellule verrouillée (`tout`, à leurs poses).
    bloc: Vec<(Brique, Arc<Maillage>, Pose)>,
    tout: bool,
    slot: String,
    type_id: String,
    /// Le slot capturé dans le repère du bloc, et dans le monde.
    local: Pose,
    monde: Pose,
}

impl Prise {
    /// Le nom de ce qui est déposé.
    fn nom(&self) -> String {
        match (&self.bloc[..], self.tout) {
            ([(b, _, _)], false) => b.nom.clone(),
            (bloc, _) => format!("L'assemblage de {}", briques(bloc.len(), false)),
        }
    }
}

/// Où la brique irait si le doigt se levait ici.
#[derive(Clone)]
pub(super) struct Cible {
    cellule: CelluleId,
    verse: usize,
    pose: Pose,
    /// Le slot ciblé (rien dans un verse vide : la copie va à l'origine).
    slot: Option<(String, Pose)>,
    /// Retournée parce que l'autre sens chevauchait davantage.
    retournee: bool,
}

pub(super) struct Glisse {
    prise: Prise,
    cible: Option<Cible>,
}

/// La brique sélectionnée d'une cellule, et sa jonction choisie.
#[derive(Clone, PartialEq)]
pub(super) struct Selection {
    inst: Option<usize>,
    jonction: Option<Jonction>,
}

/// Une jonction : un slot de la brique sélectionnée, la brique (son rang
/// d'instance) et le slot qu'il rejoint.
#[derive(Clone, PartialEq)]
struct Jonction {
    slot: String,
    autre: usize,
    slot_autre: String,
}

/// Une jonction telle que la vue la montre : ses repères (celui de la brique
/// sélectionnée, celui de l'autre : le pivot) et les degrés de liberté
/// d'assemblage de sa liaison.
struct JonctionVue {
    j: Jonction,
    mien: Pose,
    pivot: Pose,
    liaison: String,
    ddl: Vec<Ddl>,
    /// Le sens de la paire, du slot de la brique vers le pivot (7.20 : les axes
    /// d'un cardan).
    sens: f64,
}

/// Une liaison du graphe vue depuis la classe choisie.
struct LiaisonClasse {
    mien: Pose,
    pivot: Pose,
    regl: Vec<Reglage>,
    /// Les rangs d'instance des briques entraînées, ou pourquoi rien ne bouge.
    mobiles: Result<Vec<usize>, String>,
    /// Prise dans une boucle (4.00) : les autres liaisons suivent.
    boucle: bool,
    /// Le signe des valeurs montrées (4.00.1) : celui de la paire de la liaison,
    /// pour que les bornes se lisent dans son sens (+1 pour deux types identiques).
    signe: f64,
}

impl LiaisonClasse {
    /// La valeur montrée du réglage `r`, dans le sens de la paire.
    fn montree(&self, r: &Reglage) -> f64 {
        self.signe * valeur(self.mien, self.pivot, r)
    }
}

/// Un degré de liberté réglable : rotation ou translation le long d'un axe (une
/// liaison cylindrique en donne deux).
#[derive(Clone, Copy, PartialEq)]
enum Jeu {
    Rotation,
    Translation,
}

/// Un curseur d'une jonction : le jeu, l'axe dans le repère du pivot, les bornes,
/// le cran (degrés pour une rotation).
struct Reglage {
    jeu: Jeu,
    axe: [f64; 3],
    lo: f64,
    hi: f64,
    cran: f64,
    /// L'une des trois rotations d'une rotule (4.50) : pour le solveur, sans
    /// réglette ; elle suit les autres liaisons.
    rotule: bool,
    /// L'un des deux pivots d'un cardan (7.20).
    cardan: Option<Cardan>,
}

/// Un pivot de cardan (7.20) : les deux axes du croisillon dans le repère du
/// pivot, au repos (a, porté par le pivot ; b, porté par la pièce mobile), et
/// son rang : 1 autour de a, 2 autour de b, qui suit la pièce mobile (l'axe du
/// réglage est alors b dans la pose actuelle). La pose relative q = Ra(α)·Rb(β).
#[derive(Clone, Copy)]
struct Cardan {
    rang: u8,
    a: [f64; 3],
    b: [f64; 3],
}

/// Les réglages des degrés de liberté `ddl` d'une jonction, entre le slot `mien`
/// et le slot `pivot` ; `s` : le sens de la paire (voir `sens`, du slot mesuré
/// vers le pivot), qui dit quelle pièce porte quel axe d'un cardan.
fn reglages(ddl: &[Ddl], continu: bool, mien: Pose, pivot: Pose, s: f64) -> Vec<Reglage> {
    let mut r = Vec::new();
    for d in ddl {
        // Un cardan (7.20) : deux pivots, autour de l'axe a du pivot puis de
        // l'axe b de la pièce mobile ; l'arbre (son axe) ne tourne pas
        if d.genre == "cardan" {
            if !r.iter().any(|x: &Reglage| x.cardan.is_some()) {
                let (a, b) = slots::axes_cardan(d.axe.map(|x| x as f64));
                // Le pivot porte a s'il est le second type de la paire
                let (a, b) = if s < 0.0 { (b, a) } else { (a, b) };
                let q = unite(slots::produit(inverse(pivot.1), mien.1));
                let (lo, hi) = d.min.zip(d.max).map(|(a, b)| (a as f64, b as f64)).filter(|(a, b)| a < b).unwrap_or((-180.0, 180.0));
                let cran = d.pas.map(|p| p as f64).filter(|p| *p > 0.0).unwrap_or(if continu { 0.0 } else { 360.0 / CRANS_TOUR });
                for (rang, axe) in [(1u8, a), (2u8, norme(slots::tourner(q, b)))] {
                    r.push(Reglage { jeu: Jeu::Rotation, axe, lo, hi, cran, rotule: false, cardan: Some(Cardan { rang, a, b }) });
                }
            }
            continue;
        }
        // Une rotule (4.50), en continu seulement (graphe et boucles) : trois
        // rotations autour des axes du slot, en son centre
        if d.genre == "ball" {
            if continu && !r.iter().any(|x: &Reglage| x.rotule) {
                for axe in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                    r.push(Reglage { jeu: Jeu::Rotation, axe, lo: -180.0, hi: 180.0, cran: 0.0, rotule: true, cardan: None });
                }
            }
            continue;
        }
        let axe = norme(d.axe.map(|x| x as f64));
        let jeux: &[Jeu] = match d.genre.as_str() {
            "rotation" => &[Jeu::Rotation],
            "translation" => &[Jeu::Translation],
            "cylindrical" => &[Jeu::Rotation, Jeu::Translation],
            _ => &[],
        };
        for &jeu in jeux {
            // rBang déclare souvent l'axe et son opposé (pour retourner la brique) :
            // un même réglage
            if r.iter().any(|x: &Reglage| !x.rotule && x.jeu == jeu && (x.axe[0] * axe[0] + x.axe[1] * axe[1] + x.axe[2] * axe[2]).abs() > 0.999) {
                continue;
            }
            let bornes = d.min.zip(d.max).map(|(a, b)| (a as f64, b as f64)).filter(|(a, b)| a < b);
            let (lo, hi) = bornes.unwrap_or(if jeu == Jeu::Rotation { (-180.0, 180.0) } else { (-1.0, 1.0) });
            let defaut = if continu { 0.0 } else if jeu == Jeu::Rotation { 360.0 / CRANS_TOUR } else { (hi - lo) / CRANS_COURSE };
            let cran = d.pas.map(|p| p as f64).filter(|p| *p > 0.0).unwrap_or(defaut);
            r.push(Reglage { jeu, axe, lo, hi, cran, rotule: false, cardan: None });
        }
    }
    r
}

/// Les graduations du cadran d'une rotation : une par cran, celle du zéro seule
/// pour un réglage continu.
fn graduations(r: &Reglage) -> u32 {
    if r.cran > 0.0 { (360.0 / r.cran).round().clamp(1.0, 360.0) as u32 } else { 1 }
}

/// Le sens de mesure de la liaison `l` entre un slot de type `ta` (mesuré) et un
/// slot de type `tb` (le pivot), 4.00.1 : +1 si sa paire s'écrit (ta, tb), −1 si
/// elle ne s'écrit que (tb, ta) ; 0 pour deux types identiques, dont la course
/// compte alors dans les deux sens. La glissière (tige, fourreau) : la tige
/// enfoncée, mesurée depuis le fourreau, est négative.
pub(super) fn sens(l: &Liaison, ta: &str, tb: &str) -> f64 {
    if ta == tb {
        0.0
    } else if l.paires.iter().any(|(x, y)| x == ta && y == tb) {
        1.0
    } else if l.paires.iter().any(|(x, y)| x == tb && y == ta) {
        -1.0
    } else {
        0.0
    }
}

/// Les bornes d'un degré de liberté de translation (-1..1 sans bornes, comme son
/// curseur).
pub(super) fn bornes(d: &Ddl) -> (f64, f64) {
    d.min.zip(d.max).map(|(a, b)| (a as f64, b as f64)).filter(|(a, b)| a < b).unwrap_or((-1.0, 1.0))
}

/// L'avance `k` (du slot mesuré depuis le pivot, le long de l'axe) ramenée dans
/// les bornes `lo..hi` lues dans le sens `s` (dans les deux sens pour 0).
pub(super) fn dans_course(k: f64, s: f64, lo: f64, hi: f64) -> f64 {
    if s == 0.0 {
        let c = lo.abs().max(hi.abs());
        k.clamp(-c, c)
    } else {
        s * (s * k).clamp(lo, hi)
    }
}

/// Deux slots (repères `a` et `b`, de types `ta` et `tb`) sont joints par la
/// liaison `l` s'ils coïncident ; par une liaison qui glisse, aussi s'ils sont sur
/// un même axe de translation (axes parallèles, l'un sur l'axe de l'autre) et
/// écartés le long de cet axe dans sa course (3.80.1 : une glissière ouverte reste
/// une liaison ; 4.00.1 : la course lue dans le sens de la paire).
pub(super) fn jointes(l: &Liaison, ta: &str, a: Pose, tb: &str, b: Pose) -> bool {
    let d: [f64; 3] = std::array::from_fn(|i| a.0[i] - b.0[i]);
    let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if dd < COINCIDENCE * COINCIDENCE {
        return true;
    }
    l.ddl.iter().filter(|x| x.genre == "translation" || x.genre == "cylindrical").any(|x| {
        let u = norme(x.axe.map(|c| c as f64));
        let (ua, ub) = (slots::tourner(a.1, u), slots::tourner(b.1, u));
        if (ua[0] * ub[0] + ua[1] * ub[1] + ua[2] * ub[2]).abs() < 0.999 {
            return false;
        }
        let k = d[0] * ub[0] + d[1] * ub[1] + d[2] * ub[2];
        let (lo, hi) = bornes(x);
        (dd - k * k).max(0.0).sqrt() < COINCIDENCE && (k - dans_course(k, sens(l, ta, tb), lo, hi)).abs() <= COINCIDENCE
    })
}

/// La course d'un degré de liberté de translation : la plus grande de ses bornes
/// (1 sans bornes, comme son curseur).
fn course(d: &Ddl) -> f64 {
    match (d.min, d.max) {
        (Some(lo), Some(hi)) if lo < hi => (lo as f64).abs().max((hi as f64).abs()),
        _ => 1.0,
    }
}

fn norme(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-12 {
        [0.0, 0.0, 1.0]
    } else {
        v.map(|x| x / l)
    }
}

fn unite(q: Quat) -> Quat {
    let n = q.iter().map(|x| x * x).sum::<f64>().sqrt();
    if n < 1e-12 {
        slots::DROIT
    } else {
        q.map(|c| c / n)
    }
}

fn inverse(q: Quat) -> Quat {
    let q = unite(q);
    [-q[0], -q[1], -q[2], q[3]]
}

/// La rotation de `degres` autour de l'axe unitaire `a`.
fn autour(a: [f64; 3], degres: f64) -> Quat {
    let h = degres.to_radians() / 2.0;
    [a[0] * h.sin(), a[1] * h.sin(), a[2] * h.sin(), h.cos()]
}

/// `b`, donné dans le repère `a`, ramené dans celui où `a` est donné.
fn composer(a: Pose, b: Pose) -> Pose {
    let t = slots::tourner(a.1, b.0);
    (std::array::from_fn(|i| a.0[i] + t[i]), unite(slots::produit(unite(a.1), unite(b.1))))
}

/// La pose d'une brique dont le slot de repère local `l` vient sur le repère `c`.
fn accrocher(c: Pose, l: Pose) -> Pose {
    let q = unite(slots::produit(unite(c.1), inverse(l.1)));
    let t = slots::tourner(q, l.0);
    (std::array::from_fn(|i| c.0[i] - t[i]), q)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

fn en_f32<const N: usize>(v: [f64; N]) -> [f32; N] {
    v.map(|x| x as f32)
}

/// La valeur d'un jeu à une jonction : l'angle (degrés, de -180 à 180) du repère
/// `mien` autour de l'axe dans le repère `pivot`, ou son avance le long de l'axe.
fn valeur(mien: Pose, pivot: Pose, r: &Reglage) -> f64 {
    // Un cardan (7.20) : q = Ra(α)·Rb(β) ; q·b = b cos α + k sin α, et
    // q⁻¹·a = a cos β + k sin β, k = a × b (l'arbre)
    if let Some(c) = r.cardan {
        let q = unite(slots::produit(inverse(pivot.1), mien.1));
        let k = [c.a[1] * c.b[2] - c.a[2] * c.b[1], c.a[2] * c.b[0] - c.a[0] * c.b[2], c.a[0] * c.b[1] - c.a[1] * c.b[0]];
        let (v, base) = if c.rang == 1 { (slots::tourner(q, c.b), c.b) } else { (slots::tourner(inverse(q), c.a), c.a) };
        let p = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
        return p(v, k).atan2(p(v, base)).to_degrees();
    }
    match r.jeu {
        Jeu::Rotation => {
            let mut q = unite(slots::produit(inverse(pivot.1), mien.1));
            // 4.30 : un slot retourné (son axe opposé à celui du pivot) est d'abord
            // remis à l'endroit par un demi-tour autour d'une perpendiculaire à
            // l'axe ; sinon la rotation relative est un demi-tour couché, sans part
            // autour de l'axe, et l'angle restait à 0
            let za = slots::tourner(q, r.axe);
            if za[0] * r.axe[0] + za[1] * r.axe[1] + za[2] * r.axe[2] < 0.0 {
                let a = if r.axe[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                let p = norme([r.axe[1] * a[2] - r.axe[2] * a[1], r.axe[2] * a[0] - r.axe[0] * a[2], r.axe[0] * a[1] - r.axe[1] * a[0]]);
                q = unite(slots::produit(q, autour(p, 180.0)));
            }
            let v = q[0] * r.axe[0] + q[1] * r.axe[1] + q[2] * r.axe[2];
            let mut a = 2.0 * v.atan2(q[3]).to_degrees();
            while a > 180.0 {
                a -= 360.0;
            }
            while a <= -180.0 {
                a += 360.0;
            }
            a
        }
        Jeu::Translation => {
            let a = slots::tourner(pivot.1, r.axe);
            (0..3).map(|i| (mien.0[i] - pivot.0[i]) * a[i]).sum()
        }
    }
}

/// La pose `pose` d'une brique, tournée de `delta` degrés autour de l'axe du
/// pivot, ou glissée de `delta` le long de cet axe.
fn jouer(pose: Pose, pivot: Pose, r: &Reglage, delta: f64) -> Pose {
    let a = norme(slots::tourner(pivot.1, r.axe));
    match r.jeu {
        Jeu::Rotation => {
            let q = autour(a, delta);
            let t = slots::tourner(q, std::array::from_fn(|i| pose.0[i] - pivot.0[i]));
            (std::array::from_fn(|i| pivot.0[i] + t[i]), unite(slots::produit(q, pose.1)))
        }
        Jeu::Translation => (std::array::from_fn(|i| pose.0[i] + a[i] * delta), pose.1),
    }
}

/// Vrai si deux degrés de liberté d'assemblage ont des axes opposés : la liaison
/// permet deux sens.
fn deux_sens(ddl: &[Ddl]) -> bool {
    let axes: Vec<[f64; 3]> = ddl.iter().map(|d| norme(d.axe.map(|x| x as f64))).collect();
    axes.iter().enumerate().any(|(i, a)| axes[i + 1..].iter().any(|b| a[0] * b[0] + a[1] * b[1] + a[2] * b[2] < -0.999))
}

/// La pose `pose` retournée : un demi-tour autour de l'axe X du repère `pivot`,
/// par son origine.
fn retourner(pose: Pose, pivot: Pose) -> Pose {
    let q = autour(norme(slots::tourner(pivot.1, [1.0, 0.0, 0.0])), 180.0);
    let t = slots::tourner(q, std::array::from_fn(|i| pose.0[i] - pivot.0[i]));
    (std::array::from_fn(|i| pivot.0[i] + t[i]), unite(slots::produit(q, pose.1)))
}

/// Les distances le long du rayon (o, d), dans le repère du maillage, où il
/// traverse un triangle de `m`.
fn traversees(m: &Maillage, o: [f64; 3], d: [f64; 3], mut f: impl FnMut(f64)) {
    for tri in m.sommets.chunks_exact(33) {
        let p = |j: usize| -> [f64; 3] { std::array::from_fn(|k| tri[j * 11 + k] as f64) };
        let (a, b, c) = (p(0), p(1), p(2));
        let e1: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let e2: [f64; 3] = std::array::from_fn(|k| c[k] - a[k]);
        let pv = [d[1] * e2[2] - d[2] * e2[1], d[2] * e2[0] - d[0] * e2[2], d[0] * e2[1] - d[1] * e2[0]];
        let det = e1[0] * pv[0] + e1[1] * pv[1] + e1[2] * pv[2];
        if det.abs() < 1e-12 {
            continue;
        }
        let tv: [f64; 3] = std::array::from_fn(|k| o[k] - a[k]);
        let u = (tv[0] * pv[0] + tv[1] * pv[1] + tv[2] * pv[2]) / det;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let qv = [tv[1] * e1[2] - tv[2] * e1[1], tv[2] * e1[0] - tv[0] * e1[2], tv[0] * e1[1] - tv[1] * e1[0]];
        let v = (d[0] * qv[0] + d[1] * qv[1] + d[2] * qv[2]) / det;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let t = (e2[0] * qv[0] + e2[1] * qv[1] + e2[2] * qv[2]) / det;
        if t > 1e-6 {
            f(t);
        }
    }
}

/// Vrai si le point `p` (monde) est à l'intérieur de la brique `pc` : dans sa
/// boîte, en retrait d'une marge (un point posé sur sa surface n'y est pas), et
/// d'un nombre impair de traversées par un rayon oblique.
fn dedans(pc: &Piece, p: [f64; 3]) -> bool {
    const MARGE: f64 = 0.02;
    let l = slots::tourner(inverse(pc.pose.1), std::array::from_fn(|k| p[k] - pc.pose.0[k]));
    if (0..3).any(|k| l[k] < pc.m.min[k] as f64 + MARGE || l[k] > pc.m.max[k] as f64 - MARGE) {
        return false;
    }
    let mut n = 0;
    traversees(&pc.m, l, norme([0.5774, 0.5887, 0.5658]), |_| n += 1);
    n % 2 == 1
}

/// Le rayon du doigt (x, y) dans la vue de la caméra `c` (rectangle `r`).
pub(super) fn rayon(c: &Camera, r: Rect, x: f32, y: f32) -> ([f64; 3], [f64; 3]) {
    let (_, _, oeil) = vue(c, r);
    let o: [f64; 3] = oeil.map(|v| v as f64);
    let cible: [f64; 3] = c.target.map(|v| v as f64);
    let croix = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let f = norme(std::array::from_fn(|i| cible[i] - o[i]));
    // Le haut de la caméra, libre en trackball (7.10)
    let haut: [f64; 3] = c.axes().1.map(|v| v as f64);
    let s = norme(croix(f, haut));
    let u = croix(s, f);
    let t = (FOV.to_radians() as f64 / 2.0).tan();
    let aspect = (r.w / r.h.max(1.0)) as f64;
    let nx = ((x - r.x) / r.w.max(1.0) * 2.0 - 1.0) as f64;
    let ny = (1.0 - (y - r.y) / r.h.max(1.0) * 2.0) as f64;
    (o, norme(std::array::from_fn(|i| f[i] + s[i] * nx * t * aspect + u[i] * ny * t)))
}

/// La brique que le rayon touche en premier (hors `sauf`), et le point touché.
fn toucher(pieces: &[Piece], sauf: Option<usize>, o: [f64; 3], d: [f64; 3]) -> Option<(usize, [f64; 3])> {
    let mut mieux: Option<(f64, usize)> = None;
    for (i, pc) in pieces.iter().enumerate() {
        if sauf.is_some() && pc.inst == sauf {
            continue;
        }
        // Le rayon dans le repère du maillage
        let qi = inverse(pc.pose.1);
        let lo = slots::tourner(qi, std::array::from_fn(|k| o[k] - pc.pose.0[k]));
        let ld = slots::tourner(qi, d);
        // D'abord la boîte
        let (mut t0, mut t1) = (0.0f64, f64::MAX);
        let mut dedans = true;
        for k in 0..3 {
            let (a, b) = (pc.m.min[k] as f64, pc.m.max[k] as f64);
            if ld[k].abs() < 1e-12 {
                if lo[k] < a || lo[k] > b {
                    dedans = false;
                }
                continue;
            }
            let (mut u, mut v) = ((a - lo[k]) / ld[k], (b - lo[k]) / ld[k]);
            if u > v {
                std::mem::swap(&mut u, &mut v);
            }
            t0 = t0.max(u);
            t1 = t1.min(v);
        }
        if !dedans || t0 > t1 || mieux.is_some_and(|m| m.0 < t0) {
            continue;
        }
        // Puis les triangles (Möller-Trumbore)
        for tri in pc.m.sommets.chunks_exact(33) {
            let p = |j: usize| -> [f64; 3] { std::array::from_fn(|k| tri[j * 11 + k] as f64) };
            let (a, b, c) = (p(0), p(1), p(2));
            let e1: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
            let e2: [f64; 3] = std::array::from_fn(|k| c[k] - a[k]);
            let pv = [ld[1] * e2[2] - ld[2] * e2[1], ld[2] * e2[0] - ld[0] * e2[2], ld[0] * e2[1] - ld[1] * e2[0]];
            let det = e1[0] * pv[0] + e1[1] * pv[1] + e1[2] * pv[2];
            if det.abs() < 1e-12 {
                continue;
            }
            let tv: [f64; 3] = std::array::from_fn(|k| lo[k] - a[k]);
            let u = (tv[0] * pv[0] + tv[1] * pv[1] + tv[2] * pv[2]) / det;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let qv = [tv[1] * e1[2] - tv[2] * e1[1], tv[2] * e1[0] - tv[0] * e1[2], tv[0] * e1[1] - tv[1] * e1[0]];
            let v = (ld[0] * qv[0] + ld[1] * qv[1] + ld[2] * qv[2]) / det;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = (e2[0] * qv[0] + e2[1] * qv[1] + e2[2] * qv[2]) / det;
            if t > 1e-6 && mieux.is_none_or(|m| t < m.0) {
                mieux = Some((t, i));
            }
        }
    }
    mieux.map(|(t, i)| (i, std::array::from_fn(|k| o[k] + d[k] * t)))
}

impl App {
    /// Les briques que montre le verse `v` (rien tant que leur maillage manque, ni
    /// pour une brique dont la copie de travail est modifiée).
    pub(super) fn pieces<'a>(&'a self, v: &'a Verse) -> Vec<Piece<'a>> {
        let maillage = |b: &Brique| self.rendus.get(&cle(b)).and_then(|r| r.maillage.clone());
        if v.edition.as_ref().is_some_and(|e| e.revision > 0) {
            return Vec::new();
        }
        let k = &v.assemblage;
        k.instances
            .iter()
            .enumerate()
            .filter_map(|(i, x)| {
                let b = k.briques.iter().find(|b| b.id == x.brique)?;
                Some(Piece { inst: Some(i), brique: b, pose: (x.position.map(|c| c as f64), unite(x.rotation.map(|c| c as f64))), m: maillage(b)? })
            })
            .collect()
    }

    /// La plus grande distance à laquelle deux slots peuvent être joints : la
    /// coïncidence, ou la course d'une liaison qui glisse.
    pub(super) fn portee(&self) -> f64 {
        let glisse = self.meca_vue().into_iter().flat_map(|m| m.liaisons.iter()).flat_map(|l| l.ddl.iter()).filter(|d| d.genre == "translation" || d.genre == "cylindrical").map(course);
        glisse.fold(0.0, f64::max) + COINCIDENCE
    }

    /// La liaison de la méca qui relie ces deux types de slots (la première, comme
    /// rBang).
    pub(super) fn liaison_entre(&self, a: &str, b: &str) -> Option<&Liaison> {
        self.meca_vue()?.liaisons.iter().find(|l| l.paires.iter().any(|(x, y)| (x == a && y == b) || (x == b && y == a)))
    }

    /// Les jonctions de la brique `i` : ses slots qui coïncident avec un slot d'une
    /// autre brique, par une liaison.
    fn jonctions(&self, pieces: &[Piece], i: usize) -> Vec<JonctionVue> {
        let mut r = Vec::new();
        let portee = self.portee();
        let autres: Vec<(usize, String, String, Pose)> = pieces.iter().filter(|p| p.inst != pieces[i].inst).filter_map(|p| Some((p.inst?, p))).flat_map(|(k, p)| p.slots().into_iter().map(move |(id, t, s)| (k, id, t, s))).collect();
        for (id, t, s) in pieces[i].slots() {
            for (k, id2, t2, s2) in &autres {
                if distance(s.0, s2.0) >= portee {
                    continue;
                }
                if let Some(l) = self.liaison_entre(&t, t2).filter(|l| jointes(l, &t, s, t2, *s2)) {
                    r.push(JonctionVue { j: Jonction { slot: id.clone(), autre: *k, slot_autre: id2.clone() }, mien: s, pivot: *s2, liaison: l.nom.clone(), ddl: l.ddl_assemblage.clone(), sens: sens(l, &t, t2) });
                }
            }
        }
        r
    }

    /// La jonction choisie de la sélection `sel`, d'après ses ids (elle reste
    /// réglable même si une glissière a écarté ses slots).
    fn jonction_vue(&self, pieces: &[Piece], i: usize, j: &Jonction) -> Option<JonctionVue> {
        let mien = pieces[i].slots().into_iter().find(|s| s.0 == j.slot)?;
        let autre = pieces.iter().find(|p| p.inst == Some(j.autre))?;
        let pivot = autre.slots().into_iter().find(|s| s.0 == j.slot_autre)?;
        let l = self.liaison_entre(&mien.1, &pivot.1)?;
        Some(JonctionVue { j: j.clone(), mien: mien.2, pivot: pivot.2, liaison: l.nom.clone(), ddl: l.ddl_assemblage.clone(), sens: sens(l, &mien.1, &pivot.1) })
    }

    /// Les doigts dans les cellules Assembleur (`placees` : leur id et leur
    /// rectangle) : saisir une brique, suivre le glisser, poser au lever. À appeler
    /// avant que le geste de l'espace ne tourne les vues.
    pub(super) fn gestes_assembleur(&mut self, cx: &mut Cx, placees: &[(CelluleId, Rect)], neufs: &[(i32, f32, f32)]) {
        // Les réglages d'un curseur s'écrivent quand plus aucun doigt n'est posé
        if cx.ui.doigts() == 0 {
            if let Some(vi) = self.brouillon_a_ecrire.take() {
                if let Err(e) = self.ecrire_brouillon(vi) {
                    self.avis_assemblage = Some(e);
                }
            }
        }
        if self.glisse.is_none() && cx.ui.doigts() == 1 {
            for &(doigt, x, y) in neufs {
                let Some(&(f, r)) = placees.iter().find(|(f, r)| r.contains(x, y) && self.mode(*f) == MODE_ASSEMBLEUR) else { continue };
                if let Some(prise) = self.saisir(f, r, x, y) {
                    cx.ui.capturer(doigt, GLISSE);
                    self.active = f;
                    self.glisse = Some(Glisse { prise, cible: None });
                }
            }
        }
        let Some(mut g) = self.glisse.take() else { return };
        if let Some((x, y, glisse)) = cx.ui.lache(GLISSE) {
            if !glisse {
                // Un toucher bref : sélectionner la brique (ou ne plus la sélectionner) ;
                // dans une cellule verrouillée, sa classe d'équivalence
                let f = g.prise.de;
                if g.prise.tout {
                    let (vi, k) = (g.prise.verse, g.prise.inst.unwrap_or(0));
                    let classe = self.verses.get(vi).and_then(|v| v.graphe.as_ref()).and_then(|gr| gr.classes.iter().position(|c| c.contains(&k)));
                    if let Some(c) = classe {
                        if self.classe_choisie.get(&vi) == Some(&c) {
                            self.classe_choisie.remove(&vi);
                        } else {
                            self.classe_choisie.insert(vi, c);
                        }
                        self.liaison_choisie.remove(&vi);
                    }
                    return;
                }
                if self.selection.get(&f).is_some_and(|s| s.inst == g.prise.inst) {
                    self.selection.remove(&f);
                } else {
                    self.selection.insert(f, Selection { inst: g.prise.inst, jonction: None });
                }
                return;
            }
            // Dans sa propre cellule verrouillée : fermer une boucle
            if g.prise.tout {
                if let Some(&(f, r)) = placees.iter().find(|(f, r)| *f == g.prise.de && r.contains(x, y)) {
                    self.avis_assemblage = Some(self.lacher_fermeture(&g.prise, f, r, x, y));
                    return;
                }
            }
            self.avis_assemblage = Some(match self.cibler(&g.prise, placees, x, y) {
                Some(c) => self.poser(&g.prise, &c).unwrap_or_else(|e| e),
                None => "Rien n'est posé : lâcher la brique sur une autre brique, près d'un slot compatible et libre.".into(),
            });
            return;
        }
        if let Some(d) = cx.ui.suivi(GLISSE) {
            g.cible = if d.moved { self.cibler(&g.prise, placees, d.x, d.y) } else { None };
            self.glisse = Some(g);
        }
    }

    /// La brique sous le doigt (x, y) dans la cellule `f`, et son slot le plus
    /// proche du point touché (le slot capturé).
    fn saisir(&self, f: CelluleId, r: Rect, x: f32, y: f32) -> Option<Prise> {
        let cel = self.cellules.get(&f)?;
        let v = self.verses.get(cel.verse)?;
        let pieces = self.pieces(v);
        let (o, d) = rayon(&cel.cam, r, x, y);
        let (i, point) = toucher(&pieces, None, o, d)?;
        let pc = &pieces[i];
        let locaux = pc.slots_locaux();
        let s = locaux.iter().min_by(|a, b| distance(composer(pc.pose, a.2).0, point).total_cmp(&distance(composer(pc.pose, b.2).0, point)));
        // Une brique sans slot se sélectionne quand même
        let (slot, type_id, local) = s.map_or((String::new(), String::new(), ([0.0; 3], slots::DROIT)), |s| (s.0.clone(), s.1.clone(), s.2));
        let monde = composer(pc.pose, local);
        // Une cellule verrouillée : tout son assemblage, dans le repère du verse
        if self.verrouillee(f) {
            let bloc = pieces.iter().map(|p| (p.brique.clone(), p.m.clone(), p.pose)).collect();
            return Some(Prise { de: f, verse: cel.verse, inst: pc.inst, bloc, tout: true, slot, type_id, local: monde, monde });
        }
        Some(Prise { de: f, verse: cel.verse, inst: pc.inst, bloc: vec![(pc.brique.clone(), pc.m.clone(), ([0.0; 3], slots::DROIT))], tout: false, slot, type_id, local, monde })
    }

    /// Où irait le bloc saisi si le doigt se levait en (x, y) : dans une autre
    /// cellule Assembleur non verrouillée (dans n'importe quelle cellule pour un
    /// assemblage verrouillé), ou dans celle de départ pour un déplacement. La pose
    /// de la cible est celle du repère du bloc.
    fn cibler(&self, prise: &Prise, placees: &[(CelluleId, Rect)], x: f32, y: f32) -> Option<Cible> {
        let &(f, r) = placees.iter().find(|(_, r)| r.contains(x, y))?;
        if self.verrouillee(f) || !(prise.tout || self.mode(f) == MODE_ASSEMBLEUR) {
            return None;
        }
        let cel = self.cellules.get(&f)?;
        let v = self.verses.get(cel.verse)?;
        if v.edition.as_ref().is_some_and(|e| e.revision > 0) {
            return None;
        }
        // Dans son propre verse, la brique se déplace : elle n'est pas une cible ;
        // un assemblage ne se copie pas en lui-même
        let meme = cel.verse == prise.verse;
        if meme && (prise.inst.is_none() || prise.tout) {
            return None;
        }
        let sauf = if meme { prise.inst } else { None };
        // Un verse vide reçoit la copie à l'origine
        if v.est_vide() {
            return Some(Cible { cellule: f, verse: cel.verse, pose: ([0.0; 3], slots::DROIT), slot: None, retournee: false });
        }
        if prise.slot.is_empty() || !self.en_3d(f) {
            return None;
        }
        let pieces = self.pieces(v);
        // Les slots des autres briques, pour savoir lesquels sont occupés
        let tous: Vec<(usize, String, String, Pose)> = pieces.iter().enumerate().filter(|(_, p)| sauf.is_none() || p.inst != sauf).flat_map(|(i, p)| p.slots().into_iter().map(move |(id, t, s)| (i, id, t, s))).collect();
        let libre = |i: usize, p: [f64; 3]| !tous.iter().any(|(j, _, _, s)| *j != i && distance(s.0, p) < COINCIDENCE);
        let (o, d) = rayon(&cel.cam, r, x, y);
        let (i, point) = toucher(&pieces, sauf, o, d)?;
        let (_, id, t, s) = tous.iter().filter(|(j, _, t, s)| *j == i && self.liaison_entre(&prise.type_id, t).is_some() && libre(i, s.0)).min_by(|a, b| distance(a.3 .0, point).total_cmp(&distance(b.3 .0, point)))?;
        let droit = accrocher(*s, prise.local);
        // Une liaison à deux sens : celui qui chevauche le moins
        let mut pose = droit;
        let mut retournee = false;
        if self.liaison_entre(&prise.type_id, t).is_some_and(|l| deux_sens(&l.ddl_assemblage)) {
            let envers = retourner(droit, *s);
            let cible: Vec<&Piece> = pieces.iter().filter(|p| sauf.is_none() || p.inst != sauf).collect();
            let (a, b) = (self.chevauchements(prise, droit, &cible), self.chevauchements(prise, envers, &cible));
            if b.0 < a.0 || (b.0 == a.0 && b.1 > a.1) {
                (pose, retournee) = (envers, true);
            }
        }
        Some(Cible { cellule: f, verse: cel.verse, pose, slot: Some((id.clone(), *s)), retournee })
    }

    /// Ce que le bloc saisi, posé à `pose` (repère du bloc), chevauche des briques
    /// `cible` : (chevauchements, connexions). Un chevauchement : deux slots qui
    /// coïncident sans liaison qui les relie, ou un slot (non emboîté) ou le centre
    /// d'une brique à l'intérieur d'une brique de l'autre côté. Une connexion : deux
    /// slots qui coïncident par une liaison.
    fn chevauchements(&self, prise: &Prise, pose: Pose, cible: &[&Piece]) -> (usize, usize) {
        let bloc: Vec<Piece> = prise.bloc.iter().map(|(b, m, p)| Piece { inst: None, brique: b, pose: composer(pose, *p), m: m.clone() }).collect();
        let les_slots = |ps: &[&Piece]| -> Vec<(usize, String, Pose)> { ps.iter().enumerate().flat_map(|(i, p)| p.slots().into_iter().map(move |(_, t, s)| (i, t, s))).collect() };
        let refs: Vec<&Piece> = bloc.iter().collect();
        let (a, b) = (les_slots(&refs), les_slots(cible));
        let (mut chevauche, mut connexions) = (0, 0);
        let mut emboite_a = vec![false; a.len()];
        let mut emboite_b = vec![false; b.len()];
        for (ia, (_, ta, sa)) in a.iter().enumerate() {
            for (ib, (_, tb, sb)) in b.iter().enumerate() {
                if distance(sa.0, sb.0) >= COINCIDENCE {
                    continue;
                }
                if self.liaison_entre(ta, tb).is_some() {
                    connexions += 1;
                    emboite_a[ia] = true;
                    emboite_b[ib] = true;
                } else {
                    chevauche += 1;
                }
            }
        }
        // Les points d'un côté dans les briques de l'autre
        let centre = |p: &Piece| composer(p.pose, (std::array::from_fn(|k| ((p.m.min[k] + p.m.max[k]) / 2.0) as f64), slots::DROIT)).0;
        let points = |ps: &[&Piece], s: &[(usize, String, Pose)], emboite: &[bool]| -> Vec<[f64; 3]> {
            ps.iter().map(|p| centre(*p)).chain(s.iter().zip(emboite).filter(|(_, e)| !**e).map(|((_, _, x), _)| x.0)).collect()
        };
        for p in points(&refs, &a, &emboite_a) {
            chevauche += cible.iter().filter(|c| dedans(c, p)).count();
        }
        for p in points(cible, &b, &emboite_b) {
            chevauche += refs.iter().filter(|c| dedans(c, p)).count();
        }
        (chevauche, connexions)
    }

    /// Avant de modifier l'assemblage du verse `vi` : une construction enregistrée
    /// passe en brouillon (copiée sous un nouvel id, Briques/brouillons) ; un
    /// assemblage libre ou un brouillon se modifient tels quels. Les cellules de ce
    /// verse gardent leur vue.
    pub(super) fn vers_brouillon(&mut self, vi: usize) -> Result<(), String> {
        let v = self.verses.get(vi).ok_or("verse introuvable")?;
        if v.edition.as_ref().is_some_and(|e| self.modifiee(e)) {
            return Err(format!("La brique du verse « {} » a une copie de travail modifiée : enregistre-la ou abandonne-la d'abord.", v.nom));
        }
        if v.a_charger.is_some() {
            return Err(format!("La construction du verse « {} » n'est pas encore chargée.", v.nom));
        }
        if v.libre() || v.brouillon {
            return Ok(());
        }
        let ms = maintenant_ms();
        let origine = Some(v.assemblage.id.clone()).filter(|id| self.catalogue.as_ref().is_some_and(|c| c.constructions.iter().any(|k| &k.id == id)));
        let mut k = (*v.assemblage).clone();
        k.id = format!("co-{}", base36(ms));
        if k.nom.is_empty() {
            k.nom = v.nom.clone();
        }
        let contenu = format!("construction {}", k.id);
        let v = &mut self.verses[vi];
        v.assemblage = Arc::new(k);
        v.brouillon = true;
        v.origine = origine;
        v.edition = None;
        for x in self.cellules.values_mut().filter(|x| x.verse == vi) {
            x.cadree = Some(contenu.clone());
        }
        Ok(())
    }

    /// La construction du brouillon du verse `vi`, à modifier.
    pub(super) fn brouillon_mut(&mut self, vi: usize) -> Result<&mut Construction, String> {
        self.vers_brouillon(vi)?;
        let k = Arc::make_mut(&mut self.verses[vi].assemblage);
        k.modifiee = stock::date_iso(maintenant_ms());
        Ok(k)
    }

    /// Écrit le brouillon du verse `vi` ; un assemblage libre s'écrit avec
    /// espace.txt.
    pub(super) fn ecrire_brouillon(&self, vi: usize) -> Result<(), String> {
        let v = self.verses.get(vi).ok_or("verse introuvable")?;
        if !v.brouillon {
            return Ok(());
        }
        let st = Stock::new(self.dossier.clone().ok_or("pas de dossier Briques")?);
        st.enregistrer_brouillon(&v.assemblage).map(|_| ())
    }

    /// Retourne la brique sélectionnée de la cellule `f` sur sa jonction choisie
    /// (sinon la première) dont la liaison permet deux sens.
    fn retourner_selection(&mut self, f: CelluleId) -> Result<String, String> {
        let sel = self.selection.get(&f).cloned().ok_or("aucune brique sélectionnée")?;
        let inst = sel.inst.ok_or("la brique seule d'un verse n'a pas de jonction")?;
        let vi = self.cellules.get(&f).map(|c| c.verse).ok_or("pas de cellule")?;
        let (pose, nom, liaison) = {
            let pieces = self.pieces(&self.verses[vi]);
            let i = pieces.iter().position(|p| p.inst == Some(inst)).ok_or("brique introuvable")?;
            let j = self.jonction_a_retourner(&pieces, i, sel.jonction.as_ref()).ok_or("aucune jonction de cette brique ne permet deux sens")?;
            (retourner(pieces[i].pose, j.pivot), pieces[i].brique.nom.clone(), j.liaison)
        };
        self.placer(vi, inst, pose)?;
        self.brouillon_a_ecrire = None;
        self.ecrire_brouillon(vi)?;
        Ok(format!("{nom} retournée sur sa jonction « {liaison} »."))
    }

    /// La jonction de la brique `i` à retourner : la choisie si sa liaison permet
    /// deux sens, sinon la première qui le permet.
    fn jonction_a_retourner(&self, pieces: &[Piece], i: usize, choisie: Option<&Jonction>) -> Option<JonctionVue> {
        let choisie = choisie.and_then(|j| self.jonction_vue(pieces, i, j)).filter(|j| deux_sens(&j.ddl));
        choisie.or_else(|| self.jonctions(pieces, i).into_iter().find(|j| deux_sens(&j.ddl)))
    }

    /// Pose le bloc saisi dans le verse de la cible : une copie dans un autre verse
    /// (un verse vide reçoit une brique du catalogue seule), un déplacement dans le
    /// sien.
    fn poser(&mut self, prise: &Prise, c: &Cible) -> Result<String, String> {
        let ou = c.slot.as_ref().map_or(String::new(), |s| format!(", slot {} sur slot {}{}", prise.slot, s.0, if c.retournee { ", retournée" } else { "" }));
        let pose = (en_f32(c.pose.0), en_f32(c.pose.1));
        // Un déplacement dans son propre verse
        if c.verse == prise.verse {
            let i = prise.inst.ok_or("la brique seule d'un verse ne se déplace pas")?;
            let k = self.brouillon_mut(c.verse)?;
            let x = k.instances.get_mut(i).ok_or("brique introuvable")?;
            (x.position, x.rotation) = pose;
            self.ecrire_brouillon(c.verse)?;
            // Ses jonctions ont changé
            let cellules: Vec<CelluleId> = self.cellules.iter().filter(|(_, x)| x.verse == c.verse).map(|(f, _)| *f).collect();
            for f in cellules {
                if let Some(s) = self.selection.get_mut(&f) {
                    s.jonction = None;
                }
            }
            return Ok(format!("{} déplacée{ou}.", prise.nom()));
        }
        let poses: Vec<Pose> = prise.bloc.iter().map(|(_, _, p)| composer(c.pose, *p)).collect();
        let avant = self.verses.get(c.verse).ok_or("verse introuvable")?.instances().len();
        let meca = self.meca_vue().cloned();
        let lib = self.bibliotheque();
        let mut graine = self.graine;
        let k = self.brouillon_mut(c.verse)?;
        let mut sources = k.briques.clone();
        for ((b, _, _), p) in prise.bloc.iter().zip(&poses) {
            let id = slots::id_libre("in-", |s| k.instances.iter().any(|i| i.id == s), &mut graine);
            k.instances.push(Instance { id, brique: b.id.clone(), position: en_f32(p.0), rotation: en_f32(p.1) });
            if !sources.iter().any(|x| x.id == b.id) {
                sources.push(b.clone());
            }
        }
        stock::completer(k, &sources, meca.as_ref(), &[], &lib);
        let n = k.instances.len();
        self.graine = graine;
        self.ecrire_brouillon(c.verse)?;
        // Un verse qui avait déjà des briques garde sa vue ; un verse vide se cadre
        // sur ce qu'il reçoit
        if avant > 0 {
            self.garder_vue(c.verse);
        }
        let nom = self.verses[c.verse].nom.clone();
        let quoi = if prise.tout { "copié" } else { "posée" };
        Ok(format!("{} {quoi} dans « {nom} »{ou} : {}.", prise.nom(), briques(n, false)))
    }

    /// Les cellules du verse `vi` se tiennent pour cadrées sur ce qu'il montre
    /// maintenant : elles gardent leur vue.
    fn garder_vue(&mut self, vi: usize) {
        let contenu = self.verses.get(vi).and_then(|v| v.contenu());
        for x in self.cellules.values_mut().filter(|x| x.verse == vi) {
            x.cadree = contenu.clone();
        }
    }

    /// Vrai si la cellule `f` est une cellule Assembleur verrouillée.
    pub(super) fn verrouillee(&self, f: CelluleId) -> bool {
        self.mode(f) == MODE_ASSEMBLEUR && self.cellules.get(&f).is_some_and(|c| c.verrou)
    }

    /// Verrouille la cellule `f` (ou la déverrouille) : sa sélection s'efface, un
    /// glisser parti d'elle s'abandonne.
    pub(super) fn verrouiller(&mut self, f: CelluleId, oui: bool) {
        if let Some(c) = self.cellules.get_mut(&f) {
            c.verrou = oui;
        }
        self.selection.remove(&f);
        if self.glisse.as_ref().is_some_and(|g| g.prise.de == f) {
            self.glisse = None;
        }
    }

    /// Le fantôme du bloc en cours de dépôt dans la cellule `f` (et le slot ciblé).
    pub(super) fn fantome(&self, f: CelluleId) -> Vec<(Arc<Maillage>, Mat4, f32)> {
        let mut o = Vec::new();
        let Some(gl) = &self.glisse else { return o };
        if let Some(c) = gl.cible.as_ref().filter(|c| c.cellule == f) {
            for (_, m, p) in &gl.prise.bloc {
                let q = composer(c.pose, *p);
                o.push((m.clone(), placement(en_f32(q.0), en_f32(q.1)), FANTOME_POSE));
            }
            if let Some((_, s)) = &c.slot {
                o.push((crate::glyphes::glyphes().cube[0].clone(), placement(en_f32(s.0), en_f32(s.1)), AU_TRAVERS));
            }
        }
        o
    }

    /// Une variante blanche du maillage `m` (la brique sélectionnée), gardée.
    fn blanc(&self, m: &Arc<Maillage>) -> Arc<Maillage> {
        let k = Arc::as_ptr(m) as usize;
        let mut cache = self.blancs.borrow_mut();
        if let Some((_, b)) = cache.get(&k) {
            return b.clone();
        }
        let mut b = (**m).clone();
        for s in b.sommets.chunks_exact_mut(11) {
            s[6..9].copy_from_slice(&[1.0, 1.0, 1.0]);
        }
        let b = Arc::new(b);
        cache.insert(k, (m.clone(), b.clone()));
        b
    }

    /// Le cadran d'un réglage, gardé (selon ses graduations).
    fn cadran(&self, r: &Reglage) -> Arc<Maillage> {
        let cle = match r.jeu {
            Jeu::Rotation => format!("r{}", graduations(r)),
            Jeu::Translation => format!("t{:.4} {:.4} {:.4}", r.lo, r.hi, r.cran),
        };
        self.cadrans
            .borrow_mut()
            .entry(cle)
            .or_insert_with(|| {
                Arc::new(match r.jeu {
                    Jeu::Rotation => crate::glyphes::cadran_rotation(graduations(r)),
                    Jeu::Translation => crate::glyphes::cadran_translation(r.lo as f32, r.hi as f32, r.cran as f32),
                })
            })
            .clone()
    }

    /// Ce que montre la cellule Assembleur `f` : ses briques (la sélectionnée en
    /// blanc à 60 %, ses jonctions en cubes, les cadrans de la jonction choisie), le
    /// slot capturé, et la brique en fantôme accrochée au slot ciblé.
    pub(super) fn objets_assembleur(&self, f: CelluleId) -> Vec<(Arc<Maillage>, Mat4, f32)> {
        let Some(v) = self.verse_de(f) else { return Vec::new() };
        let g = crate::glyphes::glyphes();
        let cube = |p: Pose, vif: bool| (g.cube[if vif { 0 } else { 1 }].clone(), placement(en_f32(p.0), en_f32(p.1)), AU_TRAVERS);
        let pieces = self.pieces(v);
        let mut o = Vec::new();
        if pieces.is_empty() {
            o = self.objets(v, MODE_ASSEMBLEUR);
        }
        let sel = self.selection.get(&f);
        // Les briques de la classe touchée dans un graphe, en blanc
        let classe = self.cellules.get(&f).and_then(|c| self.instances_choisies(c.verse));
        for (i, p) in pieces.iter().enumerate() {
            let place = placement(en_f32(p.pose.0), en_f32(p.pose.1));
            if sel.is_none_or(|s| s.inst != p.inst) {
                if classe.is_some_and(|c| c.contains(&p.inst.unwrap_or(0))) {
                    o.push((self.blanc(&p.m), place, SELECTIONNEE));
                } else {
                    o.push((p.m.clone(), place, 1.0));
                }
                continue;
            }
            o.push((self.blanc(&p.m), place, SELECTIONNEE));
            let choisie = sel.and_then(|s| s.jonction.as_ref());
            for j in self.jonctions(&pieces, i) {
                o.push(cube(j.pivot, choisie == Some(&j.j)));
            }
            // Les cadrans de la jonction choisie, et leurs curseurs
            if let Some(j) = choisie.and_then(|j| self.jonction_vue(&pieces, i, j)) {
                for r in reglages(&j.ddl, false, j.mien, j.pivot, j.sens) {
                    let q = unite(slots::produit(j.pivot.1, slots::depuis_z(r.axe)));
                    o.push((self.cadran(&r), placement(en_f32(j.pivot.0), en_f32(q)), AU_TRAVERS));
                    let x = valeur(j.mien, j.pivot, &r);
                    let local = match r.jeu {
                        Jeu::Rotation => {
                            let rr = (crate::glyphes::RAYON_CADRAN + 0.1) as f64;
                            [rr * x.to_radians().cos(), rr * x.to_radians().sin(), 0.0]
                        }
                        Jeu::Translation => [crate::glyphes::ECART_REGLE as f64, 0.0, x],
                    };
                    let (p, _) = composer((j.pivot.0, q), (local, slots::DROIT));
                    o.push((g.curseur.clone(), placement(en_f32(p), en_f32(q)), AU_TRAVERS));
                }
            }
        }
        // Une cellule verrouillée : les liaisons de la classe choisie en cubes, les
        // cadrans de la liaison choisie
        if let Some(vi) = self.cellules.get(&f).map(|c| c.verse).filter(|_| self.verrouillee(f)) {
            let choisie = self.liaison_vue(vi);
            for e in self.liaisons_de_classe(vi) {
                let Some(lc) = self.liaison_classe(vi, e) else { continue };
                o.push(cube(lc.pivot, choisie == Some(e)));
                if choisie != Some(e) {
                    continue;
                }
                for r in lc.regl.iter().filter(|r| !r.rotule) {
                    let q = unite(slots::produit(lc.pivot.1, slots::depuis_z(r.axe)));
                    o.push((self.cadran(r), placement(en_f32(lc.pivot.0), en_f32(q)), AU_TRAVERS));
                    let x = valeur(lc.mien, lc.pivot, r);
                    let local = match r.jeu {
                        Jeu::Rotation => {
                            let rr = (crate::glyphes::RAYON_CADRAN + 0.1) as f64;
                            [rr * x.to_radians().cos(), rr * x.to_radians().sin(), 0.0]
                        }
                        Jeu::Translation => [crate::glyphes::ECART_REGLE as f64, 0.0, x],
                    };
                    let (p, _) = composer((lc.pivot.0, q), (local, slots::DROIT));
                    o.push((g.curseur.clone(), placement(en_f32(p), en_f32(q)), AU_TRAVERS));
                }
            }
        }
        if let Some(gl) = &self.glisse {
            if gl.prise.de == f && !gl.prise.slot.is_empty() {
                o.push(cube(gl.prise.monde, true));
            }
        }
        o.extend(self.fantome(f));
        o
    }

    /// Par-dessus la vue de la cellule Assembleur `f` (rectangle `c`) : les zones de
    /// toucher des jonctions de la brique sélectionnée, et au bas de la vue un
    /// curseur par degré de liberté de la jonction choisie.
    pub(super) fn dessiner_assembleur(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        if self.verrouillee(f) {
            self.dessiner_classe(cx, f, c);
            return;
        }
        let Some(sel) = self.selection.get(&f).cloned() else { return };
        let Some(cel) = self.cellules.get(&f) else { return };
        let vi = cel.verse;
        let Some(v) = self.verses.get(vi) else { return };
        let pieces = self.pieces(v);
        let Some(i) = pieces.iter().position(|p| p.inst == sel.inst) else { return };
        let (_, mvp, _) = vue(&cel.cam, c);
        let proj = projection(mvp, c);
        let px = c.h / (2.0 * (FOV.to_radians() / 2.0).tan());
        // Retirer la brique sélectionnée : une corbeille parmi les icônes discrètes
        // du coin haut droit, à gauche de l'éclairage
        let (h, m) = ((cx.commande() * 0.8).round(), cx.ecart());
        if cx.icone_discrete(sub_id(RETIRER, f as usize), super::coin(c, 3, h, m), Icon::Corbeille) {
            self.active = f;
            self.avis_assemblage = Some(self.retirer(f).unwrap_or_else(|e| e));
            return;
        }
        // La retourner, si une de ses jonctions permet deux sens : à gauche de la
        // corbeille
        if sel.inst.is_some() && self.jonction_a_retourner(&pieces, i, sel.jonction.as_ref()).is_some() && cx.icone_discrete(sub_id(RETOURNER, f as usize), super::coin(c, 4, h, m), Icon::Retourner) {
            self.active = f;
            self.avis_assemblage = Some(self.retourner_selection(f).unwrap_or_else(|e| e));
            return;
        }
        // Les jonctions : un toucher choisit (ou ne choisit plus)
        let mut choix: Option<Option<Jonction>> = None;
        for (k, j) in self.jonctions(&pieces, i).into_iter().enumerate() {
            let Some((q, w)) = proj(en_f32(j.pivot.0)) else { continue };
            let z = (crate::glyphes::COTE * 0.6 * px / w).max(14.0 * cx.dp).min(40.0 * cx.dp);
            if c.contains(q[0], q[1]) && cx.ui.click(sub_id(JONCTIONS, f as usize * 1000 + k), Rect::new(q[0] - z, q[1] - z, 2.0 * z, 2.0 * z), None) {
                choix = Some(if sel.jonction.as_ref() == Some(&j.j) { None } else { Some(j.j) });
            }
        }
        // Les curseurs de la jonction choisie
        let mut nouvelle: Option<Pose> = None;
        if let (Some(j), Some(inst)) = (sel.jonction.as_ref().and_then(|j| self.jonction_vue(&pieces, i, j)), sel.inst) {
            let regl = reglages(&j.ddl, false, j.mien, j.pivot, j.sens);
            let m = cx.ecart();
            // Une réglette étroite empile nom et piste : plus haute
            let h = (cx.commande() * if cx.curseur_etroit(c.w - 2.0 * m) { 1.4 } else { 0.85 }).round();
            let mut y = c.bottom() - m - h * regl.len() as f32 - m * (regl.len().saturating_sub(1)) as f32;
            if regl.is_empty() {
                let r = Rect::new(c.x + m, c.bottom() - m - h, c.w - 2.0 * m, h);
                let mut x = 0.0;
                cx.curseur(sub_id(CURSEURS, f as usize * 16), r, &format!("{} : rien à régler", j.liaison), "", &mut x, 0.0, 1.0, 0.0);
            }
            let mut pose = pieces[i].pose;
            for (k, r) in regl.iter().enumerate() {
                let rect = Rect::new(c.x + m, y, c.w - 2.0 * m, h);
                y += h + m;
                let x = valeur(j.mien, j.pivot, r);
                let mut v = x as f32;
                let (nom, montre) = match r.jeu {
                    Jeu::Rotation if r.cardan.is_some() => ("Cardan", format!("{}°", fr(x.round()))),
                    Jeu::Rotation => ("Pivot", format!("{}°", fr(x.round()))),
                    Jeu::Translation => ("Glissière", fr((x * 1000.0).round() / 1000.0)),
                };
                if cx.curseur(sub_id(CURSEURS, f as usize * 16 + k + 1), rect, nom, &montre, &mut v, r.lo as f32, r.hi as f32, r.cran as f32) {
                    pose = jouer(pose, j.pivot, r, v as f64 - x);
                    nouvelle = Some(pose);
                }
            }
            if let Some(p) = nouvelle {
                if let Err(e) = self.placer(vi, inst, p) {
                    self.avis_assemblage = Some(e);
                }
            }
        }
        if let Some(j) = choix {
            if let Some(s) = self.selection.get_mut(&f) {
                s.jonction = j;
            }
        }
    }

    /// Retire la brique sélectionnée de la cellule `f` de son verse. Le verse garde
    /// sa nature : un assemblage libre peut retomber à une brique, ou à rien ; une
    /// construction modifiée reste son brouillon.
    fn retirer(&mut self, f: CelluleId) -> Result<String, String> {
        let sel = self.selection.get(&f).cloned().ok_or("aucune brique sélectionnée")?;
        let vi = self.cellules.get(&f).map(|c| c.verse).ok_or("pas de cellule")?;
        let cellules: Vec<CelluleId> = self.cellules.iter().filter(|(_, x)| x.verse == vi).map(|(g, _)| *g).collect();
        let i = sel.inst.ok_or("aucune brique sélectionnée")?;
        let meca = self.meca_vue().cloned();
        let lib = self.bibliotheque();
        let k = self.brouillon_mut(vi)?;
        if i >= k.instances.len() {
            return Err("brique introuvable".into());
        }
        let x = k.instances.remove(i);
        let sources = k.briques.clone();
        let nom = sources.iter().find(|b| b.id == x.brique).map_or(x.brique.clone(), |b| b.nom.clone());
        stock::completer(k, &sources, meca.as_ref(), &[], &lib);
        let reste = k.instances.len();
        // Les sélections de ce verse suivent la renumérotation des instances
        for g in cellules {
            let Some(s) = self.selection.get_mut(&g) else { continue };
            match s.inst {
                Some(n) if n == i => {
                    self.selection.remove(&g);
                    continue;
                }
                Some(n) if n > i => s.inst = Some(n - 1),
                _ => {}
            }
            if s.jonction.as_ref().is_some_and(|j| j.autre == i) {
                s.jonction = None;
            } else if let Some(j) = s.jonction.as_mut().filter(|j| j.autre > i) {
                j.autre -= 1;
            }
        }
        self.ecrire_brouillon(vi)?;
        self.garder_vue(vi);
        Ok(match reste {
            0 => format!("{nom} retirée : le verse est vide."),
            1 => format!("{nom} retirée : 1 brique reste."),
            n => format!("{nom} retirée : {n} briques restent."),
        })
    }

    /// Met l'instance `inst` du verse `vi` à la pose `p` (en mémoire ; le brouillon
    /// s'écrit quand le doigt se lève).
    /// La liaison choisie du verse `vi`, si elle a été choisie depuis sa classe
    /// choisie.
    fn liaison_vue(&self, vi: usize) -> Option<usize> {
        self.liaison_choisie.get(&vi).filter(|x| Some(&x.0) == self.classe_choisie.get(&vi)).map(|x| x.1)
    }

    /// Les liaisons (rangs d'arête du graphe) de la classe choisie du verse `vi`.
    pub(super) fn liaisons_de_classe(&self, vi: usize) -> Vec<usize> {
        let (Some(g), Some(&s)) = (self.verses.get(vi).and_then(|v| v.graphe.as_ref()), self.classe_choisie.get(&vi)) else { return Vec::new() };
        g.aretes.iter().enumerate().filter(|(_, e)| e.a == s || e.b == s).map(|(k, _)| k).collect()
    }

    /// La liaison `e` du graphe du verse `vi`, vue depuis sa classe choisie (4.00) :
    /// le slot du côté qui bouge (opposé au bâti ; sans bâti dans la composante, le
    /// côté de la classe choisie), le pivot (le slot de l'autre côté), ses degrés de
    /// liberté de simulation, et les briques qu'elle entraîne : ce qui pend de son
    /// côté sans passer par cette liaison. Si l'autre côté y pend aussi, la
    /// liaison est prise dans une boucle : les autres liaisons suivront.
    fn liaison_classe(&self, vi: usize, e: usize) -> Option<LiaisonClasse> {
        let v = self.verses.get(vi)?;
        let g = v.graphe.as_ref()?;
        let s = *self.classe_choisie.get(&vi)?;
        let a = g.aretes.get(e)?;
        if a.a != s && a.b != s {
            return None;
        }
        let racine = self.racine_reglage(vi, g, e, s);
        let ar = boucle::arbre(g, racine, e);
        let enfant = if ar.venue[a.a].map(|x| x.0) == Some(e) { a.a } else { a.b };
        let (mien, fixe, autre) = if enfant == a.a { (&a.bout_a, &a.bout_b, a.b) } else { (&a.bout_b, &a.bout_a, a.a) };
        let pieces = self.pieces(v);
        let cadre = |(inst, slot): &(usize, String)| pieces.iter().find(|p| p.inst.unwrap_or(0) == *inst).and_then(|p| p.slots().into_iter().find(|x| x.0 == *slot)).map(|x| (x.1, x.2));
        let ((t1, mien), (t2, pivot)) = (cadre(mien)?, cadre(fixe)?);
        let li = self.liaison_entre(&t1, &t2)?;
        let regl = reglages(&li.ddl, true, mien, pivot, sens(li, &t1, &t2));
        let signe = if sens(li, &t1, &t2) < 0.0 { -1.0 } else { 1.0 };
        // Ce qui pend du côté qui bouge, sans franchir la liaison
        let mut vues = vec![false; g.classes.len()];
        vues[enfant] = true;
        let mut file = vec![enfant];
        while let Some(c) = file.pop() {
            for (k, x) in g.aretes.iter().enumerate() {
                let suivante = if x.a == c { x.b } else if x.b == c { x.a } else { continue };
                if k != e && !vues[suivante] {
                    vues[suivante] = true;
                    file.push(suivante);
                }
            }
        }
        let boucle = vues[autre];
        let mobiles = Ok(if boucle { Vec::new() } else { (0..g.classes.len()).filter(|c| vues[*c]).flat_map(|c| g.classes[c].iter().copied()).collect() });
        Some(LiaisonClasse { mien, pivot, regl, mobiles, boucle, signe })
    }

    /// Le moteur du verse `vi` (4.30) : tant que sa liaison reste choisie, son
    /// réglage tourne de la vitesse voulue pendant le temps écoulé depuis l'image
    /// précédente (au plus 0,1 s) ; une butée, une erreur ou un autre choix
    /// l'arrêtent.
    fn tourner_moteur(&mut self, vi: usize) {
        let Some(&Moteur { e, k, tr_min, dernier }) = self.moteurs.get(&vi) else { return };
        if self.liaison_vue(vi) != Some(e) {
            self.moteurs.remove(&vi);
            return;
        }
        let maintenant = std::time::Instant::now();
        if let Some(x) = self.moteurs.get_mut(&vi) {
            x.dernier = Some(maintenant);
        }
        let dt = dernier.map_or(0.0, |d| maintenant.duration_since(d).as_secs_f64().min(0.1));
        if dt <= 0.0 {
            return;
        }
        match self.jouer_classe(vi, k, tr_min * 6.0 * dt) {
            Ok(None) => {}
            Ok(Some(a)) | Err(a) => {
                self.moteurs.remove(&vi);
                self.avis_assemblage = Some(format!("Moteur arrêté. {a}"));
            }
        }
    }

    /// Le réglage que peut entraîner un moteur : le premier pivot sans bornes.
    fn reglage_moteur(lc: &LiaisonClasse) -> Option<usize> {
        if lc.mobiles.is_err() && !lc.boucle {
            return None;
        }
        lc.regl.iter().position(|r| !r.rotule && r.jeu == Jeu::Rotation && r.lo <= -180.0 && r.hi >= 180.0)
    }

    /// Joue le réglage `k` de la liaison choisie du verse `vi` de `delta` : chaque
    /// brique entraînée tourne (ou glisse) autour du pivot ; prise dans une boucle,
    /// les autres liaisons suivent (module `boucle`). `delta` dans le sens de la
    /// paire (celui des valeurs montrées). Un avis à montrer (une butée).
    fn jouer_classe(&mut self, vi: usize, k: usize, delta: f64) -> Result<Option<String>, String> {
        let e = self.liaison_vue(vi).ok_or("aucune liaison choisie")?;
        let lc = self.liaison_classe(vi, e).ok_or("liaison introuvable")?;
        let delta = lc.signe * delta;
        if lc.boucle {
            return self.jouer_boucle(vi, e, k, delta);
        }
        let r = lc.regl.get(k).ok_or(format!("pas de réglage {}", k + 1))?;
        let mobiles = lc.mobiles?;
        let poses: Vec<(usize, Pose)> = self.pieces(&self.verses[vi]).iter().filter_map(|p| Some((p.inst?, p.pose))).filter(|(i, _)| mobiles.contains(i)).map(|(i, p)| (i, jouer(p, lc.pivot, r, delta))).collect();
        for (i, p) in poses {
            self.placer(vi, i, p)?;
        }
        Ok(None)
    }

    /// Une cellule verrouillée dont le verse a une classe choisie : toucher un cube
    /// choisit une liaison de la classe ; les curseurs de la liaison choisie
    /// déplacent les briques qu'elle entraîne.
    fn dessiner_classe(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        let Some(cel) = self.cellules.get(&f) else { return };
        let vi = cel.verse;
        let Some(&s) = self.classe_choisie.get(&vi) else { return };
        self.tourner_moteur(vi);
        let Some(cel) = self.cellules.get(&f) else { return };
        let (_, mvp, _) = vue(&cel.cam, c);
        let proj = projection(mvp, c);
        let px = c.h / (2.0 * (FOV.to_radians() / 2.0).tan());
        let choisie = self.liaison_vue(vi);
        let mut choix: Option<Option<usize>> = None;
        for e in self.liaisons_de_classe(vi) {
            let Some(lc) = self.liaison_classe(vi, e) else { continue };
            let Some((q, w)) = proj(en_f32(lc.pivot.0)) else { continue };
            let z = (crate::glyphes::COTE * 0.6 * px / w).max(14.0 * cx.dp).min(40.0 * cx.dp);
            if c.contains(q[0], q[1]) && cx.ui.click(sub_id(JONCTIONS, f as usize * 1000 + 500 + e), Rect::new(q[0] - z, q[1] - z, 2.0 * z, 2.0 * z), None) {
                choix = Some(if choisie == Some(e) { None } else { Some(e) });
            }
        }
        if let Some(lc) = choisie.and_then(|e| self.liaison_classe(vi, e)) {
            let m = cx.ecart();
            let h = (cx.commande() * if cx.curseur_etroit(c.w - 2.0 * m) { 1.4 } else { 0.85 }).round();
            let tournant = Self::reglage_moteur(&lc);
            let visibles = lc.regl.iter().filter(|r| !r.rotule).count();
            let n = visibles.max(1) + tournant.is_some() as usize;
            let mut y = c.bottom() - m - h * n as f32 - m * (n - 1) as f32;
            let nom = self.verses[vi].graphe.as_ref().and_then(|g| g.aretes.get(choisie.unwrap_or(0))).map_or(String::new(), |a| a.liaison.clone());
            if visibles == 0 || lc.mobiles.is_err() {
                let texte = match &lc.mobiles {
                    Err(e) => e.clone(),
                    Ok(_) if !lc.regl.is_empty() => format!("{nom} : rotule, elle suit les autres liaisons"),
                    Ok(_) => format!("{nom} : rien à régler"),
                };
                let mut x = 0.0;
                cx.curseur(sub_id(CURSEURS, f as usize * 16 + 8), Rect::new(c.x + m, y, c.w - 2.0 * m, h), &texte, "", &mut x, 0.0, 1.0, 0.0);
            } else {
                let mut jeu = None;
                for (k, r) in lc.regl.iter().enumerate().filter(|(_, r)| !r.rotule) {
                    let rect = Rect::new(c.x + m, y, c.w - 2.0 * m, h);
                    y += h + m;
                    let x = lc.montree(r);
                    let mut v = x as f32;
                    let (titre, montre) = match r.jeu {
                        Jeu::Rotation if r.cardan.is_some() => ("Cardan", format!("{}°", fr((x * 10.0).round() / 10.0))),
                        Jeu::Rotation if r.cran > 0.0 => ("Pivot", format!("{}°", fr(x.round()))),
                        Jeu::Rotation => ("Pivot", format!("{}°", fr((x * 10.0).round() / 10.0))),
                        Jeu::Translation => ("Glissière", fr((x * 1000.0).round() / 1000.0)),
                    };
                    if cx.curseur(sub_id(CURSEURS, f as usize * 16 + 9 + k), rect, titre, &montre, &mut v, r.lo as f32, r.hi as f32, r.cran as f32) {
                        jeu = Some((k, v as f64 - x));
                    }
                }
                // Le moteur (4.30) : une vitesse, gardée au lâcher
                let mut vitesse = None;
                if let (Some(k), Some(e)) = (tournant, choisie) {
                    let rect = Rect::new(c.x + m, y, c.w - 2.0 * m, h);
                    let actuel = self.moteurs.get(&vi).filter(|x| x.e == e && x.k == k).map_or(0.0, |x| x.tr_min);
                    let mut v = actuel as f32;
                    let montre = if actuel == 0.0 { "arrêt".to_string() } else { format!("{} tr/min", fr(actuel.round())) };
                    if cx.curseur(sub_id(CURSEURS, f as usize * 16 + 15), rect, "Entraîner", &montre, &mut v, -VITESSE_MOTEUR as f32, VITESSE_MOTEUR as f32, 0.0) {
                        vitesse = Some((e, k, v as f64));
                    }
                }
                if let Some((k, d)) = jeu {
                    self.active = f;
                    match self.jouer_classe(vi, k, d) {
                        Ok(Some(a)) | Err(a) => self.avis_assemblage = Some(a),
                        Ok(None) => {}
                    }
                }
                if let Some((e, k, v)) = vitesse {
                    self.active = f;
                    self.regler_moteur(vi, e, k, v);
                }
            }
        }
        if let Some(x) = choix {
            self.active = f;
            match x {
                Some(e) => {
                    self.liaison_choisie.insert(vi, (s, e));
                }
                None => {
                    self.liaison_choisie.remove(&vi);
                }
            }
        }
    }

    /// Pour le pilote : les liaisons de la classe choisie du verse `vi`.
    pub(super) fn decrire_liaisons_classe(&self, vi: usize) -> String {
        let Some(g) = self.verses.get(vi).and_then(|v| v.graphe.as_ref()) else { return String::new() };
        let choisie = self.liaison_vue(vi);
        let mut s = String::new();
        for (n, e) in self.liaisons_de_classe(vi).into_iter().enumerate() {
            let a = &g.aretes[e];
            s += &format!("  liaison de classe {} : {}–{} « {} »{}", n + 1, a.a + 1, a.b + 1, a.liaison, if choisie == Some(e) { " (choisie)" } else { "" });
            if let Some(lc) = self.liaison_classe(vi, e) {
                match &lc.mobiles {
                    _ if lc.boucle => s += ", prise dans une boucle : les autres liaisons suivent",
                    Ok(m) => s += &format!(", entraîne {}", briques(m.len(), false)),
                    Err(x) => s += &format!(", {x}"),
                }
                if choisie == Some(e) {
                    for (k, r) in lc.regl.iter().enumerate() {
                        let cran = if r.cran > 0.0 { format!("cran {}", r.cran) } else { "continu".into() };
                        s += &format!("\n    réglage {} : {} {:.3} ({}..{}, {cran}){}", k + 1, if r.cardan.is_some() { "cardan" } else if r.jeu == Jeu::Rotation { "pivot" } else { "glissière" }, lc.montree(r), r.lo, r.hi, if r.rotule { ", axe de rotule" } else { "" });
                    }
                    if Self::reglage_moteur(&lc).is_some() {
                        let v = self.moteurs.get(&vi).filter(|x| x.e == e).map_or(0.0, |x| x.tr_min);
                        s += &format!("\n    moteur : {}", if v == 0.0 { "arrêt".to_string() } else { format!("{} tr/min", fr(v)) });
                    }
                }
            }
            s += "\n";
        }
        s
    }

    /// Pilote : graphe-liaison <n|aucune>, graphe-regler <n> <valeur>, dans le verse
    /// de la cellule active.
    pub(super) fn piloter_classe(&mut self, m: &[String]) -> Result<String, String> {
        let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
        let s = *self.classe_choisie.get(&vi).ok_or("aucune classe choisie : graphe-classe <n>")?;
        let arg = |i: usize| m.get(i).map(|x| x.as_str()).unwrap_or("");
        match arg(0) {
            "graphe-liaison" => {
                let ls = self.liaisons_de_classe(vi);
                match arg(1) {
                    "aucune" => {
                        self.liaison_choisie.remove(&vi);
                    }
                    x => {
                        let n: usize = x.parse().ok().filter(|n| (1..=ls.len()).contains(n)).ok_or(format!("graphe-liaison 1 à {} ou aucune", ls.len()))?;
                        self.liaison_choisie.insert(vi, (s, ls[n - 1]));
                    }
                }
            }
            "graphe-entrainer" => {
                let v = lire_nombre(arg(1)).map_err(|_| "graphe-entrainer <tr/min> (0 : arrêt)".to_string())?;
                let e = self.liaison_vue(vi).ok_or("aucune liaison choisie : graphe-liaison <n>")?;
                let lc = self.liaison_classe(vi, e).ok_or("liaison introuvable")?;
                let k = Self::reglage_moteur(&lc).ok_or("cette liaison n'a pas de pivot sans bornes à entraîner")?;
                self.regler_moteur(vi, e, k, v);
            }
            _ => {
                let k: usize = arg(1).parse().map_err(|_| "graphe-regler <n> <valeur>".to_string())?;
                let cible: f64 = lire_nombre(arg(2))?;
                let e = self.liaison_vue(vi).ok_or("aucune liaison choisie : graphe-liaison <n>")?;
                let lc = self.liaison_classe(vi, e).ok_or("liaison introuvable")?;
                let r = lc.regl.get(k.max(1) - 1).ok_or(format!("pas de réglage {k}"))?;
                let cible = if r.cran > 0.0 { (cible / r.cran).round() * r.cran } else { cible }.clamp(r.lo, r.hi);
                let d = cible - lc.montree(r);
                let avis = self.jouer_classe(vi, k.max(1) - 1, d)?;
                self.brouillon_a_ecrire = None;
                self.ecrire_brouillon(vi)?;
                if let Some(a) = avis {
                    return Ok(format!("{a}\n{}", self.decrire_liaisons_classe(vi)));
                }
            }
        }
        Ok(self.decrire_liaisons_classe(vi))
    }

    /// Met le moteur du verse `vi` sur le réglage `k` de la liaison `e`, à `v`
    /// tr/min (bornée ; sous 3 tr/min : arrêt).
    fn regler_moteur(&mut self, vi: usize, e: usize, k: usize, v: f64) {
        let v = v.clamp(-VITESSE_MOTEUR, VITESSE_MOTEUR);
        if v.abs() < 3.0 {
            self.moteurs.remove(&vi);
            return;
        }
        let dernier = self.moteurs.get(&vi).filter(|x| x.e == e && x.k == k).and_then(|x| x.dernier);
        self.moteurs.insert(vi, Moteur { e, k, tr_min: v, dernier });
    }

    /// Recentre la construction du verse `vi` (4.10.1) : le repère propre de la
    /// brique du bâti (celle choisie pour bâti, sinon la plus encombrante de sa
    /// classe) vient sur l'origine, axes alignés ; toutes les briques suivent,
    /// sans que rien ne bouge l'une par rapport à l'autre.
    pub(super) fn recentrer_bati(&mut self, vi: usize) -> Result<String, String> {
        let (c, choisi) = self.bati(vi).ok_or("pas de bâti : verrouiller une cellule Assembleur du verse")?;
        let v = self.verses.get(vi).ok_or("verse introuvable")?;
        let classe = v.graphe.as_ref().and_then(|g| g.classes.get(c)).cloned().ok_or("pas de graphe")?;
        let pieces = self.pieces(v);
        let volume = |i: usize| pieces.iter().find(|p| p.inst == Some(i)).map_or(0.0, |p| (0..3).map(|k| (p.m.max[k] - p.m.min[k]).max(0.0) as f64).product::<f64>());
        let choisie = if choisi { v.assemblage.instances.iter().position(|x| x.id == v.assemblage.bati) } else { None };
        let r = choisie.filter(|i| classe.contains(i)).or_else(|| classe.iter().copied().max_by(|a, b| volume(*a).total_cmp(&volume(*b)).then(b.cmp(a)))).ok_or("classe vide")?;
        let p = pieces.iter().find(|p| p.inst == Some(r)).ok_or("brique du bâti introuvable")?;
        // La pose voulue : l'origine de la brique sur celle du monde
        let d = p.m.decalage;
        let cible: Pose = ([d[0] as f64, d[1] as f64, d[2] as f64], [0.0, 0.0, 0.0, 1.0]);
        let qi = inverse(p.pose.1);
        let t = slots::tourner(qi, p.pose.0);
        let ramene = composer(cible, ([-t[0], -t[1], -t[2]], qi));
        let (dt, q) = (ramene.0.iter().map(|x| x * x).sum::<f64>().sqrt(), unite(ramene.1));
        let nom = p.brique.nom.clone();
        // Sous 10⁻⁵ unité et un millième de degré : les arrondis des poses
        // enregistrées (4.10.2)
        let angle = 2.0 * q[3].abs().min(1.0).acos().to_degrees();
        if dt < 1e-5 && angle < 1e-3 {
            return Ok(format!("Le bâti « {nom} » est déjà sur l'origine."));
        }
        let nouvelles: Vec<(usize, Pose)> = pieces.iter().filter_map(|p| p.inst.map(|i| (i, composer(ramene, p.pose)))).collect();
        for (i, p) in nouvelles {
            self.placer(vi, i, p)?;
        }
        Ok(format!("Construction recentrée sur « {nom} » : déplacée de {} unité, tournée de {}°.", fr(dt), fr((angle * 10.0).round() / 10.0)))
    }

    fn placer(&mut self, vi: usize, inst: usize, p: Pose) -> Result<(), String> {
        let k = self.brouillon_mut(vi)?;
        let x = k.instances.get_mut(inst).ok_or("brique introuvable")?;
        (x.position, x.rotation) = (en_f32(p.0), en_f32(p.1));
        self.brouillon_a_ecrire = Some(vi);
        Ok(())
    }

    /// Renomme l'assemblage en cours du verse `vi` (son brouillon est réécrit ; un
    /// enregistrement emporte le nom).
    pub(super) fn renommer_assemblage(&mut self, vi: usize, texte: &str) -> Result<String, String> {
        let t = texte.trim();
        if t.is_empty() {
            return Err("le nom de l'assemblage ne peut pas être vide".into());
        }
        let v = self.verses.get_mut(vi).ok_or("verse introuvable")?;
        if !(v.brouillon || (v.libre() && !v.est_vide())) {
            return Err("ce verse n'a pas d'assemblage en cours".into());
        }
        if v.assemblage.nom == t {
            return Ok(format!("L'assemblage s'appelle déjà « {t} »."));
        }
        let k = Arc::make_mut(&mut v.assemblage);
        let ancien = std::mem::replace(&mut k.nom, t.into());
        // Sans nom, l'assemblage portait celui du verse
        let ancien = if ancien.is_empty() { v.nom.clone() } else { ancien };
        k.modifiee = stock::date_iso(maintenant_ms());
        self.ecrire_brouillon(vi)?;
        Ok(format!("Assemblage « {ancien} » renommé « {t} »."))
    }

    /// Fait du brouillon du verse `vi` une construction du stockage, et efface le
    /// brouillon : `sur_elle`, il réécrit la construction dont il est parti (son
    /// id) ; sinon il en devient une nouvelle (l'id du brouillon), nommée
    /// autrement que l'origine.
    pub(super) fn enregistrer_assemblage(&mut self, vi: usize, sur_elle: bool) -> Result<String, String> {
        let st = Stock::new(self.dossier.clone().ok_or("pas de dossier Briques")?);
        let v = self.verses.get(vi).ok_or("verse introuvable")?;
        if !(v.brouillon || (v.libre() && !v.est_vide())) {
            return Err("ce verse n'a pas d'assemblage en cours".into());
        }
        let mut k = (*v.assemblage).clone();
        // Un assemblage libre prend un id et un nom ; un brouillon garde le sien
        let brouillon = v.brouillon.then(|| k.id.clone());
        if k.id.is_empty() {
            k.id = format!("co-{}", base36(maintenant_ms()));
        }
        if k.nom.is_empty() {
            k.nom = v.nom.clone();
        }
        let constructions: Vec<(String, String)> = self.catalogue.as_ref().map_or(Vec::new(), |c| c.constructions.iter().map(|x| (x.id.clone(), x.nom.clone())).collect());
        if sur_elle {
            let o = v.origine.clone().ok_or("cet assemblage n'est parti d'aucune construction enregistrée : « Enregistrer comme construction »")?;
            k.id = o;
        } else if constructions.iter().any(|(_, n)| *n == k.nom) {
            let base = k.nom.clone();
            k.nom = (2..).map(|n| format!("{base} ({n})")).find(|n| !constructions.iter().any(|(_, x)| x == n)).unwrap_or(base);
        }
        k.modifiee = stock::date_iso(maintenant_ms());
        let chemin = st.enregistrer_construction(&k)?;
        if let Some(b) = brouillon {
            st.effacer_brouillon(&b);
        }
        let quoi = if sur_elle { "Réécrite" } else { "Enregistrée" };
        let msg = format!("{quoi} : {} ({}), {}, {}", k.nom, k.id, briques(k.instances.len(), false), chemin.display());
        let contenu = format!("construction {}", k.id);
        let v = &mut self.verses[vi];
        v.assemblage = Arc::new(k);
        v.brouillon = false;
        v.origine = None;
        for x in self.cellules.values_mut().filter(|x| x.verse == vi) {
            x.cadree = Some(contenu.clone());
        }
        self.relire();
        Ok(msg)
    }

    /// Pour le pilote : les briques de la cellule `f` et leurs slots visibles avec
    /// leur position à l'écran (pour viser un glisser), la sélection, ses jonctions
    /// et leurs réglages.
    fn slots_ecran(&self, f: CelluleId) -> Result<String, String> {
        let cel = self.cellules.get(&f).ok_or("pas de cellule")?;
        let v = self.verses.get(cel.verse).ok_or("pas de verse")?;
        let r = self.surface.placees().iter().find(|p| p.id == f).map(|p| p.contenu).ok_or("cellule non placée")?;
        let (_, mvp, _) = vue(&cel.cam, r);
        let proj = projection(mvp, r);
        let pieces = self.pieces(v);
        let ecran = |p: [f64; 3]| proj(en_f32(p)).filter(|(q, _)| r.contains(q[0], q[1])).map(|(q, _)| format!("{:.0} {:.0}", q[0], q[1]));
        let mut s = format!("cellule {f} : {}, {} pièces\n", MODES.get(self.mode(f) as usize).map_or("?", |m| m.0), pieces.len());
        for p in &pieces {
            s += &format!("pièce {} « {} » centre {}\n", p.inst.map_or("seule".to_string(), |k| format!("instance {}", k + 1)), p.brique.nom, ecran(p.pose.0).unwrap_or("hors vue".into()));
            for (id, t, sl) in p.slots() {
                if let Some(e) = ecran(sl.0) {
                    s += &format!("  slot {id} {} : {e}\n", self.meca_vue().and_then(|m| m.nom_type(&t)).unwrap_or(&t));
                }
            }
        }
        if let Some(sel) = self.selection.get(&f) {
            s += &format!("sélection : {}\n", sel.inst.map_or("la brique seule".to_string(), |k| format!("instance {}", k + 1)));
            if let Some(i) = pieces.iter().position(|p| p.inst == sel.inst) {
                for (n, j) in self.jonctions(&pieces, i).iter().enumerate() {
                    let choisie = if sel.jonction.as_ref() == Some(&j.j) { " (choisie)" } else { "" };
                    s += &format!("  jonction {} : slot {} sur instance {} slot {}, « {} »{choisie}, écran {}\n", n + 1, j.j.slot, j.j.autre + 1, j.j.slot_autre, j.liaison, ecran(j.pivot.0).unwrap_or("hors vue".into()));
                }
                if let Some(j) = sel.jonction.as_ref().and_then(|j| self.jonction_vue(&pieces, i, j)) {
                    for (k, r) in reglages(&j.ddl, false, j.mien, j.pivot, j.sens).iter().enumerate() {
                        let nom = if r.cardan.is_some() { "cardan" } else if r.jeu == Jeu::Rotation { "pivot" } else { "glissière" };
                        s += &format!("  réglage {} : {nom} {:.3} ({}..{}, cran {})\n", k + 1, valeur(j.mien, j.pivot, r), r.lo, r.hi, r.cran);
                    }
                }
            }
        }
        if let Some(x) = &self.avis_assemblage {
            s += &format!("avis : {x}\n");
        }
        Ok(s)
    }

    /// Les commandes du pilote du mode Assembleur.
    /// Les briques posées dans l'assemblage du verse `vi` dont la copie embarquée
    /// n'est plus celle du catalogue (3.30) : (id, nom, raisons qui empêchent de
    /// la mettre à jour ; vide si elle peut l'être). Rien pour un assemblage
    /// libre, qui suit déjà le catalogue.
    pub(super) fn copies_differentes(&self, vi: usize) -> Vec<(String, String, Vec<String>)> {
        let (Some(v), Some(c)) = (self.verses.get(vi), self.catalogue.as_ref()) else { return Vec::new() };
        if v.libre() || v.a_charger.is_some() {
            return Vec::new();
        }
        // Un type qu'une liaison relie (du catalogue, ou embarquée) : sans liaison,
        // un slot ne fait aucune jonction (5.60.1)
        let lie = |t: &str| c.meca().map_or(&[][..], |m| m.liaisons.as_slice()).iter().chain(&v.assemblage.liaisons).any(|l| l.paires.iter().any(|(a, b)| a == t || b == t));
        v.assemblage
            .briques
            .iter()
            .filter(|b| v.assemblage.instances.iter().any(|i| i.brique == b.id))
            .filter_map(|b| {
                let x = c.brique(&b.id)?;
                (x.modifiee != b.modifiee).then(|| (b.id.clone(), if b.nom.is_empty() { b.id.clone() } else { b.nom.clone() }, slots_changes(b, x, &lie)))
            })
            .collect()
    }

    /// Reprend du catalogue la brique `quoi` de l'assemblage du verse `vi`, ou
    /// toutes celles qui ont changé (3.30) ; une brique dont un slot a disparu ou
    /// changé de type, de position, d'orientation ou de répétitions garde sa
    /// copie. Les poses des instances ne bougent pas ; une construction
    /// enregistrée passe en brouillon.
    pub(super) fn mettre_a_jour_copies(&mut self, vi: usize, quoi: Option<&str>) -> Result<String, String> {
        let diff: Vec<(String, String, Vec<String>)> = self.copies_differentes(vi).into_iter().filter(|(id, nom, _)| quoi.map_or(true, |q| q == id || q.eq_ignore_ascii_case(nom))).collect();
        if diff.is_empty() {
            return Err(match quoi {
                Some(q) => format!("« {q} » : aucune autre version au catalogue (ou pas posée ici)"),
                None => "Toutes les briques posées sont à jour.".into(),
            });
        }
        let (bonnes, gardees): (Vec<_>, Vec<_>) = diff.into_iter().partition(|(_, _, r)| r.is_empty());
        let refus = gardees.iter().map(|(_, nom, r)| format!("{nom} gardée : {}", r.join(", "))).collect::<Vec<_>>().join("\n");
        if bonnes.is_empty() {
            return Err(refus);
        }
        let c = self.catalogue.as_ref().ok_or("pas de catalogue")?;
        let mut sources: Vec<Brique> = bonnes.iter().filter_map(|(id, _, _)| c.brique(id).cloned()).collect();
        sources.extend(self.verses[vi].assemblage.briques.iter().cloned());
        let (meca, aspects) = (c.meca().cloned(), c.aspects.clone());
        let k = self.brouillon_mut(vi)?;
        stock::completer(k, &sources, meca.as_ref(), &[], &aspects);
        self.ecrire_brouillon(vi)?;
        let noms = bonnes.iter().map(|(_, nom, _)| nom.as_str()).collect::<Vec<_>>().join(", ");
        let mut r = format!("Mise{} à jour : {noms}.", if bonnes.len() > 1 { "s" } else { "" });
        if !refus.is_empty() {
            r = format!("{r}\n{refus}");
        }
        Ok(r)
    }

    pub(super) fn piloter_assembleur(&mut self, m: &[String]) -> Result<String, String> {
        let arg = |i: usize| m.get(i).map(|s| s.as_str()).unwrap_or("");
        let cellule = |i: usize| -> Result<CelluleId, String> { if arg(i).is_empty() { Ok(self.active) } else { arg(i).parse().map_err(|_| format!("« {} » : un numéro de cellule", arg(i))) } };
        let f = self.active;
        match m[0].as_str() {
            "slots-ecran" => self.slots_ecran(cellule(1)?),
            "construction-maj" => {
                let vi = self.cellules.get(&f).map(|c| c.verse).ok_or("pas de cellule")?;
                let quoi = m[1..].join(" ");
                if quoi.is_empty() {
                    let d = self.copies_differentes(vi);
                    if d.is_empty() {
                        return Ok("aucune copie différente du catalogue".into());
                    }
                    return Ok(d.iter().map(|(id, nom, r)| format!("{nom} ({id}) : {}", if r.is_empty() { "à mettre à jour".to_string() } else { format!("gardée, {}", r.join(", ")) })).collect::<Vec<_>>().join("\n"));
                }
                self.mettre_a_jour_copies(vi, (quoi != "tout").then_some(quoi.as_str()))
            }
            "enregistrer-assemblage" => {
                let nouvelle = arg(1) == "nouvelle";
                let i = if nouvelle { 2 } else { 1 };
                let vi = self.cellules.get(&cellule(i)?).map(|c| c.verse).ok_or("pas de cellule")?;
                let origine = self.verses.get(vi).is_some_and(|v| v.origine.is_some());
                self.enregistrer_assemblage(vi, origine && !nouvelle)
            }
            "assembleur-choisir" => {
                match arg(1) {
                    "aucune" => {
                        self.selection.remove(&f);
                    }
                    "seule" => {
                        self.selection.insert(f, Selection { inst: Some(0), jonction: None });
                    }
                    n => {
                        let n: usize = n.parse().map_err(|_| "assembleur-choisir <n|seule|aucune>".to_string())?;
                        self.selection.insert(f, Selection { inst: Some(n.max(1) - 1), jonction: None });
                    }
                }
                self.slots_ecran(f)
            }
            "assembleur-jonction" => {
                let sel = self.selection.get(&f).cloned().ok_or("aucune brique sélectionnée")?;
                let j = match arg(1) {
                    "aucune" => None,
                    n => {
                        let n: usize = n.parse().map_err(|_| "assembleur-jonction <n|aucune>".to_string())?;
                        let v = self.verse_de(f).ok_or("pas de verse")?;
                        let pieces = self.pieces(v);
                        let i = pieces.iter().position(|p| p.inst == sel.inst).ok_or("brique introuvable")?;
                        Some(self.jonctions(&pieces, i).into_iter().nth(n.max(1) - 1).ok_or(format!("pas de jonction {n}"))?.j)
                    }
                };
                if let Some(s) = self.selection.get_mut(&f) {
                    s.jonction = j;
                }
                self.slots_ecran(f)
            }
            "verrou" => {
                let oui = match arg(1) {
                    "" | "oui" => true,
                    "non" => false,
                    _ => return Err("verrou [oui|non]".into()),
                };
                if self.mode(f) != MODE_ASSEMBLEUR {
                    return Err("seule une cellule Assembleur se verrouille".into());
                }
                self.verrouiller(f, oui);
                Ok(format!("cellule {f} {}", if oui { "verrouillée" } else { "déverrouillée" }))
            }
            "assembleur-retourner" => {
                let msg = self.retourner_selection(f)?;
                self.avis_assemblage = Some(msg.clone());
                Ok(msg)
            }
            "assembleur-retirer" => {
                let msg = self.retirer(f)?;
                self.avis_assemblage = Some(msg.clone());
                Ok(msg)
            }
            "assembleur-regler" => {
                let k: usize = arg(1).parse().map_err(|_| "assembleur-regler <n> <valeur>".to_string())?;
                let cible: f64 = lire_nombre(arg(2))?;
                let sel = self.selection.get(&f).cloned().ok_or("aucune brique sélectionnée")?;
                let vi = self.cellules.get(&f).map(|c| c.verse).ok_or("pas de cellule")?;
                let (inst, pose) = {
                    let v = &self.verses[vi];
                    let pieces = self.pieces(v);
                    let i = pieces.iter().position(|p| p.inst == sel.inst).ok_or("brique introuvable")?;
                    let j = sel.jonction.as_ref().and_then(|j| self.jonction_vue(&pieces, i, j)).ok_or("aucune jonction choisie")?;
                    let regl = reglages(&j.ddl, false, j.mien, j.pivot, j.sens);
                    let r = regl.get(k.max(1) - 1).ok_or(format!("pas de réglage {k}"))?;
                    let cible = if r.cran > 0.0 { (cible / r.cran).round() * r.cran } else { cible }.clamp(r.lo, r.hi);
                    (sel.inst.ok_or("la brique seule ne se règle pas")?, jouer(pieces[i].pose, j.pivot, r, cible - valeur(j.mien, j.pivot, r)))
                };
                self.placer(vi, inst, pose)?;
                self.brouillon_a_ecrire = None;
                self.ecrire_brouillon(vi)?;
                self.slots_ecran(f)
            }
            x => Err(format!("commande inconnue : {x}")),
        }
    }
}

/// Pourquoi la copie `ancienne` d'une brique ne peut pas prendre la version
/// `nouvelle` dans une construction (3.30) : un de ses slots a disparu, ou changé
/// de type, de position, d'orientation ou de répétitions. Un slot ajouté ne gêne
/// pas (rien ne s'y accroche encore).
/// Un slot dont l'ancien type n'a aucune liaison (`lie` faux) ne bloque rien :
/// il ne pouvait faire aucune jonction (5.60.1).
pub(super) fn slots_changes(ancienne: &Brique, nouvelle: &Brique, lie: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut r = Vec::new();
    for s in ancienne.slots.iter().filter(|s| lie(&s.type_id)) {
        let Some(n) = nouvelle.slots.iter().find(|x| x.id == s.id) else {
            r.push(format!("slot {} a été supprimé", s.id));
            continue;
        };
        let mut quoi: Vec<&str> = Vec::new();
        if n.type_id != s.type_id {
            quoi.push("de type");
        }
        if (0..3).any(|i| (n.position[i] - s.position[i]).abs() > 1e-6) {
            quoi.push("de position");
        }
        // q et −q sont la même orientation
        let d: f64 = (0..4).map(|i| n.quaternion[i] * s.quaternion[i]).sum();
        if 1.0 - d.abs() > 1e-10 {
            quoi.push("d'orientation");
        }
        let rep = |x: &crate::modele::Slot| x.repetitions.iter().map(|p| (p.nombre, p.pas)).collect::<Vec<_>>();
        let (a, b) = (rep(s), rep(n));
        if a.len() != b.len() || a.iter().zip(&b).any(|(x, y)| x.0 != y.0 || (0..3).any(|i| (x.1[i] - y.1[i]).abs() > 1e-6)) {
            quoi.push("de répétitions");
        }
        if !quoi.is_empty() {
            r.push(format!("slot {} a changé {}", s.id, quoi.join(", ")));
        }
    }
    r
}
