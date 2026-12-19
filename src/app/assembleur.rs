//! Le mode Assembleur, « atomique » : une cellule montre un verse d'une ou de
//! plusieurs briques. Un doigt posé à côté des briques tourne la vue ; posé sur
//! une brique, il saisit son slot le plus proche (le slot capturé). Glissé
//! jusqu'à une autre cellule Assembleur, il montre la copie de la brique en
//! fantôme, accrochée au slot compatible le plus proche du doigt (le slot ciblé) ;
//! levé, il pose cette copie dans le verse de la destination. L'accroche est celle
//! de rBang : le repère du slot capturé vient sur celui du slot ciblé (brique =
//! cible × source⁻¹), si une liaison de la méca relie leurs types. Un toucher bref
//! sur une brique choisit un slot de la cellule : il sert de slot capturé quand on
//! saisit cette brique, et de slot ciblé quand on lâche à côté des briques.
//!
//! Un verse modifié devient un brouillon : une construction gardée dans
//! Briques/brouillons et nommée par espace.txt, jusqu'à « Enregistrer comme
//! construction » (panneau Constructions).

use super::*;
use crate::slots::Quat;

/// La capture du doigt posé sur une brique.
const GLISSE: Id = id("glisse-assembleur");
/// La distance sous laquelle deux slots coïncident, donc sont occupés (rBang).
const COINCIDENCE: f64 = 0.12;
/// La transparence de la copie en cours de pose.
const FANTOME_POSE: f32 = 0.5;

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
    fn slots(&self) -> Vec<(String, String, Pose)> {
        self.slots_locaux().into_iter().map(|(id, t, l)| (id, t, composer(self.pose, l))).collect()
    }
}

/// Ce que tient un doigt posé sur une brique.
pub(super) struct Prise {
    de: CelluleId,
    /// Le rang d'instance de la brique saisie (rien pour la brique seule).
    inst: Option<usize>,
    brique: Brique,
    m: Arc<Maillage>,
    slot: String,
    type_id: String,
    /// Le slot capturé dans le repère de la brique, et dans le monde.
    local: Pose,
    monde: Pose,
}

/// Où la copie irait si le doigt se levait ici.
#[derive(Clone)]
pub(super) struct Cible {
    cellule: CelluleId,
    verse: usize,
    pose: Pose,
    /// Le slot ciblé (rien dans un verse vide : la copie va à l'origine).
    slot: Option<(String, Pose)>,
}

pub(super) struct Glisse {
    prise: Prise,
    cible: Option<Cible>,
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

/// Le rayon du doigt (x, y) dans la vue de la caméra `c` (rectangle `r`).
fn rayon(c: &Camera, r: Rect, x: f32, y: f32) -> ([f64; 3], [f64; 3]) {
    let (_, _, oeil) = vue(c, r);
    let o: [f64; 3] = oeil.map(|v| v as f64);
    let cible: [f64; 3] = c.target.map(|v| v as f64);
    let norme = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
        v.map(|x| x / l)
    };
    let croix = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let f = norme(std::array::from_fn(|i| cible[i] - o[i]));
    let s = norme(croix(f, [0.0, 1.0, 0.0]));
    let u = croix(s, f);
    let t = (FOV.to_radians() as f64 / 2.0).tan();
    let aspect = (r.w / r.h.max(1.0)) as f64;
    let nx = ((x - r.x) / r.w.max(1.0) * 2.0 - 1.0) as f64;
    let ny = (1.0 - (y - r.y) / r.h.max(1.0) * 2.0) as f64;
    (o, norme(std::array::from_fn(|i| f[i] + s[i] * nx * t * aspect + u[i] * ny * t)))
}

/// La brique que le rayon touche en premier, et le point touché.
fn toucher(pieces: &[Piece], o: [f64; 3], d: [f64; 3]) -> Option<(usize, [f64; 3])> {
    let mut mieux: Option<(f64, usize)> = None;
    for (i, pc) in pieces.iter().enumerate() {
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
        match &v.construction {
            Some(k) => k
                .instances
                .iter()
                .enumerate()
                .filter_map(|(i, x)| {
                    let b = k.briques.iter().find(|b| b.id == x.brique)?;
                    Some(Piece { inst: Some(i), brique: b, pose: (x.position.map(|c| c as f64), unite(x.rotation.map(|c| c as f64))), m: maillage(b)? })
                })
                .collect(),
            None if v.est_construction() => Vec::new(),
            None => v.brique.as_deref().and_then(|id| self.brique_par_id(id)).and_then(|b| Some(Piece { inst: None, brique: b, pose: ([0.0; 3], slots::DROIT), m: maillage(b)? })).into_iter().collect(),
        }
    }

    /// Une liaison de la méca relie-t-elle ces deux types de slots ?
    fn compatibles(&self, a: &str, b: &str) -> bool {
        self.meca_vue().is_some_and(|m| m.liaisons.iter().any(|l| l.paires.iter().any(|(x, y)| (x == a && y == b) || (x == b && y == a))))
    }

    /// Les doigts dans les cellules Assembleur (`placees` : leur id et leur
    /// rectangle) : saisir une brique, suivre le glisser, poser au lever. À appeler
    /// avant que le geste de l'espace ne tourne les vues.
    pub(super) fn gestes_assembleur(&mut self, cx: &mut Cx, placees: &[(CelluleId, Rect)]) {
        let neufs = cx.ui.doigts_neufs();
        if self.glisse.is_none() && cx.ui.doigts() == 1 {
            for (doigt, x, y) in neufs {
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
                // Un toucher bref : choisir ce slot (ou ne plus le choisir)
                let choix = (g.prise.inst, g.prise.slot.clone());
                if self.slot_touche.get(&g.prise.de) == Some(&choix) {
                    self.slot_touche.remove(&g.prise.de);
                } else {
                    self.slot_touche.insert(g.prise.de, choix);
                }
                return;
            }
            self.avis_assemblage = Some(match self.cibler(&g.prise, placees, x, y) {
                Some(c) => self.poser(&g.prise, &c).unwrap_or_else(|e| e),
                None => "Rien n'est posé : lâcher la brique sur une brique d'une autre cellule Assembleur, près d'un slot compatible et libre.".into(),
            });
            return;
        }
        if let Some(d) = cx.ui.suivi(GLISSE) {
            g.cible = if d.moved { self.cibler(&g.prise, placees, d.x, d.y) } else { None };
            self.glisse = Some(g);
        }
    }

    /// La brique sous le doigt (x, y) dans la cellule `f`, et son slot capturé : le
    /// slot choisi par un toucher sur cette brique, sinon le plus proche du point.
    fn saisir(&self, f: CelluleId, r: Rect, x: f32, y: f32) -> Option<Prise> {
        let cel = self.cellules.get(&f)?;
        let v = self.verses.get(cel.verse)?;
        let pieces = self.pieces(v);
        let (o, d) = rayon(&cel.cam, r, x, y);
        let (i, point) = toucher(&pieces, o, d)?;
        let pc = &pieces[i];
        let locaux = pc.slots_locaux();
        let choisi = self.slot_touche.get(&f).filter(|c| c.0 == pc.inst).and_then(|c| locaux.iter().find(|s| s.0 == c.1));
        let proche = || locaux.iter().min_by(|a, b| distance(composer(pc.pose, a.2).0, point).total_cmp(&distance(composer(pc.pose, b.2).0, point)));
        let s = choisi.or_else(proche)?;
        Some(Prise { de: f, inst: pc.inst, brique: pc.brique.clone(), m: pc.m.clone(), slot: s.0.clone(), type_id: s.1.clone(), local: s.2, monde: composer(pc.pose, s.2) })
    }

    /// Où irait la copie de la brique saisie si le doigt se levait en (x, y).
    fn cibler(&self, prise: &Prise, placees: &[(CelluleId, Rect)], x: f32, y: f32) -> Option<Cible> {
        let &(f, r) = placees.iter().find(|(f, r)| r.contains(x, y) && *f != prise.de && self.mode(*f) == MODE_ASSEMBLEUR)?;
        let cel = self.cellules.get(&f)?;
        let v = self.verses.get(cel.verse)?;
        if v.edition.as_ref().is_some_and(|e| e.revision > 0) {
            return None;
        }
        // Un verse vide reçoit la copie à l'origine
        if v.brique.is_none() && !v.est_construction() {
            return Some(Cible { cellule: f, verse: cel.verse, pose: ([0.0; 3], slots::DROIT), slot: None });
        }
        let pieces = self.pieces(v);
        // Les slots de toutes les briques, pour savoir lesquels sont occupés
        let tous: Vec<(usize, String, String, Pose)> = pieces.iter().enumerate().flat_map(|(i, p)| p.slots().into_iter().map(move |(id, t, s)| (i, id, t, s))).collect();
        let libre = |i: usize, p: [f64; 3]| !tous.iter().any(|(j, _, _, s)| *j != i && distance(s.0, p) < COINCIDENCE);
        let (o, d) = rayon(&cel.cam, r, x, y);
        let (i, point) = match toucher(&pieces, o, d) {
            Some(t) => t,
            None => {
                // À côté des briques : le slot choisi d'un toucher dans cette cellule
                let (inst, id) = self.slot_touche.get(&f)?;
                let i = pieces.iter().position(|p| p.inst == *inst)?;
                (i, tous.iter().find(|(j, s, _, _)| *j == i && s == id)?.3 .0)
            }
        };
        let (_, id, _, s) = tous.iter().filter(|(j, _, t, s)| *j == i && self.compatibles(&prise.type_id, t) && libre(i, s.0)).min_by(|a, b| distance(a.3 .0, point).total_cmp(&distance(b.3 .0, point)))?;
        Some(Cible { cellule: f, verse: cel.verse, pose: accrocher(*s, prise.local), slot: Some((id.clone(), *s)) })
    }

    /// Pose la copie de la brique saisie dans le verse de la cible. Un verse vide
    /// reçoit la brique seule ; sinon le verse devient (ou reste) un brouillon.
    fn poser(&mut self, prise: &Prise, c: &Cible) -> Result<String, String> {
        let st = Stock::new(self.dossier.clone().ok_or("pas de dossier Briques")?);
        let v = self.verses.get(c.verse).ok_or("verse introuvable")?;
        if v.edition.as_ref().is_some_and(|e| e.revision > 0) {
            return Err(format!("La brique du verse « {} » a une copie de travail modifiée : enregistre-la ou abandonne-la d'abord.", v.nom));
        }
        let du_catalogue = self.catalogue.as_ref().and_then(|k| k.brique(&prise.brique.id)).is_some_and(|b| b.modifiee == prise.brique.modifiee);
        if v.brique.is_none() && !v.est_construction() && du_catalogue {
            let nom = v.nom.clone();
            self.verses[c.verse].brique = Some(prise.brique.id.clone());
            return Ok(format!("{} posée dans « {nom} ».", prise.brique.nom));
        }
        let ms = maintenant_ms();
        let mut graine = self.graine;
        let mut k = match (&v.construction, &v.brique) {
            (Some(k), _) => (**k).clone(),
            (None, Some(b)) => {
                let base = self.brique_par_id(b).cloned().ok_or("la brique du verse est introuvable")?;
                let id = slots::id_libre("in-", |_| false, &mut graine);
                Construction { instances: vec![Instance { id, brique: base.id.clone(), position: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0] }], briques: vec![base], ..Default::default() }
            }
            (None, None) => Construction::default(),
        };
        if !v.brouillon {
            k.id = format!("co-{}", base36(ms));
            k.source = "briques".into();
            if k.nom.is_empty() {
                k.nom = v.nom.clone();
            }
        }
        k.modifiee = stock::date_iso(ms);
        let id = slots::id_libre("in-", |s| k.instances.iter().any(|i| i.id == s), &mut graine);
        self.graine = graine;
        k.instances.push(Instance { id, brique: prise.brique.id.clone(), position: en_f32(c.pose.0), rotation: en_f32(c.pose.1) });
        let mut sources = k.briques.clone();
        if !sources.iter().any(|b| b.id == prise.brique.id) {
            sources.push(prise.brique.clone());
        }
        stock::completer(&mut k, &sources, self.meca_vue(), &[]);
        st.enregistrer_brouillon(&k)?;
        let contenu = format!("construction {}", k.id);
        let n = k.instances.len();
        let v = &mut self.verses[c.verse];
        v.construction = Some(Arc::new(k));
        v.brouillon = true;
        v.brique = None;
        v.edition = None;
        let nom = v.nom.clone();
        // Les cellules de ce verse gardent leur vue
        for x in self.cellules.values_mut().filter(|x| x.verse == c.verse) {
            x.cadree = Some(contenu.clone());
        }
        self.slot_touche.remove(&c.cellule);
        let ou = c.slot.as_ref().map_or(String::new(), |s| format!(", slot {} sur slot {}", prise.slot, s.0));
        Ok(format!("{} posée dans « {nom} »{ou} : {n} briques.", prise.brique.nom))
    }

    /// Ce que le mode Assembleur ajoute à la vue de la cellule `f` : le slot choisi,
    /// le slot capturé, et la copie en fantôme accrochée au slot ciblé.
    pub(super) fn objets_assembleur(&self, f: CelluleId) -> Vec<(Arc<Maillage>, Mat4, f32)> {
        let g = crate::glyphes::glyphes();
        let cube = |p: Pose, vif: bool| (g.cube[if vif { 0 } else { 1 }].clone(), placement(en_f32(p.0), en_f32(p.1)), 1.0);
        let mut o = Vec::new();
        if let (Some((inst, id)), Some(v)) = (self.slot_touche.get(&f), self.verse_de(f)) {
            let pieces = self.pieces(v);
            if let Some(s) = pieces.iter().find(|p| p.inst == *inst).and_then(|p| p.slots().into_iter().find(|s| &s.0 == id)) {
                o.push(cube(s.2, true));
            }
        }
        if let Some(gl) = &self.glisse {
            if gl.prise.de == f {
                o.push(cube(gl.prise.monde, true));
            }
            if let Some(c) = gl.cible.as_ref().filter(|c| c.cellule == f) {
                o.push((gl.prise.m.clone(), placement(en_f32(c.pose.0), en_f32(c.pose.1)), FANTOME_POSE));
                if let Some((_, s)) = &c.slot {
                    o.push(cube(*s, true));
                }
            }
        }
        o
    }

    /// Fait du brouillon du verse `vi` une construction du stockage (même id), et
    /// efface le brouillon.
    pub(super) fn enregistrer_assemblage(&mut self, vi: usize) -> Result<String, String> {
        let st = Stock::new(self.dossier.clone().ok_or("pas de dossier Briques")?);
        let v = self.verses.get(vi).ok_or("verse introuvable")?;
        let k = v.construction.as_ref().filter(|_| v.brouillon).ok_or("ce verse n'a pas d'assemblage en cours")?;
        let mut k = (**k).clone();
        k.modifiee = stock::date_iso(maintenant_ms());
        k.source = "briques".into();
        let chemin = st.enregistrer_construction(&k)?;
        st.effacer_brouillon(&k.id);
        let msg = format!("Enregistrée : {} ({}), {} briques, {}", k.nom, k.id, k.instances.len(), chemin.display());
        let v = &mut self.verses[vi];
        v.construction = Some(Arc::new(k));
        v.brouillon = false;
        self.relire();
        Ok(msg)
    }

    /// Pour le pilote : les slots visibles des briques de la cellule `f`, avec leur
    /// position à l'écran (pour viser un glisser).
    fn slots_ecran(&self, f: CelluleId) -> Result<String, String> {
        let cel = self.cellules.get(&f).ok_or("pas de cellule")?;
        let v = self.verses.get(cel.verse).ok_or("pas de verse")?;
        let r = self.surface.placees().iter().find(|p| p.id == f).map(|p| p.contenu).ok_or("cellule non placée")?;
        let (_, mvp, _) = vue(&cel.cam, r);
        let proj = projection(mvp, r);
        let mut s = format!("cellule {f} : {}, {} pièces\n", MODES.get(self.mode(f) as usize).map_or("?", |m| m.0), self.pieces(v).len());
        for (i, p) in self.pieces(v).iter().enumerate() {
            let c = proj(en_f32(p.pose.0)).map_or("hors vue".to_string(), |(q, _)| format!("{:.0} {:.0}", q[0], q[1]));
            s += &format!("pièce {} {} « {} » centre {c}\n", i + 1, p.inst.map_or("seule".to_string(), |k| format!("instance {}", k + 1)), p.brique.nom);
            for (id, t, sl) in p.slots() {
                if let Some((q, _)) = proj(en_f32(sl.0)).filter(|(q, _)| r.contains(q[0], q[1])) {
                    s += &format!("  slot {id} {} : {:.0} {:.0}\n", self.meca_vue().and_then(|m| m.nom_type(&t)).unwrap_or(&t), q[0], q[1]);
                }
            }
        }
        if let Some((inst, id)) = self.slot_touche.get(&f) {
            s += &format!("slot choisi : {} de {}\n", id, inst.map_or("la brique seule".to_string(), |k| format!("l'instance {}", k + 1)));
        }
        if let Some(x) = &self.avis_assemblage {
            s += &format!("avis : {x}\n");
        }
        Ok(s)
    }

    /// Les commandes du pilote du mode Assembleur.
    pub(super) fn piloter_assembleur(&mut self, m: &[String]) -> Result<String, String> {
        let f = match m.get(1) {
            Some(n) => n.parse::<CelluleId>().map_err(|_| format!("« {n} » : un numéro de cellule"))?,
            None => self.active,
        };
        match m[0].as_str() {
            "slots-ecran" => self.slots_ecran(f),
            "enregistrer-assemblage" => {
                let vi = self.cellules.get(&f).map(|c| c.verse).ok_or("pas de cellule")?;
                self.enregistrer_assemblage(vi)
            }
            x => Err(format!("commande inconnue : {x}")),
        }
    }
}
